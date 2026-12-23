//! A press names the person its page was drawn for
//! (tehas-app/tehas-interface#149): each page says the login once, and no
//! script sends anything but a read past the one place that adds it.

use std::path::Path;

use tehas_interface_pages::pages::{self, MenuEntry, PluginFrame, Shell, TicketHome};

fn frame() -> PluginFrame {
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
fn bar(login: Option<&str>) -> Shell {
    let framed = MenuEntry {
        label: "Room".to_owned(),
        href: String::new(),
        current: false,
        view: Some(frame()),
    };
    Shell::bar(login, vec![framed])
}

/// Every page a signed-in person can be drawn, as industry and the program
/// draw them, and the two that name the person without a bar.
fn every_page(login: Option<&str>) -> Vec<(&'static str, String)> {
    let bar = bar(login);
    let shell = Some(&bar);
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
        (
            "landing",
            pages::landing_page("t", "", None, login, "", shell),
        ),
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

/// What can send a request, in a script or a template of the pages.
const SENDS: [&str; 10] = [
    "fetch",
    "kit/press.js",
    "XMLHttpRequest",
    "sendBeacon",
    "WebSocket",
    "<form",
    "formaction",
    "requestSubmit",
    ".submit(",
    "method:",
];

/// Every line of the pages' own files that could send a request, by its file.
/// A new one is read here first: anything but a read belongs in `press` or
/// `send` of `page-press.wire.js`, or it goes out without its person.
#[test]
fn no_script_posts_past_the_place_that_names_the_person() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let read = name.ends_with(".js") || name.ends_with(".html");
        if !read || name.contains(".test.") || name == "page-press.wire.js" {
            continue;
        }
        for line in std::fs::read_to_string(&path).unwrap().lines() {
            let line = line.trim();
            let comment = ["//", "*", "/*"].iter().any(|c| line.starts_with(c));
            if !comment && SENDS.iter().any(|s| line.contains(s)) {
                found.push(format!("{name}: {line}"));
            }
        }
    }
    // The templates write the sign-out's form in a longer line.
    let signout = r#"<form class="signout" method="post" action="/auth/signout">"#;
    for line in &mut found {
        if line.matches("<form").count() == 1 && line.contains(signout) {
            *line = format!("{}: the sign-out", line.split(':').next().unwrap());
        }
    }
    found.sort();
    let want = [
        // Reads, and the browser's own fetch handed to them.
        "chat.js: fetch: window.fetch.bind(window),",
        "industry-chat.wire.js: const r = await env.fetch(\"/api/factories\", { headers: { \"X-Viewer\": me } });",
        "industry-chat.wire.js: const r = await env.fetch(api(current, \"waits\"), { headers: { \"X-Viewer\": me } });",
        "landing.js: const response = await fetch(answerAt, {",
        "milestones.js: const r = await fetch(read);",
        // The sign-out's forms: under /auth/, where nobody is compared.
        "industry-chat-bar.render.js: the sign-out",
        "landing.html: the sign-out",
        "ticket.html: the sign-out",
        // The box of the chat, whose submit calls `post`.
        "industry-chat-talk.render.js: <form class=\"compose\" ref=${(el) => (compose = el)} onSubmit=${onSubmit}>",
        "industry-chat-talk.render.js: compose.requestSubmit();",
        // The milestones' press, through `send`.
        "milestones.js: method: \"POST\",",
        // The relay: its `fetch` is `send`, which `install` hands it.
        "shell-relay.wire.js: const res = await fetch(base + path, {",
        "shell-relay.wire.js: export function relayOf(annex, fetch, say = () => {}) {",
        "shell-relay.wire.js: install(document, { fetch: send, say: sayOnPage });",
        "shell-relay.wire.js: if (typeof annex === \"string\" && ANNEX.test(annex)) el.relay = relayOf(annex, with_.fetch, with_.say);",
        "shell-relay.wire.js: method: \"GET\",",
        "shell-relay.wire.js: method: method === \"GET\" ? \"GET\" : \"POST\",",
        "shell-relay.wire.js: res = await fetch(base + path, {",
    ];
    let mut want: Vec<String> = want.map(str::to_owned).to_vec();
    want.sort();
    assert_eq!(found, want);
}
