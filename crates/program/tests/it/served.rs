//! Every script, style and image that a page of the program names, and all that they
//! load, is answered on the site the page stands on, whatever kind of site that is.

use std::collections::{BTreeMap, BTreeSet};

use tehas_interface_pages::routes::{Site, core_routes};

use super::named_files::named;
use super::through_industry::{CHAT, HOST, LANDING, Run, handle, known};
use super::waiting::at;

/// One site of each kind.
const SITES: [&str; 5] = [LANDING, CHAT, HOST, "acme.example", "green-view.example"];

/// The paths of the whole table, with the ways a sign-in fails, on each site: a page
/// for a person is looked at where industry is still finding out what they may read.
#[tokio::test]
async fn a_site_answers_all_that_its_pages_name() {
    let run = Run::with(&["acme"]).await;
    let open = known(&["acme"]).seen("waiting 00000000000000aa");
    run.fake().record("GET", "/v1/known", open);
    run.signs_in("person-1", &handle('a'));
    let landing = run.sign_in(LANDING).await;
    let cookies = BTreeMap::from([
        (CHAT, run.session_on(CHAT, &landing).await),
        (HOST, run.session_on(HOST, &landing).await),
        (LANDING, landing),
    ]);
    let table = Site::ALL.into_iter().flat_map(core_routes);
    let mut paths: BTreeSet<String> = table
        .filter(|route| route.registration.methods.admits("GET"))
        .map(|route| at(route.registration.prefix.as_str()))
        .collect();
    paths.insert("/auth/callback?code=none&state=none".to_owned());
    paths.insert("/none".to_owned());

    let mut missing = BTreeSet::new();
    let mut few = BTreeSet::new();
    let mut looked = BTreeMap::<_, usize>::new();
    for host in SITES {
        let mut seen = BTreeSet::new();
        for cookie in [None, cookies.get(host).map(String::as_str)] {
            for path in &paths {
                // A stream has no end.
                if path.ends_with("/live") || path.contains("/events") {
                    continue;
                }
                let page = run.get(host, path, cookie).await;
                let kind = page.header("content-type").unwrap_or("");
                if !kind.starts_with("text/html") {
                    continue;
                }
                *looked.entry(host).or_default() += 1;
                if page.body.contains("What is missing comes by itself.") {
                    few.insert(host);
                }
                let mut next = named(path, kind, &page.body);
                while let Some(name) = next.pop() {
                    if !seen.insert(name.clone()) {
                        continue;
                    }
                    let file = run.get(host, &name, None).await;
                    let kind = file.header("content-type").unwrap_or("");
                    if file.status != 200 || kind.starts_with("text/html") {
                        missing.insert(format!("{host}{path}: {name} is {}", file.status));
                    }
                    if kind.starts_with("text/") {
                        next.extend(named(&name, kind, &file.body));
                    }
                }
            }
        }
    }
    assert!(missing.is_empty(), "named and not there: {missing:#?}");
    assert_eq!(few, BTreeSet::from([LANDING, CHAT, HOST]), "{looked:?}");
    run.stop().await;
}
