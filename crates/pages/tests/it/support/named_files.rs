//! The files that a page, a script or a style names, read from its text: what a
//! browser loads by itself to draw the page. It runs nothing. The program's tests
//! read the pages with it too.

/// The paths that `text`, the answer at `at` of the type `kind`, has a browser load
/// from the page's own site.
pub fn named(at: &str, kind: &str, text: &str) -> Vec<String> {
    let found = match kind.split(';').next().unwrap_or("") {
        "text/html" => of_page(text),
        "text/javascript" => of_script(text),
        "text/css" => between(text, "url(", ")"),
        _ => Vec::new(),
    };
    let own = |name: &String| !name.contains(':') && !name.starts_with("//");
    let found = found
        .into_iter()
        .map(|name| name.trim_matches(['"', '\'']).to_owned());
    found.filter(own).map(|name| resolved(at, &name)).collect()
}

/// What stands between each `open` and the `close` after it.
fn between(text: &str, open: &str, close: &str) -> Vec<String> {
    let rests = text.split(open).skip(1);
    let ends = rests.map(|rest| rest.split_once(close).expect("its end").0.to_owned());
    ends.collect()
}

/// The scripts, the links that load something, and the images.
fn of_page(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (tag, attribute) in [("<script", "src"), ("<link", "href"), ("<img", "src")] {
        for of in between(html, tag, ">") {
            found.extend(between(&of, &format!(" {attribute}=\""), "\""));
        }
    }
    found
}

/// The imports, those that are made later too. The type of another module, in a
/// comment, is none.
fn of_script(script: &str) -> Vec<String> {
    let comment = |line: &&str| ["//", "*", "/*"].iter().any(|c| line.starts_with(c));
    let lines = script.lines().map(str::trim).filter(|line| !comment(line));
    let code = format!("\n{}", lines.collect::<Vec<_>>().join("\n"));
    let code = code.replace("{import(", "").replace("<import(", "");
    let mut found = between(&code, "import(\"", "\"");
    for statement in code.split("\nimport ").skip(1) {
        let (statement, _) = statement.split_once(';').expect("its end");
        found.extend(statement.rsplit('"').nth(1).map(str::to_owned));
    }
    found
}

/// `name` as the browser asks for it, which found it at `at`.
fn resolved(at: &str, name: &str) -> String {
    if name.starts_with('/') {
        return name.to_owned();
    }
    let mut parts: Vec<&str> = at.split('/').collect();
    parts.pop();
    for part in name.split('/') {
        match part {
            "." => {}
            // The root has none above it.
            ".." if parts.len() == 1 => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.join("/")
}
