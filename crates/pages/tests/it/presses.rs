//! A press names the person its page was drawn for
//! (tehas-app/tehas-interface#149): each page says the login once, and no
//! script sends anything but a read past the one place that adds it.

use std::path::Path;

use tehas_interface_pages::pages::{self, MenuEntry, PluginFrame, Shell, TicketHome};

pub(super) fn frame() -> PluginFrame {
    PluginFrame {
        name: "room".to_owned(),
        origin: "http://green-view.example".to_owned(),
        version: "1.0.0".to_owned(),
        src: "http://green-view.example/_v/1.0.0/plugin/room/room.html".to_owned(),
        annex: "green".to_owned(),
        view: "room".to_owned(),
    }
}

/// A bar for `login` that frames a view of an annex.
pub(super) fn bar(login: Option<&str>) -> Shell {
    let framed = MenuEntry {
        label: "Room".to_owned(),
        href: String::new(),
        current: false,
        annex: None,
        view: Some(frame()),
    };
    Shell::bar(login, vec![framed])
}

/// The landing page of an industry that has nothing yet, for `login`.
pub(super) fn landing(login: Option<&str>, shell: Option<&Shell>) -> String {
    let landing = pages::Landing {
        now: 1_793_280_030,
        domain: None,
        usage: String::new(),
        activity: String::new(),
        login: login.map(str::to_owned),
        line: None,
        annexes: Vec::new(),
        shell: shell.cloned(),
    };
    pages::landing(None, &interface_model::Known::default(), &[], &landing)
}

/// Every page a signed-in person can be drawn, as industry and the program
/// draw them, and the two that name the person without a bar.
fn every_page(login: Option<&str>) -> Vec<(&'static str, String)> {
    every_page_under(login, &bar(login))
}

fn every_page_under(login: Option<&str>, bar: &Shell) -> Vec<(&'static str, String)> {
    let shell = Some(bar);
    let name = "acme-web";
    let host = TicketHome::Host;
    vec![
        ("chat", pages::chat(login, shell)),
        ("chat, no bar", pages::chat(login, None)),
        ("ticket", pages::ticket(name, 7, login, shell)),
        ("ticket, no bar", pages::ticket(name, 7, login, None)),
        ("host ticket", pages::ticket_at(host, name, 7, login, shell)),
        ("milestones", pages::milestones(name, None, shell)),
        ("factory", pages::factory(name, "", true, shell)),
        ("room", pages::room(shell)),
        ("view", pages::view_page(&frame(), "Room", None, shell)),
        ("landing", landing(login, shell)),
    ]
}

#[test]
fn every_page_names_its_person_once_and_never_on_a_framed_view() {
    for (page, html) in every_page(Some("person-1")) {
        assert_eq!(html.matches("data-login=").count(), 1, "{page}: {html}");
        assert!(html.contains(" data-login=\"person-1\""), "{page}: {html}");
        for element in html.split("<tehas-plugin-view").skip(1) {
            let element = element.split("</tehas-plugin-view>").next().unwrap();
            assert!(!element.contains("person-1"), "{page}: {element}");
        }
    }
    for (page, html) in every_page(None) {
        let named = html.replace("data-login=\"\"", "");
        assert!(!named.contains("data-login"), "{page}: {html}");
    }
}

/// The number of the person's account is on the bar of every page, once and as text,
/// and on no framed view. A page that has none is as it is without.
#[test]
fn the_account_is_on_every_bar_and_never_on_a_framed_view() {
    let odd = "\"><script>'&";
    let written = " data-account=\"&quot;&gt;&lt;script&gt;&#39;&amp;\"";
    let shell = bar(Some("person-1"));
    let with = every_page_under(Some("person-1"), &shell.clone().of_account(Some(odd)));
    let without = every_page_under(Some("person-1"), &shell);
    for ((page, with), (_, without)) in with.iter().zip(&without) {
        let bars = usize::from(!page.ends_with("no bar"));
        assert_eq!(with.matches(written).count(), bars, "{page}: {with}");
        assert_eq!(&with.replacen(written, "", 1), without, "{page}");
        assert!(!without.contains("data-account"), "{page}: {without}");
    }
}

/// Every page for a person, and one that a dashboard frames, has the script once
/// by which it is loaded anew when the browser held it.
#[test]
fn every_page_of_a_person_is_loaded_anew_once_it_was_held() {
    let mut pages = every_page(Some("person-1"));
    pages.push(("releases", pages::releases("acme", None, None)));
    for (page, html) in pages {
        let held = html.matches("src=\"/page-held.").count();
        assert_eq!(held, 1, "{page}: {html}");
    }
}

/// The page has its own line, outside the frame, for why a framed view's press
/// was refused: one wherever the relay is loaded, and none elsewhere.
#[test]
fn a_page_that_frames_a_view_has_one_line_for_a_refused_press() {
    let line = "<p class=\"shell-said\" role=\"alert\" hidden></p>";
    let plain = Shell::bar(Some("person-1"), Vec::new());
    let mut pages = every_page(Some("person-1"));
    for shell in [Some(&plain), None] {
        pages.push((
            "plain view",
            pages::view_page(&frame(), "Room", None, shell),
        ));
        pages.push(("plain room", pages::room(shell)));
    }
    for (page, html) in pages {
        let relays = html.matches("src=\"/shell-relay.wire.").count();
        assert_eq!(html.matches(line).count(), relays, "{page}: {html}");
        assert!(relays <= 1, "{page}: {html}");
    }
}

#[test]
fn the_login_in_the_page_is_escaped() {
    for (page, html) in every_page(Some("\"><script>'&")) {
        let escaped = " data-login=\"&quot;&gt;&lt;script&gt;&#39;&amp;\"";
        assert_eq!(html.matches(escaped).count(), 1, "{page}: {html}");
        assert!(!html.contains("\"><script>'"), "{page}: {html}");
    }
}

/// What can send a request, in a script, a template or the markup that the
/// Rust of this crate writes.
const SENDS: [&str; 18] = [
    "fetch",
    "kit/press.js",
    "XMLHttpRequest",
    "sendBeacon",
    "WebSocket",
    "EventSource",
    "import(",
    "new Image",
    "\"img\"",
    ".src =",
    "srcset",
    "<form",
    "\"form\"",
    "'form'",
    "`form`",
    "formaction",
    "requestSubmit",
    ".submit(",
];

/// The forms that are known, each a piece of its longer line: the sign-out's,
/// under `/auth/`, where nobody is compared, and the ticket's reason and its
/// reply, whose submits call `press`.
const FORMS: [(&str, &str); 3] = [
    (
        "the sign-out",
        r#"<form class="signout" method="post" action="/auth/signout">"#,
    ),
    (
        "the reason's form",
        r#"<form class=\"tk-reason\" data-form=\"hold\" hidden>"#,
    ),
    (
        "the reply's form",
        r#"<form data-form=\"reply\" data-question=\"{question}\" hidden>"#,
    ),
];

/// Whether `line` could send a request, or names the method of one: `method`
/// as a word of its own, so with a colon, in quotes or in short.
fn sends(line: &str) -> bool {
    let inside = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let method = line.match_indices("method").any(|(at, word)| {
        !line[..at].ends_with(inside) && !line[at + word.len()..].starts_with(inside)
    });
    // The type of another module, in a comment that a line of code has.
    let line = line.replace("{import(", "");
    method || SENDS.iter().any(|s| line.contains(s))
}

/// Every line of the pages' own files that could send a request, by its file.
/// A new one is seen here first: anything but a read belongs in `press` or
/// `send` of `page-press.wire.js`, or it goes out without its person.
///
/// It reads the text and runs nothing. So it does not see a word put together
/// from pieces, a sender under another name (`window["fe" + "tch"]`), or what
/// is added to a call whose line stands here already without naming a method.
#[test]
fn no_script_posts_past_the_place_that_names_the_person() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for entry in ["assets", "src"]
        .iter()
        .flat_map(|dir| std::fs::read_dir(root.join(dir)).unwrap())
    {
        let path = entry.unwrap().path();
        assert!(path.is_file(), "a folder is not read: {}", path.display());
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let read = [".js", ".html", ".rs"].iter().any(|e| name.ends_with(e));
        // assets.rs is generated, and holds the names of the scripts only.
        let own = ["page-press.wire.js", "assets.rs"].contains(&name.as_str());
        if !read || name.contains(".test.") || own {
            continue;
        }
        for line in std::fs::read_to_string(&path).unwrap().lines() {
            let mut line = line.trim().to_owned();
            if ["//", "*", "/*"].iter().any(|c| line.starts_with(c)) {
                continue;
            }
            for (what, form) in FORMS {
                if line.contains(form) {
                    found.push(format!("{name}: {what}"));
                    line = line.replacen(form, "", 1);
                }
            }
            if sends(&line) {
                found.push(format!("{name}: {line}"));
            }
        }
    }
    found.sort();
    let want = [
        // The browser's own fetch, which the chat hands to `ask`. Every read goes by it.
        "chat.js: fetch: window.fetch.bind(window),",
        "industry-chat.wire.js: const by = (env) => ({ fetch: env.fetch, load: () => env.location.reload() });",
        // The sign-out's forms: under /auth/, where nobody is compared.
        "industry-chat-bar.render.js: the sign-out",
        "landing.html: the sign-out",
        "ticket.html: the sign-out",
        "ticket_parts.rs: the reason's form",
        "ticket_parts.rs: the reply's form",
        // The box of the chat, whose submit calls `post`.
        "industry-chat-talk.render.js: <form class=\"compose\" ref=${(el) => (compose = el)} onSubmit=${onSubmit}>",
        "industry-chat-talk.render.js: compose.requestSubmit();",
        // The milestones' press, through `send`.
        "milestones.js: method: \"POST\",",
        // The logo, the same for everybody.
        "chat.js: el(\"img\", { src: \"/favicon.svg\", alt: \"\", width: 26, height: 26 }),",
        "chat.js: el(\"img\", { class: \"wordmark\", src: \"/tehas-logotype.svg\", alt: \"tehas\", width: 92, height: 26 }),",
        // The code of an island: a file of the program's own, the same for everybody.
        "industry-chat-bar.js: load: () => import(\"./industry-chat-bar.render.js\"),",
        "industry-chat-queue.js: load: () => import(\"./industry-chat-queue.render.js\"),",
        "industry-chat-talk.js: load: () => import(\"./industry-chat-talk.render.js\"),",
        // The relay: its `fetch` is `send`, and `install` hands it.
        "shell-relay.wire.js: install(document, { fetch: send, say: sayOnPage, stale: staleOnPage });",
        "shell-relay.wire.js: const res = await fetch(base + path, {",
        "shell-relay.wire.js: export function relayOf(annex, fetch, say = () => {}, factory = null, stale = () => {}) {",
        "shell-relay.wire.js: if (typeof annex === \"string\" && ANNEX.test(annex)) el.relay = relayOf(annex, with_.fetch, with_.say, el.getAttribute(\"part\"), with_.stale);",
        "shell-relay.wire.js: method: \"GET\",",
        // The view's own method, which the relay checks and hands on.
        "shell-relay.wire.js: export const METHOD_HEADER = \"x-industry-method\";",
        // A plugin's picture: the page gives the address of the view's own file,
        // or none, and the list names the element.
        "plugin-html-list.pure.js: \"name\": \"img\",",
        "plugin-html.render.js: const name = e.localName === \"img\" ? e.getAttribute(\"src\") : null;",
        "plugin-html.render.js: for (const e of nodes.flatMap((n) => (n instanceof Element ? [n, ...n.querySelectorAll(\"img\")] : []))) this.#file(e);",
        "shell-relay.wire.js: const method = call?.method;",
        "shell-relay.wire.js: if (path === null || typeof method !== \"string\" || !METHODS.includes(method) || headers === null) return refused;",
        "shell-relay.wire.js: if (method === \"GET\") return refused;",
        "shell-relay.wire.js: if (method !== \"GET\") headers[METHOD_HEADER] = method;",
        "shell-relay.wire.js: if (method !== \"GET\") say(await sentence(word, res), mayBeDone(word, res));",
        "shell-relay.wire.js: if (method !== \"GET\") say(NOT_KNOWN, true);",
        "shell-relay.wire.js: method: method === \"GET\" ? \"GET\" : \"POST\",",
        "shell-relay.wire.js: res = await fetch(base + path, {",
    ];
    let mut want: Vec<String> = want.map(str::to_owned).to_vec();
    want.sort();
    assert_eq!(found, want);
}

/// What a form or a button needs to send anything of its own, without a script.
const ADDRESSES: [&str; 3] = [" action=", " formaction=", " method="];

/// No page has a form with an address but the sign-out. Every other press goes out by a
/// script alone, which names the person.
#[test]
fn no_form_has_an_address_but_the_sign_out() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (mut signs_out, mut wrong) = (0, Vec::new());
    let mut hold = |at: &str, text: &str| {
        for tag in ["<form", "<button", "<input"] {
            for one in text.split(tag).skip(1) {
                let one = one
                    .split('>')
                    .next()
                    .unwrap_or("")
                    .replace(['\\', '\n'], " ");
                if !ADDRESSES.iter().any(|a| one.contains(a)) {
                    continue;
                }
                if one == r#" class="signout" method="post" action="/auth/signout""# {
                    signs_out += 1;
                } else {
                    wrong.push(format!("{at}: {tag}{one}"));
                }
            }
        }
    };
    for (page, html) in every_page(Some("person-1")) {
        hold(page, &html);
    }
    for dir in ["assets", "src"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            if name.contains(".test.") || ![".js", ".html", ".rs"].iter().any(|e| name.ends_with(e))
            {
                continue;
            }
            hold(&name, &std::fs::read_to_string(&path).unwrap());
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(signs_out >= 3, "{signs_out}");
}
