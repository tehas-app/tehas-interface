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
