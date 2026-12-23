//! What the copied tests do not ask: where the provider's sign-in is, how
//! long a hand-off is good, what ends with a login, and who may be signed in.

use tehas_interface_auth::{COOKIE, HANDOFF_TTL, NONCE, Person, Seat, Secret, challenge};

use crate::{HANDLE, Provider, Rig, VERIFIER, title};

const HOST: &str = "acme-web-host";

fn rig() -> Rig {
    Rig::new("http", "tehas")
}

/// A host site signs in by the hand-off alone: the provider's two routes are
/// none of its own.
#[tokio::test]
async fn a_host_site_has_no_sign_in_of_the_provider_s() {
    let s = rig();
    let (state, nonce) = s.start_sign_in("industry").await;
    let callback = format!("/auth/callback?code=good&state={state}");
    for path in ["/auth/signin?back=%2F", callback.as_str()] {
        let got = s.get(HOST, path, Some(&nonce)).await;
        assert_eq!(got.status, 303, "{path}");
        let to = got.location();
        assert!(
            to.starts_with("http://industry.tehas/auth/pass?state="),
            "{path}: {to}"
        );
    }
    assert!(s.provider.asked.lock().unwrap().is_empty());
    // The state is still the landing site's to take.
    let got = s.get("industry", &callback, Some(&nonce)).await;
    assert_eq!(got.location(), "http://industry.tehas/");
}

#[tokio::test]
async fn a_hand_off_is_good_for_a_minute() {
    assert_eq!(HANDOFF_TTL, 60);
    for host in ["chat", HOST] {
        for (after, status) in [(60, 303), (61, 400)] {
            let s = rig();
            let asked = s.get(host, "/ticket/1", None).await;
            let landing = s.landing("jules");
            let passed = s.get("industry", &asked.path(), Some(&landing)).await;
            s.pass_time(after);
            let nonce = asked.cookie(NONCE);
            let got = s.get(host, &passed.path(), Some(&nonce)).await;
            assert_eq!(got.status, status, "{host} after {after} s");
            let opened = got.set().iter().any(|c| c.starts_with(COOKIE));
            assert_eq!(opened, status == 303);
        }
    }
}

/// A login that ends takes its frame sessions and the codes for new ones with
/// it, however the name is cased, and nobody else's.
#[test]
fn the_end_of_a_login_ends_its_frames_and_their_codes() {
    let s = rig();
    let auth = s.sign_in.auth();
    let code = |login: &str| {
        let person = Person::new(login.into(), Secret::new(HANDLE), None);
        let made = auth.frame_code(Seat::Obeya, &person, &challenge(VERIFIER), s.now());
        made.unwrap()
    };
    let take = |code: &str| auth.frame_take(Seat::Obeya, code, VERIFIER, s.now());
    let alive = |id: &str| auth.frame_alive(Seat::Obeya, id, s.now());
    let (jules, mate) = (take(&code("jules")), take(&code("mate")));
    let (jules, mate) = (jules.unwrap(), mate.unwrap());
    let (hers, his) = (code("jules"), code("mate"));
    assert!(alive(&jules) && alive(&mate));
    auth.end_login(&Person::new("Jules".into(), Secret::new(HANDLE), None));
    assert!(!alive(&jules));
    assert_eq!(take(&hers), None);
    assert!(alive(&mate));
    assert!(take(&his).is_some());
}

/// Signing out ends the codes too, which no frame has taken yet.
#[test]
fn a_sign_out_ends_the_codes_of_its_person_s_frames() {
    let s = rig();
    let auth = s.sign_in.auth();
    let cookie = s.landing("jules");
    let person = auth.person(Some(&cookie), s.now()).unwrap();
    let code = auth
        .frame_code(Seat::Obeya, &person, &challenge(VERIFIER), s.now())
        .unwrap();
    auth.sign_out(Some(&cookie));
    assert_eq!(auth.frame_take(Seat::Obeya, &code, VERIFIER, s.now()), None);
}

#[tokio::test]
async fn an_answer_without_a_login_opens_no_session() {
    for login in ["", " ", "ju les", "jules\n", "ju\u{0}les", "jules\u{a0}"] {
        let provider = Provider {
            login: Some(login),
            ..Provider::default()
        };
        let s = Rig::with("http", "tehas", provider, None);
        let got = s.sign_in_on("industry", "good").await;
        assert_eq!(got.status, 400, "{login:?}");
        let why = "the sign-in's answer of who signed in has no login";
        assert_eq!(title(&got), why);
        let opened = got.set().iter().any(|c| c.starts_with(COOKIE));
        assert!(!opened, "{login:?}");
    }
    let provider = Provider {
        login: Some("a-mate"),
        ..Provider::default()
    };
    let s = Rig::with("http", "tehas", provider, None);
    let got = s.sign_in_on("industry", "good").await;
    let cookie = got.cookie(COOKIE);
    let page = s.get("industry", "/", Some(&cookie)).await;
    assert_eq!(page.body, "a-mate");
}

/// A frame of a later sign-in than the one asked about stays, and so does a code
/// for one.
#[test]
fn a_frame_of_a_later_sign_in_outlives_the_answer() {
    let s = rig();
    let auth = s.sign_in.auth();
    let code = |handle: &str| {
        let person = Person::new("jules".into(), Secret::new(handle), None);
        let id = auth.session_for(person, s.now()).unwrap();
        let cookie = format!("{COOKIE}={id}");
        let person = auth.person(Some(&cookie), s.now()).unwrap();
        let made = auth.frame_code(Seat::Obeya, &person, &challenge(VERIFIER), s.now());
        (made.unwrap(), person)
    };
    let take = |code: &str| auth.frame_take(Seat::Obeya, code, VERIFIER, s.now());
    let old = take(&code("h-1").0).unwrap();
    let (old_code, asked) = code("h-2");
    let (new, new_code) = (take(&code("h-3").0).unwrap(), code("h-4").0);
    auth.end_login(&asked);
    assert!(!auth.frame_alive(Seat::Obeya, &old, s.now()));
    assert_eq!(take(&old_code), None);
    assert!(auth.frame_alive(Seat::Obeya, &new, s.now()));
    assert!(take(&new_code).is_some());
}
