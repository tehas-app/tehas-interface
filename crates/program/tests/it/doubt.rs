//! What a signed-in person meets while it is not known whether they may read a
//! factory: every pair of what industry says of the name (27) and of all that they
//! may read (5), for a factory and for a name that is none, at each door that asks.

use std::time::Duration;

use serde_json::json;
use tehas_interface_fake_industry::Answer;
use tokio::time::Instant;

use super::sessions::ask_with;
use super::through_industry::{CHAT, known, signed_out};
use super::view_page::{PAGE_VIEW, on_for};
use super::views::{LANDING, Seated, TestDir, copy_in_manifest};

/// The factory, and a name that is none.
const REAL: &str = "acme-web";
const MADE_UP: &str = "ghost";
const OPEN: &str = "waiting 00000000000000aa";
const BOUND: u64 = 8500;
const SOON: u64 = 300;
/// How far apart the answers for a factory and for a name that is none may be.
const MOST_APART: u64 = 10;

/// What a person meets.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Is {
    Opens,
    /// The 403 of a factory.
    Shut,
    /// The 404 of a name that is none.
    Nothing,
    /// It is still being checked.
    Checking,
    /// It could not be checked.
    Unknown,
    /// The code host refuses the person the question, in industry's words.
    Refused,
    /// Industry does not reach the code host for the factory, in its words.
    Apart,
    /// It cannot be checked, however often it is asked.
    NoWay,
    /// Their sign-in is over: what nobody signed in meets.
    SignIn,
}
use Is::{Apart, Checking, NoWay, Nothing, Opens, Refused, Shut, SignIn, Unknown};

/// The sentences of industry's own page.
const REFUSED: &str = "GitHub does not let you read the repository";
const APART: &str = "the workshop does not reach GitHub for this factory";

/// What industry says of the factory (27). Of a name that is none it says so at
/// once, but where it answers nobody.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    /// After so many milliseconds.
    Yes(u64),
    No(u64),
    /// It is none any more.
    Gone(u64),
    /// It refuses the question, as its own page does.
    Refuses(u64),
    Apart,
    NoWay,
    /// The person's sign-in is over.
    Over(u64),
    Unsure,
    Silent,
    Fails,
}

/// What it says of all that the person may read (5).
#[derive(Clone, Copy, Debug, PartialEq)]
enum All {
    /// Every word is in, and the factory is not named. The answer takes so long.
    Whole(u64),
    /// Words are to come, and it waited for them.
    Held,
    /// Words are missing, and it waits for none.
    Lacks,
    /// It names the factory, after so long, and other words are missing.
    Names(u64),
    /// It names the factory, after so long, and every word is in.
    NamesWhole(u64),
    /// The one, and what is asked a second or more after the page was, the other.
    Then(&'static All, &'static All),
    /// The person's sign-in is over.
    Over,
    Fails,
    Silent,
}

/// What each name meets, after how many milliseconds, and after how many questions
/// what the person may read.
type End = (Is, u64, usize);

struct Row {
    of: Of,
    all: All,
    /// On a factory's pages: the factory, and the name that is none.
    pages: [End; 2],
    /// At a view's page and in the relay.
    views: [End; 2],
}

const fn row(of: Of, all: All, pages: [End; 2], views: [End; 2]) -> Row {
    Row {
        of,
        all,
        pages,
        views,
    }
}

const CHECKING: End = (Checking, BOUND, 6);
const LACKING: End = (Checking, SOON, 1);
/// Industry failed each time, a second apart.
const FAILING: End = (Unknown, BOUND, 9);
const SILENT: End = (Unknown, BOUND, 1);
const NOTHING: End = (Nothing, SOON, 1);
const UNKNOWN: End = (Unknown, SOON, 1);
const SHUT: End = (Shut, 0, 0);
/// 27 says at once that the sign-in is over, and then 5 does.
const OVER: End = (SignIn, 0, 0);
const ENDED: End = (SignIn, SOON, 1);

/// Every case. A yes of either answer is a yes, whenever it comes in time. Else the
/// two names differ on a factory's own pages alone, and there only by a no that is
/// known, or once industry waits for no word.
const TABLE: &[Row] = &[
    row(
        Of::Yes(2000),
        All::Held,
        [(Opens, 2000, 2), CHECKING],
        [(Opens, 2000, 2), CHECKING],
    ),
    row(
        Of::Yes(2000),
        All::Fails,
        [(Opens, 2000, 2), FAILING],
        [(Opens, 2000, 2), FAILING],
    ),
    // The answer of 5 was made just before the yes, and comes just after it.
    row(
        Of::Yes(800),
        All::Whole(700),
        [(Opens, 800, 1), (Nothing, 1000, 1)],
        [(Opens, 800, 1), (Nothing, 1000, 1)],
    ),
    row(Of::No(0), All::Whole(0), [SHUT, NOTHING], [NOTHING; 2]),
    row(Of::No(0), All::Held, [SHUT, CHECKING], [CHECKING; 2]),
    row(Of::No(0), All::Lacks, [SHUT, LACKING], [LACKING; 2]),
    row(Of::No(0), All::Fails, [SHUT, FAILING], [FAILING; 2]),
    row(
        Of::No(0),
        All::Names(0),
        [SHUT, LACKING],
        [(Opens, SOON, 1), LACKING],
    ),
    // A no that comes while 5 is out is newer than what that one says.
    row(
        Of::No(1000),
        All::NamesWhole(1500),
        [(Shut, 1000, 1), (Nothing, 1800, 1)],
        [(Nothing, 1800, 1); 2],
    ),
    row(
        Of::No(1000),
        All::Then(&All::Names(1500), &All::Whole(0)),
        [(Shut, 1000, 1), (Nothing, 1800, 2)],
        [(Nothing, 1800, 2); 2],
    ),
    // So is a word that the name is none. A factory's own page is then for industry to
    // answer, which has the ticket here.
    row(
        Of::Gone(1000),
        All::NamesWhole(1500),
        [(Opens, 1800, 1), (Nothing, 1800, 1)],
        [(Nothing, 1800, 1); 2],
    ),
    // A 5 that is asked after the no is newer than it, and one that comes before it
    // has opened the page already.
    row(
        Of::No(1000),
        All::Then(&All::Held, &All::NamesWhole(0)),
        [(Shut, 1000, 1), (Nothing, 1800, 2)],
        [(Opens, 1800, 2), (Nothing, 1800, 2)],
    ),
    row(
        Of::No(1000),
        All::NamesWhole(0),
        [(Opens, SOON, 1), NOTHING],
        [(Opens, SOON, 1), NOTHING],
    ),
    // What 5 said last is what the person hears at the end.
    row(
        Of::Unsure,
        All::Then(&All::Held, &All::Fails),
        [(Unknown, BOUND, 8); 2],
        [(Unknown, BOUND, 8); 2],
    ),
    row(
        Of::Unsure,
        All::Then(&All::Held, &All::Silent),
        [(Checking, BOUND, 2); 2],
        [(Checking, BOUND, 2); 2],
    ),
    row(Of::Unsure, All::Whole(0), [UNKNOWN, NOTHING], [NOTHING; 2]),
    row(Of::Unsure, All::Held, [CHECKING; 2], [CHECKING; 2]),
    row(Of::Unsure, All::Lacks, [LACKING; 2], [LACKING; 2]),
    row(Of::Unsure, All::Fails, [FAILING; 2], [FAILING; 2]),
    row(Of::Unsure, All::Silent, [SILENT; 2], [SILENT; 2]),
    row(
        Of::Unsure,
        All::Names(500),
        [(Opens, 800, 1), (Checking, 800, 1)],
        [(Opens, 800, 1), (Checking, 800, 1)],
    ),
    // Why there is no word is said on the factory's own pages alone, once industry
    // waits for none, and a 5 that is asked after it may open.
    row(
        Of::Refuses(0),
        All::Whole(0),
        [(Refused, SOON, 1), NOTHING],
        [NOTHING; 2],
    ),
    row(
        Of::Apart,
        All::Whole(0),
        [(Apart, SOON, 1), NOTHING],
        [NOTHING; 2],
    ),
    row(
        Of::NoWay,
        All::Whole(0),
        [(NoWay, SOON, 1), NOTHING],
        [NOTHING; 2],
    ),
    row(Of::Refuses(0), All::Held, [CHECKING; 2], [CHECKING; 2]),
    row(Of::Refuses(0), All::Lacks, [LACKING; 2], [LACKING; 2]),
    row(Of::Refuses(0), All::Fails, [FAILING; 2], [FAILING; 2]),
    row(Of::Refuses(0), All::Silent, [SILENT; 2], [SILENT; 2]),
    row(
        Of::Refuses(0),
        All::Then(&All::Held, &All::Whole(0)),
        [(Refused, 1800, 2), (Nothing, 1800, 2)],
        [(Nothing, 1800, 2); 2],
    ),
    row(
        Of::Refuses(1000),
        All::NamesWhole(1500),
        [(Refused, 1800, 1), (Nothing, 1800, 1)],
        [(Nothing, 1800, 1); 2],
    ),
    row(
        Of::Apart,
        All::NamesWhole(0),
        [(Opens, SOON, 1), NOTHING],
        [(Opens, SOON, 1), NOTHING],
    ),
    row(
        Of::Refuses(1000),
        All::Then(&All::Held, &All::NamesWhole(0)),
        [(Opens, 1800, 2), (Nothing, 1800, 2)],
        [(Opens, 1800, 2), (Nothing, 1800, 2)],
    ),
    // A sign-in that is over is no doubt: whichever of the two says it, the person
    // meets what nobody does. Neither a no nor a refusal that came before it stays.
    row(
        Of::Over(0),
        All::NamesWhole(0),
        [OVER, NOTHING],
        [OVER, NOTHING],
    ),
    row(
        Of::Over(1000),
        All::Held,
        [(SignIn, 1000, 1), CHECKING],
        [(SignIn, 1000, 1), CHECKING],
    ),
    row(Of::Unsure, All::Over, [ENDED; 2], [ENDED; 2]),
    row(Of::No(0), All::Over, [SHUT, ENDED], [ENDED; 2]),
    row(Of::Refuses(0), All::Over, [ENDED; 2], [ENDED; 2]),
    row(Of::Silent, All::Whole(0), [SILENT, NOTHING], [NOTHING; 2]),
    row(Of::Silent, All::Held, [CHECKING; 2], [CHECKING; 2]),
    row(Of::Silent, All::Lacks, [LACKING; 2], [LACKING; 2]),
    row(Of::Silent, All::Fails, [FAILING; 2], [FAILING; 2]),
    row(Of::Silent, All::Silent, [SILENT; 2], [SILENT; 2]),
    row(
        Of::Silent,
        All::Names(500),
        [(Opens, 800, 1), (Checking, 800, 1)],
        [(Opens, 800, 1), (Checking, 800, 1)],
    ),
    row(Of::Fails, All::Whole(0), [UNKNOWN; 2], [NOTHING; 2]),
    row(Of::Fails, All::Held, [CHECKING; 2], [CHECKING; 2]),
    row(Of::Fails, All::Lacks, [LACKING; 2], [LACKING; 2]),
    row(Of::Fails, All::Fails, [UNKNOWN; 2], [UNKNOWN; 2]),
    row(
        Of::Fails,
        All::Names(0),
        [(Opens, SOON, 1), LACKING],
        [(Opens, SOON, 1), LACKING],
    ),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Door {
    Page,
    View,
    Relay,
    /// A framed view's press, of which the right is asked twice.
    Write,
}

impl Door {
    /// Whether it is a framed view's call.
    fn framed(self) -> bool {
        matches!(self, Door::Relay | Door::Write)
    }
}

fn millis(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// An industry that fails, in words that it does not have.
fn fails() -> Answer {
    Answer::problem(503, "not-now", "not now").odd()
}

fn word(word: &str) -> Answer {
    Answer::json(&json!({ "reads": word }))
}

/// Industry says what `row` has.
fn says(seated: &Seated, row: &Row) {
    let of = match row.of {
        Of::Yes(late) => word("yes").after(millis(late)),
        Of::No(late) => word("no").after(millis(late)),
        Of::Gone(late) => word("none").after(millis(late)),
        Of::Refuses(late) => Answer::problem(403, "forbidden", REFUSED).after(millis(late)),
        Of::Apart => Answer::problem(503, "unavailable", APART),
        Of::NoWay => Answer::problem(503, "no-way-to-tell", "GitHub cannot find it"),
        Of::Over(late) => signed_out().after(millis(late)),
        Of::Unsure => word("unsure"),
        Of::Silent => Answer::never(),
        Of::Fails => fails(),
    };
    let none = if row.of == Of::Fails {
        fails()
    } else {
        word("none")
    };
    for (name, answer) in [(REAL, of), (MADE_UP, none)] {
        let path = format!("/v1/people/reads/{name}");
        seated.fake.record("GET", &path, answer);
    }
    let first = if let All::Then(first, _) = row.all {
        *first
    } else {
        row.all
    };
    seated.fake.record("GET", "/v1/known", said(first));
}

/// The answer of 5.
fn said(all: All) -> Answer {
    match all {
        All::Whole(late) => known(&[]).after(millis(late)),
        All::Held => known(&[]).seen(OPEN).after(millis(1500)),
        All::Lacks => known(&[]).seen(OPEN),
        All::Names(late) => known(&[REAL]).seen(OPEN).after(millis(late)),
        All::NamesWhole(late) => known(&[REAL]).after(millis(late)),
        All::Then(first, _) => said(*first),
        All::Over => signed_out(),
        All::Fails => fails(),
        All::Silent => Answer::never(),
    }
}

/// What an answer is, by its status, its sentence and the kind of its problem.
fn is(door: Door, status: u16, text: &str) -> Is {
    let problem: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let kind = problem["type"].as_str().unwrap_or_default();
    let kind = kind.strip_prefix("urn:tehas:industry:").unwrap_or(kind);
    match (status, kind) {
        (200, _) if text.contains("href=\"/auth/signin?back=") => SignIn,
        (200, _) => Opens,
        (401, "sign-in") => SignIn,
        (403, "forbidden") if text.contains(REFUSED) => Refused,
        (403, "not-a-reader") if !text.contains(REFUSED) => Shut,
        (503, "unavailable") if text.contains(APART) => Apart,
        (404, "not-found") => Nothing,
        // A page's, which is no problem.
        (404, "") if door == Door::View => Nothing,
        (502, "bad-gateway")
            if text.contains("could not be checked. Whoever runs this industry") =>
        {
            NoWay
        }
        (502, "bad-gateway") if text.contains("is still being checked. Try again.") => Checking,
        (502, "bad-gateway")
            if text.contains("could not be checked. Try again; if it stays so") =>
        {
            Unknown
        }
        // The view hears one word for both.
        (503, _) if door.framed() && text.contains("industry is not answering") => Unknown,
        _ => panic!("{door:?}: {status} {text}"),
    }
}

/// An industry and a program for one row, with the cookie of who is signed in.
async fn seat() -> (TestDir, Seated, String) {
    let d = TestDir::new("doubt");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let seated = Seated::with(d.path(), &[REAL], on_for(&[REAL])).await;
    let sent = Answer::of_annex(200, "application/json", "{}");
    for method in ["GET", "POST"] {
        seated
            .fake
            .record(method, "/v1/relay/green/x", sent.clone());
    }
    let ticket = format!("/v1/f/{REAL}/ticket/7");
    seated.fake.record("GET", &ticket, Answer::json(&json!({})));
    let cookie = seated.sign_in("good").await;
    (d, seated, cookie)
}

/// `row` at `door`, on a clock that stands still while anything is at work.
async fn walked(door: Door, row: &Row, seated: &Seated, mut cookie: String) {
    let ends = if door == Door::Page {
        row.pages
    } else {
        row.views
    };
    let mut told = Vec::new();
    for (name, (what, least, asked)) in [REAL, MADE_UP].into_iter().zip(ends) {
        let why = format!("{door:?} {name}: {:?}, {:?}", row.of, row.all);
        let path = match door {
            Door::Page => format!("/api/{name}/ticket/7"),
            Door::View => format!("/v/green/main?factory={name}"),
            Door::Relay | Door::Write => "/relay/green/x".to_owned(),
        };
        let own = cookie.clone();
        let mut with = vec![("cookie", own.as_str())];
        if door.framed() {
            with.extend([
                ("x-industry-relay", "call"),
                ("x-industry-factory", name),
                ("sec-fetch-site", "same-origin"),
                ("sec-fetch-mode", "cors"),
            ]);
        }
        let origin = format!("http://{LANDING}");
        let (method, body) = if door == Door::Write {
            with.extend([
                ("x-industry-method", "POST"),
                ("x-industry-login", "person-1"),
                ("content-type", "application/json"),
                ("origin", origin.as_str()),
            ]);
            ("POST", "{}")
        } else {
            ("GET", "")
        };
        says(seated, row);
        let before = seated.fake.requests().len();
        let from = Instant::now();
        let asks = ask_with(seated.port, (LANDING, method, &path), &with, body);
        // Nothing asks between the two answers of 5 but the first question.
        let later = async {
            if let All::Then(_, second) = row.all {
                tokio::time::sleep(millis(1200)).await;
                seated.fake.record("GET", "/v1/known", said(*second));
            }
        };
        let (got, ()) = tokio::join!(asks, later);
        let took = from.elapsed();
        let text = got.body.clone();
        let met = is(door, got.status, &text);
        let same = met == what || (door.framed() && what == Checking && met == Unknown);
        assert!(same, "{why}: {met:?} for {what:?}: {text}");
        let mut calls: Vec<_> = seated.fake.requests()[before..]
            .iter()
            .map(|call| call.path.replace(name, "~"))
            .collect();
        // Whatever is asked of a name, its own question went out first, so an answer
        // that every word is in is never older than that question.
        let first = calls.iter().position(|c| c.contains("/people/reads/"));
        let five = calls.iter().position(|c| c == "/v1/known");
        assert!(first < five || five.is_none(), "{why}: {calls:?}");
        assert!(took >= millis(least), "{why}: {took:?}");
        // A page that opens, and the 404 of a factory's page, read more after the
        // wait. So does a view's page, for its bar, with the same for each name.
        let alone = !matches!(what, Opens) && (door != Door::Page || what != Nothing);
        if alone && door != Door::View {
            assert!(took < millis(least + 900), "{why}: {took:?}");
            let knowns = calls.iter().filter(|c| *c == "/v1/known").count();
            assert_eq!(knowns, asked, "{why}: {calls:?}");
        }
        calls.sort();
        let mut headers = got.headers.clone();
        headers.retain(|(name, _)| name != "date");
        let mut text = text;
        if door == Door::View && what == SignIn {
            // The way back is the address as the person asked it, and the name is
            // nowhere else on the page. Its length and its tag are of that.
            let back = format!("back={}\"", tehas_interface_auth::form(&path));
            let there = (text.matches(&back).count(), text.matches(name).count());
            assert_eq!(there, (1, 1), "{why}: {text}");
            text = text.replace(&back, "back=~\"");
            headers.retain(|(name, _)| name != "etag" && name != "content-length");
        }
        told.push((what, took, (got.status, headers, text, calls)));
        if what == SignIn {
            cookie = seated.sign_in("good").await;
        }
    }
    let [(real, long, a), (made_up, short, b)] = &told[..] else {
        panic!("two names");
    };
    if real == made_up {
        let why = format!("{door:?}: {:?}, {:?}", row.of, row.all);
        assert_eq!(a, b, "{why}");
        let apart = long.abs_diff(*short);
        assert!(apart < millis(MOST_APART), "{why}: {long:?} and {short:?}");
    }
}

/// Every row at `door`. The clock is the runtime's own and moves on only when nobody has
/// anything to do, so a busy machine makes no answer late. The seats are taken before.
async fn walk(door: Door) {
    let seats = futures_util::future::join_all(TABLE.iter().map(|_| seat())).await;
    tokio::time::pause();
    let rows = TABLE.iter().zip(&seats);
    let rows = rows.map(|(row, (_, seated, cookie))| walked(door, row, seated, cookie.clone()));
    futures_util::future::join_all(rows).await;
    tokio::time::resume();
    for (_, seated, _) in seats {
        seated.stop().await;
    }
}

/// A browser that asks for a page has a page of what is still being checked, on every
/// site and the same for each name, with the files of the site alone and kept by
/// nobody. What could not be checked is no such page, and neither is an answer to a
/// script or into a frame, which is the problem and the same for each name.
#[tokio::test]
async fn a_browser_has_a_page_while_a_right_is_checked() {
    const HTML: &str = "text/html,application/xhtml+xml,*/*;q=0.8";
    let d = TestDir::new("doubt-page");
    copy_in_manifest(d.path(), PAGE_VIEW);
    let seated = Seated::with(d.path(), &[REAL], on_for(&[REAL])).await;
    let cookie = seated.sign_in("good").await;
    let chat = seated.session_on(CHAT, &cookie).await;
    let asks = async |host, path: &str, accept: Option<&str>| {
        let own = if host == CHAT { &chat } else { &cookie };
        let mut with = vec![("cookie", own.as_str())];
        with.extend(accept.map(|a| ("accept", a)));
        seated.get(host, path, &with).await
    };
    says(
        &seated,
        &row(Of::Unsure, All::Lacks, [LACKING; 2], [LACKING; 2]),
    );
    let mut told = Vec::new();
    for (host, path) in [
        (LANDING, "/factory/~"),
        (LANDING, "/factory/~/milestones"),
        (LANDING, "/v/green/main?factory=~"),
        (LANDING, "/v/green/ghost?factory=~"),
        (CHAT, "/chat/~"),
        (CHAT, "/~/ticket/7"),
    ] {
        for name in [REAL, MADE_UP] {
            let at = path.replace('~', name);
            let got = asks(host, &at, Some(HTML)).await;
            assert_eq!(got.status, 502, "{at}: {}", got.text());
            assert_eq!(got.header("cache-control"), Some("no-store"), "{at}");
            assert_eq!(got.header("etag"), None, "{at}");
            assert_eq!(got.header("vary"), Some("accept, sec-fetch-dest"), "{at}");
            assert_eq!(got.header("content-type"), Some("text/html; charset=utf-8"));
            let text = got.text();
            let words = "data-again>What your account may do is still being checked. Try again.<";
            assert!(text.contains(words), "{at}: {text}");
            assert!(!text.contains(name), "{at}: {text}");
            // Nothing in it is a script or a style of its own.
            assert_eq!(text.matches("<script").count(), 1, "{at}: {text}");
            assert!(
                text.contains("<script type=\"module\" src=\"/page-again."),
                "{at}: {text}"
            );
            assert!(
                !text.contains("<style") && !text.contains(" style="),
                "{at}: {text}"
            );
            let mut headers = got.headers.clone();
            headers.retain(|(name, _)| name != "date");
            told.push((headers, text));
        }
        // A frame has what a script has, whatever the name, and a tab has the page.
        let mut framed = Vec::new();
        for name in [REAL, MADE_UP] {
            let at = path.replace('~', name);
            let own = if host == CHAT { &chat } else { &cookie };
            for (dest, accept) in [("iframe", HTML), ("frame", HTML), ("empty", "*/*")] {
                let with = [
                    ("cookie", own.as_str()),
                    ("accept", accept),
                    ("sec-fetch-dest", dest),
                ];
                let got = seated.get(host, &at, &with).await;
                let mut headers = got.headers.clone();
                headers.retain(|(name, _)| name != "date");
                framed.push((got.status, headers, got.text()));
            }
            let with = [
                ("cookie", own.as_str()),
                ("accept", HTML),
                ("sec-fetch-dest", "document"),
            ];
            let got = seated.get(host, &at, &with).await;
            assert!(got.text().contains("/page-again."), "{at}: {}", got.text());
        }
        assert!(framed.iter().all(|one| *one == framed[0]), "{framed:?}");
        let (status, headers, text) = &framed[0];
        assert_eq!(*status, 502, "{path}");
        let kind = ("content-type", "application/problem+json");
        assert!(
            headers
                .iter()
                .any(|(n, v)| (n.as_str(), v.as_str()) == kind)
        );
        assert!(text.contains("is still being checked"), "{path}: {text}");
        // A script or another program has the problem.
        for accept in [None, Some("*/*"), Some("application/json")] {
            let got = asks(host, &path.replace('~', REAL), accept).await;
            assert_eq!(got.status, 502);
            let kind = got.header("content-type");
            assert_eq!(kind, Some("application/problem+json"), "{path} {accept:?}");
        }
    }
    assert!(told.iter().all(|one| *one == told[0]), "{told:?}");
    // The policy is that of every page.
    says(
        &seated,
        &row(Of::Yes(0), All::Whole(0), [LACKING; 2], [LACKING; 2]),
    );
    let policy = |headers: &[(String, String)]| {
        let of = |(name, _): &&(String, String)| name == "content-security-policy";
        headers.iter().find(of).expect("a policy").1.clone()
    };
    let front = asks(LANDING, "/room", Some(HTML)).await;
    let own = policy(&told[0].0);
    assert!(policy(&front.headers).starts_with(&own), "{own}");
    assert!(
        own.contains("script-src 'self';") && !own.contains("unsafe"),
        "{own}"
    );
    // Data and streams are no page, whatever their caller takes.
    says(
        &seated,
        &row(Of::Unsure, All::Lacks, [LACKING; 2], [LACKING; 2]),
    );
    for path in [
        format!("/api/{REAL}/ticket/7"),
        format!("/factory/{REAL}/live"),
    ] {
        let got = asks(LANDING, &path, Some(HTML)).await;
        let kind = got.header("content-type");
        assert_eq!(
            (got.status, kind),
            (502, Some("application/problem+json")),
            "{path}"
        );
    }
    says(
        &seated,
        &row(Of::Fails, All::Fails, [UNKNOWN; 2], [UNKNOWN; 2]),
    );
    let got = asks(LANDING, &format!("/factory/{REAL}"), Some(HTML)).await;
    assert!(
        got.text().contains("could not be checked"),
        "{}",
        got.text()
    );
    assert!(!got.text().contains("page-again"), "{}", got.text());
    seated.stop().await;
}

#[tokio::test]
async fn a_factory_s_page_answers_as_the_table_says() {
    walk(Door::Page).await;
}

#[tokio::test]
async fn a_view_s_page_answers_as_the_table_says() {
    walk(Door::View).await;
}

#[tokio::test]
async fn the_relay_answers_as_the_table_says() {
    walk(Door::Relay).await;
}

#[tokio::test]
async fn a_framed_view_s_press_goes_on_as_the_table_says() {
    walk(Door::Write).await;
}
