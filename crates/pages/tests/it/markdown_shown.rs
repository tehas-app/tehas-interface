//! The pages show the one renderer's markup (`interface_site::markdown`): no
//! page script renders Markdown or makes HTML of its own.

/// The browser renders no Markdown: the one renderer is the server's, and
/// the chat page and the ticket page put its markup in place through
/// swap.js alone.
#[test]
fn no_page_script_renders_markdown_and_the_chat_pages_make_no_html() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert_ne!(name, "markdown.js", "the browser's renderer is back");
        if path.extension().is_none_or(|e| e != "js") {
            continue;
        }
        seen += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("Markdown."), "{name} renders Markdown");
        // The pages that show what GitHub, a model or a person wrote make
        // no HTML of their own. The landing page swaps in panels the server
        // drew, which hold no such text as it came.
        if name == "chat.js" || name == "ticket.js" || name.starts_with("industry-") {
            for sink in ["innerHTML", "outerHTML", "insertAdjacentHTML", "DOMParser"] {
                assert!(!text.contains(sink), "{name} has {sink}");
            }
        }
    }
    assert!(seen >= 5, "{seen} scripts");
}

/// What makes elements of a text, in a script.
const MAKES: [&str; 10] = [
    "innerHTML",
    "outerHTML",
    "insertAdjacentHTML",
    "DOMParser",
    "createContextualFragment",
    "document.write",
    "setHTML",
    "parseHTML",
    "srcdoc",
    "Swap",
];

/// Every line of the pages' scripts that makes elements of a text, by its file.
/// What it is given there is a part, a panel or Markdown that a server drew,
/// each with its own field in an answer or an event of its own. The words of an
/// answer (its title, a holder, what was said) are text.
///
/// It reads the text of the scripts and runs nothing. What the pages show of an
/// answer is tried in a browser, by `what_a_press_is_answered_is_text` of the
/// chat's and the ticket's test pages, and by answers.test.html.
#[test]
fn markup_goes_into_a_page_by_the_known_lines_alone() {
    let known = [
        // The two scripts that have it, each under its own name.
        "industry-chat-talk.render.js: import { Swap } from \"./swap.js\";",
        "industry-ticket.render.js: import { Swap } from \"./swap.js\";",
        "swap.js: export const Swap = (() => {",
        // One line of the chat, its Markdown as the server drew it.
        "industry-chat-talk.render.js: ...Swap.nodes(r.html).childNodes,",
        // The parts of a ticket, from its stream and from a press.
        "industry-ticket.render.js: const pane = Swap.part(root, \"chat\", s.chat);",
        "industry-ticket.render.js: const fresh = Swap.nodes(markup).firstElementChild;",
        "industry-ticket.render.js: const fresh = Swap.part(root, name, markup);",
        // The panel of the token use and its two blocks of each second.
        "landing.js: body.innerHTML = answer.panel;",
        "landing.js: graph.innerHTML = html;",
        "landing.js: flight.innerHTML = data.flight;",
        // The page itself, drawn anew.
        "page-seen.js: const page = new DOMParser().parseFromString(await answer.text(), \"text/html\");",
        // A plugin's HTML, which no server of ours drew: cleaned by the
        // browser against the standard's list, in a document that is not
        // shown, and held to the list once more before a page has it.
        // plugin-html.test.html runs the standard's hostile documents.
        "plugin-html.render.js: const NATIVE = \"setHTML\" in Element.prototype;",
        "plugin-html.render.js: cleans.setHTML(html, { sanitizer: new (cleaners().Sanitizer)(LIST) });",
        // The one place behind `Swap`.
        "swap.js: t.innerHTML = typeof markup === \"string\" ? markup : \"\";",
    ];
    let mut known: Vec<String> = known.map(str::to_owned).to_vec();
    let mut new = Vec::new();
    for (name, text) in scripts() {
        for line in text.lines().map(str::trim) {
            if ["//", "*", "/*"].iter().any(|c| line.starts_with(c)) {
                continue;
            }
            if !MAKES.iter().any(|m| line.contains(m)) {
                continue;
            }
            let line = format!("{name}: {line}");
            match known.iter().position(|k| *k == line) {
                Some(at) => drop(known.remove(at)),
                None => new.push(line),
            }
        }
    }
    assert!(
        new.is_empty() && known.is_empty(),
        "Add a line here only if what it puts in place is markup that a server drew,\n\
         or is cleaned as a plugin's HTML is.\n\
         new: {new:#?}\ngone: {known:#?}"
    );
}

/// The scripts that send a press, each with its test page that answers it with
/// markup in every word. A new one needs such a test first.
#[test]
fn every_script_that_presses_is_answered_with_markup_in_a_test() {
    let tried = [
        ("industry-chat.wire.js", "chat.test.html"),
        ("industry-ticket.wire.js", "ticket.test.html"),
        ("milestones.js", "answers.test.html"),
        ("shell-relay.wire.js", "answers.test.html"),
    ];
    let mut press: Vec<String> = scripts()
        .into_iter()
        .filter(|(_, text)| {
            let from = " from \"./page-press.wire.js\"";
            let mut names = text.lines().filter_map(|l| l.split_once(from));
            names.any(|(names, _)| {
                let mut words = names.split(|c: char| !c.is_alphanumeric());
                words.any(|w| ["press", "send"].contains(&w))
            })
        })
        .map(|(name, _)| name)
        .collect();
    press.sort();
    assert_eq!(press, tried.map(|(name, _)| name));
    for (name, page) in tried {
        let page = std::fs::read_to_string(assets().join(page)).unwrap();
        assert!(page.contains("/marked_answers.mjs\""), "{name}");
    }
}

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}

/// The pages' own scripts: each name with its text.
fn scripts() -> Vec<(String, String)> {
    let files = std::fs::read_dir(assets()).unwrap();
    let files = files.map(|f| f.unwrap().path());
    let own = files.filter_map(|path| {
        let name = path.file_name()?.to_str()?.to_owned();
        let script = name.ends_with(".js") && !name.contains(".test.");
        script.then(|| (name, std::fs::read_to_string(&path).unwrap()))
    });
    own.collect()
}
