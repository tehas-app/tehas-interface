//! The pages and the files they load, built into the binary so the chat
//! needs nothing beside it at run time. This is the moving half of
//! industry's `crates/workshop/src/pages.rs` at v2.1.0-beta.2 (the plan's
//! section 1.3): the page structs and their render functions, the shell's
//! bar, the files the pages load, and the landing page's template over a
//! body drawn elsewhere. The functions that read the factory's own state
//! — the landing body, the pool and disk panels, the endpoints, the
//! features — stay in industry until the page models come (the plan's
//! sections 1.3 and 2).
//!
//! Each page is an askama template under `assets/`, checked when the crate
//! compiles. The template escapes every value it writes with
//! `interface_site::Html` (`askama.toml`), and a panel built here in code escapes
//! with `escape`, the same function: a factory's problem is text from a log,
//! and must not become markup. Only a field marked `safe` in a template is
//! written as it is, and each such field is markup drawn here.

use std::fmt::Write as _;

use askama::Template;

/// The release these pages belong to, handed in with [`set_version`]:
/// industry's version, which is what its release is tagged with. A
/// dependency cannot read its dependent's version, so the site that
/// serves these pages names it; the shell's foot writes [`version`].
static VERSION: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// Name the release these pages belong to. Industry calls it in its
/// router's constructor, which every test rig goes through; a page that
/// renders before the call says nothing of a version it does not know.
pub fn set_version(version: &'static str) {
    let _ = VERSION.set(version);
}

/// The version [`set_version`] named, empty while nobody has.
pub fn version() -> &'static str {
    VERSION.get().copied().unwrap_or("")
}

/// A page as its template writes it. The fields are text and numbers, and
/// writing those to a String cannot fail.
fn render(page: &impl Template) -> String {
    page.render().unwrap_or_default()
}

/// One entry of the shell's menu (#2098): the label, where it leads, and
/// whether the page on screen is the one it leads to.
#[derive(Clone, Debug)]
pub struct MenuEntry {
    pub label: String,
    pub href: String,
    pub current: bool,
    /// The plugin's view the entry frames in place of a link, read only,
    /// or None for a link (#2528).
    pub view: Option<PluginFrame>,
}

/// A plugin's view as the bar frames it with `<tehas-plugin-view>`
/// (#2528): the plugin's name, the view site's origin, which with the
/// version and the name gives the plugin's versioned path the page's
/// `frame-src` names, the version, and the
/// address the frame loads there, inside that path. The page
/// gives the element no driver, so every press of the view is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginFrame {
    pub name: String,
    pub origin: String,
    /// The version the view site serves the plugin's files under now.
    pub version: String,
    pub src: String,
}

/// The shell's bar as the frame draws it (#2098): the menu the core views
/// and the parts' kept lists make, and the person, or nothing where the
/// page does not know one. A frame passes `None` and draws no bar: the
/// dock that frames it has its own.
#[derive(Clone, Debug)]
pub struct Shell {
    pub entries: Vec<MenuEntry>,
    pub login: Option<String>,
    /// The name's first letter, uppercased: the round sign before it.
    pub initial: String,
    /// Whether an entry frames a plugin's view: the page then loads the
    /// element that frames it (#2528).
    pub framed: bool,
}

impl Shell {
    /// The bar for `login` over the menu `entries`.
    pub fn bar(login: Option<&str>, entries: Vec<MenuEntry>) -> Shell {
        Shell {
            framed: entries.iter().any(|e| e.view.is_some()),
            entries,
            login: login.map(str::to_owned),
            initial: login
                .and_then(|l| l.chars().next())
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default(),
        }
    }
}

/// The chat page.
#[derive(Template)]
#[template(path = "chat.html")]
struct Chat<'a> {
    login: &'a str,
    shell: Option<&'a Shell>,
}

/// The chat page. Its script draws everything above the foot, and shows
/// `login`, who is signed in, beside Sign out.
pub fn chat(login: Option<&str>, shell: Option<&Shell>) -> String {
    render(&Chat {
        login: login.unwrap_or(""),
        shell,
    })
}

/// Where a ticket page is served: on the chat site, `/<factory>/ticket/<n>`,
/// or at the root of the factory's host site (spec
/// `docs/specs/2026-11-08-host-bridge.md`). The page names its API by where
/// it is, so one script serves both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketHome {
    Chat,
    Host,
}

impl TicketHome {
    /// The API of `factory`'s ticket `issue` here.
    fn api(self, factory: &str, issue: u64) -> String {
        match self {
            TicketHome::Chat => format!("/api/{factory}/ticket/{issue}"),
            TicketHome::Host => format!("/api/ticket/{issue}"),
        }
    }
}

/// The ticket page of `factory`'s issue `issue` on the chat site: the
/// skeleton of its parts, which its stream fills with the parts the server
/// renders (`ticket_parts`), chat included; `login` is who is signed in.
pub fn ticket(factory: &str, issue: u64, login: Option<&str>, shell: Option<&Shell>) -> String {
    ticket_at(TicketHome::Chat, factory, issue, login, shell)
}

/// A ticket page: on the chat site or a host site, or in the wizard's frame.
#[derive(Template)]
#[template(path = "ticket.html")]
struct Ticket<'a> {
    factory: &'a str,
    issue: u64,
    api: String,
    login: Option<&'a str>,
    /// In the wizard's frame, the origin of the wizard's page that signs the
    /// frame in. The frame has no top bar and no foot: the dock has its own.
    frame: Option<&'a str>,
    shell: Option<&'a Shell>,
}

/// The ticket page of `factory`'s issue `issue` at `home`.
pub fn ticket_at(
    home: TicketHome,
    factory: &str,
    issue: u64,
    login: Option<&str>,
    shell: Option<&Shell>,
) -> String {
    render(&Ticket {
        factory,
        issue,
        api: home.api(factory, issue),
        login,
        frame: None,
        shell,
    })
}

/// The ticket page as the wizard's frame shows it, in the dock: no top bar
/// and no foot, since the dock has its own, and no login, since the frame
/// is signed in by the session the wizard's page at `parent` posts to it.
pub fn ticket_frame(factory: &str, issue: u64, parent: &str) -> String {
    render(&Ticket {
        factory,
        issue,
        api: TicketHome::Chat.api(factory, issue),
        login: None,
        frame: Some(parent),
        shell: None,
    })
}

/// The sign-in page.
#[derive(Template)]
#[template(path = "signin.html")]
struct Signin<'a> {
    href: &'a str,
    shell: Option<&'a Shell>,
}

/// The sign-in page: a large tehas logo and one button, whose link is
/// `href`, the start of GitHub's sign-in.
pub fn signin(href: &str, shell: Option<&Shell>) -> String {
    render(&Signin { href, shell })
}

/// The room's stub (#2098): the shell's own answer where spec 7.2's list
/// names the room. Plain and not available, never a pretence of content:
/// the room's view is #2103's to draw.
#[derive(Template)]
#[template(path = "room.html")]
struct Room<'a> {
    shell: Option<&'a Shell>,
}

/// The room's stub page.
pub fn room(shell: Option<&Shell>) -> String {
    render(&Room { shell })
}

/// A file the pages load, by its path: its type and its bytes. Scripts and
/// styles are named by a hash of their bytes ([`crate::assets`]). The pages
/// have no import map, so a script another imports is also served at the
/// path the import asks for, under its plain name
/// ([`crate::assets::PLAIN`]); the fonts,
/// the favicon and the wordmark keep their names. The theme, its fonts, the
/// favicon and the wordmark are the pinned tehas release's ([`interface_site::theme`]), and the theme names its
/// fonts under `/fonts/`, where this server keeps them. The dashboard's
/// stylesheet is served as only the rules the pages share with it, the bytes
/// its name holds the hash of.
pub fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    static THEME: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(|| interface_site::theme::theme_at("/fonts/"));
    static PAGES: std::sync::LazyLock<Option<String>> =
        std::sync::LazyLock::new(|| interface_site::theme::pages().ok());
    if path == crate::assets::THEME_BEESKNEES26_CSS {
        return Some(("text/css; charset=utf-8", THEME.as_bytes()));
    }
    if path == crate::assets::PAGES_CSS {
        let css = PAGES.as_deref()?;
        return Some(("text/css; charset=utf-8", css.as_bytes()));
    }
    if let Some(a) = crate::assets::FILES.iter().find(|a| a.path == path) {
        return Some((a.kind, a.bytes));
    }
    if let Some((_, to)) = crate::assets::PLAIN.iter().find(|(p, _)| *p == path) {
        return asset(to);
    }
    if path == "/favicon.svg" {
        return Some(("image/svg+xml", interface_site::theme::FAVICON));
    }
    if path == "/tehas-logotype.svg" {
        return Some(("image/svg+xml", interface_site::theme::LOGOTYPE));
    }
    interface_site::theme::font_file(path.strip_prefix("/fonts/")?)
}

/// `path` names a file by the hash of its bytes, on any site: its bytes
/// never change, so a browser may keep it for good.
pub fn hashed(path: &str) -> bool {
    crate::assets::FILES.iter().any(|a| a.path == path)
}

/// The files the ticket page loads, the only ones a host site serves: the
/// chat site's, at the same paths. Its scripts are the ones `ticket.js`
/// imports ([`crate::assets::TICKET_JS_IMPORTS`]).
const TICKET_ASSETS: [&str; 7] = [
    crate::assets::PAGES_CSS,
    crate::assets::THEME_INDUSTRY_CSS,
    crate::assets::CHAT_CSS,
    crate::assets::TICKET_CSS,
    crate::assets::TICKET_JS,
    "/favicon.svg",
    "/tehas-logotype.svg",
];

/// The ticket page's files as a host site serves them: [`TICKET_ASSETS`],
/// the scripts it imports, the theme and its fonts, at the root, as on the
/// chat site.
pub fn ticket_asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    let shown = TICKET_ASSETS.contains(&path)
        || crate::assets::TICKET_JS_IMPORTS.contains(&path)
        || path == crate::assets::THEME_BEESKNEES26_CSS
        || path.starts_with("/fonts/");
    if !shown {
        return None;
    }
    asset(path)
}

/// `s` as HTML text, safe in an element and in a quoted attribute.
pub use interface_site::escape;

/// A moment as a `<time>`, with how long ago it was: the one rendering the
/// activity rows and the achievements cards share, so a page cannot hold two
/// ideas of what "three hours ago" looks like. `at` and `now` are seconds since
/// the epoch. A moment that will not format is drawn as a plain age in a
/// `<span>`: an empty `datetime` beside an age that still prints would read as
/// a card whose moment was known.
pub fn when(at: i64, now: i64) -> String {
    let Some(t) = chrono::DateTime::from_timestamp(at, 0) else {
        return format!(
            "<span>{}</span>",
            interface_site::numbers::ago(now.saturating_sub(at))
        );
    };
    let iso = t.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let shown = t.format("%Y-%m-%d %H:%M UTC").to_string();
    format!(
        "<time datetime=\"{}\" title=\"{}\">{}</time>",
        escape(&iso),
        escape(&shown),
        interface_site::numbers::ago(now.saturating_sub(at))
    )
}

/// An issue number, linked to `href` when there is one. `class` is the class
/// the panel's own style sheet gives it, since the activity rows and the cards
/// draw the same element under different names. Without `href` the number
/// stands alone in a `<span>` of the same class.
pub fn issue_link(class: &str, href: Option<&str>, issue: u64) -> String {
    match href {
        Some(h) => format!(
            "<a class=\"{class}\" href=\"{}\" target=\"_blank\" rel=\"noopener\">#{issue}</a>",
            escape(h)
        ),
        None => format!("<span class=\"{class}\">#{issue}</span>"),
    }
}

/// Text cut to `limit` characters on a word: its `words`, run together with one
/// space between them, shortened to the last whole word that fits. The second
/// is true when the words are longer than `limit` — whether or not the cut
/// changed anything, which is what both panels ask when they decide to carry
/// the whole elsewhere. When even one word is too long the cut takes the first
/// `limit` characters of it rather than drawing nothing, and with `ellipsis` it
/// ends on the mark the activity rows print.
pub fn cut_to_words(words: &[&str], limit: usize, ellipsis: bool) -> (String, bool) {
    let joined = words.join(" ");
    let cut = joined.chars().count() > limit;
    if !cut {
        return (joined, false);
    }
    let room = limit - usize::from(ellipsis);
    let mut out = String::new();
    for w in words {
        let n = out.chars().count() + usize::from(!out.is_empty()) + w.chars().count();
        if n > room {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    if out.is_empty() {
        out = joined.chars().take(room).collect();
    }
    if ellipsis {
        out.push('…');
    }
    (out, true)
}

/// One factory's page: its name and `usage`, the token panel, drawn already
/// from what that factory may see. No link: it opens in a frame on the
/// factory's own dashboard, where no other page of this site can show.
pub fn factory(
    name: &str,
    usage: &str,
    achievements: &str,
    milestones: bool,
    shell: Option<&Shell>,
) -> String {
    render(&FactoryPage {
        name,
        milestones,
        usage,
        achievements,
        shell,
    })
}

/// One factory's page. `usage` and `achievements` are panels drawn here.
#[derive(Template)]
#[template(path = "factory.html")]
struct FactoryPage<'a> {
    name: &'a str,
    milestones: bool,
    usage: &'a str,
    achievements: &'a str,
    shell: Option<&'a Shell>,
}

/// A managed factory's Milestones view.
#[derive(Template)]
#[template(path = "milestones.html")]
struct Milestones<'a> {
    name: &'a str,
    /// Where the factory's tickets open in the shell, without the number;
    /// empty where they have no page there.
    tickets: &'a str,
    /// The read-only form the dashboard frames: no presses, and links open
    /// in a new tab.
    frame: bool,
    shell: Option<&'a Shell>,
}

/// A managed factory's Milestones view. Its script draws it from
/// `milestones.json`.
/// `tickets` is where the factory's tickets open in the shell, the landing
/// origin and `/f/<factory>/t/` (#2098), which an issue's number ends;
/// without it an issue links to GitHub.
pub fn milestones(name: &str, tickets: Option<&str>, shell: Option<&Shell>) -> String {
    render(&Milestones {
        name,
        tickets: tickets.unwrap_or(""),
        frame: false,
        shell,
    })
}

/// The read-only Releases view the factory's dashboard frames in its dock.
/// Its script draws it from `releases.json`, and links an issue as
/// [`milestones`] does.
pub fn releases(name: &str, tickets: Option<&str>, shell: Option<&Shell>) -> String {
    render(&Milestones {
        name,
        tickets: tickets.unwrap_or(""),
        frame: true,
        shell,
    })
}

/// A menu item for each section of `body` that has an id, named by its
/// first heading, in the order they are drawn.
pub fn tabs(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(at) = rest.find("<section") {
        rest = &rest[at..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..end];
        rest = &rest[end..];
        let Some(id) = tag
            .split_once(" id=\"")
            .and_then(|(_, v)| v.split_once('"'))
            .map(|(v, _)| v)
        else {
            continue;
        };
        let next = rest.find("<section").unwrap_or(rest.len());
        let Some(name) = rest[..next]
            .split_once("<h2>")
            .and_then(|(_, h)| h.split_once("</h2>"))
            .map(|(h, _)| h)
        else {
            continue;
        };
        // Both are taken from markup this crate drew, so already escaped.
        let _ = write!(out, "<a class=\"tab\" href=\"#{id}\">{name}</a>");
    }
    out
}

/// The landing page: the name `title`, the section menu `tabs` drawn from
/// the body by [`tabs`], the host the chat site's link is built from, who
/// is signed in, the drawn `body`, and the shell's bar over the page.
/// Industry's `landing` draws `body` from its own status and hands it
/// here, since the template struct below is private (the plan's section
/// 1.3).
pub fn landing_page(
    title: &str,
    tabs: &str,
    chat: Option<&str>,
    login: Option<&str>,
    body: &str,
    shell: Option<&Shell>,
) -> String {
    render(&LandingPage {
        title,
        tabs,
        chat,
        login,
        body,
        shell,
    })
}

/// The landing page. `tabs` and `body` are markup drawn here.
#[derive(Template)]
#[template(path = "landing.html")]
struct LandingPage<'a> {
    title: &'a str,
    tabs: &'a str,
    /// The host the chat site's link is built from, when there is a chat.
    chat: Option<&'a str>,
    login: Option<&'a str>,
    body: &'a str,
    shell: Option<&'a Shell>,
}
