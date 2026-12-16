//! The life of the program: start against a fake industry, answer
//! `/health`, judge requests by their `Host`, and stop when asked — and
//! the two starts that fail: no socket, and the pair of versions that only
//! a broken install gives (the design's 2.6).

use std::path::Path;

use serde_json::{Value, json};

use super::{Error, FakeIndustry, Started, exit_code, hello};
use tehas_interface_program::run_from;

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
    let (status, body) = started.get("industry.example", "/health").await;
    assert_eq!(status, 200, "health did not answer");
    assert_eq!(body, "ok");
    started.stop().await;
}

/// A known site whose pages do not answer yet is 501, not 404: it is
/// nobody's fault that N3 and N5 have not landed.
#[tokio::test]
async fn a_known_site_is_not_implemented_yet() {
    let started = Started::against(hello_at).await;
    for host in [
        "industry.example",
        "chat.example",
        "acme-host.example",
        "green-view.example",
    ] {
        let (status, body) = started.get(host, "/").await;
        assert_eq!(status, 501, "{host} is a known site");
        assert!(
            body.contains("not-implemented"),
            "{host}: the problem does not name itself: {body}"
        );
    }
    started.stop().await;
}

/// The `Host` is read as browsers and Caddy write it: any case, with a
/// port or without one (the design's 1).
#[tokio::test]
async fn the_host_is_read_lowercase_and_without_a_port() {
    let started = Started::against(hello_at).await;
    let (status, _) = started.get("Chat.Example", "/").await;
    assert_eq!(status, 501, "a Host in another case is still the chat");
    let (status, _) = started.get("ACME-HOST.Example:8443", "/").await;
    assert_eq!(status, 501, "a Host with its port is still the host");
    started.stop().await;
}

/// A `Host` that is none of `hello`'s origins is nobody's site: 404, and
/// nothing behind it (the design's 1).
#[tokio::test]
async fn an_unknown_host_is_no_site() {
    let started = Started::against(hello_at).await;
    for host in ["elsewhere.example", "industry.example.evil", ""] {
        let (status, body) = started.get(host, "/").await;
        assert_eq!(status, 404, "{host} is not a site of this listener");
        assert!(
            body.contains("no-site"),
            "{host}: the problem does not name itself: {body}"
        );
    }
    started.stop().await;
}

/// A stop is clean: the word `ok` was given, and the program leaves on
/// the word `stop` (`Restart=always` asks for that, the design's 4.1).
#[tokio::test]
async fn it_stops_cleanly_when_asked() {
    let started = Started::against(hello_at).await;
    let (status, _) = started.get("chat.example", "/health").await;
    assert_eq!(status, 200);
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

/// `ui.sock` that takes no connection is the ordinary answer of an early
/// boot: the program says so and lets systemd restart it, not 78
/// (the design's 4.1).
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
