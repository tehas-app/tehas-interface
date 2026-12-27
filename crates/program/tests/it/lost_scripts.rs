//! A page whose scripts did not all come, with every button of it pressed after
//! somebody else has signed in. No press reaches industry in the other person's name,
//! and none leaves the page without the name of the person it was drawn for. The
//! sign-out alone names nobody. Without a browser it is not run, and `in_a_browser.rs`
//! says so for all.

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, Frame, Seen, people};
use tokio::io::BufReader;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, Semaphore};
use tokio::task::JoinSet;

use super::another_account::parts;
use super::bound::bound;
use super::press_in_a_browser::{read, write};
use super::through_industry::{CHAT, LANDING, Run, handle};

/// Presses all there is, once the other person is signed in.
const PRESS: &str = r#"<script>
window.confirm = () => true;
const all = () => [...document.querySelectorAll("button, input[type=submit]")].filter((b) => !b.disabled && !b.closest(".signout"));
setTimeout(async () => {
  const names = all().map((b) => b.dataset.kind || b.textContent.trim().slice(0, 24));
  const forms = [...document.forms].filter((f) => !f.matches(".signout"));
  await fetch("/law/ready", { method: "POST", body: JSON.stringify(names) });
  for (const b of document.querySelectorAll("textarea, input:not([type=submit], [type=hidden])")) {
    b.value = "words";
    b.dispatchEvent(new Event("input", { bubbles: true }));
  }
  const item = document.querySelector('.item[data-n="10"]');
  const list = document.querySelector('[data-list="prio"]');
  if (item && list) {
    const dataTransfer = new DataTransfer();
    const fire = (at, type) => at.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer }));
    fire(item, "dragstart"); fire(list, "dragover"); fire(list, "drop"); fire(item, "dragend");
  }
  const seen = new Set();
  for (let n = 0; n < 4; n++) {
    for (const b of all()) if (!seen.has(b)) { seen.add(b); b.click(); }
    await 0;
  }
  for (const f of forms) f.requestSubmit();
}, 1500);
</script>"#;

struct Proxy {
    site: &'static str,
    path: &'static str,
    /// Somebody else signs in before the presses.
    other: bool,
    /// The beginning of the path of each script that does not come.
    missing: &'static str,
    program: u16,
    cookies: [String; 2],
    second: AtomicBool,
    pages: AtomicUsize,
    ready: Notify,
    found: Mutex<Value>,
    /// How many scripts did not come.
    lost: AtomicUsize,
    /// Each press: its path, whom it names, and the answer's status.
    posts: Mutex<Vec<[String; 3]>>,
}

async fn carry(proxy: &Proxy, stream: TcpStream) -> std::io::Result<()> {
    let mut browser = BufReader::new(stream);
    while let Some((first, mut headers, body)) = read(&mut browser).await? {
        if first.starts_with("POST /law/ready ") {
            *proxy.found.lock().unwrap() = serde_json::from_slice(&body).unwrap_or(Value::Null);
            proxy.second.store(proxy.other, Ordering::SeqCst);
            proxy.ready.notify_one();
            let ok = ("HTTP/1.1 200 OK".to_owned(), Vec::new(), Vec::new());
            write(browser.get_mut(), ok).await?;
            continue;
        }
        let path = first.split(' ').nth(1).unwrap_or("").to_owned();
        if path.ends_with(".js") && path.starts_with(proxy.missing) {
            proxy.lost.fetch_add(1, Ordering::SeqCst);
            let no = ("HTTP/1.1 404 Not Found".to_owned(), Vec::new(), Vec::new());
            write(browser.get_mut(), no).await?;
            continue;
        }
        let post = !first.starts_with("GET ");
        let named = headers.iter().find(|(n, _)| n == "x-industry-login");
        let named = named.map_or("nobody", |(_, v)| v).to_owned();
        headers.retain(|(n, _)| !["host", "origin", "cookie", "accept-encoding"].contains(&&**n));
        headers.push(("host".to_owned(), proxy.site.to_owned()));
        if post {
            headers.push(("origin".to_owned(), format!("http://{}", proxy.site)));
        }
        let of = usize::from(proxy.second.load(Ordering::SeqCst));
        headers.push(("cookie".to_owned(), proxy.cookies[of].clone()));
        let mut program = TcpStream::connect(("127.0.0.1", proxy.program)).await?;
        write(&mut program, (first.clone(), headers, body)).await?;
        if path.contains("/events") {
            let mut browser = browser.into_inner();
            tokio::io::copy_bidirectional(&mut program, &mut browser).await?;
            return Ok(());
        }
        let Some((status, headers, mut body)) = read(&mut BufReader::new(program)).await? else {
            return Ok(());
        };
        if post {
            let code = status.split(' ').nth(1).unwrap_or("").to_owned();
            proxy.posts.lock().unwrap().push([path, named, code]);
        }
        // The page that the first person opened, and not one that comes after it.
        if first.starts_with(&format!("GET {} ", proxy.path))
            && proxy.pages.fetch_add(1, Ordering::SeqCst) == 0
        {
            let page = String::from_utf8_lossy(&body);
            let with = format!("<head>{PRESS}");
            body = page.replacen("<head>", &with, 1).into_bytes();
        }
        write(browser.get_mut(), (status, headers, body)).await?;
    }
    Ok(())
}

fn answers(run: &Run, held: bool) {
    let fake = run.fake();
    let factories = json!([{"name": "acme", "waiting": false, "repo": "example/acme"}]);
    fake.record("GET", "/v1/factories", Answer::json(&factories));
    let waits = json!([{
        "issue": 4, "link": "example/acme/issues/4", "question": "Ship it?", "options": ["Yes"],
    }]);
    fake.record("GET", "/v1/f/acme/waits", Answer::json(&waits));
    let holder = held.then_some("Viewer 1");
    let loose = |n: u32| json!({"issue": n, "title": "Fix it", "state": "CanStart"});
    let queue = json!({
        "order": {"priority": [], "epics": [], "loose": [9, 10]},
        "view": {"epics": {}, "loose": {"9": loose(9), "10": loose(10)}},
        "next": [9], "paused": null,
    });
    let presence = json!({"here": 1, "holder": holder, "you": "Viewer 2"});
    let events = [("presence", presence), ("queue", queue), ("waits", waits)];
    let events = events.map(|(event, data)| Frame::Event {
        id: None,
        event: Some(event.to_owned()),
        data: data.to_string(),
    });
    let events = Answer::sse(&events).left_open();
    fake.record("GET", "/v1/f/acme/events", events);
    let ticket = Answer::sse(&parts()).left_open();
    fake.record("GET", "/v1/f/acme/ticket/42/events", ticket);
    let next =
        json!({"number": 2, "title": "0.11", "open_issues": 0, "closed_issues": 1, "epics": []});
    let view = json!({"view": {
        "repo": "example/acme", "target": null, "pending": null, "latest": "0.10.0",
        "hand": false, "own_releases": false, "buttons": {"minor": "0.11.0"},
        "patch_holds": [], "current": null, "next": next, "later": [],
        "backlog": null, "epics": [],
    }});
    fake.record("GET", "/v1/f/acme/milestones", Answer::json(&view));
    fake.record_presses("acme", 42);
}

/// Its name, its site and path, and whether somebody else has the controls.
type Page = (&'static str, &'static str, &'static str, bool);

const PAGES: [Page; 4] = [
    ("chat", CHAT, "/chat/acme", false),
    ("chat of a reader", CHAT, "/chat/acme", true),
    ("ticket", CHAT, "/acme/ticket/42", false),
    ("milestones", LANDING, "/factory/acme/milestones", false),
];

/// What came of the presses.
struct Came {
    lost: usize,
    /// The buttons that were there.
    found: Value,
    posts: Vec<[String; 3]>,
    /// Each press that industry heard, and whose handle it had.
    work: Vec<(String, char)>,
}

/// Whose handle a call of industry has.
fn whose(seen: &Seen) -> char {
    let has = |of: &char| {
        let handle = handle(*of);
        let body = String::from_utf8_lossy(&seen.body);
        seen.headers.iter().any(|(_, v)| v == handle.as_bytes()) || body.contains(&handle)
    };
    ['b', 'c'].into_iter().find(has).unwrap_or('?')
}

/// Opens the page for `person-1` without the scripts `missing`, and presses, with
/// `person-2` signed in by then where it is to be an `other`. None where the page did not
/// come to its presses.
async fn look((_, site, path, held): Page, missing: &'static str, other: bool) -> Option<Came> {
    let run = Run::with_milestones(&["acme"], &["acme"]).await;
    let mut cookies = Vec::new();
    for (of, login, account) in [('b', "person-1", "4711"), ('c', "person-2", "4712")] {
        let of = handle(of);
        let who =
            json!({"login": login, "handle": of, "ends_at": people::ENDS_AT, "account": account});
        let who = Answer::json(&who);
        run.fake().record("POST", "/v1/people/exchange", who);
        let landing = run.sign_in(LANDING).await;
        cookies.push(match site {
            LANDING => landing,
            _ => run.session_on(site, &landing).await,
        });
    }
    run.is_quiet();
    answers(&run, held);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let proxy = Arc::new(Proxy {
        site,
        path,
        other,
        missing,
        program: run.port,
        cookies: cookies.try_into().expect("two"),
        second: AtomicBool::new(false),
        pages: AtomicUsize::new(0),
        ready: Notify::new(),
        found: Mutex::default(),
        lost: AtomicUsize::new(0),
        posts: Mutex::default(),
    });
    let serves = Arc::clone(&proxy);
    let listens = tokio::spawn(async move {
        let mut open = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            let proxy = Arc::clone(&serves);
            open.spawn(async move { carry(&proxy, stream).await });
        }
    });
    let browser = browser().expect("a browser");
    let mut child = bound(&browser)
        .args(["--headless", "--no-sandbox", "--disable-gpu"])
        .arg(format!("http://127.0.0.1:{port}{path}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .expect("the browser starts");
    let ready = tokio::time::timeout(Duration::from_secs(20), proxy.ready.notified()).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let group = format!("-{}", child.id());
    let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
    let _ = child.wait();
    listens.abort();
    let seen = run.fake().requests().into_iter();
    let presses = seen.filter(|s| s.path.starts_with("/v1/f/") && s.method != "GET");
    let work = presses.map(|s| (s.path.clone(), whose(&s))).collect();
    let came = Came {
        lost: proxy.lost.load(Ordering::SeqCst),
        found: proxy.found.lock().unwrap().clone(),
        posts: proxy.posts.lock().unwrap().clone(),
        work,
    };
    run.stop().await;
    ready.is_ok().then_some(came)
}

fn browser() -> Option<PathBuf> {
    let browser = std::env::var_os("INDUSTRY_TEST_BROWSER").filter(|b| !b.is_empty());
    browser.map(PathBuf::from)
}

/// The most pages that are opened until one shows what it is to show.
const TRIES: usize = 8;

/// None missing.
const NONE: &str = "none";

/// What does not come, by the beginning of its path: nothing, every script, the one that
/// asks whose the page is, and one in the middle of the others. In the chat also one of
/// its three parts, beside which the others press. And whether the page then presses.
///
/// The other scripts are left out for the time they take: each is imported on the way to
/// the page's own, which does not run without it, as without the one in the middle. The
/// landing page is left out since it has nothing to press but the sign-out.
fn cases(path: &str) -> Vec<(&'static str, bool)> {
    let mut cases = vec![(NONE, true), ("/", false), ("/page-held.", true)];
    if path.contains("milestones") {
        cases.push(("/kit.", false));
    } else {
        cases.push(("/page-stream.render.", false));
    }
    if path.starts_with("/chat") {
        cases.push(("/industry-chat-queue.render.", true));
    }
    cases
}

/// One page, looked at until it showed what it is to show. A browser drops what it loads
/// when the network of the computer changes, so a page may lose more than it is to lose,
/// and then presses nothing. Such a page shows nothing and is followed by a new one. A
/// wrong press on any of them fails at once.
async fn hold(page: Page, missing: &'static str, presses: bool, other: bool) {
    let at = format!("{}, without {missing}, other {other}", page.0);
    for _ in 0..TRIES {
        let Some(came) = look(page, missing, other).await else {
            eprintln!("{at}: the page did not come to its presses");
            continue;
        };
        let (posts, work) = (&came.posts, &came.work);
        let at = format!("{at}: {}", came.found);
        let named = posts.iter().all(|[_, named, _]| named == "person-1");
        assert!(named, "{at}: a press names another or nobody: {posts:?}");
        if other {
            assert!(work.is_empty(), "{at}: industry heard {work:?}");
            let refused = posts.iter().all(|[_, _, code]| code == "409");
            assert!(refused, "{at}: {posts:?}");
        } else {
            assert!(work.iter().all(|(_, of)| *of == 'b'), "{at}: {work:?}");
        }
        assert!(missing != "/" || posts.is_empty(), "{at}: {posts:?}");
        let lost = missing == NONE || came.lost > 0;
        let pressed = if other {
            !posts.is_empty()
        } else {
            !work.is_empty()
        };
        if lost && (pressed || !presses) {
            return;
        }
        eprintln!("{at}: it showed nothing, lost {}, {posts:?}", came.lost);
    }
    panic!("{at}: none of {TRIES} pages showed it");
}

#[tokio::test]
async fn a_page_without_its_scripts_presses_for_nobody_else() {
    if browser().is_none() {
        return;
    }
    let places = Arc::new(Semaphore::new(6));
    let mut open = JoinSet::new();
    for page in PAGES {
        // The same person presses too: then it is seen that the buttons press, and whose
        // press it is.
        let mut all: Vec<_> = cases(page.2)
            .into_iter()
            .map(|(m, p)| (m, p, true))
            .collect();
        all.push((NONE, true, false));
        for (missing, presses, other) in all {
            let places = Arc::clone(&places);
            open.spawn(async move {
                let _place = places.acquire_owned().await;
                hold(page, missing, presses, other).await;
            });
        }
    }
    let mut wrong = Vec::new();
    while let Some(one) = open.join_next().await {
        if let Err(e) = one {
            let why = e.into_panic();
            let words = why.downcast_ref::<String>().cloned();
            wrong.push(words.unwrap_or_else(|| "no words".to_owned()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
