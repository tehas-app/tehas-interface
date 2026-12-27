//! The life of the program: start against a fake industry, answer
//! `/health`, judge requests by their `Host`, and stop when asked — and
//! the two starts that fail: no socket, and the pair of versions that only
//! a broken install gives (the design's 2.6).

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};

use super::{Answer, Error, FakeIndustry, Started, exit_code, hello, hold_problem};
use tehas_interface_program::{Listener, PEOPLE_SOCKET, UI_SOCK, run_from, run_with, sessions};

/// The hello of a whole release at `port`, as `hello` must name the
/// address and the program binds exactly what it says.
fn hello_at(port: u16) -> Value {
    hello(&format!("127.0.0.1:{port}"))
}

/// The ticket's first done-word: it starts against a fake industry.
/// `/health` answers the word `ok` while `hello` answered
/// (the design's 2.5).
#[tokio::test]
async fn it_starts_and_answers_health() {
    let started = Started::against(hello_at).await;
    // Twice: the line asks health again and again, and the second word
    // must come as easily as the first.
    for _ in 0..2 {
        let answer = started.get("industry.example", "/health").await;
        assert_eq!(answer.status, 200, "health did not answer");
        assert_eq!(answer.content_type, "text/plain; charset=utf-8");
        assert_eq!(answer.body, "ok");
    }
    started.stop().await;
}

/// Two lives against one fake industry, as systemd and a whole industry
/// are: the second `hello` is a new connection to `ui.sock`, so the
/// accept loop must mind the socket past the first. A timeout is the
/// word no: a fake that stopped answering would hang the start, not
/// answer wrongly (the design's 4.1).
#[tokio::test]
async fn a_second_life_asks_the_same_socket_again() {
    let (port, _held) = super::own_port();
    let industry = FakeIndustry::new(hello_at(port)).await;
    for life in 1..=2 {
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let path = industry.path.clone();
        let lived = tokio::time::timeout(Duration::from_secs(5), async {
            let handle = tokio::spawn(async move {
                run_from(&path, async move {
                    let _ = stopped.await;
                })
                .await
            });
            super::wait_open(port).await;
            let _ = stop.send(());
            handle
                .await
                .expect("the program died")
                .expect("the program stopped badly");
        })
        .await;
        assert!(lived.is_ok(), "life {life} never reached the fake industry");
    }
    drop(industry);
}

/// The third shape std5 R6 asks of a port, the one that times out:
/// industry opens the door of `ui.sock` and says nothing. `hello` has an
/// end to its waiting (the review round's promise, now held): the start
/// fails with the hello error and the restartable 1, not pinned forever
/// until systemd has to cut it. The bound here is generous; the real
/// word is the timeout inside, and a missing one would outlive this.
#[tokio::test]
async fn a_hello_that_hangs_ends_as_a_plain_start_failure() {
    let industry = FakeIndustry::hanging().await;
    let outcome = tokio::time::timeout(
        Duration::from_secs(30),
        run_from(&industry.path, std::future::pending()),
    )
    .await
    .expect("the hang outlived even the generous bound: hello has no end to its waiting");
    let error = outcome.expect_err("a hanging hello must fail the start");
    assert!(
        matches!(error, Error::Hello(_)),
        "not the hello error: {error}"
    );
    assert_eq!(exit_code(&error), 1, "a restart may mend this one");
}

/// The review round's other promise, held: the stop is heard while
/// `hello` is in flight. Against the hanging socket the life is stopped
/// mid-round and ends cleanly at once — at once is the law, so the
/// bound is short, well inside the timeout: a stop only honoured after
/// the hello round would breach this (the design's 4.1).
#[tokio::test]
async fn a_stop_is_heard_while_hello_is_in_flight() {
    let industry = FakeIndustry::hanging().await;
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let path = industry.path.clone();
    let handle = tokio::spawn(async move {
        run_from(&path, async move {
            let _ = stopped.await;
        })
        .await
    });
    // The round is in flight once the fake has taken the connection.
    let taken = || industry.connections.load(Ordering::Relaxed) > 0;
    super::until("the hello round", taken).await;
    let _ = stop.send(());
    let life = tokio::time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("the stop was not heard while hello was in flight")
        .expect("the program died");
    assert!(
        life.is_ok(),
        "a stop during hello must end the life cleanly, not fail it: {life:?}"
    );
}

/// A known site whose pages do not answer yet is 501, not 404: it is
/// nobody's fault that N3b has not landed. The answer is held to
/// the whole shape of a problem: the content type, the type that names
/// the kind, the title, the status (the design's 2.6). An annex's view
/// site is not one of them: since N5 it answers its own paths, and what
/// its copy does not vouch for is the views' one 404, held in `views`.
#[tokio::test]
async fn a_known_site_is_not_implemented_yet() {
    let started = Started::against(hello_at).await;
    for host in ["industry.example", "chat.example", "acme-host.example"] {
        let answer = started.get(host, "/").await;
        hold_problem(
            &answer,
            501,
            "not-implemented",
            "the site's pages are not served yet",
        );
    }
    started.stop().await;
}

/// The `Host` is read as browsers and Caddy write it: any case, with a
/// port or without one (the design's 1).
#[tokio::test]
async fn the_host_is_read_lowercase_and_without_a_port() {
    let started = Started::against(hello_at).await;
    let answer = started.get("Chat.Example", "/").await;
    assert_eq!(answer.status, 501, "a Host in another case is the chat");
    let answer = started.get("ACME-HOST.Example:8443", "/").await;
    assert_eq!(answer.status, 501, "a Host with its port is the host");
    started.stop().await;
}

/// A `Host` that is none of `hello`'s origins is nobody's site: 404, and
/// nothing behind it (the design's 1).
#[tokio::test]
async fn an_unknown_host_is_no_site() {
    let started = Started::against(hello_at).await;
    for host in ["elsewhere.example", "industry.example.evil"] {
        let answer = started.get(host, "/").await;
        hold_problem(
            &answer,
            404,
            "no-site",
            "no site of this listener answers that Host",
        );
    }
    started.stop().await;
}

/// A `Host` that is no name, with a port in digits or none, is a bad request
/// before a site is looked for, also when its first part is a site's name.
#[tokio::test]
async fn a_host_that_is_no_name_is_a_bad_request() {
    let started = Started::against(hello_at).await;
    for host in [
        "",
        "chat.example:",
        "chat.example:?",
        "chat.example:#x",
        "chat.example:80:90",
        "chat.example:65536",
        "chat.example:+80",
        "chat.example?",
        "person-1@chat.example",
        "chat.example/x",
        "chat.example\r\nHost: chat.example",
    ] {
        for path in ["/", "/host/x"] {
            let answer = started.get(host, path).await;
            let title = "the request needs one Host: a name, with a port or without";
            hold_problem(&answer, 400, "bad-request", title);
        }
        let health = started.get(host, "/health").await;
        assert_eq!(health.status, 200, "{host:?}: health asks for no host");
    }
    let answer = started.get("chat.example:65535", "/").await;
    assert_eq!(answer.status, 501, "a port is a port");
    started.stop().await;
}

/// The hosts of `hello` that no start can make sense of: one that two sites
/// have, one with an empty part, and a web host that is no name.
#[tokio::test]
async fn hosts_that_cannot_be_are_a_plain_start_failure() {
    let mut twice = hello_at(1);
    let view = json!({"host": "GREEN-view.example", "origin": "http://green-view.example",
        "site": "annex-view", "annex": "other"});
    twice["origins"].as_array_mut().expect("them").push(view);
    let mut gap = hello_at(1);
    gap["origins"][4]["host"] = json!(".example");
    gap["origins"][4]["origin"] = json!("http://.example");
    let mut web = hello_at(1);
    web["adapter"]["web_host"] = json!("forge.example.org:443");
    for (document, named) in [
        (twice, "\"GREEN-view.example\" for two sites"),
        (gap, "\".example\", which has an empty part"),
        (web, "\"forge.example.org:443\", which is no name"),
    ] {
        let industry = FakeIndustry::new(document).await;
        let error = run_from(&industry.path, std::future::pending())
            .await
            .expect_err("no such host may stand");
        assert!(matches!(error, Error::Hello(_)), "{named}: {error}");
        assert_eq!(exit_code(&error), 1, "{named}");
        assert!(error.to_string().contains(named), "{error}");
    }
}

/// Names of any length start: first labels of 63 characters, also where they
/// make a host longer than 253.
#[tokio::test]
async fn long_names_are_no_reason_not_to_start() {
    let factory = "f".repeat(58);
    let suffix = format!("{0}.{0}.{0}.{0}", "s".repeat(47));
    let annex = "a".repeat(58);
    let started = Started::against(|port| {
        let mut document = super::hello_under(&format!("127.0.0.1:{port}"), "https", "");
        let site = |name: String, mut site: Value| {
            let host = format!("{name}.{suffix}");
            site["origin"] = json!(format!("https://{host}"));
            site["host"] = json!(host);
            site
        };
        document["origins"] = json!([
            site("industry".to_owned(), json!({"site": "landing"})),
            site("chat".to_owned(), json!({"site": "chat"})),
            site(
                format!("{factory}-host"),
                json!({"site": "host", "factory": factory})
            ),
            site(
                factory.clone(),
                json!({"site": "factory", "factory": factory})
            ),
            site(
                format!("{annex}-view"),
                json!({"site": "annex-view", "annex": annex})
            ),
        ]);
        document["factories"] = json!([factory]);
        document["milestones"] = json!([factory]);
        document
    })
    .await;
    let host = format!("{factory}-host.{suffix}");
    assert!(host.len() > 253, "{}", host.len());
    assert_eq!(started.get(&host, "/").await.status, 501);
    started.stop().await;
}

/// A stop is clean: the word `ok` was given, and the program leaves on
/// the word `stop` (`Restart=always` asks for that, the design's 4.1).
#[tokio::test]
async fn it_stops_cleanly_when_asked() {
    let started = Started::against(hello_at).await;
    let answer = started.get("chat.example", "/health").await;
    assert_eq!(answer.status, 200);
    started.stop().await;
}

/// The ticket's other done-word: it exits 78 on a version mismatch.
/// Another tag is a broken install, and a restart cannot mend it
/// (the design's 2.6, 4.3).
#[tokio::test]
async fn another_interface_tag_is_a_broken_install() {
    let mut document = hello_at(1);
    document["interface"] = json!("v9.9.9");
    let industry = FakeIndustry::new(document).await;
    let error = run_from(&industry.path, std::future::pending())
        .await
        .expect_err("the mismatch must stop the start");
    assert!(
        matches!(error, Error::Version { .. }),
        "not the version error: {error}"
    );
    assert_eq!(exit_code(&error), 78, "EX_CONFIG is the answer");
}

/// The same answer for the API's version: both sides come of one release,
/// so a different api is the same broken install (the design's 2.6).
#[tokio::test]
async fn another_api_version_is_a_broken_install() {
    let mut document = hello_at(1);
    document["api"] = json!(tehas_interface_program::API_VERSION + 1);
    let industry = FakeIndustry::new(document).await;
    let error = run_from(&industry.path, std::future::pending())
        .await
        .expect_err("the mismatch must stop the start");
    assert!(
        matches!(error, Error::Version { .. }),
        "not the version error: {error}"
    );
    assert_eq!(exit_code(&error), 78, "EX_CONFIG is the answer");
}

/// The versions are compared before the rest is read, so an industry of
/// another release is named as that, whatever its `hello` looks like: in the
/// shape of an earlier release, or in one yet to come. With the right
/// versions a rest that does not read is no broken install.
#[tokio::test]
async fn another_release_is_told_by_its_versions_whatever_its_shape() {
    use tehas_interface_program::{API_VERSION, INTERFACE_TAG};
    // As v2.3.0-alpha.6 had it. The tag is a parameter, since this program
    // has that very version until the next one is set.
    let old = |tag: &str, api: u32| {
        json!({
            "industry": "2.3.0-ui.1",
            "interface": tag,
            "api": api,
            "listen": "127.0.0.1:1",
            "origins": [
                {"host": "industry.example", "site": "landing"},
                {"host": "chat.example", "site": "chat"},
                {"host": "acme-host.example", "site": "host", "factory": "acme"},
                {"host": "green-view.example", "site": "annex-view", "annex": "green"},
            ],
            "factories": ["acme"],
            "limits": {"say_body_max": 27_000_000_u64},
        })
    };
    let mut lacking = hello_at(1);
    lacking.as_object_mut().expect("a hello").remove("adapter");
    for (document, code, named) in [
        (old("v2.3.0-alpha.5", 1), 78, "v2.3.0-alpha.5 with api 1"),
        // The number alone stops it too.
        (old(INTERFACE_TAG, 1), 78, "with api 1, this program"),
        (
            json!({"industry": "x", "interface": "v9.9.9", "api": 2}),
            78,
            "v9.9.9 with api 2",
        ),
        (old(INTERFACE_TAG, API_VERSION), 1, "missing field `origin`"),
        (lacking, 1, "missing field `adapter`"),
        (
            json!({"industry": "x"}),
            1,
            "names no interface and api version",
        ),
    ] {
        let industry = FakeIndustry::new(document).await;
        let error = run_from(&industry.path, std::future::pending())
            .await
            .expect_err("no such hello may stand");
        let words = error.to_string();
        assert_eq!(exit_code(&error), code, "{words}");
        assert!(words.contains(named), "{words}");
        let own = format!("this program is {INTERFACE_TAG} with api {API_VERSION}");
        assert_eq!(words.contains(&own), code == 78, "{words}");
    }
}

/// An industry with other calls is asked nothing but who it is, so no word goes
/// to one that does not know it.
#[tokio::test]
async fn an_industry_with_other_calls_is_asked_for_its_hello_alone() {
    use tehas_interface_fake_industry::{Answer, FakeIndustry};
    use tehas_interface_program::API_VERSION;
    for (what, other) in [
        ("api", json!(API_VERSION - 1)),
        ("api", json!(API_VERSION + 1)),
        ("interface", json!("v9.9.9")),
    ] {
        let mut document = hello_at(1);
        document[what] = other;
        let fake = FakeIndustry::start().await.expect("the fake binds");
        fake.record("GET", "/v1/hello", Answer::json(&document));
        let error = run_from(fake.path(), std::future::pending())
            .await
            .expect_err("the mismatch must stop the start");
        assert_eq!(exit_code(&error), 78, "{error}");
        let asked: Vec<_> = fake.requests().into_iter().map(|c| c.path).collect();
        assert_eq!(asked, ["/v1/hello"], "{what}");
    }
}

/// `ui.sock` that takes no connection is the ordinary answer of an early
/// boot: the program says so and lets systemd restart it, not 78
/// (the design's 4.1, 4.2).
#[tokio::test]
async fn no_socket_is_a_plain_start_failure() {
    let error = run_from(
        Path::new("/tmp/tehas-interface-n1-no-such-socket.sock"),
        std::future::pending(),
    )
    .await
    .expect_err("there is no socket here");
    assert!(
        matches!(error, Error::Socket(_)),
        "not the socket error: {error}"
    );
    assert_eq!(exit_code(&error), 1, "a restart may mend this one");
    // The line says which socket it tried, and the truth the io said.
    let line = error.to_string();
    assert!(
        line.contains("/tmp/tehas-interface-n1-no-such-socket.sock"),
        "the line hides the socket: {line}"
    );
}

/// Industry up and `hello` not answering is not a version mismatch: the
/// program says hello did not answer, and restarts to try again.
#[tokio::test]
async fn a_hello_that_does_not_answer_is_a_plain_start_failure() {
    let industry = FakeIndustry::broken().await;
    let error = run_from(&industry.path, std::future::pending())
        .await
        .expect_err("hello does not answer");
    assert!(
        matches!(error, Error::Hello(_)),
        "not the hello error: {error}"
    );
    assert_eq!(exit_code(&error), 1, "a restart may mend this one");
}

/// A hello that is a lie about a host name is caught before anything is
/// bound: an origin written as a URL could silently never match, and the
/// design's 1 has no such thing (the check that keeps it out).
#[tokio::test]
async fn an_origin_that_is_no_host_name_is_a_plain_start_failure() {
    let mut document = hello_at(1);
    document["origins"][1]["host"] = json!("https://chat.example");
    let industry = FakeIndustry::new(document).await;
    let error = run_from(&industry.path, std::future::pending())
        .await
        .expect_err("no such host may stand");
    assert!(
        matches!(error, Error::Hello(_)),
        "not the hello error: {error}"
    );
    assert_eq!(exit_code(&error), 1, "a restart may mend this one");
}

/// The 503 line, held to its shape before N2a brings the calls that set
/// the flag: while `hello` does not answer, `/health` says not-answering
/// and a known site still gives its 501 (the design's 2.5, 2.6). The
/// state is built as N2a's quiet will build it.
#[tokio::test]
async fn health_gives_the_line_of_a_quiet_industry() {
    let hello: tehas_interface_model::hello::Hello =
        serde_json::from_value(hello_at(1)).expect("not a hello");
    // The socket is named for the state's door and never dialled:
    // this test only asks the 503 line and the 501 of a known site.
    let state =
        tehas_interface_program::serve::State::waiting(&hello, Path::new("/nowhere/ui.sock"));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("no listener for the state");
    let port = listener.local_addr().expect("no address").port();
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let life = tokio::spawn(async move {
        axum::serve(listener, tehas_interface_program::serve::router(state))
            .with_graceful_shutdown(async move {
                let _ = stopped.await;
            })
            .await
    });
    let answer: Answer = super::call(port, "industry.example", "/health").await;
    hold_problem(&answer, 503, "not-answering", "industry is not answering");
    let answer = super::call(port, "acme-host.example", "/").await;
    hold_problem(
        &answer,
        501,
        "not-implemented",
        "the site's pages are not served yet",
    );
    let _ = stop.send(());
    life.await
        .expect("the state's listener died")
        .expect("it stopped badly");
}

/// An origin that is not its host's, or not one a browser writes, stops the
/// start in the same way.
#[tokio::test]
async fn an_origin_that_is_not_its_host_s_is_a_plain_start_failure() {
    for origin in [
        "http://other.example",
        "ftp://chat.example",
        "chat.example",
        "http://chat.example/",
        "http://chat.example:80",
        "https://chat.example:443",
        "http://chat.example:0",
        "http://chat.example:",
        "http://person-1@chat.example",
        "http://Chat.example",
    ] {
        let mut document = hello_at(1);
        document["origins"][1]["origin"] = json!(origin);
        let industry = FakeIndustry::new(document).await;
        let error = run_from(&industry.path, std::future::pending())
            .await
            .expect_err("no such origin may stand");
        assert!(matches!(error, Error::Hello(_)), "{origin}: {error}");
        assert_eq!(exit_code(&error), 1, "{origin}");
    }
}

/// Over http a cookie has no mark that keeps it to its site, so a suffix that
/// another name could set one for stops the start. So does an origin that is
/// not the one the landing site's gives by the rule for names, which is where
/// the sign-in sends a person. The line names the origin.
#[tokio::test]
async fn origins_that_do_not_agree_are_a_plain_start_failure() {
    let https = |at: usize, to: &str| {
        let mut document = super::hello_under("127.0.0.1:1", "https", "");
        document["origins"][at]["origin"] = json!(to);
        document
    };
    let renamed = |at: usize, host: &str| {
        let mut document = hello_at(1);
        document["origins"][at]["host"] = json!(host);
        document["origins"][at]["origin"] = json!(format!("http://{host}"));
        document
    };
    let mut long = hello_at(1);
    for origin in long["origins"].as_array_mut().expect("the origins") {
        let host = format!("{}.org", origin["host"].as_str().expect("a host"));
        origin["origin"] = json!(format!("http://{host}"));
        origin["host"] = json!(host);
    }
    for (document, named) in [
        (long, "http://industry.example.org"),
        (renamed(0, "industry"), "http://industry"),
        (renamed(0, "front.example"), "http://front.example"),
        (renamed(1, "talk.example"), "http://talk.example"),
        (
            renamed(2, "other-host.example"),
            "http://other-host.example",
        ),
        (renamed(3, "other.example"), "http://other.example"),
        (
            renamed(4, "green-view.example.org"),
            "http://green-view.example.org",
        ),
        (
            https(1, "https://chat.example:8443"),
            "https://chat.example:8443",
        ),
        (
            https(2, "http://acme-host.example"),
            "http://acme-host.example",
        ),
        (https(3, "https://acme.example:1"), "https://acme.example:1"),
    ] {
        let industry = FakeIndustry::new(document).await;
        let error = run_from(&industry.path, std::future::pending())
            .await
            .expect_err("no such origins may stand");
        assert!(matches!(error, Error::Hello(_)), "{named}: {error}");
        assert_eq!(exit_code(&error), 1, "{named}");
        assert!(error.to_string().contains(&format!("{named:?}")), "{error}");
    }
}

/// The binary, handed no listener: it ends with 78 and one line at its start.
#[test]
fn the_program_opens_no_listener_by_itself() {
    // One that went on would have the 124 of `timeout`.
    let program = std::process::Command::new("timeout")
        .args(["-k", "1", "10", env!("CARGO_BIN_EXE_industry-interface")])
        .output()
        .expect("it does not start");
    assert_eq!(program.status.code(), Some(78));
    let log = String::from_utf8(program.stderr).expect("a log that reads");
    let says = "industry-interface: a broken install: systemd handed over no socket called \
                \"people\", and this program does not open the people's address by itself\n";
    assert_eq!(log, says);
}

/// Two lives on one listener that was handed over, as the program's own rounds
/// are: it stays open between them, and who asks meanwhile is answered by the
/// second one.
#[tokio::test]
async fn a_listener_handed_over_outlives_a_life() {
    let handed = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    handed.set_nonblocking(true).expect("non-blocking");
    let port = handed.local_addr().expect("its address").port();
    let listener = Listener::Handed(handed);
    let industry = FakeIndustry::new(hello_at(port)).await;
    for life in 1..=2 {
        // It asks before the life begins, and its answer is the life's end.
        let asks = tokio::spawn(super::call(port, "industry.example", "/health"));
        super::until("the call", || waiting(port)).await;
        let (answered, stop) = tokio::sync::oneshot::channel::<()>();
        let answer = async {
            let answer = asks.await.expect("no answer");
            let _ = answered.send(());
            answer
        };
        let stop = async move {
            let _ = stop.await;
        };
        let mount = sessions::through_industry(&industry.path);
        let runs = run_with(&industry.path, &listener, stop, mount);
        let both = async { tokio::join!(runs, answer) };
        let both = tokio::time::timeout(Duration::from_secs(20), both).await;
        let (ended, answer) = both.expect("it hangs");
        ended.expect("it ended badly");
        assert_eq!((answer.status, answer.body.as_str()), (200, "ok"), "{life}");
    }
}

/// Whether a connection to `port` of this machine is open, taken in or not.
fn waiting(port: u16) -> bool {
    let table = std::fs::read_to_string("/proc/net/tcp").expect("the connections");
    let to = format!(" 0100007F:{port:04X} ");
    // The state 01 is an open one; the local address comes before the other's.
    let open = |line: &str| line.contains(&to) && line.split_whitespace().nth(3) == Some("01");
    table.lines().any(open)
}

/// The program as a binary runs it, with no industry there: it says so once and
/// not at every try, and either signal ends it during the pause with success.
#[test]
fn a_signal_ends_the_program_while_it_waits() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};
    assert!(!Path::new(UI_SOCK).exists(), "an industry runs here");
    // At once after its first try, and past a try or two more.
    let mut fastest = Duration::MAX;
    for (signal, after) in [("-TERM", 0), ("-INT", 0), ("-TERM", 4)] {
        let start = std::time::Instant::now();
        let people = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        // `$$` is the program's pid too: `exec` keeps it.
        let mut program = Command::new("sh")
            .args(["-c", "LISTEN_PID=$$ exec \"$0\" 3<&0 </dev/null"])
            .arg(env!("CARGO_BIN_EXE_industry-interface"))
            .env("LISTEN_FDS", "1")
            .env("LISTEN_FDNAMES", PEOPLE_SOCKET)
            .stdin(std::os::fd::OwnedFd::from(people))
            .stderr(Stdio::piped())
            .spawn()
            .expect("it does not start");
        let mut log = BufReader::new(program.stderr.take().expect("its log"));
        let mut first = String::new();
        log.read_line(&mut first).expect("no line");
        fastest = fastest.min(start.elapsed());
        let says = "industry-interface: ui.sock did not answer: ";
        assert!(first.starts_with(says), "{first}");
        assert!(first.contains("; /run/industry/ui.sock is asked again 1.5 "));
        std::thread::sleep(Duration::from_secs(after));
        let from = std::time::Instant::now();
        let sent = Command::new("kill")
            .args([signal, &program.id().to_string()])
            .status();
        assert!(sent.expect("no kill").success());
        let ended = loop {
            if let Some(ended) = program.try_wait().expect("no word of its end") {
                break ended;
            }
            if from.elapsed() > Duration::from_secs(10) {
                program.kill().expect("it cannot be killed");
                program.wait().expect("it did not end");
                panic!("{signal} did not end it");
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(ended.code(), Some(0), "{signal}");
        let mut more = String::new();
        log.read_to_string(&mut more).expect("its log");
        assert_eq!(more, "", "{signal}");
    }
    // One of three, as a busy machine can hold one up.
    let bound = Duration::from_secs(2);
    assert!(fastest < bound, "the first try came after {fastest:?}");
}

/// Two tests never have one port: whoever asks for any gets another, and who
/// asks for this one is refused. The program listens on it all the same, and
/// after it has stopped the port is still the test's.
#[tokio::test]
async fn a_port_is_the_test_s_own_while_it_holds_it() {
    let (port, held) = super::own_port();
    let at = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let refused = || {
        let other = tokio::net::TcpSocket::new_v4().expect("a socket");
        other.set_reuseaddr(false).expect("no SO_REUSEADDR");
        let why = other.bind(at).expect_err("a port that another holds");
        assert_eq!(why.kind(), std::io::ErrorKind::AddrInUse);
    };
    refused();
    let listener = tokio::net::TcpListener::bind(at).await;
    refused();
    drop(listener.expect("the program could not listen"));
    refused();
    drop(held);
}
