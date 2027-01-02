//! What the pages' scripts say and do not say, read as text: the tests of the
//! workshop's `tests/it/ticket_page.rs`, `web.rs` and `pages.rs` that ask a
//! script and need no server. What those tests ask of the routes, and the
//! queue's words in the chat's queue model, stay in industry.

use tehas_interface_pages::assets::{FILES, TICKET_JS};
use tehas_interface_pages::pages;

/// The factory most tests run.
const MANAGED: &str = "acme-web";

/// Where the kit is, in the repository and on each site.
const KIT_PATH: &str = "/vendor/tehas/host/fun/kit/";

#[test]
fn the_script_names_no_label() {
    let js = include_str!("../../assets/ticket.js");
    assert!(!js.contains("tehas:") && !js.contains("needs-human"));
}

#[test]
fn the_page_names_its_home_on_the_host_site() {
    // The host site's page has its files and sign-out at the root, and its
    // API without the factory in the path.
    let bar = pages::Shell::bar(Some("jules"), Vec::new());
    let page = pages::ticket_at(
        pages::TicketHome::Host,
        MANAGED,
        398,
        Some("jules"),
        Some(&bar),
    );
    for want in [
        "data-api=\"/api/ticket/398\"",
        &format!("src=\"{TICKET_JS}\""),
        "href=\"/vendor/tehas/host/fun/kit/stream.js\"",
        "action=\"/auth/signout\"",
    ] {
        assert!(page.contains(want), "{want}: {page}");
    }
    assert!(!routes(&page).contains("/host"), "{page}");

    // One script for both: it takes its API from the page. Links to other
    // tickets are relative, so they need no base.
    let js = include_str!("../../assets/industry-ticket.render.js");
    assert!(js.contains("root.dataset.api") && !js.contains("dataset.tickets"));
}

#[test]
fn the_page_reads_its_ticket_from_one_stream_alone() {
    // No `GET` of the view and no EventSource: the first parts of one
    // stream draw the page, followed with the kit's stream over `fetch`,
    // and its presses are the kit's.
    // The page's behaviour is in its render module; how it asks is in its
    // wire module.
    let js = concat!(
        include_str!("../../assets/industry-ticket.render.js"),
        include_str!("../../assets/industry-ticket.wire.js"),
        include_str!("../../assets/ticket.js"),
    );
    assert!(!js.contains(".EventSource"), "a second way to follow");
    assert!(!js.contains("\"GET\""), "a GET of the view");
    assert!(!js.contains("getReader("), "a stream reader of its own");
    assert!(!js.contains("fetch("), "a request of its own");
    assert_eq!(js.matches("base + \"/events\"").count(), 1);
    assert!(js.contains("followStream(base + \"/events\", { on: onEvent, heard })"));
    // It imports the pages' one way to follow a stream, the kit's press and the
    // shared helpers, and its page preloads them; the page keeps no copy.
    assert!(js.contains("import { follow as followStream } from \"./page-stream.render.js\";"));
    // The press goes by the place that names the page's person.
    assert!(js.contains("import { PressError, press } from \"./page-press.wire.js\";"));
    assert!(js.contains("import { Kit } from \"./kit.js\";"));
    let page = pages::ticket(MANAGED, 398, None, None);
    for preload in [
        "/kit.js",
        "/page-stream.render.js",
        "/vendor/tehas/host/fun/kit/stream.js",
        "/page-press.wire.js",
        "/vendor/tehas/host/fun/kit/press.js",
        "/vendor/tehas/host/fun/kit/request.js",
    ] {
        let at = page
            .find(&format!("<link rel=\"modulepreload\" href=\"{preload}\">"))
            .unwrap_or_else(|| panic!("{preload}: {page}"));
        assert!(
            at < page.find(&format!("src=\"{TICKET_JS}\"")).unwrap(),
            "{page}"
        );
    }
    assert!(js.contains("Kit.ago(") && !js.contains("function el("));
    // Its page preloads its render module and Solid with it.
    for preload in [
        "/industry-ticket.render.js",
        "/vendor/tehas/host/fun/kit/vendor/solid.js",
    ] {
        assert!(
            page.contains(&format!("<link rel=\"modulepreload\" href=\"{preload}\">")),
            "{preload}: {page}"
        );
    }
}

#[test]
fn the_chat_and_milestones_link_tickets_into_the_shell() {
    // The script puts the number after the page's address, and has no other.
    let js = include_str!("../../assets/milestones.js");
    assert!(js.contains("? tickets + n"), "{js}");
    assert!(!js.contains("/host/"), "{js}");
    assert!(
        js.contains(": \"https://github.com/\" + repo + \"/issues/\" + n"),
        "{js}"
    );
    let js = include_str!("../../assets/industry-chat-queue.model.js");
    assert!(js.contains("f.tickets ? f.tickets + n"));
    // Pull requests stay on GitHub.
    assert!(js.contains("\"https://github.com/\" + f.repo + \"/pull/\" + n"));
}

#[test]
fn a_senders_line_is_drawn_apart_and_markdown_goes_through_swap() {
    let talk = include_str!("../../assets/industry-chat-talk.render.js");
    assert!(talk.contains("Swap.nodes(r.html)"));
    assert!(talk.contains(">${r.text}</div>"));
    // A sender's line is drawn apart from the administrator's, with its
    // name (chat.test.html checks how).
    let model = include_str!("../../assets/industry-chat-talk.model.js");
    assert!(model.contains("case \"sender\":"));
    assert!(model.contains("row(\"msg sender\""));
}

/// The number a line `const name = 123;` of the script holds.
fn script_const(script: &str, name: &str) -> u64 {
    let start = script
        .find(&format!("const {name} = "))
        .unwrap_or_else(|| panic!("no {name} in the script"));
    let rest = &script[start + "const  = ".len() + name.len()..];
    rest[..rest.find(';').unwrap()].parse().unwrap()
}

#[test]
fn a_poll_that_hangs_is_given_up_before_the_next_one() {
    let script = include_str!("../../assets/landing.js");
    assert!(
        script.contains("signal: AbortSignal.timeout(WAIT_MS)"),
        "an unanswered read must reach the offline note"
    );
    assert!(script_const(script, "WAIT_MS") < script_const(script, "EVERY_MS"));
}

#[test]
fn the_script_polls_beside_its_own_page() {
    let script = include_str!("../../assets/landing.js");
    assert!(script.contains("/usage.json"));
    assert!(!script.contains("\"/usage.json\""), "{script}");
    assert!(script.contains("location.pathname"), "{script}");
}

/// `page` with the kit's path, and only that, taken out of every link, so
/// a check for a `/host` route sees every other one. The page has no import
/// map to hide one in.
fn routes(page: &str) -> String {
    assert!(!page.contains("importmap"), "{page}");
    page.replace(KIT_PATH, "/kit/")
}

/// The ticket's chat with the assistant is gone (tehas-app/tehas-industry#3129):
/// no file the ticket page loads asks its `say` route, and no served file of
/// any page chooses, reads or takes a dropped file. The factory's own chat
/// has a `say` of its own and stays.
#[test]
fn no_served_file_says_to_the_assistant_or_takes_a_file() {
    let mut ticket = 0;
    for file in FILES {
        let Ok(text) = std::str::from_utf8(file.bytes) else {
            continue;
        };
        if pages::ticket_asset(file.path).is_some() {
            ticket += 1;
            assert!(!text.contains("/say"), "{}", file.path);
        }
        if file.path.starts_with("/vendor/") {
            continue;
        }
        for gone in [
            "type=\"file\"",
            "FileReader",
            "dataTransfer.files",
            "clipboardData.files",
        ] {
            assert!(!text.contains(gone), "{}: {gone}", file.path);
        }
    }
    assert!(ticket > 5, "the ticket page's files: {ticket}");
    let page = pages::ticket(MANAGED, 398, None, None);
    assert!(!page.contains("/say") && !page.contains("type=\"file\""));
}
