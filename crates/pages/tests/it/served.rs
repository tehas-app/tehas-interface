//! Every script, style and image a page names, and all that they load, is served by
//! the site the page stands on.

use std::collections::BTreeSet;
use std::path::Path;

use tehas_interface_pages::pages::{self, PluginFrame, Shell, TicketHome};
use tehas_interface_pages::routes::{Handler, Site, core_routes};

use super::presses::{bar, frame};
use super::support::named_files::named;

type Page = (&'static str, String);

/// The page that answers a route, by its template, or none for a route that answers
/// something else. A new handler does not compile until it has its place.
fn page(handler: Handler, login: Option<&str>, shell: Option<&Shell>) -> Option<Page> {
    let (name, n) = ("acme-web", 7);
    let view: PluginFrame = frame();
    Some(match handler {
        Handler::Landing => {
            let page = pages::landing_page("t", "", None, login, "", shell);
            ("landing.html", page)
        }
        Handler::ShellSignin => ("signin.html", pages::signin("/auth/signin", shell)),
        Handler::Room => ("room.html", pages::room(shell)),
        Handler::FactoryPage => ("factory.html", pages::factory(name, "", true, shell)),
        Handler::MilestonesPage => ("milestones.html", pages::milestones(name, None, shell)),
        Handler::ReleasesPage => ("milestones.html", pages::releases(name, None, shell)),
        Handler::ShellTicketPage | Handler::ChatTicketPage => {
            ("ticket.html", pages::ticket(name, n, login, shell))
        }
        Handler::HostTicketPage => {
            let page = pages::ticket_at(TicketHome::Host, name, n, login, shell);
            ("ticket.html", page)
        }
        Handler::ViewPage => ("view.html", pages::view_page(&view, "Room", None, shell)),
        Handler::ChatPage => ("chat.html", pages::chat(login, shell)),
        Handler::ChatRedirect
        | Handler::UsageJson
        | Handler::LandingLive
        | Handler::FactoryUsage
        | Handler::FactoryHeld
        | Handler::FactoryLive
        | Handler::PressMilestone
        | Handler::MilestonesJson
        | Handler::ReleasesJson
        | Handler::TicketJson
        | Handler::TicketEvents
        | Handler::TicketAct
        | Handler::PostMessage
        | Handler::MessageAnswer
        | Handler::Factories
        | Handler::Lines
        | Handler::Events
        | Handler::Queue
        | Handler::MoveQueue
        | Handler::Waits
        | Handler::PressWait
        | Handler::Say
        | Handler::Control
        | Handler::Health
        | Handler::AuthSignin
        | Handler::AuthCallback
        | Handler::AuthSignout
        | Handler::AuthPass
        | Handler::AuthFrame
        | Handler::AuthTake
        | Handler::AuthOther => return None,
    })
}

/// What a site answers in the place of any page of its own.
fn instead(shell: Option<&Shell>) -> [Page; 4] {
    [
        ("signin.html", pages::signin("/auth/signin", shell)),
        ("signin-failed.html", pages::signin_failed("No.", "/")),
        ("busy.html", pages::busy("Many ask.")),
        ("checking.html", pages::checking("Not yet.")),
    ]
}

/// Every bar a page may have: none, a plain one, one that frames a view, and each
/// again where something may be missing; for a person and for nobody.
fn bars() -> Vec<(Option<&'static str>, Option<Shell>)> {
    let mut bars = Vec::new();
    for login in [None, Some("person-1")] {
        bars.push((login, None));
        for bar in [Shell::bar(login, Vec::new()), bar(login)] {
            for waiting in [false, true] {
                let bar = bar.clone().seen("one".to_owned(), waiting);
                bars.push((login, Some(bar)));
            }
        }
    }
    bars
}

#[test]
fn a_site_serves_all_that_its_pages_name() {
    let mut templates = BTreeSet::new();
    let mut missing = BTreeSet::new();
    for site in Site::ALL {
        let served = match site {
            Site::Landing | Site::Chat => pages::asset,
            Site::Host => pages::ticket_asset,
        };
        for (login, shell) in bars() {
            let shell = shell.as_ref();
            let routes = core_routes(site).into_iter();
            let own = routes.filter_map(|route| page(route.handler, login, shell));
            for (template, html) in own.chain(instead(shell)) {
                templates.insert(template);
                let mut asked = BTreeSet::new();
                let mut next = named("/a/page", "text/html", &html);
                assert!(!next.is_empty(), "{template} names nothing");
                while let Some(path) = next.pop() {
                    if !asked.insert(path.clone()) {
                        continue;
                    }
                    match served(&path) {
                        Some((kind, bytes)) if kind.starts_with("text/") => {
                            let text = std::str::from_utf8(bytes).expect("a text");
                            next.extend(named(&path, kind, text));
                        }
                        Some(_) => {}
                        None => drop(missing.insert(format!("{site:?} {template}: {path}"))),
                    }
                }
            }
        }
    }
    assert!(missing.is_empty(), "named and not served: {missing:#?}");
    // Every template that is a page of its own was looked at.
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let files = std::fs::read_dir(assets).expect("the templates");
    let files = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    let own = files.filter(|name| {
        let part = name.contains(".test.") || name.starts_with("shell-");
        name.ends_with(".html") && !part
    });
    let own: BTreeSet<String> = own.collect();
    let seen: BTreeSet<String> = templates.into_iter().map(str::to_owned).collect();
    assert_eq!(seen, own);
}

/// The reader finds each way in which a page loads a file.
#[test]
fn what_a_text_names_is_found() {
    let page = "<a href=\"/no\"><link rel=\"stylesheet\" href=\"/a.css\"><img src=\"b.svg\" alt=\"\">\
        <script type=\"module\" src=\"/c.js\"></script><tehas-plugin-view src=\"http://no.example/\">";
    let of_page = ["/c.js", "/a.css", "/x/b.svg"];
    let script = "// import \"./no.js\";\nimport { a,\n  b } from \"./a.js\";\nimport \"../../b.js\";\n\
        const load = () => import(\"./c.js\"); /** @type {import(\"./no.js\").T} */\n";
    let of_script = ["/x/c.js", "/x/a.js", "/b.js"];
    let first = "import \"/a.js\";\n";
    let style = "@font-face { src: url(\"/fonts/a.woff2\") } a { b: url(data:c) }";
    for (kind, text, want) in [
        ("text/html; charset=utf-8", page, &of_page[..]),
        ("text/javascript; charset=utf-8", script, &of_script),
        ("text/javascript", first, &["/a.js"]),
        ("text/css", style, &["/fonts/a.woff2"]),
        ("image/svg+xml", "import \"/no.js\";", &[]),
    ] {
        assert_eq!(named("/x/y", kind, text), want, "{kind}");
    }
}
