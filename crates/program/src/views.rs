//! The views, in the program (N5, the design's 1 and 5.1): the two traits
//! the views crate draws its view lists and its annex view sites over,
//! read here rather than in industry. [`Read`] is the `Registry`: one
//! fresh answer of endpoint 30 (`GET /v1/annexes`, the design's 2.4), the
//! names, origins, served and pins it carries, and nothing else.
//! [`Copies`] is the `Vouched`: the folder of the annexes' copies, read
//! by the trait's own contract, and the contract alone —
//!
//! - the set is the one the apply wrote **beside** the copy, never the
//!   one inside it: [`set`](Vouched::set) reads `<folder>/<annex>.set.json`
//!   and nothing under the copy is ever taken for the set;
//! - **no link is followed anywhere on the way**: the folder, the copy,
//!   a folder on the way and the file are each looked at without
//!   following it ([`read_plain`], industry's own reading verbatim), a
//!   folder must be a folder and the file a regular file, and anything
//!   else is None;
//! - no file larger than [`LARGEST`](annex_view::LARGEST) is read whole;
//! - the pin is read when it is asked — endpoint 30 is read at the
//!   moment the site answers, never kept from the start (industry reads
//!   the clone's `industry.toml` at serve time for the same reason,
//!   #2528) — and an answer that does not come is a pin that cannot be
//!   read: nothing is served, and the people's pages are not stopped by
//!   it (the design's 2.6, rule 4);
//! - no part of a way may be empty, `.` or `..`, or hold a `/`, a `\`,
//!   a `%` or a NUL ([`plain_part`]): nothing here hands a name of the
//!   request or of an answer to the disk unchecked.
//!
//! The folder of the copies is compiled in ([`COPIES_FOLDER`], the
//! design's 4.1: no setting names it); the tests of the unit name their
//! own through [`crate::run_with_copies`], as industry's tests named
//! theirs beside `FOLDER`.
//!
//! What waits on endpoints this program does not have: [`Registry::door`]
//! answers None, because none of the endpoints of N2a carries the
//! bridge's door — the bridge and its signing are the door family,
//! endpoint 31 with N2b and R2 — so the list poll is not started here.
//! Industry asks the annexes for their lists, and endpoint 30 says what each
//! puts in the menu ([`Read::menu`]). The plugin views of the vouched copies
//! need no list.

use std::collections::BTreeMap;
use std::collections::{BTreeSet, HashMap};
use std::io::Read as _;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use bytes::Bytes;
use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use tehas_interface_inside::{Call, Error, Inside, Share};
use tehas_interface_model::AnnexPage;
use tehas_interface_model::annexes::{Annex, Annexes, MenuView};
use tehas_interface_model::seen::Seen;
use tehas_interface_views::annex_view::{self, LARGEST};
use tehas_interface_views::view_list::BODY_MAX;
use tehas_interface_views::wire::view_list::hides;
use tehas_interface_views::{Registry, Vouched};

use crate::log::Lines;
use crate::serve::State;

/// The folder that holds the annexes' view copies, one folder per annex
/// named for it, each with its set beside it: root's, read only, made by
/// the apply (`industry annex apply`, the design's 4.1). Compiled in —
/// the program reads no setting (the E6 condition), and the uid check on
/// `ui.sock` guards the calls, not a path in a file.
pub const COPIES_FOLDER: &str = "/var/lib/industry-annex-views";

/// The name of an annex's set beside its copy, after the annex's name:
/// the digests every serve checks against, as the apply wrote them. The
/// copy's own set is a different file, and is never read.
const SET_BESIDE: &str = ".set.json";

/// Whether one part of a way is plain: not empty, not `.` nor `..`, and
/// holding no `/`, no `\`, no `%` and no NUL. The `Vouched` doc's rule,
/// held by the supplier of the reading, as the doc says.
fn plain_part(part: &str) -> bool {
    !part.is_empty() && part != "." && part != ".." && !part.contains(['/', '\\', '%', '\0'])
}

/// Every name the endpoint has ever answered with, kept for the life of
/// the process, so [`Registry::known`] can hand out a slice of `&str`
/// that borrows from something that outlives the read it came of. The
/// names are few, short, and come from the checked peer on `ui.sock`;
/// one leak each is the price of the trait's borrowed slice, and the
/// table behind it keeps the leak at one per name however often the
/// endpoint is read.
fn intern(name: &str) -> &'static str {
    static NAMES: OnceLock<Mutex<BTreeMap<String, &'static str>>> = OnceLock::new();
    let names = NAMES.get_or_init(Default::default);
    let mut names = names.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = names.get(name) {
        return known;
    }
    let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(name.to_owned(), kept);
    kept
}

/// Endpoint 30, read at one moment: the one answer every ask of the two
/// traits of this unit is made from. Made once per ask of the site or of
/// the page, never kept across a life: the pin is read when it is asked.
#[derive(Clone, Debug)]
pub struct Read {
    annexes: Annexes,
    /// The names in the registry's order, interned so `known` can hand
    /// out a slice (see [`intern`]).
    names: Vec<&'static str>,
    /// By which rights the answer was made. None of an answer that did not come.
    pub(crate) seen: Option<Seen>,
}

impl Read {
    /// The registry `answer` names. An answer that did not come is the
    /// empty one: every ask of it is nothing, which is what a pin that
    /// cannot be read is.
    pub fn new(answer: Annexes) -> Read {
        Read {
            names: answer.annexes.iter().map(|a| intern(&a.name)).collect(),
            annexes: answer,
            seen: None,
        }
    }

    /// The one entry `annex` names, when a plain name registers it.
    fn annex(&self, annex: &str) -> Option<&Annex> {
        plain_part(annex)
            .then(|| self.annexes.annexes.iter().find(|a| a.name == annex))
            .flatten()
    }

    /// Whether the view site of `annex` is served, with a release pinned.
    pub(crate) fn serves(&self, annex: &str) -> bool {
        self.annex(annex)
            .is_some_and(|a| a.served && a.pinned.is_some())
    }

    /// Whether `annex` is on for some factory that the person of the read may read.
    pub(crate) fn on_for_some(&self, annex: &str) -> bool {
        self.annex(annex).is_some_and(|a| !a.factories.is_empty())
    }

    /// Whether a factory may be missing in the lists for now.
    pub(crate) fn waiting(&self) -> bool {
        self.seen.as_ref().is_some_and(|seen| seen.waiting)
    }

    /// Whether industry lists `factory` among those `annex` is on for.
    pub(crate) fn on_for(&self, annex: &str, factory: &str) -> bool {
        self.annex(annex)
            .is_some_and(|a| a.factories.iter().any(|f| f == factory))
    }

    /// What the annexes' own lists put in the menu, each with its annex, of those
    /// alone that are on for some factory of the person's. A list is a stranger's text, so it is held to a list's own limits here too: one
    /// that is longer than a list may be, or has a character that hides, gives
    /// nothing at all, and an address that is no plain path of the pages' own
    /// site is left out.
    pub(crate) fn menu(&self) -> impl Iterator<Item = (&str, &MenuView)> {
        let annexes = self.annexes.annexes.iter();
        let annexes = annexes.filter(|a| self.on_for_some(&a.name) && !hides(&a.name));
        annexes.filter(|a| within_limits(&a.menu)).flat_map(|a| {
            let views = a.menu.iter().filter(|v| same_site_path(&v.path));
            views.map(|v| (a.name.as_str(), v))
        })
    }

    /// The pages the annexes have for people, each for the factories of
    /// `may_name` that its annex is on for (`view_page::row_links` has Obeya's
    /// room besides). An annex that says none has none, and
    /// so has one whose address is no page of its own origin.
    pub(crate) fn pages(&self, may_name: impl Fn(&str) -> bool) -> Vec<AnnexPage> {
        let annexes = self.annexes.annexes.iter().filter_map(|a| {
            let path = a
                .page
                .as_deref()
                .filter(|p| same_site_path(p) && !hides(p))?;
            let shown = plain_part(&a.name) && !hides(&a.name) && is_web_origin(&a.origin);
            let on = a.factories.iter().filter(|f| may_name(f));
            shown.then(|| AnnexPage {
                name: a.name.clone(),
                url: format!("{}{path}", a.origin),
                factories: on.cloned().collect(),
            })
        });
        annexes.collect()
    }
}

/// Whether `origin` is a scheme of the web and a host, with a port if any, so that
/// a path after it leads to that host.
fn is_web_origin(origin: &str) -> bool {
    let host = ["http://", "https://"]
        .iter()
        .find_map(|scheme| origin.strip_prefix(scheme));
    host.is_some_and(|host| {
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':');
        !host.is_empty() && host.chars().all(plain)
    })
}

/// Whether the words of `list` are no longer than a whole list may be, and all
/// of them show.
fn within_limits(list: &[MenuView]) -> bool {
    let words = |v: &MenuView| v.id.len() + v.title.len() + v.path.len();
    list.iter().map(words).sum::<usize>() <= BODY_MAX
        && !list
            .iter()
            .any(|v| hides(&v.id) || hides(&v.title) || hides(&v.path))
}

/// Whether `path` stays on the site of the page that links it: it starts with
/// one `/`, so it names no scheme and no other host, and has no backslash, which
/// a browser reads as a slash, and no control character, which it strips.
fn same_site_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
}

impl Registry for Read {
    /// Every annex industry knows, in the registry's order.
    fn known(&self) -> &[&str] {
        &self.names
    }

    /// The origin `annex` is registered at: its entry's `url`, as the
    /// settings hold it. None when nothing registers it.
    fn url(&self, annex: &str) -> Option<String> {
        self.annex(annex).map(|a| a.origin.clone())
    }

    /// The bridge's door: no endpoint of N2a carries it (the door's
    /// family is endpoint 31, with N2b and R2), so there is none to
    /// name, and the list poll is not started. Every other ask of the
    /// views needs no door.
    fn door(&self) -> Option<SocketAddr> {
        None
    }

    /// The annexes whose view site is served: registered with a release
    /// and on for at least one factory when the workshop started — the
    /// `served` of each entry, worked out by industry where the settings
    /// are.
    fn served(&self) -> BTreeSet<String> {
        self.annexes
            .annexes
            .iter()
            .filter(|a| a.served)
            .map(|a| a.name.clone())
            .collect()
    }

    /// The origin of `annex`'s view site beside the landing site; None
    /// while there is no landing site, which is what no `view_origin`
    /// in the entry says.
    fn view_site(&self, annex: &str) -> Option<String> {
        self.annex(annex).and_then(|a| a.view_origin.clone())
    }
}

/// The folder of the annexes' copies with the registry read beside it:
/// the `Vouched`, read by its doc's rules alone. The folder is root's
/// and the set beside the copy is root's, and this is safe only where
/// nobody who runs the sessions can change the way in between — the
/// apply writes both, and the design's 4.1 has the copies in a folder of
/// root's, mode 0755, read only to everyone else.
#[derive(Debug)]
pub struct Copies<'a> {
    folder: &'a Path,
    read: &'a Read,
}

impl<'a> Copies<'a> {
    /// The copies in `folder`, pinned as `read` names them now.
    pub fn new(folder: &'a Path, read: &'a Read) -> Copies<'a> {
        Copies { folder, read }
    }
}

impl Vouched for Copies<'_> {
    /// The release tag the settings pin `annex` at now: what the fresh
    /// answer names, and None when the answer did not come, names no
    /// such annex, or pins none — an unreadable pin serves nothing.
    fn pinned(&self, annex: &str) -> Option<String> {
        self.read.annex(annex).and_then(|a| a.pinned.clone())
    }

    /// The names of what is in the `plugin` folder of `annex`'s copy, in
    /// any order and unchecked: the listing gives only names, and every
    /// read that follows them goes through [`read_plain`], so a folder
    /// that is a link holds no manifest and no file (industry's own
    /// listing is this same one).
    fn plugins(&self, annex: &str) -> Vec<String> {
        if !plain_part(annex) {
            return Vec::new();
        }
        if !std::fs::symlink_metadata(self.folder).is_ok_and(|m| m.is_dir()) {
            return Vec::new();
        }
        let Ok(folders) = std::fs::read_dir(self.folder.join(annex).join("plugin")) else {
            return Vec::new();
        };
        folders
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect()
    }

    /// The bytes of the set beside `annex`'s copy — never the one
    /// inside it, which is what a forged copy agrees with instead
    /// (#2528).
    fn set(&self, annex: &str) -> Option<Vec<u8>> {
        if !plain_part(annex) {
            return None;
        }
        read_plain(self.folder, &[&format!("{annex}{SET_BESIDE}")])
    }

    /// The bytes of the file of `annex`'s copy that `parts` name. Every
    /// part of the way is held to the doc's rule before it is looked at,
    /// and the look itself follows nothing — the folder of the copies
    /// included, which `read_plain` could not see once the annex's name
    /// is joined to it (the kernel would resolve the folder for us, as
    /// any other part of the way).
    fn file(&self, annex: &str, parts: &[&str]) -> Option<Vec<u8>> {
        if !plain_part(annex) || !parts.iter().all(|p| plain_part(p)) {
            return None;
        }
        if !std::fs::symlink_metadata(self.folder).ok()?.is_dir() {
            return None;
        }
        read_plain(&self.folder.join(annex), parts)
    }
}

/// The bytes of the regular file `parts` names under `copy`, when no
/// part of the way, `copy` itself included, is a link: each is looked at
/// without following it, a folder must be a folder and the file a
/// regular file of at most [`LARGEST`](annex_view::LARGEST) bytes.
/// Industry's `read_plain` (its `web/annex_view.rs`, as 2.2 has it), whole —
/// the one reading rule the `Vouched` doc hands to the supplier, and the
/// one the program now holds.
fn read_plain(copy: &Path, parts: &[&str]) -> Option<Vec<u8>> {
    let (last, folders) = parts.split_last()?;
    let mut at = copy.to_path_buf();
    if !std::fs::symlink_metadata(&at).ok()?.is_dir() {
        return None;
    }
    for f in folders {
        at.push(f);
        if !std::fs::symlink_metadata(&at).ok()?.is_dir() {
            return None;
        }
    }
    at.push(last);
    let meta = std::fs::symlink_metadata(&at).ok()?;
    if !meta.is_file() {
        return None;
    }
    if meta.len() > LARGEST {
        too_large(&at);
        return None;
    }
    // Read at most one byte past the limit, so a file that grew after the
    // look above is still never read whole.
    let mut bytes = Vec::new();
    std::fs::File::open(&at)
        .ok()?
        .take(LARGEST + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > LARGEST {
        too_large(&at);
        return None;
    }
    Some(bytes)
}

/// Says in the program's log that the file at `at` is not served for its
/// size.
fn too_large(at: &Path) {
    static LINES: OnceLock<Lines> = OnceLock::new();
    LINES.get_or_init(Lines::default).say(&format!(
        "annex view: {} is larger than {LARGEST} bytes, the most the view site reads; not served",
        at.display()
    ));
}

/// Endpoint 30, read now for the person of `call`: the answer of the moment, or
/// None where it does not come. The views' pins are read at ask time, never kept
/// from the start. The log says that it does not come ([`Said`]).
pub(crate) async fn asked(state: &State, call: &Call) -> Result<Option<Read>, Error> {
    let answer = state.inside.annexes(call).await;
    unless_signed_out(state, answer)
}

/// The same for a page, whose menu has the annexes' entries of this answer alone. A
/// question that fails within [`AT_ONCE`], by a broken connection or a 5xx, is asked
/// once more. One that took longer is not, so that no page waits for two long answers,
/// and neither is one answered with a 4xx or with what does not read. The log hears of
/// the last answer.
pub(crate) async fn asked_for_page(state: &State, call: &Call) -> Result<Option<Read>, Error> {
    let begun = Instant::now();
    let mut answer = state.inside.annexes(call).await;
    if matches!(answer, Err(Error::Quiet(_))) && begun.elapsed() < AT_ONCE {
        answer = state.inside.annexes(call).await;
    }
    unless_signed_out(state, answer)
}

/// How soon a page's question about the annexes has failed for it to be asked again.
const AT_ONCE: Duration = Duration::from_secs(1);

fn unless_signed_out(
    state: &State,
    answer: Result<(Annexes, Seen), Error>,
) -> Result<Option<Read>, Error> {
    match answer {
        Err(out @ Error::SignedOut { .. }) => Err(out),
        answer => Ok(said(state, answer)),
    }
}

/// The same for the views' own sites, which ask for nobody: they go by the
/// names, the origins and the pins, and by no factory.
async fn for_sites(state: &State) -> Option<Read> {
    read_over(&state.inside, &state.annexes_said, (state.now)()).await
}

async fn read_over(inside: &Inside, said: &Said, now: i64) -> Option<Read> {
    // One answer for whoever opens a view, signed in or not. In the share of those who
    // are not, it would find no place while they fill it, and nobody's views had files.
    let call = Call::none().share(Share::Program);
    of(inside.annexes(&call).await, said, now)
}

/// What `answer` of the annexes says, and None where there is none, with its line
/// in the log.
pub(crate) fn said(state: &State, answer: Result<(Annexes, Seen), Error>) -> Option<Read> {
    of(answer, &state.annexes_said, (state.now)())
}

fn of(answer: Result<(Annexes, Seen), Error>, said: &Said, now: i64) -> Option<Read> {
    said.say(answer.as_ref().err().map(kind), now);
    let (annexes, seen) = answer.ok()?;
    Some(Read {
        seen: Some(seen),
        ..Read::new(annexes)
    })
}

/// What kind of failure a call to industry met, in the program's own words
/// and a status alone. The error's own text goes neither to a page nor to the
/// log: it can hold a value of the answer, or the socket's path.
pub(crate) fn kind(why: &Error) -> String {
    match why {
        Error::Quiet(_) | Error::Broken(_) => "industry is not answering".to_owned(),
        Error::SignedOut { .. } => "industry answered 401".to_owned(),
        Error::Problem { status, .. } => format!("industry answered {}", status.as_u16()),
        _ => "industry's answer does not read".to_owned(),
    }
}

/// The fewest seconds between two lines of the log on one [`Said`]: ten
/// minutes, as the views crate has it for a view list.
const SAY_EVERY: i64 = 600;

/// What the log last said of one kind of call that many requests make: the read
/// of the annexes, which every page asks for, and the relay of a framed view's
/// calls. A failure is said once and not at each request: a line when the kind
/// of failure changes, and when it is over, but for the first one no sooner
/// than [`SAY_EVERY`] after the line before. A change held back is said at the
/// first call after that, if it still is one.
#[derive(Debug)]
pub(crate) struct Said {
    failed: &'static str,
    mended: &'static str,
    last: Mutex<(Option<String>, Option<i64>)>,
}

impl Said {
    fn new(failed: &'static str, mended: &'static str) -> Said {
        let last = Mutex::default();
        Said {
            failed,
            mended,
            last,
        }
    }

    /// Of the read of the annexes.
    pub(crate) fn of_annexes() -> Said {
        Said::new(
            "the annexes were not read, so no view is shown",
            "the annexes are read again",
        )
    }

    /// Of the relay (`crate::relay`).
    pub(crate) fn of_relay() -> Said {
        Said::new(
            "a call of a framed view had no answer to pass on",
            "the calls of the framed views are answered again",
        )
    }

    /// Logs `failure`, or its end where it is `None`, by that rule, and
    /// answers the line.
    pub(crate) fn say(&self, failure: Option<String>, now: i64) -> Option<String> {
        let mut said = self.last.lock().unwrap_or_else(|e| e.into_inner());
        let (was, at) = &*said;
        if *was == failure || at.is_some_and(|at| (0..SAY_EVERY).contains(&(now - at))) {
            return None;
        }
        let line = match &failure {
            Some(kind) => format!("industry-interface: {}: {kind}", self.failed),
            None => format!("industry-interface: {}", self.mended),
        };
        eprintln!("{line}");
        *said = (failure, Some(now));
        Some(line)
    }
}

/// The answer of annex `annex`'s view site, read from the copy as it
/// stands now: no session is read, no cookie set, and the site is the
/// views crate's own — this unit hands it the two traits and the landing
/// site, which alone may frame the files, and composes no answer of its own.
pub(crate) async fn answer_site(state: &Arc<State>, annex: &str, request: Request) -> Response {
    // An industry that is not answering pins nothing, which serves nothing and
    // stops no page (the design's 2.6, rule 4).
    let read = state.one_read.of(state).await;
    let read = read.unwrap_or_else(|| Arc::new(Read::new(Annexes::default())));
    let copies = Copies::new(&state.copies, &read);
    let landing = state.landing.as_slice();
    let answer = annex_view::site(&*read, &copies, annex, &request, landing);
    if answer.status() != StatusCode::OK {
        return answer;
    }
    let (head, body) = answer.into_parts();
    // The body is one piece, which is there already.
    match to_bytes(body, usize::MAX).await {
        Ok(file) => {
            let at = format!("{annex}{}", request.uri().path());
            Response::from_parts(head, Body::from(state.one_copy.of(at, file)))
        }
        Err(_) => crate::serve::quiet_line(),
    }
}

/// The read of the annexes (30) that is under way for a file of a view. Whoever
/// asks for a file meanwhile takes its answer, so all the files of all the views
/// that are asked for at one moment cost one question. It is kept no longer.
#[derive(Default)]
pub(crate) struct OneRead(Mutex<Option<UnderWay>>);

/// How old a question may be for one more file to take its answer. With an older
/// one, a frame could miss the version that its page has just named.
const JOINS: Duration = Duration::from_secs(1);

/// Since when the task asks, the task, and what it answers.
type UnderWay = (
    Instant,
    AbortHandle,
    Shared<BoxFuture<'static, Option<Arc<Read>>>>,
);

impl OneRead {
    async fn of(&self, state: &Arc<State>) -> Option<Arc<Read>> {
        let answer = {
            let mut under_way = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            match &*under_way {
                Some((begun, task, answer)) if !task.is_finished() && begun.elapsed() < JOINS => {
                    answer.clone()
                }
                _ => {
                    let state = Arc::clone(state);
                    let task = tokio::spawn(async move { for_sites(&state).await.map(Arc::new) });
                    let ends = task.abort_handle();
                    // A task that broke has no answer.
                    let answer = task.map(|read| read.ok().flatten()).boxed().shared();
                    *under_way = Some((Instant::now(), ends, answer.clone()));
                    answer
                }
            }
        };
        answer.await
    }
}

/// The files that are on their way to somebody, by where they are. Each is read
/// anew for whoever asks, and checked, and all who are sent the same bytes are
/// sent them from one copy. So what slow readers hold is a few files and not one
/// for each of them.
#[derive(Default)]
pub(crate) struct OneCopy(Mutex<HashMap<String, Weak<Bytes>>>);

impl OneCopy {
    fn of(&self, at: String, file: Bytes) -> Bytes {
        struct Shared(Arc<Bytes>);
        impl AsRef<[u8]> for Shared {
            fn as_ref(&self) -> &[u8] {
                &self.0
            }
        }
        let mut files = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let first = files.get(&at).and_then(Weak::upgrade);
        let first = first.filter(|first| **first == file).unwrap_or_else(|| {
            files.retain(|_, one| one.strong_count() > 0);
            let first = Arc::new(file);
            files.insert(at, Arc::downgrade(&first));
            first
        });
        Bytes::from_owner(Shared(first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_sent_the_same_file_shares_one_copy() {
        let files = OneCopy::default();
        let sent = |at: &str, bytes: &'static str| {
            files.of(at.to_owned(), Bytes::copy_from_slice(bytes.as_bytes()))
        };
        let one = sent("a", "x");
        let two = sent("a", "x");
        assert_eq!(one.as_ptr(), two.as_ptr());
        // Another file at the same place is another one.
        let new = sent("a", "y");
        assert_eq!((&one[..], &new[..]), (&b"x"[..], &b"y"[..]));
        drop((one, two, new));
        sent("b", "x");
        assert_eq!(
            files.0.lock().unwrap().len(),
            1,
            "what has left is forgotten"
        );
    }
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn an_origin_of_the_web_is_a_scheme_and_a_host() {
        for good in ["http://memo.example", "https://memo-1.example:8443"] {
            assert!(is_web_origin(good), "{good}");
        }
        let bad = [
            "",
            "http://",
            "memo.example",
            "javascript://a",
            "ftp://a.example",
        ];
        let more = [
            "http://a.example/b",
            "http://me@a.example",
            "http://a b",
            "//a.example",
        ];
        for bad in bad.into_iter().chain(more) {
            assert!(!is_web_origin(bad), "{bad}");
        }
    }

    /// A failed read of the annexes is in the log by its kind, once per change
    /// and at most every ten minutes, with nothing that industry wrote.
    #[tokio::test]
    async fn a_failed_read_of_the_annexes_is_said_once_per_change() {
        use tehas_interface_fake_industry::{Answer, FakeIndustry};
        let fake = FakeIndustry::start().await.expect("no fake ui.sock");
        let inside = Inside::new(fake.path());
        let said = Said::of_annexes();
        let good = Answer::json(&json!({"annexes": []}));
        let refused = |status| Answer::problem(status, "secret-kind", "secret title").odd();
        let odd = Answer::json(&json!({"secret": "secret"})).odd();
        let not_read = "the annexes were not read, so no view is shown";
        // The second, the answer, and what the log's last line says then.
        for (now, answer, last) in [
            (0, good.clone(), None),
            (1, refused(403), Some(("industry answered 403", 1))),
            (2, refused(403), Some(("industry answered 403", 1))),
            // Another kind waits, and so does the end of it.
            (3, odd.clone(), Some(("industry answered 403", 1))),
            (600, good.clone(), Some(("industry answered 403", 1))),
            (
                601,
                odd.clone(),
                Some(("industry's answer does not read", 601)),
            ),
            (9000, odd, Some(("industry's answer does not read", 601))),
            (
                9001,
                refused(500),
                Some(("industry is not answering", 9001)),
            ),
        ] {
            fake.record("GET", "/v1/annexes", answer);
            read_over(&inside, &said, now).await;
            let is = said.last.lock().unwrap().clone();
            let wanted = last.map(|(kind, at)| (Some(kind.to_owned()), Some(at)));
            assert_eq!(is, wanted.unwrap_or_default(), "at {now}");
        }
        let quiet = Some("industry is not answering".to_owned());
        assert_eq!(said.say(quiet.clone(), 20_000), None);
        let again = "industry-interface: the annexes are read again";
        assert_eq!(said.say(None, 20_000).as_deref(), Some(again));
        assert_eq!(said.say(None, 30_000), None);
        let line = said.say(quiet, 30_000).expect("a line");
        let wanted = format!("industry-interface: {not_read}: industry is not answering");
        assert_eq!(line, wanted);
        fake.stop();
    }

    /// The annex of these tests.
    const ANNEX: &str = "green";
    const PINNED: &str = "v1.1.0-beta.2";

    /// A fresh, empty directory under the temp dir, gone when the value
    /// drops, so a test leaves nothing behind whether it passes or
    /// panics (the shape the views crate's tests use).
    struct TestDir(PathBuf);

    impl TestDir {
        fn new(prefix: &str) -> TestDir {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("{prefix}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("TestDir: cannot make the directory");
            TestDir(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The registry read of one annex, served and pinned.
    fn answer(pinned: Option<&str>, served: bool, view_origin: Option<&str>) -> Annexes {
        serde_json::from_value(json!({
            "annexes": [{
                "name": ANNEX,
                "origin": "http://green.example",
                "view_origin": view_origin,
                "served": served,
                "pinned": pinned,
                "factories": ["acme"],
            }],
        }))
        .expect("the answer reads")
    }

    /// A copy as the apply writes it: the folder, its `plugin/room` file
    /// `name`, and the set beside the copy. `inside` is the copy's own
    /// set, which the reading must never take.
    fn copy_with_set(d: &Path, beside: &[u8], inside: &[u8], name: &str, bytes: &[u8]) -> PathBuf {
        let copy = d.join(ANNEX);
        let room = copy.join("plugin/room");
        std::fs::create_dir_all(&room).unwrap();
        std::fs::write(room.join(name), bytes).unwrap();
        std::fs::write(copy.join("vouched.json"), inside).unwrap();
        std::fs::write(d.join(format!("{ANNEX}{SET_BESIDE}")), beside).unwrap();
        copy
    }

    /// The `Registry` of one read: the names in order, the origins, the
    /// served set, the view site — and the door, which none of N2a's
    /// endpoints can name.
    #[test]
    fn the_registry_answers_endpoint_30() {
        let read = Read::new(answer(
            Some(PINNED),
            true,
            Some("http://green-view.example"),
        ));
        assert_eq!(read.known(), [ANNEX]);
        assert_eq!(read.url(ANNEX).as_deref(), Some("http://green.example"));
        assert_eq!(read.url("other"), None);
        assert_eq!(read.served(), [ANNEX.to_owned()].into_iter().collect());
        assert_eq!(
            read.view_site(ANNEX).as_deref(),
            Some("http://green-view.example")
        );
        // No landing site, no view site: the entry says so, and None it
        // stays — not knowing is not being unserved.
        let no_site = Read::new(answer(Some(PINNED), true, None));
        assert_eq!(no_site.view_site(ANNEX), None);
        // Off: not among the served, whatever else it says.
        let off = Read::new(answer(
            Some(PINNED),
            false,
            Some("http://green-view.example"),
        ));
        assert!(off.served().is_empty());
        // The bridge's door is the door family's to bring (endpoint 31).
        assert_eq!(read.door(), None);
    }

    /// `served` is what the workshop served at start, independent of
    /// the pin: an annex served and pinned by nothing is among the
    /// served all the same, the pin being the ask's own to miss (the
    /// seam's words, and the reading tests never see the served set).
    #[test]
    fn the_served_set_does_not_ask_the_pin() {
        let d = TestDir::new("n5-served");
        let read = Read::new(answer(None, true, Some("http://green-view.example")));
        assert_eq!(read.served(), [ANNEX.to_owned()].into_iter().collect());
        let copies = Copies::new(d.path(), &read);
        assert_eq!(copies.pinned(ANNEX), None, "the answer pins none");
    }

    /// The `Registry` of an answer that did not come: no names, nothing
    /// served, no origin — the empty read asks nothing.
    #[test]
    fn an_answer_that_did_not_come_is_the_empty_registry() {
        let read = Read::new(Annexes::default());
        assert!(read.known().is_empty());
        assert_eq!(read.url(ANNEX), None);
        assert!(read.served().is_empty());
        assert_eq!(read.view_site(ANNEX), None);
    }

    /// The pin is the answer's, asked now: Some while the answer pins
    /// it, None for an annex nothing pins, None where the whole read
    /// was empty, and None for a name that is no part at all.
    #[test]
    fn the_pin_is_read_when_it_is_asked() {
        let d = TestDir::new("n5-pin");
        let read = Read::new(answer(Some(PINNED), true, None));
        let copies = Copies::new(d.path(), &read);
        assert_eq!(copies.pinned(ANNEX).as_deref(), Some(PINNED));
        assert_eq!(copies.pinned("other"), None);
        let empty = Read::new(Annexes::default());
        let none = Copies::new(d.path(), &empty);
        assert_eq!(none.pinned(ANNEX), None);
        // The pin asks nothing of the disk, so these names answer
        // nothing by the answer's own table; the disk rule for the same
        // names is driven where the disk is touched, in the file, set
        // and listing tests below.
        for odd in ["", ".", "..", "a/b", "a\\b", "a%b", "a\0b"] {
            assert_eq!(copies.pinned(odd), None, "a name that is no part: {odd:?}");
        }
    }

    /// The set is the one beside the copy, never the one inside it:
    /// the copy's own set, agreeing with the copy, is not what `set`
    /// hands back (#2528).
    #[test]
    fn the_set_is_the_one_beside_the_copy() {
        let d = TestDir::new("n5-set");
        let read = Read::new(answer(Some(PINNED), true, None));
        let copies = Copies::new(d.path(), &read);
        copy_with_set(d.path(), b"beside", b"inside", "x.js", b"x");
        assert_eq!(copies.set(ANNEX).unwrap(), b"beside");
        // No set beside: no set, whatever the copy holds.
        std::fs::remove_file(d.path().join(format!("{ANNEX}{SET_BESIDE}"))).unwrap();
        assert_eq!(copies.set(ANNEX), None);
        // A set beside that is a link, a folder, or nothing at all.
        std::fs::write(d.path().join("elsewhere"), b"elsewhere").unwrap();
        std::os::unix::fs::symlink(
            d.path().join("elsewhere"),
            d.path().join(ANNEX).join(SET_BESIDE),
        )
        .unwrap();
        assert_eq!(copies.set(ANNEX), None);
        std::fs::create_dir(d.path().join(format!("{ANNEX}{SET_BESIDE}"))).unwrap();
        assert_eq!(copies.set(ANNEX), None);
    }

    /// A file, an index or a set is read up to the limit and not one byte
    /// past it (tehas-app/tehas-industry#2557).
    #[test]
    fn a_file_larger_than_the_limit_is_not_read() {
        let d = TestDir::new("n5-large");
        let read = Read::new(answer(Some(PINNED), true, None));
        let copies = Copies::new(d.path(), &read);
        let copy = copy_with_set(d.path(), b"beside", b"inside", "x.js", b"x");
        let whole = usize::try_from(LARGEST).unwrap();
        let mut bytes = vec![b' '; whole];
        let (file, set) = (
            copy.join("plugin/room/x.js"),
            d.path().join(format!("{ANNEX}{SET_BESIDE}")),
        );
        let lengths = || {
            let file = copies.file(ANNEX, &["plugin", "room", "x.js"]);
            [file, copies.set(ANNEX)].map(|read| read.map(|b| b.len()))
        };
        for at in [&file, &set] {
            std::fs::write(at, &bytes).unwrap();
        }
        assert_eq!(lengths(), [Some(whole); 2], "files at the limit");
        bytes.push(b' ');
        for at in [&file, &set] {
            std::fs::write(at, &bytes).unwrap();
        }
        assert_eq!(lengths(), [None; 2], "files one byte over it");
    }

    /// A file far over the limit is refused by its size before a byte of it
    /// is read, so a huge one costs no more than a small one: this one is
    /// sparse and would take a long while to read whole
    /// (tehas-app/tehas-industry#2557).
    #[test]
    fn a_file_far_over_the_limit_is_never_read() {
        let d = TestDir::new("n5-huge");
        let copy = copy_with_set(d.path(), b"beside", b"inside", "x.js", b"x");
        std::fs::File::create(copy.join("plugin/room/huge.js"))
            .unwrap()
            .set_len(LARGEST * 1024)
            .unwrap();
        assert!(read_plain(&copy, &["plugin", "room", "huge.js"]).is_none());
        // The one beside it, well under the limit, still reads.
        assert!(read_plain(&copy, &["plugin", "room", "x.js"]).is_some());
    }

    /// No link is followed anywhere on the way: not the folder of the
    /// copies, not the copy, not a folder on the way, not the file. Each
    /// is looked at without following it, a folder must be a folder and
    /// the file a regular file, and anything else is None.
    /// Every leg is built so that following the link would reach the
    /// very bytes the ask names: a leg whose target is unreachable
    /// either way answers None with the check removed too, and proves
    /// nothing. Each of these fails the moment a look starts following.
    #[test]
    fn no_link_is_followed_anywhere_on_the_way() {
        let d = TestDir::new("n5-links");
        let read = Read::new(answer(Some(PINNED), true, None));
        let real = TestDir::new("n5-links-real");
        let room = real.path().join("plugin/room");
        std::fs::create_dir_all(&room).unwrap();
        std::fs::write(room.join("x.js"), b"x").unwrap();

        // The file itself a link: followed, the bytes are there and the
        // ask would answer them.
        copy_with_set(d.path(), b"beside", b"inside", "x.js", b"x");
        std::fs::remove_file(d.path().join(ANNEX).join("plugin/room/x.js")).unwrap();
        std::os::unix::fs::symlink(
            room.join("x.js"),
            d.path().join(ANNEX).join("plugin/room/x.js"),
        )
        .unwrap();
        let copies = Copies::new(d.path(), &read);
        assert_eq!(copies.file(ANNEX, &["plugin", "room", "x.js"]), None);

        // A folder on the way a link, pointed at the folder that holds
        // `room`: followed, `plugin/room/x.js` resolves to real bytes.
        let d = TestDir::new("n5-links-folder");
        copy_with_set(d.path(), b"beside", b"inside", "keep", b"k");
        std::fs::remove_dir_all(d.path().join(ANNEX).join("plugin")).unwrap();
        std::os::unix::fs::symlink(
            real.path().join("plugin"),
            d.path().join(ANNEX).join("plugin"),
        )
        .unwrap();
        let copies = Copies::new(d.path(), &read);
        assert_eq!(
            copies.file(ANNEX, &["plugin", "room", "x.js"]),
            None,
            "a folder on the way is followed"
        );

        // The copy itself a link to a folder that holds the whole way.
        let d = TestDir::new("n5-links-copy");
        let real_copy = TestDir::new("n5-links-copy-real");
        let _ = copy_with_set(real_copy.path(), b"beside", b"inside", "x.js", b"x");
        std::fs::write(d.path().join(format!("{ANNEX}{SET_BESIDE}")), b"beside").unwrap();
        std::os::unix::fs::symlink(real_copy.path().join(ANNEX), d.path().join(ANNEX)).unwrap();
        let copies = Copies::new(d.path(), &read);
        assert_eq!(
            copies.file(ANNEX, &["plugin", "room", "x.js"]),
            None,
            "the copy is followed"
        );

        // The folder of the copies itself a link, to a folder holding a
        // copy with its set beside it: followed, both reads answer.
        let d = TestDir::new("n5-links-root");
        let real_folder = TestDir::new("n5-links-root-real");
        let _ = copy_with_set(real_folder.path(), b"beside", b"inside", "x.js", b"x");
        let link = d.path().join("link");
        std::os::unix::fs::symlink(real_folder.path(), &link).unwrap();
        let copies = Copies::new(&link, &read);
        assert_eq!(
            copies.file(ANNEX, &["plugin", "room", "x.js"]),
            None,
            "the folder of the copies is followed"
        );
        assert_eq!(
            copies.set(ANNEX),
            None,
            "the set is read through a folder that is a link"
        );
        assert_eq!(
            copies.plugins(ANNEX),
            Vec::<String>::new(),
            "the listing of a folder that is a link is empty"
        );
    }

    /// No part of a way may be empty, `.` or `..`, or hold a `/`, a
    /// `\`, a `%` or a NUL: the file and the set asks refuse each
    /// before the disk is touched, and the plugin listing of such a
    /// name is empty. Every refusal is asked against a folder that
    /// holds the bytes a naive join would have reached: take the rule
    /// away and the asks answer the decoys below, not None.
    #[test]
    fn no_part_of_a_way_is_one_that_hides() {
        let w = TestDir::new("n5-parts");
        // The folder of the copies sits inside an outer one, so `..`
        // has somewhere to climb to that holds bytes.
        let folder = w.path().join("copies");
        std::fs::create_dir_all(&folder).unwrap();
        let copy = copy_with_set(&folder, b"beside", b"inside", "x.js", b"x");
        let read = Read::new(answer(Some(PINNED), true, None));
        let copies = Copies::new(&folder, &read);
        // The decoys: what each removed rule would let a join reach.
        std::fs::create_dir_all(w.path().join("plugin/room")).unwrap();
        std::fs::write(w.path().join("plugin/room/x.js"), b"CLIMB").unwrap();
        std::fs::write(w.path().join("x.js"), b"OUTER").unwrap();
        std::fs::write(folder.join("x.js"), b"ABOVE").unwrap();
        std::fs::write(copy.join("x.js"), b"EMPTY-PART").unwrap();
        std::fs::create_dir_all(copy.join("plugin/a")).unwrap();
        std::fs::write(copy.join("plugin/a/b"), b"SLASH").unwrap();
        std::fs::write(copy.join("plugin/a\\b"), b"BACKSLASH").unwrap();
        std::fs::write(copy.join("plugin/a%b"), b"PERCENT").unwrap();
        // For every bad annex name that can name a path at all, the set
        // a naive join would answer, the plugin folder one would list,
        // and the file another would read. A NUL holds out by nature: no
        // filename carries one, and the read fails before the rule
        // would matter, so its asks are kept for uniformity alone.
        std::fs::write(folder.join(".set.json"), b"EMPTY-ANNEX").unwrap();
        std::fs::write(folder.join("..set.json"), b"DOT-ANNEX").unwrap();
        std::fs::write(folder.join("...set.json"), b"DOTDOT-ANNEX").unwrap();
        for bad in ["", ".", "a/b", "a\\b", "a%b"] {
            let listed = folder.join(bad).join("plugin");
            std::fs::create_dir_all(&listed).unwrap();
            std::fs::write(listed.join("listed.js"), b"LISTED").unwrap();
        }
        for bad in ["a/b", "a\\b", "a%b"] {
            std::fs::write(folder.join(bad).join("x.js"), b"ANNEXED").unwrap();
            std::fs::write(folder.join(format!("{bad}.set.json")), b"ANNEXED-SET").unwrap();
        }
        for bad in ["", ".", "..", "a/b", "a\\b", "a%b", "a\0b"] {
            assert!(copies.plugins(bad).is_empty(), "an annex listing: {bad:?}");
            assert_eq!(copies.set(bad), None, "a set: {bad:?}");
            assert_eq!(copies.file(bad, &["x.js"]), None, "an annex: {bad:?}");
        }
        // A part that is a whole way, or a climb, is joined as one and
        // refused: the decoys sit where each removed rule would reach.
        for bad in ["a/b", "a\\b", "a%b", "a\0b"] {
            assert_eq!(
                copies.file(ANNEX, &["plugin", bad]),
                None,
                "a part: {bad:?}"
            );
        }
        // The ways that name the decoys only when a rule is gone: the
        // annex that climbs to the outer folder, the empty part and the
        // staying part, and the part that is a whole way or a climb.
        assert_eq!(
            copies.file("..", &["plugin", "room", "x.js"]),
            None,
            "the annex that climbs is answered the bytes above the folder"
        );
        assert_eq!(
            copies.file(ANNEX, &["", "x.js"]),
            None,
            "the empty part is answered the file beside the way"
        );
        assert_eq!(
            copies.file(ANNEX, &[".", "plugin", "room", "x.js"]),
            None,
            "the staying part is answered through itself"
        );
        assert_eq!(
            copies.file(ANNEX, &["..", "x.js"]),
            None,
            "the climbing part is answered above the copy"
        );
        // The listing of the annex that climbs would name the outer
        // folder's plugins; the rule keeps it empty.
        assert!(copies.plugins("..").is_empty(), "the listing climbs");
        // The empty way, and a way whose only part is the file: the
        // reading has no file to name, and says None rather than the
        // folder.
        assert_eq!(copies.file(ANNEX, &[]), None);
        assert_eq!(
            copies.file(ANNEX, &["plugin", "room"]),
            None,
            "a folder is no file"
        );
    }

    /// The listing names what is in the plugin folder, in any order and
    /// unchecked: names, and nothing about what they hold. No folder,
    /// and the listing is empty.
    #[test]
    fn the_listing_names_the_plugin_folders() {
        let d = TestDir::new("n5-listing");
        let read = Read::new(answer(Some(PINNED), true, None));
        let copies = Copies::new(d.path(), &read);
        assert!(copies.plugins(ANNEX).is_empty());
        let _ = copy_with_set(d.path(), b"beside", b"inside", "x.js", b"x");
        std::fs::create_dir_all(d.path().join(ANNEX).join("plugin/other")).unwrap();
        let mut names = copies.plugins(ANNEX);
        names.sort();
        assert_eq!(names, vec!["other".to_owned(), "room".to_owned()]);
    }
}
