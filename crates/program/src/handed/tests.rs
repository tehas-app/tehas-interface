//! The words of a hand-over, and the listener of a life. The hand-over itself is
//! held with the whole program, in `start`.

use super::*;

fn of(pid: &str, fds: &str, named: Option<&str>) -> Result<Vec<String>, String> {
    names(7, |k| match k {
        "LISTEN_PID" => Some(pid.to_owned()),
        "LISTEN_FDS" => Some(fds.to_owned()),
        "LISTEN_FDNAMES" => named.map(str::to_owned),
        _ => None,
    })
}

#[test]
fn the_descriptors_are_this_process_s_alone() {
    assert_eq!(names(7, |_| None).unwrap(), [""; 0]);
    assert_eq!(of("8", "1", Some("people")).unwrap(), [""; 0]);
    let no_pid = |k: &str| (k != "LISTEN_PID").then(|| "1".to_owned());
    assert_eq!(names(7, no_pid).unwrap(), [""; 0]);
    assert_eq!(of("7", "2", Some("ui:people")).unwrap(), ["ui", "people"]);
    assert_eq!(of("7", "1", None).unwrap(), ["unknown"]);
    assert_eq!(of("7", "0", Some("")).unwrap(), [""; 0]);
}

#[test]
fn words_that_do_not_agree_are_refused() {
    for (pid, fds, named) in [("x", "1", "people"), ("7", "-1", "people"), ("7", "2", "a")] {
        assert!(of(pid, fds, Some(named)).is_err(), "{pid} {fds} {named}");
    }
}

/// `hello` says where the listener is, by address and by port.
#[tokio::test]
async fn a_listener_at_another_address_is_not_served() {
    let handed = TcpListener::bind("127.0.0.1:0").expect("a port");
    handed.set_nonblocking(true).expect("non-blocking");
    let own = handed.local_addr().expect("its address");
    let listener = Listener::Handed(handed);
    let served = listener.at(&own.to_string()).await.expect("its own");
    assert_eq!(served.local_addr().expect("an address"), own);
    let port = own.port();
    for named in [
        format!("127.0.0.2:{port}"),
        format!("0.0.0.0:{port}"),
        "127.0.0.1:1".to_owned(),
        format!("localhost:{port}"),
        String::new(),
    ] {
        let error = listener.at(&named).await.expect_err(&named);
        assert_eq!(crate::exit_code(&error), 1, "{named}");
        let says = format!("is at {own}, and hello says {named}: sudo industry workshop create ");
        assert!(error.to_string().contains(&says), "{error}");
    }
}
