//! The body of a request that comes slowly, over a real connection and by a clock
//! that the test moves: of a press and of a framed view's call.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::through_industry::{CHAT, LANDING, Run, handle};

const BODY: &str = r#"{"version":"0.11.0","action":"release"}"#;

/// A way a body goes.
struct Way {
    /// The site and the path of the page's request.
    from: (&'static str, &'static str),
    /// Industry's path.
    to: &'static str,
    /// How many seconds the body may take in all, and how many it may rest.
    time: (u64, u64),
    /// What is said of one that comes too late.
    late: &'static str,
}

/// Industry's own words, for a press.
const PRESS_LATE: &str =
    "This did not arrive whole in time, and nothing was done with it. Send it again.";
const PRESS: Way = Way {
    from: (LANDING, "/factory/acme/milestones"),
    to: "/v1/f/acme/milestones",
    time: (10, 10),
    late: PRESS_LATE,
};
const ON_A_TICKET: Way = Way {
    from: (LANDING, "/api/acme/ticket/7/act"),
    to: "/v1/f/acme/ticket/7/act",
    time: (30, 30),
    late: PRESS_LATE,
};
const IN_THE_CHAT: Way = Way {
    from: (CHAT, "/api/acme/say"),
    to: "/v1/f/acme/say",
    time: (10, 10),
    late: PRESS_LATE,
};
const OF_A_VIEW: Way = Way {
    from: (LANDING, "/relay/green/x"),
    to: "/v1/relay/green/x",
    time: (600, 30),
    late: "The call did not arrive in time. Nothing was done.",
};
const WAYS: [Way; 4] = [PRESS, ON_A_TICKET, IN_THE_CHAT, OF_A_VIEW];

/// The program, and the cookies of person-1 on the landing site and the chat's.
async fn started() -> (Run, [String; 2]) {
    let run = Run::start().await;
    run.fake().record_annexes("acme");
    run.fake().record_presses("acme", 7);
    run.signs_in("person-1", &handle('a'));
    let landing = run.sign_in(LANDING).await;
    let chat = run.session_on(CHAT, &landing).await;
    (run, [landing, chat])
}

/// The head of a `POST` as the page of `way` sends it, with a body of `long`
/// bytes, that goes on with its connection.
fn head(way: &Way, [landing, chat]: &[String; 2], long: usize) -> String {
    let (site, path) = way.from;
    let cookie = if site == CHAT { chat } else { landing };
    format!(
        "POST {path} HTTP/1.1\r\nHost: {site}\r\ncookie: {cookie}\r\n\
         origin: http://{site}\r\ncontent-type: application/json\r\n\
         x-industry-login: person-1\r\nx-viewer: w1\r\nx-industry-relay: call\r\n\
         x-industry-method: POST\r\nx-industry-factory: acme\r\n\
         content-length: {long}\r\n\r\n"
    )
}

/// A connection to `run` that has sent `begun`, and the program has read it.
async fn sent(run: &Run, begun: &str) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", run.port)).await.unwrap();
    s.write_all(begun.as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    s
}

/// How long after `each` piece of eight bytes the answer came, and the answer.
async fn dripping(run: &Run, way: &Way, cookies: &[String; 2], each: Duration) -> (u64, String) {
    let mut s = sent(run, &head(way, cookies, BODY.len())).await;
    tokio::time::pause();
    let from = tokio::time::Instant::now();
    let (mut reads, mut writes) = s.split();
    let mut status = vec![0; 1024];
    let sends = async {
        for piece in BODY.as_bytes().chunks(8) {
            tokio::time::sleep(each).await;
            // The program may have given it up.
            let _ = writes.write_all(piece).await;
        }
        std::future::pending::<()>().await;
    };
    let read = tokio::select! {
        read = reads.read(&mut status) => read.unwrap(),
        () = sends => unreachable!(),
    };
    let took = from.elapsed().as_secs();
    tokio::time::resume();
    (took, String::from_utf8_lossy(&status[..read]).into_owned())
}

/// Each body has its five pieces a little before its time is over.
#[tokio::test]
async fn a_slow_body_is_read_as_long_as_it_comes_in_its_time() {
    let (run, cookies) = started().await;
    for way in WAYS {
        let (whole, rest) = way.time;
        let each = Duration::from_millis(1000 * whole.min(rest * 4) / 5 - 200);
        let (_, got) = dripping(&run, &way, &cookies, each).await;
        assert!(got.starts_with("HTTP/1.1 200 "), "{}: {got}", way.to);
        assert_eq!(run.fake().arrived("POST", way.to), 1);
        let calls = run.fake().requests().into_iter();
        let came = calls.filter(|c| c.path == way.to).map(|c| c.body.len());
        assert_eq!(came.collect::<Vec<_>>(), [BODY.len()]);
    }
    run.stop().await;
}

/// A press whose body never rests for long, and is not whole in its time, is not
/// made, and its page is told what industry would say.
#[tokio::test]
async fn a_press_that_drips_ends_with_its_time() {
    let (run, cookies) = started().await;
    for way in [PRESS, ON_A_TICKET, IN_THE_CHAT] {
        let each = Duration::from_millis(1000 * way.time.0 * 3 / 10);
        let (took, got) = dripping(&run, &way, &cookies, each).await;
        assert!(got.starts_with("HTTP/1.1 400 "), "{}: {got}", way.to);
        assert!(got.contains(way.late), "{}: {got}", way.to);
        let whole = way.time.0;
        assert!((whole - 1..whole + 2).contains(&took), "{}: {took}", way.to);
        assert_eq!(run.fake().arrived("POST", way.to), 0, "{}", way.to);
    }
    run.stop().await;
}

/// The answer is a 400 that closes the connection. Another request stands in what
/// came of the body, and nobody reads it as one.
#[tokio::test]
async fn a_body_that_stops_is_a_400_and_the_last_of_its_connection() {
    let (run, cookies) = started().await;
    for way in WAYS {
        let (path, call) = (way.from.1, way.to);
        let within = format!("{}{BODY}", head(&way, &cookies, BODY.len()));
        let begun = format!("{}{within}", head(&way, &cookies, 5000));
        let mut s = sent(&run, &begun).await;
        let calls = run.fake().arrived("POST", call);
        tokio::time::pause();
        let from = tokio::time::Instant::now();
        let mut got = Vec::new();
        let _ = s.read_to_end(&mut got).await;
        let took = from.elapsed().as_secs();
        tokio::time::resume();
        let got = String::from_utf8_lossy(&got).into_owned();
        assert!(got.starts_with("HTTP/1.1 400 "), "{path}: {got}");
        assert!(got.contains("\r\nconnection: close\r\n"), "{path}: {got}");
        assert!(got.contains(way.late), "{path}: {got}");
        assert_eq!(got.matches("HTTP/1.1 ").count(), 1, "{path}: {got}");
        let rest = way.time.1;
        assert!((rest - 1..rest + 5).contains(&took), "{path}: {took} s");
        assert_eq!(run.fake().arrived("POST", call), calls, "{path}");
    }
    run.stop().await;
}
