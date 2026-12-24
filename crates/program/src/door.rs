//! The places at the program's door (the plan's 2.7): how many pages that
//! industry is asked for are drawn at once, and how many live streams are
//! open. Visitors who are not signed in have places of their own, counted by
//! address, and the signed-in theirs, counted by login. So nobody who only
//! visits can hold up a person who works.

use std::time::Duration;

use axum::http::header::{CACHE_CONTROL, ETAG, RETRY_AFTER};
use axum::http::{HeaderValue, StatusCode};
use axum::response::Response;
use tehas_interface_auth::places::{Full, Place, Places, Rule, Who};
use tehas_interface_auth::wants_data;
use tehas_interface_pages::pages;

use crate::serve::State;
use crate::web;

/// How long a request waits in the line for its page.
const WAIT: Duration = Duration::from_secs(2);
/// The pages of visitors drawn at once. Each has one read under way at a time.
const VISITORS: Rule = Rule::of(64, 8).with_line(256, 64, WAIT);
/// The pages of signed-in people drawn at once.
const PEOPLE: Rule = Rule::of(128, 8).by_share_alone().with_line(512, 64, WAIT);

/// The files of the views' sites on their way, each until it has left, and the
/// visitors who wait for a page. A browser asks for all the files of a view at
/// once, and not again for a script it was refused, so the view stays broken. So
/// none of them waits for another: they share one question of industry's
/// ([`views`](crate::views)) and one copy of each file, and one more costs its
/// connection alone. Thirty people who open a view of 28 scripts at one moment
/// have room. With all that visitors may hold beside it, that is 1156 connections:
/// the other 380 are for who is signed in.
const CROWD: Rule = Rule::of(864, 160).by_share_alone().to_the_last();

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

impl Default for Door {
    fn default() -> Door {
        Door {
            visitors: Places::new(VISITORS),
            people: Places::new(PEOPLE),
            crowd: Places::new(CROWD),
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

    /// The place of a file of a view's site for `who`, until it has left. Nobody
    /// waits for one.
    pub(crate) fn file(&self, who: &Who) -> Result<Place, Full> {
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

    use tehas_interface_auth::SIGN_INS;

    use super::*;
    use crate::passed;

    fn at(n: usize) -> Who {
        let address = format!("198.18.{}.{}", n / 256, n % 256);
        Who::at(address.parse().expect("an address"))
    }

    #[test]
    fn a_login_has_24_streams_and_visitors_a_quarter() {
        let door = Door::default();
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
            let door = Door::default();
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
        let door = Door::default();
        let mut held = Vec::new();
        for n in 0..30 {
            for _ in 0..28 {
                held.push(door.file(&at(n)).expect("a place"));
            }
        }
        held.clear();
        for n in 0..6 {
            let from = held.len();
            held.extend((0..200).map_while(|_| door.file(&at(n)).ok()));
            assert_eq!(held.len() - from, if n < 5 { 160 } else { 64 });
        }
        assert_eq!(door.file(&at(7)).err(), Some(Full::All));
        held.clear();
        held.extend((0..1000).map_while(|_| door.file(&Who::Unnamed).ok()));
        assert_eq!(held.len(), 648);
        assert!(door.file(&at(1)).is_ok());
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
            ("program/door.rs CROWD", CROWD.all, ""),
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
            let door = &Door::default();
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
                    files.extend(door.file(&who(n)));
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
        const OUT: usize = STREAMS.all + VIEW_READS.all + VIEW_WRITES.all + PRESSES.all;
        // The calls of the sign-ins that begin and come back.
        const SIGN_INS: usize = 32 + 64;
        assert_eq!(OUT + passed::PLACES.all + SIGN_INS, 992);
        const { assert!(OUT + passed::PLACES.all + SIGN_INS <= crate::listen::CONNECTIONS) };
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
        let door = Door::default();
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
        let door = Door::default();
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
        let door = Door::default();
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
