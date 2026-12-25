//! The places at the program's door (the plan's 2.7): how many pages that
//! industry is asked for are drawn at once, and how many live streams are
//! open. Visitors who are not signed in have places of their own, counted by
//! address, and the signed-in theirs, counted by login. So nobody who only
//! visits can hold up a person who works.

use std::time::Duration;

use axum::http::header::{CACHE_CONTROL, ETAG, RETRY_AFTER};
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use tehas_interface_auth::SIGN_INS;
use tehas_interface_auth::places::{Full, Place, Places, Rule, Who};
use tehas_interface_auth::wants_data;
use tehas_interface_pages::pages;

use crate::listen::CONNECTIONS;
use crate::passed;
use crate::serve::State;
use crate::web;

/// How long a request waits in the line for its page.
const WAIT: Duration = Duration::from_secs(2);
/// The pages of visitors drawn at once. Each has one read under way at a time.
const VISITORS: Rule = Rule::of(64, 8).with_line(256, 64, WAIT);
/// The pages of signed-in people drawn at once.
const PEOPLE: Rule = Rule::of(128, 8).by_share_alone().with_line(512, 64, WAIT);

/// The files of the views' sites on their way, each until it has left, and the
/// visitors who wait for a page. The files share one question of industry's
/// ([`views`](crate::views)) and one copy of each, so one more costs its connection
/// alone. Thirty people who open a view of 28 scripts at one moment have room. With
/// all that visitors may hold beside it, that is 1156 connections: the other 380
/// are for who is signed in.
///
/// A browser does not ask again for a script it was refused, and the view stays
/// broken. So over the share of an address a file waits for one of the same address
/// to leave. A browser has six requests to a site under way, so 160 and 272 are 72
/// people behind one address. One that waits holds a connection too, and so has room
/// within the 864, half of them at the most.
const CROWD: Rule = Rule::of(864, 160)
    .by_share_alone()
    .to_the_last()
    .with_line(432, 272, FILE_WAIT)
    .within();
/// How long a file of a view waits for its place. Long, since it costs nobody
/// else anything. Seventy people whose six files at once are all of 400 KB waited
/// 25 seconds at the most on a line of 25 Mbit/s, and 6 on one of 100. Files of 100
/// KB leave into the system's buffers, and then nobody waited for a second.
const FILE_WAIT: Duration = Duration::from_secs(30);

/// The reads of framed views under way, each until its answer has left. Nobody
/// waits for one, nor for one of the two below: a view may ask again.
const VIEW_READS: Rule = Rule::of(256, 32).by_share_alone();
/// The writes of framed views under way.
const VIEW_WRITES: Rule = Rule::of(64, 4).by_share_alone();
/// Those of them whose body is large or of no named length. Each may hold 16 MiB,
/// and as much again while its parts are put together.
const LARGE_WRITES: Rule = Rule::of(16, 2).by_share_alone();

/// The presses of signed-in people under way, each from before its body is read
/// until industry has answered, also when its browser has gone. Nobody waits for
/// one: a press is taken at once or not at all.
const PRESSES: Rule = Rule::of(256, 4).by_share_alone();

/// The answers with the lines of a chat (14), each until it has left. One may be
/// 64 MiB. Nobody waits for one: no page asks for them by itself.
const LINES: Rule = Rule::of(8, 2).by_share_alone();
/// Those of them that visitors have.
const VISITORS_LINES: Rule = Rule::of(4, 1).by_share_alone();

/// The live streams open at once, everybody's.
const STREAMS: Rule = Rule::of(256, 24).by_share_alone();
/// Those of them that visitors have.
const VISITORS_STREAMS: Rule = Rule::of(64, 12);

/// The calls that have a place each until they end: the streams, what framed
/// views ask, the presses, the passed-on calls and the sign-ins.
const PLACED: usize =
    STREAMS.all + VIEW_READS.all + VIEW_WRITES.all + PRESSES.all + passed::PLACES.all + SIGN_INS;

/// The connections to industry that no connection of a person's stands for: the
/// reads under way or kept, and the questions of the open streams, with the one
/// about the annexes. The program's own open files are reckoned with them
/// ([`listen`](crate::listen)).
pub(crate) const UNPLACED: usize = tehas_interface_inside::READ_CONNECTIONS + STREAMS.all + 1;

/// The most connections the program has open to industry at once. industry
/// reckons its own open files by it, so what a new limit adds stands here too:
/// the placed calls, those of [`UNPLACED`], and the question of each page
/// whether its reader may see it. A handle told of as used no more, and the
/// start's `hello`, are a few beside them.
pub const CALLS_AT_ONCE: usize = PLACED + UNPLACED + VISITORS.all + PEOPLE.all;

/// Those of them that industry sends on to an annex, each over one connection
/// more: the calls of framed views, and their event streams, each for as long as
/// it is open. A view's stream has one of the places of all streams, and all of
/// them may be views'.
pub const RELAYED_AT_ONCE: usize = VIEW_READS.all + VIEW_WRITES.all + STREAMS.all;

pub(crate) struct Door {
    visitors: Places,
    people: Places,
    crowd: Places,
    view_reads: Places,
    view_writes: Places,
    large_writes: Places,
    presses: Places,
    lines: Places,
    visitors_lines: Places,
    streams: Places,
    visitors_streams: Places,
}

/// [`CROWD`] where `connections` are served at once. Who waits holds one, so of
/// fewer the line is as much shorter as they are fewer.
fn crowd_of(connections: usize) -> Rule {
    let part = |n: usize| n * connections / CONNECTIONS;
    CROWD.with_line(part(CROWD.line), part(CROWD.line_share), CROWD.wait)
}

impl Door {
    /// The door of a program that serves `connections` at once.
    pub(crate) fn of(connections: usize) -> Door {
        let crowd = crowd_of(connections);
        Door {
            visitors: Places::new(VISITORS),
            people: Places::new(PEOPLE),
            crowd: Places::new(crowd),
            view_reads: Places::new(VIEW_READS),
            view_writes: Places::new(VIEW_WRITES),
            large_writes: Places::new(LARGE_WRITES),
            presses: Places::new(PRESSES),
            lines: Places::new(LINES),
            visitors_lines: Places::new(VISITORS_LINES),
            streams: Places::new(STREAMS),
            visitors_streams: Places::new(VISITORS_STREAMS),
        }
    }
}

/// The place of an open stream, for as long as it is open.
#[derive(Debug)]
pub(crate) struct StreamPlace {
    _place: Place,
    _of_visitors: Option<Place>,
}

impl Door {
    /// The place of a page for the person of `login`, or for the visitor
    /// `who`. A visitor has it until the answer begins, and a person until it
    /// has left.
    pub(crate) async fn page(&self, login: Option<&str>, who: &Who) -> Result<Place, Full> {
        match login {
            Some(login) => {
                let person = Who::person(login);
                self.people.wait(&person).await
            }
            None => {
                if let Ok(place) = self.visitors.take(who) {
                    return Ok(place);
                }
                let _waits = self.crowd.take(who)?;
                self.visitors.wait(who).await
            }
        }
    }

    /// The place of a file of a view's site for `who`, until it has left.
    pub(crate) async fn file(&self, who: &Who) -> Result<Place, Full> {
        self.crowd.wait(who).await
    }

    /// The same, at once or not at all.
    pub(crate) fn file_now(&self, who: &Who) -> Result<Place, Full> {
        self.crowd.take(who)
    }

    /// The places of a call of a framed view, for the person of `login`.
    pub(crate) fn call(&self, login: &str, writes: bool, large: bool) -> Result<Vec<Place>, Full> {
        let who = Who::person(login);
        let of_all = if writes {
            &self.view_writes
        } else {
            &self.view_reads
        };
        let mut places = vec![of_all.take(&who)?];
        if large {
            places.push(self.large_writes.take(&who)?);
        }
        Ok(places)
    }

    /// The place of a press of the person of `login`.
    pub(crate) fn press(&self, login: &str) -> Result<Place, Full> {
        self.presses.take(&Who::person(login))
    }

    /// The places of an answer with the lines of a chat, for the person of `login`,
    /// or for the visitor `who`.
    pub(crate) fn lines(&self, login: Option<&str>, who: &Who) -> Result<Vec<Place>, Full> {
        let Some(login) = login else {
            let own = self.visitors_lines.take(who)?;
            return Ok(vec![own, self.lines.take(&Who::Unnamed)?]);
        };
        Ok(vec![self.lines.take(&Who::person(login))?])
    }

    /// The place of a stream for the person of `login`, or for the visitor
    /// `who`. Nobody waits for one.
    pub(crate) fn stream(&self, login: Option<&str>, who: &Who) -> Result<StreamPlace, Full> {
        let (of_visitors, who) = match login {
            Some(login) => (None, Who::person(login)),
            // Their share is counted among the visitors.
            None => (Some(self.visitors_streams.take(who)?), Who::Unnamed),
        };
        Ok(StreamPlace {
            _place: self.streams.take(&who)?,
            _of_visitors: of_visitors,
        })
    }
}

/// What a request for a page meets that finds no place: a page for a page, and
/// a problem where data is asked for. It says nothing of what was asked for.
pub(crate) fn no_page(state: &State, full: Full, signed_in: bool, path: &str) -> Response {
    let (status, why) = words(full, signed_in);
    let mut answer = if wants_data(path) {
        web::refused(status, kind(full), why)
    } else {
        let mut page = web::page_under(state, web::POLICY, pages::busy(why));
        *page.status_mut() = status;
        let headers = page.headers_mut();
        headers.remove(ETAG);
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        page
    };
    soon(&mut answer);
    answer
}

/// [`no_page`] on a view's own site, which answers a word in plain text.
pub(crate) fn no_file(full: Full) -> Response {
    let (status, why) = words(full, false);
    let mut answer = web::plain(status, format!("{why}\n"));
    soon(&mut answer);
    answer
}

/// What the live stream of a page meets that finds no place: 429 when its share is
/// full, 503 when all are taken. The page puts the sentence into its line and asks
/// again by itself after both, so the sentence asks for no new load of the page.
pub(crate) fn no_stream(full: Full, signed_in: bool) -> Response {
    let (status, why) = match full {
        Full::Share if signed_in => (
            StatusCode::TOO_MANY_REQUESTS,
            "No more live pages can be open for you just now. Close one.",
        ),
        Full::Share => (
            StatusCode::TOO_MANY_REQUESTS,
            "No more live pages can be open for you or your network just now. Close one.",
        ),
        Full::All => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Too many live pages are open just now.",
        ),
    };
    web::refused(status, "too-many", why)
}

/// What a press meets that finds no place: nothing was done.
pub(crate) fn no_press(full: Full) -> Response {
    let why = match full {
        Full::Share => "Too many of your presses are still under way. Nothing was done.",
        Full::All => "Too many presses are under way. Nothing was done.",
    };
    web::refused(StatusCode::TOO_MANY_REQUESTS, "too-many", why)
}

/// What a request for the lines of a chat meets that finds no place.
pub(crate) fn no_lines(full: Full, signed_in: bool) -> Response {
    let (status, why) = match full {
        Full::Share if !signed_in => (
            StatusCode::TOO_MANY_REQUESTS,
            "Lines of a chat are on their way to you or your network already. Try again when they are there.",
        ),
        Full::Share => (
            StatusCode::TOO_MANY_REQUESTS,
            "Lines of a chat are on their way to you already. Try again when they are there.",
        ),
        Full::All => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Lines of many chats are being read. Try again in a few seconds.",
        ),
    };
    let mut answer = web::refused(status, kind(full), why);
    soon(&mut answer);
    answer
}

/// Who has no share left has one place at the least, and maybe no more: so it
/// says some.
fn words(full: Full, signed_in: bool) -> (StatusCode, &'static str) {
    match full {
        Full::Share if signed_in => (
            StatusCode::TOO_MANY_REQUESTS,
            "Many pages are being asked for, some of them by you. Reload this page in a few seconds.",
        ),
        Full::Share => (
            StatusCode::TOO_MANY_REQUESTS,
            "Many pages are being asked for, some of them from your network. Reload this page in a few seconds.",
        ),
        Full::All => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Many pages are being asked for. Reload this page in a few seconds.",
        ),
    }
}

fn kind(full: Full) -> &'static str {
    match full {
        Full::Share => "too-many",
        Full::All => "unavailable",
    }
}

fn soon(answer: &mut Response) {
    let headers = answer.headers_mut();
    headers.insert(RETRY_AFTER, HeaderValue::from_static("2"));
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use tokio::task::JoinHandle;

    use super::*;
    use crate::passed;

    fn at(n: usize) -> Who {
        let address = format!("198.18.{}.{}", n / 256, n % 256);
        Who::at(address.parse().expect("an address"))
    }

    #[test]
    fn a_login_has_24_streams_and_visitors_a_quarter() {
        let door = Door::of(CONNECTIONS);
        let mut held = Vec::new();
        let one = "person-1";
        for _ in 0..24 {
            held.push(door.stream(Some(one), &Who::Unnamed).expect("a place"));
        }
        let over = door.stream(Some(one), &Who::Unnamed);
        assert_eq!(over.err(), Some(Full::Share));
        for n in 0..200 {
            held.extend(door.stream(None, &at(n)));
        }
        assert_eq!(held.len(), 24 + 64);
        assert_eq!(door.stream(None, &at(201)).err(), Some(Full::All));
        for n in 2..200 {
            held.extend(door.stream(Some(&format!("person-{n}")), &Who::Unnamed));
        }
        assert_eq!(held.len(), 256);
        let last = door.stream(Some("person-0"), &Who::Unnamed);
        assert_eq!(last.err(), Some(Full::All));
        drop(held);
        assert_eq!(door.streams.taken() + door.visitors_streams.taken(), 0);
    }

    #[test]
    fn no_login_has_all_the_calls_of_the_views() {
        for (writes, large, own, all) in [
            (false, false, 32, 256),
            (true, false, 4, 64),
            (true, true, 2, 16),
        ] {
            let door = Door::of(CONNECTIONS);
            let mut held = Vec::new();
            let mut last = [Full::All; 2];
            for n in 0..200 {
                let login = format!("person-{n}");
                let from = held.len();
                let full = loop {
                    match door.call(&login, writes, large) {
                        Ok(places) => held.push(places),
                        Err(full) => break full,
                    }
                };
                if n == 0 {
                    assert_eq!((held.len() - from, full), (own, Full::Share));
                }
                last = [last[1], full];
            }
            assert_eq!((held.len(), last), (all, [Full::All; 2]));
            drop(held);
            let left = [&door.view_reads, &door.view_writes, &door.large_writes];
            assert_eq!(left.map(Places::taken), [0; 3]);
        }
    }

    /// An address has 160 files on their way and no more, and thirty of them have
    /// 28 each. Those of whom nothing is known leave a quarter.
    #[test]
    fn a_team_has_room_for_its_files_and_no_address_for_all() {
        let door = Door::of(CONNECTIONS);
        let mut held = Vec::new();
        for n in 0..30 {
            for _ in 0..28 {
                held.push(door.crowd.take(&at(n)).expect("a place"));
            }
        }
        held.clear();
        for n in 0..6 {
            let from = held.len();
            held.extend((0..200).map_while(|_| door.crowd.take(&at(n)).ok()));
            assert_eq!(held.len() - from, if n < 5 { 160 } else { 64 });
        }
        assert_eq!(door.crowd.take(&at(7)).err(), Some(Full::All));
        held.clear();
        held.extend((0..1000).map_while(|_| door.crowd.take(&Who::Unnamed).ok()));
        assert_eq!(held.len(), 648);
        assert!(door.crowd.take(&at(1)).is_ok());
    }

    /// One who asks for a file, and keeps its place for `keeps`.
    fn asks(door: &Arc<Door>, who: Who, keeps: Duration) -> JoinHandle<Result<(), Full>> {
        let door = Arc::clone(door);
        tokio::spawn(async move {
            let _place = door.file(&who).await?;
            tokio::time::sleep(keeps).await;
            Ok(())
        })
    }

    /// `many` who ask at one moment and keep what they get.
    async fn flood(door: &Arc<Door>, who: &Who, many: usize) -> Vec<JoinHandle<Result<(), Full>>> {
        let hour = Duration::from_secs(3600);
        let all = (0..many).map(|_| asks(door, who.clone(), hour)).collect();
        tokio::time::sleep(Duration::from_millis(1)).await;
        let crowd = &door.crowd;
        assert!(crowd.taken() + crowd.waiting() <= CROWD.all, "{crowd:?}");
        assert!(crowd.waiting() <= CROWD.line, "{crowd:?}");
        all
    }

    /// The files of one large view for one browser, six at a time, each kept for
    /// `keeps`: how many of the 44 it did not get.
    async fn view(door: &Arc<Door>, who: &Who, keeps: Duration) -> usize {
        let six = (0..6).map(|n| async move {
            let mut refused = 0;
            for _ in (n..44).step_by(6) {
                let one = asks(door, who.clone(), keeps).await;
                refused += usize::from(one.expect("no panic").is_err());
            }
            refused
        });
        futures_util::future::join_all(six).await.into_iter().sum()
    }

    /// Seventy people behind one address open a view at one moment, and have every
    /// file. A file may take 15 seconds to leave: 260 wait for 160 places, so
    /// the last of them waits for two to leave.
    #[tokio::test(start_paused = true)]
    async fn an_office_behind_one_address_has_every_file() {
        for (keeps, comes) in [(100, true), (14_900, true), (15_100, false)] {
            let door = &Arc::new(Door::of(CONNECTIONS));
            let who = &at(1);
            let keeps = Duration::from_millis(keeps);
            let office = (0..70).map(|_| view(door, who, keeps));
            let refused: usize = futures_util::future::join_all(office)
                .await
                .into_iter()
                .sum();
            assert_eq!(refused == 0, comes, "{keeps:?}: {refused}");
            assert_eq!((door.crowd.taken(), door.crowd.waiting()), (0, 0));
        }
    }

    /// Beside a flood from one address, and from five, an ordinary visitor of another
    /// has the page and every file, and so has whoever is signed in. An address has
    /// 160 places and 272 who wait, whatever it asks for.
    #[tokio::test(start_paused = true)]
    async fn a_flood_leaves_the_others_their_pages_and_files() {
        for (from, taken, waiting) in [(1, 160, 272), (2, 320, 432), (5, 800, 64)] {
            let door = &Arc::new(Door::of(CONNECTIONS));
            let mut held = Vec::new();
            for n in 0..from {
                held.extend(flood(door, &at(n), 2000).await);
            }
            assert_eq!((door.crowd.taken(), door.crowd.waiting()), (taken, waiting));
            let began = tokio::time::Instant::now();
            let other = &at(200);
            drop(door.page(None, other).await.expect("a page"));
            drop(door.page(Some("person-1"), &at(0)).await.expect("a page"));
            assert_eq!(view(door, other, Duration::ZERO).await, 0, "{from}");
            assert!(began.elapsed() < Duration::from_millis(100), "it waited");
            held.iter().for_each(JoinHandle::abort);
        }
    }

    /// With 4096 open files the line is whole. With 1024 there are 303 connections, and
    /// the line is as much shorter: one address, with places and line, leaves 90.
    #[tokio::test(start_paused = true)]
    async fn with_fewer_connections_the_line_is_shorter() {
        for (files, connections, line, own) in [(4096, 1536, 432, 272), (1024, 303, 85, 53)] {
            assert_eq!(crate::listen::for_files(files), connections);
            let door = &Arc::new(Door::of(connections));
            let one = flood(door, &at(1), 1000).await;
            assert_eq!((door.crowd.taken(), door.crowd.waiting()), (160, own));
            assert!(160 + own <= connections * 3 / 4, "{files}");
            let two = flood(door, &at(2), 1000).await;
            assert_eq!((door.crowd.taken(), door.crowd.waiting()), (320, line));
            one.iter().chain(&two).for_each(JoinHandle::abort);
        }
    }

    /// Who waits costs nobody a place: an address that comes new has its 160, and as
    /// many who wait as any other.
    #[tokio::test(start_paused = true)]
    async fn who_comes_new_has_an_equal_part_of_the_line() {
        let door = &Arc::new(Door::of(CONNECTIONS));
        let mut held = Vec::new();
        for n in 0..5 {
            let from = held.len();
            held.extend(flood(door, &at(n), 1000).await);
            let refused = held[from..].iter().filter(|h| h.is_finished()).count();
            let waits = [272, 216, 128, 56, 13][n];
            assert!(
                (1000 - refused).abs_diff(160 + waits) <= 1,
                "{n}: {refused}"
            );
            assert_eq!(door.crowd.taken(), 160 * (n + 1));
            // Those who came first stay, and the last of them made room.
            let done: Vec<_> = held.iter().map(JoinHandle::is_finished).collect();
            for one in done.chunks(1000) {
                assert!(one.is_sorted(), "{n}: one who came later stayed");
            }
            // Who has as many as the others gets no more, and those stay.
            let more = flood(door, &at(n), 100).await;
            assert!(more.iter().all(JoinHandle::is_finished), "{n}");
            let still = held[from..].iter().filter(|h| h.is_finished()).count();
            assert_eq!(still, refused, "{n}");
        }
        // Many nets of one that is wider have the line of one, and leave it as one.
        let door = &Arc::new(Door::of(CONNECTIONS));
        for n in 0..400 {
            let net = format!("2001:db8:1:{n:x}::1").parse().expect("an address");
            held.extend(flood(door, &Who::at(net), 2).await);
        }
        assert_eq!(door.crowd.taken(), 320);
        let one = flood(door, &at(1), 1000).await;
        let refused = one.iter().filter(|h| h.is_finished()).count();
        assert!((1000 - refused).abs_diff(160 + 192) <= 1, "{refused}");
        assert_eq!((door.crowd.taken(), door.crowd.waiting()), (480, 384));
        held.extend(one);
        held.iter().for_each(JoinHandle::abort);
    }

    /// Who is refused is told so after thirty seconds, or at once where the line has no
    /// room, and leaves nothing behind. So does who goes away.
    #[tokio::test(start_paused = true)]
    async fn a_file_waits_thirty_seconds_and_who_goes_leaves_the_line() {
        let door = &Arc::new(Door::of(CONNECTIONS));
        let who = &at(1);
        let held = flood(door, who, 432).await;
        let began = tokio::time::Instant::now();
        assert_eq!(door.file(who).await.err(), Some(Full::Share));
        assert_eq!(began.elapsed(), Duration::ZERO, "it waited");
        held[431].abort();
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(door.crowd.waiting(), 271);
        let began = tokio::time::Instant::now();
        assert_eq!(door.file(who).await.err(), Some(Full::Share));
        assert_eq!(began.elapsed(), Duration::from_secs(30));
        assert_eq!((door.crowd.taken(), door.crowd.waiting()), (160, 0));
        // Those of no known address have no share to wait for.
        let none = flood(door, &Who::Unnamed, 1000).await;
        assert_eq!((door.crowd.taken(), door.crowd.waiting()), (648, 0));
        held.iter().chain(&none).for_each(JoinHandle::abort);
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(door.crowd.taken(), 0);
    }

    /// Every table of places in the program, how many of its places visitors can have
    /// together, each with a connection, and why where that is none.
    fn tables() -> Vec<(&'static str, usize, &'static str)> {
        let signed_in = "a login's";
        let counted = "who has one holds another place too, which is counted";
        let calls = "calls to industry, by whoever has a place or a session";
        vec![
            ("auth/sign_in.rs STARTS", SIGN_INS, ""),
            ("auth/sign_in.rs TRADES", 0, "in the number of the starts"),
            ("inside/client.rs READS_AT_ONCE", 0, calls),
            ("program/door.rs LARGE_WRITES", 0, signed_in),
            ("program/door.rs LINES", 0, counted),
            ("program/door.rs PEOPLE", 0, signed_in),
            ("program/door.rs PRESSES", 0, signed_in),
            ("program/door.rs STREAMS", 0, counted),
            ("program/door.rs VIEW_READS", 0, signed_in),
            ("program/door.rs VIEW_WRITES", 0, signed_in),
            ("program/door.rs VISITORS", VISITORS.all, ""),
            ("program/door.rs VISITORS_LINES", VISITORS_LINES.all, ""),
            ("program/door.rs VISITORS_STREAMS", VISITORS_STREAMS.all, ""),
            ("program/door.rs crowd", CROWD.all, ""),
            ("program/listen.rs most", 0, "all of the connections"),
            ("program/serve.rs passed::PLACES", passed::PLACES.all, ""),
        ]
    }

    /// A new table of places is in the sum below, or [`tables`] says why visitors
    /// hold nothing of it.
    #[test]
    fn every_table_of_places_is_in_the_sum() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut found = Vec::new();
        for name in std::fs::read_dir(&crates).expect("the crates") {
            let name = name.expect("a crate").file_name();
            let name = name.to_str().expect("a name");
            // Neither is a part of the program.
            if ["fake-industry", "xtask"].contains(&name) {
                continue;
            }
            let src = crates.join(name).join("src");
            let mut left = vec![src.clone()];
            while let Some(path) = left.pop() {
                if path.is_dir() {
                    let inner = std::fs::read_dir(&path).expect("a folder");
                    left.extend(inner.map(|entry| entry.expect("an entry").path()));
                    continue;
                }
                if path.extension() != Some("rs".as_ref()) || path.ends_with("tests.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("a source");
                // The tests within a file are left out, and what stands below them is not.
                let (code, tests) = text.split_once("\nmod tests {").unwrap_or((&text, ""));
                let below = tests.split_once("\n}\n").map_or("", |(_, below)| below);
                let code = code.lines().chain(below.lines());
                let code = code.filter(|l| !l.trim_start().starts_with("//"));
                let code: String = code.flat_map(str::split_whitespace).collect();
                let file = path.strip_prefix(&src).expect("inside").display();
                // Under another name a table would not be found.
                for kind in ["Places", "Semaphore"] {
                    let mut parts = code.split([';', '{', '}']);
                    let renamed = parts.any(|p| p.ends_with(kind) && p.contains('='))
                        || code.contains(&format!("{kind}as"));
                    assert!(!renamed, "{name}/{file} calls {kind} by another name");
                }
                for new in ["Places::new(", "Semaphore::new(", "Semaphore::const_new("] {
                    for made in code.split(new).skip(1) {
                        let rule = made.split([')', ',']).next().unwrap_or_default();
                        found.push(format!("{name}/{file} {rule}"));
                    }
                }
            }
        }
        found.sort();
        let tables = tables();
        let named: Vec<_> = tables.iter().map(|(name, ..)| *name).collect();
        assert_eq!(found, named, "say in `tables` what visitors hold of it");
        for (name, visitors, why) in tables {
            assert_eq!(visitors == 0, !why.is_empty(), "{name}");
        }
    }

    /// All that visitors can hold at once, also while they wait and while they sign
    /// in, leaves 380 connections to people who are signed in. And the open files of
    /// a full program fit what the unit may open.
    #[tokio::test(start_paused = true)]
    async fn visitors_leave_380_connections_to_the_signed_in() {
        for many in [true, false] {
            let door = &Door::of(CONNECTIONS);
            let who = |n: usize| if many { at(n) } else { Who::Unnamed };
            let mut held = Vec::new();
            let mut streams = Vec::new();
            let mut lines = Vec::new();
            for n in 0..2000 {
                // Two places for each: of all, and of the visitors'.
                lines.extend(door.lines(None, &who(n)));
                streams.extend(door.stream(None, &who(n)));
                held.extend(door.visitors.take(&who(n)));
            }
            let begun = tokio::time::Instant::now();
            let waits = &std::cell::Cell::new(0);
            let waiting = futures_util::future::join_all((0..2000).map(|n| {
                let who = who(n);
                async move {
                    waits.set(waits.get() + 1);
                    let _ = door.page(None, &who).await;
                    waits.set(waits.get() - 1);
                }
            }));
            let files = async {
                tokio::time::sleep(Duration::from_millis(1)).await;
                let mut files = Vec::new();
                for n in 0..2000 {
                    files.extend(door.crowd.take(&who(n)));
                }
                assert!(begun.elapsed() < WAIT);
                let all = waits.get() + files.len() + held.len() + streams.len() + lines.len();
                all + passed::PLACES.all + SIGN_INS
            };
            let (_, all) = tokio::join!(waiting, files);
            let most: usize = tables().iter().map(|(_, visitors, _)| visitors).sum();
            assert_eq!(most, crate::listen::CONNECTIONS - 380);
            assert!(all <= most, "{all} of {most}");
            assert!(!many || all == most, "{all}: the plan says {most}");
        }
        const { assert!(2 * crate::listen::CONNECTIONS + crate::listen::BESIDE <= 4096) };
    }

    /// A call to industry that is no read has one of these places, also a press
    /// whose browser has gone. All of them are fewer than the connections, so the
    /// sum above, with one call for each connection, holds for those too.
    #[test]
    fn all_that_goes_out_has_a_place_and_fits() {
        assert_eq!(PLACED, 992);
        const { assert!(PLACED <= crate::listen::CONNECTIONS) };
        // A change of either, up or down, is one for industry too.
        assert_eq!(CALLS_AT_ONCE, 1601);
        assert_eq!(RELAYED_AT_ONCE, 576);
    }

    /// A visitor may have none open: the share is that of all behind one address.
    #[tokio::test]
    async fn a_visitor_without_a_place_hears_of_the_network() {
        for (answer, whose) in [
            (no_stream(Full::Share, true), "for you just now"),
            (no_stream(Full::Share, false), "for you or your network"),
            (no_lines(Full::Share, true), "to you already"),
            (no_lines(Full::Share, false), "to you or your network"),
        ] {
            assert_eq!(answer.status(), StatusCode::TOO_MANY_REQUESTS);
            let body = axum::body::to_bytes(answer.into_body(), 4096).await;
            let body = String::from_utf8(body.expect("a body").to_vec()).expect("a text");
            assert!(body.contains(whose), "{body}");
        }
    }

    /// The page puts the sentence before its own "The page keeps trying.".
    #[tokio::test]
    async fn a_stream_without_a_place_is_asked_for_again() {
        for (full, signed_in, status) in [
            (Full::Share, true, 429),
            (Full::Share, false, 429),
            (Full::All, true, 503),
            (Full::All, false, 503),
        ] {
            let answer = no_stream(full, signed_in);
            assert_eq!(answer.status().as_u16(), status);
            let body = axum::body::to_bytes(answer.into_body(), 4096).await;
            let body = String::from_utf8(body.expect("a body").to_vec()).expect("a text");
            for not in ["without", "reload", "again"] {
                assert!(!body.contains(not), "{body}");
            }
        }
    }

    /// 48 logins have four presses each, and the last quarter is for one of each
    /// other login.
    #[test]
    fn a_login_has_four_presses_and_the_last_go_to_who_has_none() {
        let door = Door::of(CONNECTIONS);
        let mut held = Vec::new();
        for n in 0..112 {
            let login = format!("person-{n}");
            let from = held.len();
            held.extend((0..5).map_while(|_| door.press(&login).ok()));
            assert_eq!(held.len() - from, if n < 48 { 4 } else { 1 });
        }
        assert_eq!(door.press("person-112").err(), Some(Full::All));
        drop(held);
        assert_eq!(door.presses.taken(), 0);
    }

    #[test]
    fn a_login_has_two_answers_with_lines_and_visitors_four() {
        let door = Door::of(CONNECTIONS);
        let mut held = Vec::new();
        for n in 0..6 {
            held.extend((0..3).map_while(|_| door.lines(None, &at(n)).ok()));
        }
        assert_eq!(held.len(), 4);
        let one = Some("person-1");
        held.extend((0..3).map_while(|_| door.lines(one, &at(1)).ok()));
        assert_eq!(held.len(), 6);
        // The last go to who has none.
        for n in 2..6 {
            held.extend(door.lines(Some(&format!("person-{n}")), &at(1)));
        }
        assert_eq!(held.len(), 8);
        drop(held);
        assert_eq!(door.lines.taken() + door.visitors_lines.taken(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn visitors_never_hold_up_the_signed_in() {
        let door = Door::of(CONNECTIONS);
        let mut held = Vec::new();
        for n in 0..200 {
            let who = at(n);
            let soon = tokio::time::timeout(Duration::from_millis(1), door.page(None, &who));
            held.extend(soon.await.ok().and_then(Result::ok));
        }
        assert_eq!(held.len(), 64);
        let one = "person-1";
        for _ in 0..8 {
            held.push(door.page(Some(one), &at(1)).await.expect("a place"));
        }
        let over = door.page(Some(one), &at(1)).await;
        assert_eq!(over.err(), Some(Full::Share));
        // Another login has its own.
        let other = door.page(Some("person-2"), &at(1)).await;
        assert!(other.is_ok());
    }
}
