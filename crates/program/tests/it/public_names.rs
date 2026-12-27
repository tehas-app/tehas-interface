//! `api/public-names.txt`, the public names the program answers itself, held to
//! the program both ways: each route of the file is asked of the running
//! program, with every method, and each route the program has is in the file or
//! has its place outside it here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use tehas_interface_fake_industry::people;
use tehas_interface_pages::routes::{Handler, Site, core_routes};

use super::through_industry::{LANDING, Run};
use super::views::{PLUGIN, Seated, TestDir, copy_in_manifest};
use super::{relay, sessions, view_page};

const FILE: &str = include_str!("../../../../api/public-names.txt");
const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
const RELAY: &str = "/relay/<annex>/<path>";

/// The file's names of `kind`, each once and in order.
fn names(kind: &str) -> BTreeSet<&'static str> {
    let lines: Vec<&str> = FILE.lines().filter(|l| !l.starts_with('#')).collect();
    assert!(lines.is_sorted_by(|a, b| a < b), "{lines:?}");
    let known = |l: &&str| l.starts_with("header ") || l.starts_with("route ");
    assert!(lines.iter().all(known), "{lines:?}");
    let of = |l: &&'static str| l.strip_prefix(kind)?.strip_prefix(' ');
    lines.iter().filter_map(of).collect()
}

/// The file's routes: each path with its methods.
fn routes() -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let mut routes = BTreeMap::<_, BTreeSet<_>>::new();
    for name in names("route") {
        let (method, path) = name.split_once(' ').expect(name);
        routes.entry(path).or_default().insert(method);
    }
    routes
}

/// Where a route of the pages' table belongs.
#[derive(PartialEq)]
enum Place {
    /// In the file.
    Public,
    /// The senders' own, which industry answers and names.
    Senders,
    /// Asked by the program's own pages alone.
    Pages,
}

/// The place of each handler's routes. A new handler does not compile until it
/// has one.
fn place(handler: Handler) -> Place {
    match handler {
        Handler::Health | Handler::AuthFrame | Handler::ViewPage => Place::Public,
        Handler::PostMessage | Handler::MessageAnswer => Place::Senders,
        Handler::Landing
        | Handler::ShellSignin
        | Handler::Room
        | Handler::ChatRedirect
        | Handler::UsageJson
        | Handler::LandingLive
        | Handler::FactoryPage
        | Handler::FactoryUsage
        | Handler::FactoryHeld
        | Handler::FactoryLive
        | Handler::MilestonesPage
        | Handler::MilestonesJson
        | Handler::PressMilestone
        | Handler::ReleasesPage
        | Handler::ReleasesJson
        | Handler::ShellTicketPage
        | Handler::ChatTicketPage
        | Handler::HostTicketPage
        | Handler::TicketJson
        | Handler::TicketEvents
        | Handler::TicketAct
        | Handler::ChatPage
        | Handler::Factories
        | Handler::Lines
        | Handler::Events
        | Handler::Queue
        | Handler::MoveQueue
        | Handler::Waits
        | Handler::PressWait
        | Handler::Say
        | Handler::Control
        | Handler::AuthSignin
        | Handler::AuthCallback
        | Handler::AuthSignout
        | Handler::AuthPass
        | Handler::AuthTake
        | Handler::AuthOther => Place::Pages,
    }
}

/// The file has the public routes of the pages' table and the relay's, which is
/// in no table, and no other.
#[test]
fn the_file_has_every_public_route_of_the_program() {
    let mut ours = BTreeSet::from([format!("GET {RELAY}"), format!("POST {RELAY}")]);
    for site in Site::ALL {
        for route in core_routes(site) {
            if place(route.handler) != Place::Public {
                continue;
            }
            let is = &route.registration;
            let path = is.prefix.as_str().replace('{', "<").replace('}', ">");
            let methods = METHODS.iter().filter(|m| is.methods.admits(m));
            ours.extend(methods.map(|m| format!("{m} {path}")));
        }
    }
    let file: BTreeSet<String> = names("route").into_iter().map(str::to_owned).collect();
    assert_eq!(ours, file, "the program's, then the file's");
}

/// Every path the sources of the program and of the sign-in write out, each with
/// its source: what it looks for before or beside the pages' table, what it
/// mounts, what it links and what it opens.
/// However a source uses one, a new one has its place here, and in the file if
/// the program answers it for the public. A path put together of pieces is not
/// seen whole, only its first piece.
#[test]
fn a_path_the_program_writes_has_its_place() {
    let known = [
        // In the file.
        ("auth/sign_in.rs", "/auth/frame"),
        ("serve.rs", "/auth/frame"),
        ("serve.rs", "/health"),
        ("relay.rs", "/relay/"),
        ("view_page.rs", "/v/{part}/{view}"),
        // The rest of the sign-in's, for the pages.
        ("auth/auth.rs", "/auth/take"),
        ("auth/sign_in.rs", "/auth"),
        ("auth/sign_in.rs", "/auth/"),
        ("auth/sign_in.rs", "/auth/callback"),
        ("auth/sign_in.rs", "/auth/pass"),
        ("auth/sign_in.rs", "/auth/signin"),
        ("auth/sign_in.rs", "/auth/signout"),
        ("auth/sign_in.rs", "/auth/take"),
        ("auth/sign_in.rs", "/auth/{*rest}"),
        ("named.rs", "/auth/"),
        ("serve.rs", "/auth"),
        ("serve.rs", "/auth/"),
        ("serve.rs", "/auth/signin"),
        ("web/front.rs", "/auth/signin"),
        // The same as links, each with what it takes along.
        (
            "auth/sign_in.rs",
            "/auth/frame?origin={}&challenge={challenge}",
        ),
        ("auth/sign_in.rs", "/auth/pass?state={}"),
        ("auth/sign_in.rs", "/auth/signin?back=%2F"),
        ("auth/sign_in.rs", "/auth/signin?back={}"),
        // Where a sign-in may lead back to.
        ("auth/auth.rs", "/"),
        ("auth/auth.rs", "//"),
        ("auth/auth.rs", "/api/"),
        ("auth/auth.rs", "/auth"),
        ("auth/auth.rs", "/live"),
        ("auth/sign_in.rs", "/"),
        // Handed to industry, which names what is there.
        ("serve.rs", "/host/"),
        // Pages of the table, as the program links, marks or sends to them, and
        // what a 404 looks like.
        ("sessions.rs", "/"),
        ("sessions.rs", "/chat"),
        ("sessions.rs", "/chat/"),
        ("sessions.rs", "/room"),
        ("sessions.rs", "/signin"),
        ("serve.rs", "/v/"),
        ("web.rs", "/api/"),
        ("web/chat.rs", "/"),
        ("web/chat.rs", "/chat"),
        ("web/front.rs", "/chat"),
        ("web/menu.rs", "/"),
        ("web/menu.rs", "/auth"),
        ("web/menu.rs", "/chat"),
        ("web/menu.rs", "/chat/"),
        ("web/menu.rs", "/factory/{f}"),
        ("web/menu.rs", "/factory/{f}/releases"),
        ("web/menu.rs", "/room"),
        ("web/menu.rs", "/signin"),
        // Places in Obeya's room, in the fragment of the address of its frame.
        ("view_page.rs", "/"),
        ("view_page.rs", "/?view=milestones"),
        ("view_page.rs", "/t/{n}?view=ticket"),
        // How no path of a view may start.
        ("views.rs", "//"),
        // On the host's disk.
        ("lib.rs", "/run/industry/ui.sock"),
        ("listen.rs", "/proc/self/limits"),
        ("views.rs", "/var/lib/industry-annex-views"),
    ];
    let mut found = BTreeSet::new();
    for (of, folder) in [("", "src"), ("auth/", "../auth/src")] {
        for (name, code) in sources(folder) {
            let paths = written(&code, "/").into_iter();
            found.extend(paths.map(|path| (format!("{of}{name}"), path)));
        }
    }
    assert_eq!(found, placed(&known), "written, then placed here");
}

/// The headers of the family's own that the program's sources name, in whatever
/// case, each with its source: those of the program, of the sign-in, of its calls
/// to industry and of the server's crate. A new one has its place here, and in the file if it is
/// public.
#[test]
fn a_header_the_program_names_has_its_place() {
    // In the file.
    let public = [
        ("inside/relay.rs", "x-industry-framed"),
        ("inside/relay.rs", "x-industry-relay"),
        ("relay.rs", "x-industry-method"),
    ];
    let known = [
        // Between the program and industry alone.
        ("inside/client.rs", "x-industry-person"),
        ("inside/client.rs", "x-industry-read-failed"),
        ("inside/client.rs", "x-industry-seen"),
        ("inside/client.rs", "x-industry-viewer"),
        ("inside/public.rs", "x-industry-person"),
        ("inside/public.rs", "x-industry-viewer"),
        ("inside/relay.rs", "x-industry-annex-status"),
        // What the people's proxy says to the program.
        ("inside/public.rs", "x-industry-caller"),
        ("inside/public.rs", "x-industry-caller-word"),
        // Between the program and its own pages.
        ("inside/relay.rs", "x-industry-factory"),
        ("inside/public.rs", "x-industry-account"),
        ("inside/public.rs", "x-industry-login"),
        ("inside/public.rs", "x-industry-other-person"),
        ("inside/public.rs", "x-industry-press"),
        // What a door says to a plant behind it.
        ("server/headers.rs", "x-industry-annex"),
        ("server/headers.rs", "x-industry-apis"),
        ("server/headers.rs", "x-industry-door"),
        ("server/headers.rs", "x-industry-person"),
    ];
    let mut found = BTreeSet::new();
    let folders = [
        ("", "src"),
        ("auth/", "../auth/src"),
        ("inside/", "../inside/src"),
        ("server/", "../server/src"),
    ];
    for (of, folder) in folders {
        for (name, code) in sources(folder) {
            let headers = written(&code.to_ascii_lowercase(), "x-industry-").into_iter();
            found.extend(headers.map(|header| (format!("{of}{name}"), header)));
        }
    }
    let all: Vec<_> = public.iter().chain(&known).copied().collect();
    assert_eq!(found, placed(&all), "named, then placed here");
    let public: BTreeSet<&str> = public.iter().map(|(_, header)| *header).collect();
    assert_eq!(public, names("header"), "the program's, then the file's");
}

fn placed(known: &[(&str, &str)]) -> BTreeSet<(String, String)> {
    let known = known.iter();
    known
        .map(|(of, name)| ((*of).to_owned(), (*name).to_owned()))
        .collect()
}

/// The sources under `folder` of this crate, without their tests and comments,
/// each with its name there.
fn sources(folder: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
    let (mut sources, mut folders) = (Vec::new(), vec![root.clone()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("the sources") {
            let path = entry.expect("a source").path();
            if path.is_dir() {
                folders.push(path);
            } else if !path.ends_with("tests.rs") {
                let name = path.strip_prefix(&root).expect("under it");
                let text = std::fs::read_to_string(&path).expect("a source");
                let text = text.split("#[cfg(test)]\nmod ").next().expect("a source");
                let lines = text.lines().map(str::trim);
                let code: Vec<&str> = lines.filter(|l| !l.starts_with("//")).collect();
                sources.push((name.display().to_string(), code.join(" ")));
            }
        }
    }
    sources
}

/// The literals of `code` that begin with `start`.
fn written(code: &str, start: &str) -> Vec<String> {
    let begun = code.split('"').skip(1);
    let whole = begun.filter(|part| part.starts_with(start));
    whole.map(str::to_owned).collect()
}

/// Holds the methods `path` was answered for to those of the file. A `HEAD` goes
/// with its `GET`, and need not be there.
fn hold(path: &str, answered: &BTreeSet<&str>) {
    let mut named = routes().remove(path).expect(path);
    if named.contains("GET") && answered.contains("HEAD") {
        named.insert("HEAD");
    }
    assert_eq!(*answered, named, "{path}: answered, then named");
}

/// Each path of the file is asked of the running program with every method, and
/// is what the file says: the program's own answer to the methods it names, and
/// none to the others.
#[tokio::test]
async fn the_program_answers_what_the_file_names_and_no_other_method() {
    let (run, cookie) = relay::started().await;
    let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
    let frame = format!("/auth/frame?origin=http%3A%2F%2Fobeya.example&challenge={challenge}");
    let mut asked = BTreeSet::new();
    for path in routes().into_keys() {
        let mut answered = BTreeSet::new();
        for method in METHODS {
            let own = match path {
                "/health" => {
                    let got = sessions::ask(run.port, LANDING, method, path, &[]).await;
                    got.status == 200 && (method == "HEAD" || got.body == "ok")
                }
                "/auth/frame" => {
                    let with = [("cookie", cookie.as_str())];
                    let got = sessions::ask(run.port, LANDING, method, &frame, &with).await;
                    got.status == 200 && got.body.contains(people::FRAME_CODE)
                }
                RELAY => relayed(&run, &cookie, method).await,
                "/v/<part>/<view>" => continue,
                other => panic!("{other} is asked of no program here"),
            };
            if own {
                answered.insert(method);
            }
        }
        asked.insert(path);
        if path != "/v/<part>/<view>" {
            hold(path, &answered);
        }
    }
    assert_eq!(asked.len(), 4, "{asked:?}");
    run.stop().await;
}

/// Whether the relay hands a call of `method` to the annex and answers with the
/// annex's own.
async fn relayed(run: &Run, cookie: &str, method: &str) -> bool {
    let mut with = relay::own(cookie);
    if method == "POST" {
        with.extend([("x-industry-method", "POST"), ("content-length", "0")]);
    }
    let got = sessions::ask(run.port, LANDING, method, "/relay/green/x", &with).await;
    got.status == 200 && got.body == "{\"of\":\"green\"}"
}

/// The page of a view needs the annex's copy, so it has a program of its own.
#[tokio::test]
async fn the_page_of_a_view_is_answered_as_the_file_names_it() {
    let d = TestDir::new("public-names");
    copy_in_manifest(d.path(), view_page::PAGE_VIEW);
    let seated = Seated::start(d.path()).await;
    let cookie = seated.sign_in("good").await;
    let with = [("cookie", cookie.as_str())];
    let mut answered = BTreeSet::new();
    for method in METHODS {
        let got = seated.ask(LANDING, method, "/v/green/main", &with).await;
        if got.status == 200 && got.text().contains(PLUGIN) {
            answered.insert(method);
        }
    }
    hold("/v/<part>/<view>", &answered);
    seated.stop().await;
}
