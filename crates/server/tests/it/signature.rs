//! The door's signature as a plant checks it, made here by the crate's page
//! and not by the crate's code, and what the crate says of its keys.

use std::sync::Arc;

use axum::http::HeaderMap;
use hyper_util::client::legacy::connect::HttpConnector;
use ring::{hkdf, hmac};
use tehas_interface_routes::build;
use tehas_interface_server::{
    BadOrigin, BadUrl, DoorKey, Given, Handlers, Plant, Sessions, ShortKey, Site, Unsure,
};
use tokio::io::AsyncWriteExt;

use crate::{ANNEX_KEY, FakePlant, NOW, Seen, bench, door_of, given, json, limits, text};

/// What an annex's plant does with a request, given its annex key and time.
fn checked(annex_key: &str, now: i64, seen: &Seen) -> Result<(), &'static str> {
    let value = seen.header("x-industry-door").ok_or("unsigned")?;
    let (t, sig) = value.split_once(",sig=").ok_or("malformed")?;
    let t = t.strip_prefix("t=").ok_or("malformed")?;
    let said: i64 = t.parse().map_err(|_| "malformed")?;
    if !(0..=60).contains(&(now - said)) {
        return Err("old");
    }
    let login = seen.header("x-industry-person").ok_or("nobody")?;
    let secret = hkdf::Salt::new(hkdf::HKDF_SHA256, b"").extract(annex_key.as_bytes());
    let okm = secret.expand(&[b"door"], hmac::HMAC_SHA256).expect("a key");
    let text = [seen.method.as_str(), seen.target.as_str(), t, login].join("\n");
    let tag: Vec<u8> = (0..sig.len() / 2)
        .map(|i| u8::from_str_radix(&sig[2 * i..2 * i + 2], 16).expect("hex"))
        .collect();
    let key = hmac::Key::from(okm);
    hmac::verify(&key, text.as_bytes(), &tag).map_err(|_| "wrong")
}

/// A plant that answers what its check says.
async fn checking(annex_key: &'static str, now: i64) -> FakePlant {
    FakePlant::does(move |seen, mut stream| async move {
        let answer = match checked(annex_key, now, &seen) {
            Ok(()) => json("200 OK", "", "\"let in\""),
            Err(why) => json("401 Unauthorized", "", &format!("\"{why}\"")),
        };
        let _ = stream.write_all(answer.as_bytes()).await;
    })
    .await
}

#[tokio::test]
async fn a_plant_takes_the_signature_and_refuses_a_wrong_key_and_an_old_time() {
    let cases = [
        (ANNEX_KEY, NOW, 200, "\"let in\""),
        (ANNEX_KEY, NOW + 60, 200, "\"let in\""),
        (ANNEX_KEY, NOW + 61, 401, "\"old\""),
        (
            "another-annexes-key-0123456789abcdef",
            NOW,
            401,
            "\"wrong\"",
        ),
    ];
    for (key, now, status, says) in cases {
        let plant = checking(key, now).await;
        let answer = bench(&plant).get("/annex/obeya/f/f1/a?b=1").await;
        assert_eq!(answer.status(), status, "{says}");
        assert_eq!(text(answer).await, says);
    }
}

/// The value itself, worked out with another program's HMAC, for whoever
/// writes the plant's side.
#[tokio::test]
async fn the_signature_is_this_one() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    bench(&plant).get("/annex/obeya/f/f1/a?b=1").await;
    let wanted = "t=1800000000,\
        sig=f542c0fa6afe45e85f533bfd4a1d39bed507a8cc69e70146fb91819a39aae820";
    assert_eq!(plant.only().header("x-industry-door"), Some(wanted));
}

#[tokio::test]
async fn each_part_of_the_request_is_in_the_signature() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    bench(&plant).get("/annex/obeya/f/f1/a?b=1").await;
    let seen = plant.only();
    assert_eq!(checked(ANNEX_KEY, NOW, &seen), Ok(()));
    let mut other = [seen.clone(), seen.clone(), seen.clone(), seen.clone()];
    other[0].method = "DELETE".to_owned();
    other[1].target = "/f/f1/b?b=1".to_owned();
    other[2].target = "/f/f1/a?b=2".to_owned();
    for (name, value) in &mut other[3].headers {
        if name == "x-industry-person" {
            *value = "root".to_owned();
        }
    }
    for seen in other {
        assert_eq!(checked(ANNEX_KEY, NOW, &seen), Err("wrong"), "{seen:?}");
    }
}

#[test]
fn a_key_is_long_enough_and_never_printed() {
    assert_eq!(DoorKey::derive(&[b'a'; 31]).err(), Some(ShortKey));
    let key = DoorKey::derive(ANNEX_KEY.as_bytes()).expect("a long key");
    assert_eq!(format!("{key:?}"), "DoorKey");
    let plant = Plant::new("http://127.0.0.1:1", key).expect("an origin");
    let printed = format!("{plant:?}");
    assert!(printed.contains("key: DoorKey"), "{printed}");
    let mut given = given(limits());
    given
        .headers
        .insert("x-a", "secret".parse().expect("a value"));
    assert!(!format!("{given:?}").contains("secret"));
}

#[test]
fn an_origin_is_an_origin_alone() {
    let key = DoorKey::derive(ANNEX_KEY.as_bytes()).expect("a long key");
    for good in ["http://192.0.2.1:8080", "https://obeya.example/"] {
        assert!(Plant::new(good, key.clone()).is_ok(), "{good}");
    }
    let bad = [
        "",
        "/",
        "obeya.example",
        "ftp://obeya.example",
        "https://user:pass@obeya.example",
        "https://obeya.example/under",
        "https://obeya.example/?a=1",
        "https://obeya.example#a",
        "https://",
    ];
    for bad in bad {
        let refused = Plant::new(bad, key.clone()).err();
        assert_eq!(refused, Some(BadUrl), "{bad}");
        assert_eq!(site_at(bad), Err(BadOrigin), "{bad}");
    }
    let plant = Plant::new("http://192.0.2.1", key).expect("an origin");
    for bad in ["", "a b", "me@obeya.example", "a/b"] {
        assert!(plant.clone().named(bad).is_err(), "{bad}");
    }
}

fn site_at(origin: &str) -> Result<(), BadOrigin> {
    let site = Site::new(
        crate::People::default(),
        crate::Registered::default(),
        HttpConnector::new(),
        Given {
            origin: origin.to_owned(),
            ..given(limits())
        },
        Handlers::new(),
    );
    site.map(|_| ())
}

/// Else the site would start, and then refuse every change made on it.
#[test]
fn a_sites_origin_is_spelled_as_a_browser_does() {
    let good = [
        "https://industry.example",
        "https://xn--bcher-kva.example:8443",
        "http://localhost:8080",
        "https://industry.example:80",
        "http://127.0.0.1:443",
        "http://[::1]:8080",
    ];
    for good in good {
        assert_eq!(site_at(good), Ok(()), "{good}");
    }
    let bad = [
        "https://industry.example/",
        "https://Industry.example",
        "HTTPS://industry.example",
        "https://industry.example:443",
        "http://industry.example:80",
        "https://industry.example:08443",
        "https://industry.example:",
        "https://industry..example",
        "https://industry%2eexample",
        "https://b\u{fc}cher.example",
        "http://127.1",
        "http://127.0.0.01",
        "http://[0:0::1]",
        "http://[::AB]",
        "http://[::ffff:1.2.3.4]",
        "http://[::1.2.3.4]",
    ];
    for bad in bad {
        assert_eq!(site_at(bad), Err(BadOrigin), "{bad}");
    }
}

/// A login that could end a header, or move the lines of the signed text, is
/// never sent, nor as another.
#[tokio::test]
async fn a_login_that_is_not_plain_is_not_sent() {
    let plant = FakePlant::says(json("200 OK", "", "{}")).await;
    let logins = [
        "",
        "a b",
        "a\tb",
        "\u{e4}",
        "alice\n",
        "alice\r\nx-industry-person: root",
        "1800000000\nroot",
        "alice\0",
    ];
    for login in logins {
        let site = Site::new(
            Named(login),
            bench(&plant).plants,
            HttpConnector::new(),
            given(limits()),
            Handlers::new(),
        );
        let site = Arc::new(site.expect("the site's origin"));
        let table = build(door_of("obeya")).expect("a table");
        site.serve(table).expect("a good table");
        let request = crate::asks("GET", "/annex/obeya/me", "x", "");
        let answer = tower_service::Service::call(&mut site.router(), request).await;
        assert_eq!(answer.expect("an answer").status(), 502, "{login:?}");
    }
    assert!(plant.seen().is_empty());
}

/// Sessions where everyone has this login.
struct Named(&'static str);

impl Sessions for Named {
    type Session = ();

    async fn signed_in(&self, _: &HeaderMap) -> Result<Option<()>, Unsure> {
        Ok(Some(()))
    }

    fn login<'a>(&self, (): &'a ()) -> &'a str {
        self.0
    }

    fn live(&self, (): &()) -> bool {
        true
    }

    async fn reads(&self, (): &(), _: &str) -> Result<bool, Unsure> {
        Ok(true)
    }

    async fn admin(&self, (): &()) -> Result<bool, Unsure> {
        Ok(true)
    }
}
