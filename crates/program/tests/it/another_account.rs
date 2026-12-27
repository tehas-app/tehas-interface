//! A page of one account, looked at again after another account of the same login
//! has signed in: by Back, by a load anew, held by the browser, and in a tab that a
//! browser started anew restores. And a page that stays open while its stream comes
//! back. It shows nothing of the first, neither what they
//! wrote nor what was read for them. And no box is one that a browser may fill in.
//!
//! A headless shell holds no page and restores no tab. With one in
//! `INDUSTRY_TEST_BROWSER` those two are not run, and it is said on the standard error
//! and in the job's summary; a whole Chrome, as the gate has, runs them. With no browser
//! none runs, and `in_a_browser.rs` says so for all.
//!
//! A browser drops what it loads when the network of the computer changes, as when a
//! container starts beside the test. A page that lost a script then says nothing. Where
//! the browser's own log says that of a load of this very page, a new page is looked at,
//! [`TRIES`] at most, and it is said on the standard error. A page that says nothing
//! without it fails, and so does one that says something wrong.

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tehas_interface_fake_industry::{Answer, Frame, people};
use tokio::io::BufReader;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::JoinSet;

use super::bound::bound;
use super::press_in_a_browser::{read, write};
use super::through_industry::{CHAT, LANDING, Run, handle, known};
use super::until;

/// How the page is looked at again.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Another page, and Back.
    Back,
    /// The same with a page that the browser may hold: a proxy says so.
    Held,
    /// The page loaded anew.
    Anew,
    /// The browser ended, and started again with its tabs.
    Restored,
    /// The page stays open, and its stream breaks and is asked for again.
    Open,
    /// The page names 4711 each time, and all else it asks says that 4712 is signed in.
    /// The first try of each stream fails.
    Always,
    /// 4711, 4712, 4711 and 4712 again sign in while one page stays open.
    Twice,
    /// The page stays open, and the focus goes from it into a frame of its own.
    Framed,
    /// The page stays open while nobody is signed in, and gets the focus once the
    /// other account is; and then the other way round.
    Later,
}

/// The script of each page, before its own. At first it writes in every box and
/// goes on; when it comes again it tells what is there.
const LOOK: &str = r#"<script>
(() => {
  const WAY = "%WAY%";
  const send = (what, said) => fetch("/law/" + what, { method: "POST", body: JSON.stringify(said ?? null), keepalive: true });
  const boxes = () => [...document.querySelectorAll("textarea, input:not([type=radio])")];
  const now = (held) => ({
    held,
    account: document.querySelector("[data-account]")?.dataset.account ?? null,
    hidden: document.documentElement.hidden,
    text: document.body.textContent,
    boxes: boxes().map((b) => b.value),
    filled: boxes().filter((b) => b.autocomplete !== "off").length,
  });
  const fill = (words) => {
    for (const b of boxes()) {
      b.value = words;
      b.dispatchEvent(new Event("input", { bubbles: true }));
    }
  };
  const again = () => {
    if (WAY === "Back" || WAY === "Held") location.href = "/law/away";
    else send("left").then(() => {
      if (WAY === "Anew") location.reload();
      if (WAY === "Framed") document.body.appendChild(document.createElement("iframe")).focus();
      if (WAY !== "Later") return;
      dispatchEvent(new Event("focus"));
      fill("typed too late");
    });
  };
  const begin = () => {
    const look = setInterval(() => {
      if (!document.querySelector("%READY%")) return;
      clearInterval(look);
      fill("words of " + now().account);
      sessionStorage.setItem("law", first ? "left" : "back");
      setTimeout(again, 1000);
    }, 50);
  };
  const first = !sessionStorage.getItem("law");
  let over = false;
  addEventListener("pagehide", () => { over = true; });
  addEventListener("pageshow", (e) => {
    if (e.persisted) return send("held", now(true));
    if (WAY === "Always") {
      setTimeout(() => setInterval(() => dispatchEvent(new Event("focus")), 400), 3500);
      return setTimeout(() => over || send("end", now(false)), 6000);
    }
    if (WAY === "Twice") {
      setInterval(() => dispatchEvent(new Event("focus")), 400);
      return void send("shown", now(false));
    }
    if (first) return begin();
    setTimeout(() => {
      if (over) return;
      send("end", now(false));
      if (WAY === "Later" && sessionStorage.getItem("law") === "left") begin();
    }, 2500);
  });
})();
</script>"#;

const AWAY: &str = r#"<!doctype html><script>
fetch("/law/left", { method: "POST" }).then(() => setTimeout(() => history.back(), 300));
</script>"#;

/// The browser's way to the program, with the cookie of whoever is signed in.
struct Proxy {
    site: &'static str,
    path: &'static str,
    script: String,
    way: Way,
    program: u16,
    /// Of the first account, and of the second.
    cookies: [String; 2],
    second: AtomicBool,
    /// Nobody is signed in.
    nobody: AtomicBool,
    /// The next stream finds no answer.
    fails: AtomicBool,
    told: UnboundedSender<(String, Value)>,
    /// The second one is signed in, and the browser may go on.
    changed: Notify,
    /// The open streams break.
    breaks: Notify,
    /// The loads of the page and the answers to its stream since then.
    since: Mutex<Vec<String>>,
}

impl Proxy {
    fn notes(&self, what: String) {
        self.since.lock().expect("the list").push(what);
    }
}

async fn carry(proxy: &Proxy, stream: TcpStream) -> std::io::Result<()> {
    let mut browser = BufReader::new(stream);
    while let Some((first, mut headers, body)) = read(&mut browser).await? {
        let mut own = None;
        if let Some(what) = first.strip_prefix("POST /law/") {
            let what = what.split(' ').next().unwrap_or("").to_owned();
            let said = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let left = what == "left";
            let _ = proxy.told.send((what, said));
            if left {
                proxy.changed.notified().await;
            }
            own = Some("");
        } else if first.starts_with("GET /law/away ") {
            own = Some(AWAY);
        }
        if let Some(own) = own {
            let headers = vec![
                ("content-type".to_owned(), "text/html".to_owned()),
                ("cache-control".to_owned(), "no-store".to_owned()),
            ];
            let answer = ("HTTP/1.1 200 OK".to_owned(), headers, own.into());
            write(browser.get_mut(), answer).await?;
            continue;
        }
        headers.retain(|(n, _)| !["host", "origin", "cookie", "accept-encoding"].contains(&&**n));
        let page = first.starts_with(&format!("GET {} ", proxy.path));
        let always = proxy.way == Way::Always && !page;
        let of = usize::from(always || proxy.second.load(Ordering::SeqCst));
        headers.push(("host".to_owned(), proxy.site.to_owned()));
        if !proxy.nobody.load(Ordering::SeqCst) {
            headers.push(("cookie".to_owned(), proxy.cookies[of].clone()));
        }
        let stream = first.contains("/events") || first.contains("/live");
        if stream && proxy.way == Way::Always && proxy.fails.swap(false, Ordering::SeqCst) {
            proxy.notes("stream 503".to_owned());
            let answer = "HTTP/1.1 503 Service Unavailable".to_owned();
            write(browser.get_mut(), (answer, Vec::new(), Vec::new())).await?;
            continue;
        }
        if page {
            proxy.fails.store(true, Ordering::SeqCst);
        }
        let mut program = TcpStream::connect(("127.0.0.1", proxy.program)).await?;
        write(&mut program, (first.clone(), headers, body)).await?;
        let mut goes_on = false;
        if stream {
            let mut head = [0; 12];
            while program.peek(&mut head).await? < head.len() {}
            let status = String::from_utf8_lossy(&head).replace("HTTP/1.1", "stream");
            goes_on = status == "stream 200";
            proxy.notes(status);
        }
        if goes_on {
            let mut browser = browser.into_inner();
            tokio::select! {
                done = tokio::io::copy_bidirectional(&mut program, &mut browser) => drop(done?),
                () = proxy.breaks.notified() => {}
            }
            return Ok(());
        }
        let Some((status, mut headers, mut body)) = read(&mut BufReader::new(program)).await?
        else {
            return Ok(());
        };
        if page {
            let page = String::from_utf8_lossy(&body);
            let with = format!("<head>{}", proxy.script);
            proxy.notes("page".to_owned());
            body = page.replacen("<head>", &with, 1).into_bytes();
            if proxy.way == Way::Held {
                headers.retain(|(n, _)| n != "cache-control");
                headers.push(("cache-control".to_owned(), "no-cache".to_owned()));
            }
        }
        write(browser.get_mut(), (status, headers, body)).await?;
    }
    Ok(())
}

/// A browser of its own group, which ends with the test, also when that fails.
struct Browser(Child);

impl Browser {
    /// With its log of the network in the new file `log`.
    fn opens(browser: &Path, profile: &Path, log: &Path, what: &str) -> Browser {
        let child = bound(browser)
            .args(["--headless", "--no-sandbox", "--disable-gpu"])
            .arg("--no-first-run")
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg(format!("--log-net-log={}", log.display()))
            .arg(what)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn();
        Browser(child.expect("the browser starts"))
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        // The first of them alone, which writes its tabs down and ends the rest.
        let own = self.0.id().to_string();
        let _ = Command::new("kill").args(["-TERM", &own]).status();
        let _ = self.0.wait();
        let group = format!("-{own}");
        let _ = Command::new("kill")
            .args(["-KILL", "--", &group])
            .stderr(Stdio::null())
            .status();
    }
}

/// The folder of the browser's own, which goes with the test.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Tells past the test's own output, which is kept for a failure alone, that this
/// browser cannot show `way`.
fn not_run(way: Way) {
    let line = format!(
        "SKIPPED a page of the account before, {way:?}: this browser holds no page and \
         restores no tab. Name a whole Chrome in INDUSTRY_TEST_BROWSER.\n"
    );
    let _ = std::io::stderr().write_all(line.as_bytes());
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY").filter(|v| !v.is_empty()) {
        let file = std::fs::OpenOptions::new().append(true).open(summary);
        let _ = file.and_then(|mut f| f.write_all(line.as_bytes()));
    }
}

async fn next(told: &mut UnboundedReceiver<(String, Value)>, at: &str) -> (String, Value) {
    let one = tokio::time::timeout(Duration::from_secs(40), told.recv()).await;
    one.ok()
        .flatten()
        .unwrap_or_else(|| panic!("{at}{NOTHING}"))
}

/// What is said of a page that says nothing.
const NOTHING: &str = ": the page says nothing";

/// The most pages that are looked at, where the network changed under each of them.
const TRIES: usize = 4;

/// What a change of the network ended of the page at `address`, by the browser's logs in
/// `logs`: the page itself, its scripts, and what it tells the test. A log has a line for
/// each event. The last few lines may be missing, and then this says less than there was.
fn lost(logs: &Path, address: &str) -> Vec<String> {
    let mut lost = Vec::new();
    for log in std::fs::read_dir(logs).expect("the logs") {
        let log = std::fs::read(log.expect("a log").path()).expect("a log");
        let log = String::from_utf8_lossy(&log);
        let mut lines = log.lines();
        let head = lines.next().unwrap_or("").trim_end_matches(',');
        let Ok(head) = serde_json::from_str::<Value>(&format!("{head}}}")) else {
            continue;
        };
        let known = &head["constants"];
        let changed = &known["netError"]["ERR_NETWORK_CHANGED"];
        let load = &known["logEventTypes"]["REQUEST_ALIVE"];
        let end = &known["logEventPhase"]["PHASE_END"];
        assert!(changed.is_i64() && load.is_i64() && end.is_i64(), "the log");
        let mut loads = std::collections::HashMap::new();
        for line in lines {
            let Ok(event) = serde_json::from_str::<Value>(line.trim_end_matches(',')) else {
                continue;
            };
            let of = event["source"]["id"].as_i64();
            if let Some(url) = event["params"]["url"].as_str() {
                loads.entry(of).or_insert_with(|| url.to_owned());
            }
            let ended = event["type"] == *load && event["phase"] == *end;
            if !ended || event["params"]["net_error"] != *changed {
                continue;
            }
            let path = loads.get(&of).and_then(|url| url.strip_prefix(address));
            if let Some(path) = path {
                let page = !path.contains('.') && !path.contains("/events");
                if page || path.ends_with(".js") {
                    lost.push(path.to_owned());
                }
            }
        }
    }
    lost
}

/// The parts of a ticket's page with a box each: the logbook's, the reply's and the
/// reason's, as they are recorded for the page's own tests.
pub(super) fn parts() -> Vec<Frame> {
    let recorded = include_str!("../../../pages/assets/ticket.parts.test.js");
    let of = |name: &str, with: &[&str]| {
        let start = format!("\"{name}\": ");
        let line = recorded.lines().find_map(|line| {
            let line = line.trim().strip_prefix(&start)?;
            let has = with.iter().all(|w| line.contains(w));
            has.then_some(line.trim_end_matches(','))
        });
        let markup: String = serde_json::from_str(line.expect(name)).expect("a text");
        Frame::Event {
            id: None,
            event: Some(name.to_owned()),
            data: Value::from(markup).to_string(),
        }
    };
    vec![
        of("chat", &["=\\\"hold\\\"", "=\\\"reply\\\""]),
        of("logbook", &["<textarea"]),
    ]
}

/// What industry reads for `account`, which says whose it is.
fn answers(run: &Run, account: &str) {
    let fake = run.fake();
    let factories = json!([{"name": "acme", "waiting": false, "repo": "example/acme"}]);
    fake.record("GET", "/v1/factories", Answer::json(&factories));
    let waits = json!([{
        "issue": 4, "link": "example/acme/issues/4",
        "question": format!("read for {account}"), "options": ["Yes"],
    }]);
    fake.record("GET", "/v1/f/acme/waits", Answer::json(&waits));
    let presence = json!({"here": 1, "holder": null, "you": "Viewer 2"});
    let events = [("presence", presence), ("waits", waits)];
    let events = events.map(|(event, data)| Frame::Event {
        id: None,
        event: Some(event.to_owned()),
        data: data.to_string(),
    });
    let events = Answer::sse(&events).left_open();
    fake.record("GET", "/v1/f/acme/events", events);
    let ticket = Answer::sse(&parts()).left_open();
    fake.record("GET", "/v1/f/acme/ticket/42/events", ticket);
    let title = format!("read for {account}");
    let view = json!({"view": {
        "repo": "example/acme", "target": null, "pending": null, "latest": "0.10.0",
        "hand": false, "own_releases": false, "buttons": {}, "patch_holds": [],
        "current": null, "later": [], "backlog": null, "epics": [],
        "next": {"number": 2, "title": title, "open_issues": 0, "closed_issues": 1, "epics": []},
    }});
    fake.record("GET", "/v1/f/acme/milestones", Answer::json(&view));
    let own = format!("read-for-{account}");
    fake.record("GET", "/v1/known", known(&["acme", &own]));
}

/// The program with two accounts of one login, and their cookies on `site`.
async fn start(site: &str) -> (Run, [String; 2]) {
    let run = Run::with_milestones(&["acme"], &["acme"]).await;
    let mut cookies = Vec::new();
    for (of, account) in [('b', "4711"), ('c', "4712")] {
        let of = handle(of);
        let who = json!({"login": "person-1", "handle": of, "ends_at": people::ENDS_AT, "account": account});
        run.fake()
            .record("POST", "/v1/people/exchange", Answer::json(&who));
        let landing = run.sign_in(LANDING).await;
        cookies.push(match site {
            LANDING => landing,
            _ => run.session_on(site, &landing).await,
        });
    }
    run.is_quiet();
    answers(&run, "4711");
    (run, cookies.try_into().expect("two"))
}

/// A page, what says that its script has drawn it, and how many boxes it has.
type Page = (&'static str, &'static str, &'static str, usize);

const PAGES: [Page; 5] = [
    (CHAT, "/chat/acme", ".compose textarea:enabled", 1),
    (CHAT, "/acme/ticket/42", ".tk-logbook textarea", 3),
    (LANDING, "/factory/acme/milestones", "#ms-next", 0),
    (LANDING, "/", ".landing", 0),
    (LANDING, "/room", ".landing", 0),
];

/// Where the pages with a stream stand in [`PAGES`].
const FOLLOW: [usize; 3] = [0, 1, 3];

/// Looks at the page as 4711, then by `way` as 4712. The browser's logs go to `logs`, and
/// the address of the page's site to `here`.
async fn look(
    browser: &Path,
    (site, path, ready, boxes): Page,
    way: Way,
    logs: &Path,
    here: &Mutex<String>,
) {
    let at = format!("{site}{path}, {way:?}");
    let follows = FOLLOW
        .iter()
        .any(|n| PAGES[*n].1 == path && PAGES[*n].0 == site);
    let (run, cookies) = start(site).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let port = listener.local_addr().expect("its address").port();
    let (tell, mut told) = unbounded_channel();
    let script = LOOK.replace("%WAY%", &format!("{way:?}"));
    let proxy = Arc::new(Proxy {
        site,
        path,
        script: script.replace("%READY%", ready),
        way,
        program: run.port,
        cookies,
        second: AtomicBool::new(false),
        nobody: AtomicBool::new(false),
        fails: AtomicBool::new(false),
        told: tell,
        changed: Notify::new(),
        breaks: Notify::new(),
        since: Mutex::default(),
    });
    let serves = Arc::clone(&proxy);
    let listens = tokio::spawn(async move {
        let mut open = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            let proxy = Arc::clone(&serves);
            open.spawn(async move { carry(&proxy, stream).await });
        }
    });
    let name = format!("another-account-{}-{port}", std::process::id());
    let profile = Folder(std::env::temp_dir().join(name));
    let site_here = format!("http://127.0.0.1:{port}");
    let address = format!("{site_here}{path}");
    *here.lock().expect("the address") = site_here;
    let first = logs.join("first");
    let mut open = Some(Browser::opens(browser, &profile.0, &first, &address));
    if way == Way::Always {
        // It is loaded anew once, shows the sentence alone, and rests.
        let (what, end) = next(&mut told, &at).await;
        assert_eq!(what, "end", "{at}: {end}");
        let since = proxy.since.lock().expect("the list").clone();
        let of = |what: &str| since.iter().filter(|s| *s == what).count();
        assert_eq!(of("page"), 2, "{at}: {since:?}");
        assert!(of("stream 409") <= 2, "{at}: {since:?}");
        assert_eq!(of("stream 200"), 0, "{at}: {since:?}");
        let sentence = "You are signed in to another account now. Load the page again to go on.";
        assert_eq!(end["text"], sentence, "{at}");
        assert_eq!(end["boxes"], json!([]), "{at}");
        drop(open);
        listens.abort();
        return run.stop().await;
    }
    if way == Way::Twice {
        for (n, account) in ["4711", "4712", "4711", "4712"].into_iter().enumerate() {
            let (what, shown) = next(&mut told, &at).await;
            assert_eq!(
                (&*what, &shown["account"]),
                ("shown", &json!(account)),
                "{at}, {n}"
            );
            answers(&run, if account == "4711" { "4712" } else { "4711" });
            proxy.second.store(account == "4711", Ordering::SeqCst);
        }
        drop(open);
        listens.abort();
        return run.stop().await;
    }
    assert_eq!(next(&mut told, &at).await.0, "left", "{at}");
    if way == Way::Restored {
        // The browser writes its tabs down a moment after they change.
        tokio::time::sleep(Duration::from_secs(4)).await;
        open = None;
    }
    if way == Way::Open {
        // For the same person the stream alone comes back, and no page is read.
        let since = || proxy.since.lock().expect("the list").clone();
        since_then(&proxy);
        until("the stream", || !since().is_empty()).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(since(), ["stream 200"], "{at}, the same person");
    }
    if way == Way::Later {
        signed_out(&proxy, follows).await;
    }
    answers(&run, "4712");
    proxy.second.store(true, Ordering::SeqCst);
    proxy.nobody.store(false, Ordering::SeqCst);
    if way == Way::Open {
        since_then(&proxy);
    }
    proxy.changed.notify_one();
    if way == Way::Restored {
        let again = "--restore-last-session";
        let second = logs.join("second");
        open = Some(Browser::opens(browser, &profile.0, &second, again));
    }
    // A browser may hold a page that says `no-store` too.
    let mut again = next(&mut told, &at).await;
    let held = again.0 == "held";
    assert!(held || way != Way::Held, "{at}: not held, {again:?}");
    if held {
        let (_, held) = again;
        assert_eq!(held["hidden"], true, "{at}: shown before it is new: {held}");
        let words = held["boxes"].to_string();
        assert!(!words.contains("words of 4711"), "{at}, held: {words}");
        again = next(&mut told, &at).await;
    }
    let (what, end) = again;
    assert_eq!(what, "end", "{at}: {end}");
    if way == Way::Open {
        // The page of 4711 had nothing of a stream of 4712.
        let since = proxy.since.lock().expect("the list").clone();
        assert_eq!(since[..2], ["stream 409", "page"], "{at}: {since:?}");
        assert!(!since[2..].contains(&"stream 409".to_owned()), "{since:?}");
    }
    if way == Way::Later {
        assert_eq!(next(&mut told, &at).await.0, "left", "{at}, back");
        signed_out(&proxy, follows).await;
        answers(&run, "4711");
        proxy.second.store(false, Ordering::SeqCst);
        proxy.nobody.store(false, Ordering::SeqCst);
        proxy.changed.notify_one();
        let (what, back) = next(&mut told, &at).await;
        assert_eq!(what, "end", "{at}, back: {back}");
        assert_eq!(back["account"], "4711", "{at}, back");
        let written = back["boxes"].to_string();
        let none = ["words", "typed"].iter().all(|w| !written.contains(w));
        assert!(none, "{at}, back: {written}");
        assert!(!back.to_string().contains("read for 4712"), "{at}: {back}");
    }
    drop(open);
    listens.abort();
    let old = [
        "words of 4711",
        "typed too late",
        "read for 4711",
        "read-for-4711",
    ];
    let old = old.map(|old| (old, end.to_string().contains(old)));
    let (whose, written) = (&end["account"], &end["boxes"]);
    assert!(
        old.iter().all(|(_, there)| !there),
        "{at}: {old:?}, the page is of {whose}, its boxes {written}"
    );
    assert_eq!(whose, "4712", "{at}");
    assert_eq!(end["filled"], 0, "{at}: a browser may fill in a box: {end}");
    assert_eq!(
        written.as_array().expect("boxes").len(),
        boxes,
        "{at}: {end}"
    );
    run.stop().await;
}

/// Nobody is signed in any more, and the page has heard it where it has a stream:
/// the chat's and a ticket's are refused, the landing's goes on for nobody.
async fn signed_out(proxy: &Proxy, follows: bool) {
    proxy.nobody.store(true, Ordering::SeqCst);
    since_then(proxy);
    if follows {
        let answered = || !proxy.since.lock().expect("the list").is_empty();
        until("the stream's answer", answered).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

/// Breaks the open streams, and counts anew from there.
fn since_then(proxy: &Proxy) {
    proxy.since.lock().expect("the list").clear();
    proxy.breaks.notify_waiters();
}

/// Looks at the page until the network of the computer let it be, and gives what was wrong.
async fn hold(browser: &Path, page: Page, way: Way) -> Result<(), String> {
    let mut tries = 1;
    loop {
        let name = format!("another-account-log-{}-{way:?}-{tries}", std::process::id());
        let logs = Folder(std::env::temp_dir().join(name));
        let _ = std::fs::remove_dir_all(&logs.0);
        std::fs::create_dir(&logs.0).expect("a folder for the logs");
        let here = Arc::new(Mutex::default());
        let one = {
            let (browser, logs) = (browser.to_owned(), logs.0.clone());
            let here = Arc::clone(&here);
            tokio::spawn(async move { look(&browser, page, way, &logs, &here).await })
        };
        let Err(e) = one.await else {
            return Ok(());
        };
        let why = e.into_panic();
        let words = why.downcast_ref::<String>().cloned();
        let words = words.unwrap_or_else(|| "no words".to_owned());
        let here = here.lock().expect("the address").clone();
        // The browser has ended with the look.
        if !words.ends_with(NOTHING) || here.is_empty() {
            return Err(words);
        }
        let lost = lost(&logs.0, &here);
        if lost.is_empty() {
            return Err(words);
        }
        if tries == TRIES {
            return Err(format!(
                "{words}, on each of {TRIES} pages under which the network changed"
            ));
        }
        let line = format!(
            "AGAIN {words}: page {tries} of {TRIES} at most, the network of this computer \
             changed and the browser dropped {} of its loads, {lost:?}\n",
            lost.len()
        );
        // Past the harness, which keeps the words of a test that passes.
        let _ = std::io::stderr().write_all(line.as_bytes());
        tries += 1;
    }
}

async fn in_each_page(way: Way) {
    let browser = std::env::var_os("INDUSTRY_TEST_BROWSER").filter(|b| !b.is_empty());
    let Some(browser) = browser.map(PathBuf::from) else {
        return;
    };
    let whole = !browser.to_string_lossy().contains("headless");
    if !whole && matches!(way, Way::Held | Way::Restored) {
        return not_run(way);
    }
    let mut wrong = Vec::new();
    for (n, page) in PAGES.into_iter().enumerate() {
        if way == Way::Open && !FOLLOW.contains(&n) {
            continue;
        }
        if let Err(why) = hold(&browser, page, way).await {
            wrong.push(why);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[tokio::test]
async fn back_shows_nothing_of_the_account_before() {
    in_each_page(Way::Back).await;
}

#[tokio::test]
async fn a_page_that_was_held_shows_nothing_of_the_account_before() {
    in_each_page(Way::Held).await;
}

#[tokio::test]
async fn a_page_loaded_anew_shows_nothing_of_the_account_before() {
    in_each_page(Way::Anew).await;
}

#[tokio::test]
async fn an_open_page_is_loaded_anew_before_a_stream_of_another_account() {
    in_each_page(Way::Open).await;
}

#[tokio::test]
async fn a_page_that_is_always_of_another_account_is_loaded_anew_once() {
    in_each_page(Way::Always).await;
}

#[tokio::test]
async fn an_open_page_is_loaded_anew_for_each_change_of_the_account() {
    in_each_page(Way::Twice).await;
}

#[tokio::test]
async fn an_open_page_that_is_looked_at_shows_nothing_of_the_account_before() {
    in_each_page(Way::Later).await;
}

#[tokio::test]
async fn an_open_page_shows_nothing_of_the_account_before_once_its_frame_has_the_focus() {
    in_each_page(Way::Framed).await;
}

#[tokio::test]
async fn a_restored_tab_shows_nothing_of_the_account_before() {
    in_each_page(Way::Restored).await;
}
