//! The menu of the pages' bar, in one run by number: the program's own items,
//! what the annexes' own lists put in it, and the views of their embedded
//! plugins.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use tehas_interface_pages::pages;
use tehas_interface_routes::is_plain;
use tehas_interface_views::view_lists::PluginView;
use tehas_interface_views::wire::view_list::hides_char;
use unicode_general_category::{GeneralCategory, get_general_category};

use super::Plugins;
use crate::relay::decode_once;
use crate::serve::State;
use crate::sites::{Site, address_of};

/// The part the program's own items sort as where an annex's view has the same
/// number: compared like any annex's name.
const CORE: &str = "industry";

/// The numbers of the program's own items, in hundreds, so that an annex can
/// put a view between two. An annex writes its list against them, so they stay.
const INDUSTRY: u64 = 100;
const CHAT: u64 = 300;
const FACTORIES: u64 = 400;

/// The words by which people know the way to the core's own pages. No annex's
/// entry has one of them.
const OWN: [&str; 5] = ["Industry", "Chat", "Sign in", "Sign out", "Releases"];

/// The most entries that one annex's own list puts in the menu.
const OF_ONE_LIST: usize = 8;

/// The word in the query of a factory's releases that asks for them with the menu.
/// Without it they are what the factory's dashboard frames, and have none.
pub(super) const WITH_MENU: &str = "menu";

/// The longest title of an entry, in characters: a plugin's label has no more.
const TITLE_MAX: usize = 24;

/// One item before the sort. The first three order the run: the number, then
/// the part and the id as plain text.
struct Item<'a> {
    order: u64,
    part: &'a str,
    id: String,
    label: String,
    href: String,
    /// Whose words the label is, where they are an annex's.
    annex: Option<&'a str>,
    view: Option<pages::PluginFrame>,
}

/// The menu of the page at `path`: Industry, Chat, and for a person each factory with a
/// chat that they may read.
///
/// After Industry, for a person and never on the sign-in's own page, stand the
/// views of the annexes, each by its number, a tie by the annex's name and then
/// the view's id, and each with its annex's name. None stands before Industry:
/// one with a lower number comes right after it. One with the words of the core's
/// own items or the name of a factory is left out ([`Taken`]). One of an annex's
/// own list is a link, and a list has [`OF_ONE_LIST`] at the most. One that leads to a
/// page that the row of its factory has is not in the menu ([`in_a_row`]); one that says
/// and leads to the same as an item of the program's is left out, and so is one whose
/// address names a factory the person may not read ([`named_in`]). A plugin's
/// is framed on its annex's view site, labelled by the plugin, and by its id too
/// where the plugin has several.
pub(super) fn entries(
    state: &State,
    path: &str,
    login: Option<&str>,
    plugins: &Plugins,
) -> Vec<pages::MenuEntry> {
    let mut run = vec![
        core(INDUSTRY, "industry", "Industry", "/"),
        core(CHAT, "chat", "Chat", "/chat"),
    ];
    if login.is_some() {
        let listed = if path == "/signin" {
            Vec::new()
        } else {
            listed(state, plugins)
        };
        let readable = || factories(state, plugins);
        run.extend(readable().map(|f| core(FACTORIES, "factories", f, &format!("/factory/{f}"))));
        let said: BTreeSet<(String, String)> = run
            .iter()
            .map(|i| (i.label.clone(), i.href.clone()))
            .collect();
        run.extend(listed.into_iter().filter(|i| {
            !in_a_row(state, plugins, i) && !said.contains(&(i.label.clone(), i.href.clone()))
        }));
        run.extend(framed(state, plugins));
    }
    // Stable, so the factories keep industry's order among themselves.
    run.sort_by(by_number);
    let mut drawn = BTreeSet::new();
    run.retain(|i| drawn.insert((i.label.clone(), i.href.clone())));
    let drawn = run.into_iter().map(|i| pages::MenuEntry {
        current: i.view.is_none() && leads_here(&i.href, path),
        label: i.label,
        href: i.href,
        annex: i.annex.map(str::to_owned),
        view: i.view,
    });
    drawn.collect()
}

/// Whether the row of its factory has the page that `i` leads to: only a factory with
/// milestones has the two, and for another an annex's entry stays in the menu. So does
/// one for the milestones of a factory that its annex is not on for, whose row does
/// not name it. One for the releases of such a factory stands nowhere.
fn in_a_row(state: &State, plugins: &Plugins, i: &Item) -> bool {
    let of = i.href.strip_prefix("/factory/");
    let page = of.and_then(|of| of.split_once('/'));
    page.is_some_and(|(f, page)| {
        let row_has = match page {
            "milestones" => plugins.read.on_for(i.part, f),
            "releases" => true,
            _ => false,
        };
        row_has && state.milestones.contains(f)
    })
}

/// The row of `factory`'s pages for the page at `path`: the factory itself, its
/// milestones and its releases where it has them, its chat where it has one, and its
/// dashboard. The way to its releases asks for the page with the menu ([`WITH_MENU`]).
pub(crate) fn row(
    state: &State,
    path: &str,
    factory: &str,
    plugins: &Plugins,
) -> pages::FactoryRow {
    let entry = |label: &str, href: String| pages::RowEntry {
        current: href == path,
        label: label.to_owned(),
        href,
        annex: None,
        out: false,
    };
    let mut entries = vec![entry("Overview", format!("/factory/{factory}"))];
    if state.milestones.contains(factory) {
        let listed = listed(state, plugins);
        for (label, page) in [("Milestones", "milestones"), ("Releases", "releases")] {
            let at = format!("/factory/{factory}/{page}");
            let on_for = |i: &&Item| i.href == at && plugins.read.on_for(i.part, factory);
            let own = listed.iter().find(on_for);
            let mut way = pages::RowEntry {
                annex: own.and_then(|i| i.annex).map(str::to_owned),
                ..entry(own.map_or(label, |i| i.label.as_str()), at.clone())
            };
            if page == "releases" {
                way.href = format!("{at}?{WITH_MENU}");
            }
            entries.push(way);
        }
    }
    if state.factories.iter().any(|f| f == factory) {
        entries.push(entry("Chat", format!("/chat/{factory}")));
    }
    let site = Site::Factory {
        factory: factory.to_owned(),
    };
    if let Some(at) = address_of(&state.origins, &site) {
        entries.push(pages::RowEntry {
            out: true,
            ..entry("Dashboard \u{2197}", format!("{at}/"))
        });
    }
    pages::FactoryRow {
        factory: factory.to_owned(),
        entries,
    }
}

/// Industry first, whatever number an annex gives a view, then all by number.
fn by_number(a: &Item, b: &Item) -> Ordering {
    let later = |i: &Item| i.annex.is_some() || i.order != INDUSTRY;
    (later(a), a.order, a.part, &a.id).cmp(&(later(b), b.order, b.part, &b.id))
}

fn core(order: u64, id: &str, label: &str, href: &str) -> Item<'static> {
    Item {
        order,
        part: CORE,
        id: id.to_owned(),
        label: label.to_owned(),
        href: href.to_owned(),
        annex: None,
        view: None,
    }
}

/// The factories the menu may name to the person, in industry's order.
fn factories<'a>(state: &'a State, plugins: &'a Plugins) -> impl Iterator<Item = &'a str> {
    let all = state.factories.iter().map(String::as_str);
    all.filter(|f| plugins.may_name(f))
}

/// The views of the annexes' own lists that the person may see, in the menu's
/// order, each with where it leads: `{factory}` is the first factory the menu
/// names, and without one such a view leads nowhere. The first [`OF_ONE_LIST`] of
/// each annex alone.
fn listed<'a>(state: &State, plugins: &'a Plugins) -> Vec<Item<'a>> {
    let first = factories(state, plugins).next();
    let taken = Taken::of(state);
    let views = plugins.read.menu();
    let views = views.filter(|(part, view)| !taken.has(part, &view.title));
    let leads = views.filter_map(|(part, view)| {
        let href = match first {
            Some(f) => view.path.replace("{factory}", f),
            None if view.path.contains("{factory}") => return None,
            None => view.path.clone(),
        };
        let names = named_in(state, &href)?;
        let all = names.iter().all(|f| plugins.may_name(f));
        all.then(|| Item {
            order: view.order,
            part,
            id: view.id.clone(),
            label: short(&folded(&view.title)),
            href,
            annex: Some(part),
            view: None,
        })
    });
    let mut listed: Vec<_> = leads.collect();
    listed.sort_by(by_number);
    let mut had = BTreeMap::new();
    listed.retain(|i| {
        let had: &mut usize = had.entry(i.part).or_default();
        *had += 1;
        *had <= OF_ONE_LIST
    });
    listed
}

/// The titles no annex's entry has, each as [`plain`] reads it.
struct Taken {
    /// Those of the core's own pages.
    own: BTreeSet<String>,
    factories: BTreeSet<String>,
}

impl Taken {
    /// Every factory's name, to hold an entry against.
    fn of(state: &State) -> Taken {
        let releases = state.factories.iter().map(|f| format!("{f} · Releases"));
        let own = OWN.into_iter().map(str::to_owned).chain(releases);
        Taken {
            own: own.map(|title| plain(&title)).collect(),
            factories: state.factories.iter().map(|f| plain(f)).collect(),
        }
    }

    /// Whether an entry of `annex` may not be called `title`. An annex may use
    /// its own name, whatever the factories are called: that is no other's.
    fn has(&self, annex: &str, title: &str) -> bool {
        let title = plain(title);
        self.own.contains(&title) || (self.factories.contains(&title) && title != plain(annex))
    }
}

/// `title` without its case and without what a reader does not see: spaces, and
/// the characters that hide or are drawn as nothing.
fn plain(title: &str) -> String {
    let seen = title
        .chars()
        .filter(|&c| !c.is_whitespace() && !hides_char(c) && !ignorable(c) && c != BRAILLE_BLANK);
    seen.flat_map(char::to_lowercase).collect()
}

/// The empty Braille cell: drawn as a space, and of no property that says so.
const BRAILLE_BLANK: char = '\u{2800}';

/// Whether `c` has the property Default_Ignorable_Code_Point of Unicode 15.0
/// (DerivedCoreProperties.txt), the whole of it: a font that does not know such
/// a character draws nothing for it. Characters that are not assigned yet are in
/// it too.
fn ignorable(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}'
        | '\u{17b4}'..='\u{17b5}' | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}'
        | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fff8}'
        | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

/// `title` with one plain space for each run of white space, and none at its ends.
fn folded(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `title`, or its beginning with a `…` for the rest where it is longer than
/// [`TITLE_MAX`]. It is cut between two signs as a reader sees them: a letter
/// keeps its accents, and a flag its two halves, or goes whole.
fn short(title: &str) -> String {
    let start: Vec<char> = title.chars().take(TITLE_MAX + 1).collect();
    if start.len() <= TITLE_MAX {
        return title.to_owned();
    }
    let mut end = TITLE_MAX - 1;
    while end > 0 && goes_on(&start[..end], start[end]) {
        end -= 1;
    }
    let kept: String = start[..end].iter().collect();
    format!("{}…", kept.trim_end())
}

/// Whether `next` is a part of the sign that `before` ends with.
fn goes_on(before: &[char], next: char) -> bool {
    let half_flag = |c: &char| matches!(c, '\u{1f1e6}'..='\u{1f1ff}');
    if half_flag(&next) {
        let halves = before.iter().rev().take_while(|c| half_flag(c));
        return halves.count() % 2 == 1;
    }
    let skin = matches!(next, '\u{1f3fb}'..='\u{1f3ff}');
    let syllable = matches!(next, '\u{1160}'..='\u{11ff}' | '\u{d7b0}'..='\u{d7fb}');
    let mark = matches!(
        get_general_category(next),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    );
    skin || syllable || mark
}

/// `entries` with one at the most marked as the page the person is on: the core's
/// own, else the first. An annex's entry may lead to a page of the core's, which
/// is then still the core's.
pub(super) fn one_marked(mut entries: Vec<pages::MenuEntry>) -> Vec<pages::MenuEntry> {
    let own = |e: &pages::MenuEntry| e.current && e.annex.is_none();
    let marked = entries.iter().position(own);
    let marked = marked.or_else(|| entries.iter().position(|e| e.current));
    for (i, e) in entries.iter_mut().enumerate() {
        e.current = Some(i) == marked;
    }
    entries
}

/// Whether an item to `href` is the one of the page at `path`: Chat is for every
/// tab under it.
fn leads_here(href: &str, path: &str) -> bool {
    href == path || (href == "/chat" && path.starts_with("/chat/"))
}

/// The factories that `href`, an address of the landing site, names: in its path
/// where a route of the site has one, in the `factory` of its query, and as the
/// tab that the chat's page opens by the fragment. Every part is read with its
/// escapes decoded. Such a name need not be a factory.
///
/// None where that cannot be said: an address the site does not take, an escape
/// that does not read, and the sign-in's paths, which lead on to an address
/// inside another.
fn named_in(state: &State, href: &str) -> Option<Vec<String>> {
    let (rest, tab) = href.split_once('#').unwrap_or((href, ""));
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    if !is_plain(&as_sent(path)) {
        return None;
    }
    let path = decode_once(path)?;
    let under = |of: &str| {
        let rest = path.strip_prefix(of);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    if under("/auth") {
        return None;
    }
    let mut names = Vec::new();
    for route in &state.tables.landing.routes {
        let prefix = route.registration.prefix.as_str();
        let before = prefix.split_once("{factory}").map(|(before, _)| before);
        let name = before.and_then(|before| path.strip_prefix(before)?.split('/').next());
        names.extend(name.map(str::to_owned));
    }
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let (key, value) = (decode_once(key)?, decode_once(value)?);
        if key == "factory" {
            names.push(value);
        }
    }
    if under("/chat") {
        let tab = decode_once(tab)?;
        // The number of a line may stand after the name.
        let line = |l: &str| !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit());
        let name = tab.rsplit_once('/').filter(|(_, l)| line(l));
        names.push(name.map_or(tab.as_str(), |(name, _)| name).to_owned());
    }
    names.retain(|name| !name.is_empty());
    Some(names)
}

/// `path` as a browser sends it: what is no plain ASCII is escaped.
fn as_sent(path: &str) -> String {
    let sent = path.bytes().map(|b| {
        if b.is_ascii_graphic() {
            char::from(b).to_string()
        } else {
            format!("%{b:02X}")
        }
    });
    sent.collect()
}

/// Whether the bar may draw `view` for its person.
pub(crate) fn may_frame(state: &State, plugins: &Plugins, view: &PluginView) -> bool {
    framable(&Taken::of(state), plugins, view)
}

/// Whether the label of `view` is one that no annex's entry has.
pub(crate) fn is_taken(state: &State, view: &PluginView) -> bool {
    Taken::of(state).has(&view.annex, &view.label)
}

fn framable(taken: &Taken, plugins: &Plugins, p: &PluginView) -> bool {
    plugins.read.on_for_some(&p.annex) && !taken.has(&p.annex, &p.label)
}

/// The views of the annexes' embedded plugins, each with its plugin's name before
/// its own id in the order, so that two plugins of one annex that name a view
/// alike keep one order and are both drawn. One whose label is [`Taken`] is not, nor
/// one whose annex is on for no factory of the person's.
fn framed<'a>(state: &State, plugins: &'a Plugins) -> impl Iterator<Item = Item<'a>> {
    let taken = Taken::of(state);
    let views = plugins.views.iter();
    let views = views.filter(move |p| framable(&taken, plugins, p));
    views.map(|p| {
        let twin = |q: &PluginView| q.annex == p.annex && q.plugin == p.plugin && q.id != p.id;
        let label = if plugins.views.iter().any(twin) {
            format!("{} · {}", folded(&p.label), p.id)
        } else {
            folded(&p.label)
        };
        let src = p.src();
        Item {
            order: p.order,
            part: &p.annex,
            id: format!("{}/{}", p.plugin, p.id),
            label,
            href: src.clone(),
            annex: Some(&p.annex),
            view: Some(pages::PluginFrame {
                name: p.plugin.clone(),
                origin: p.origin.clone(),
                version: p.version.clone(),
                src,
                annex: p.annex.clone(),
                view: p.id.clone(),
            }),
        }
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::{Value, json};
    use tehas_interface_model::annexes::Annexes;

    use super::*;
    use crate::rights::{Readable, Rights};
    use crate::views::Read;
    use tehas_interface_model::Known;
    use tehas_interface_views::view_list::BODY_MAX;

    /// A menu of two factories, `acme` and `beta`, both with milestones, whose
    /// person may read those of `readable`.
    struct Menu {
        state: std::sync::Arc<State>,
        plugins: Plugins,
    }

    impl Menu {
        fn new(readable: &[&str], annexes: &[Value]) -> Menu {
            let hello = serde_json::from_value(json!({
                "industry": "2.3.0", "interface": crate::INTERFACE_TAG, "api": crate::API_VERSION,
                "listen": "127.0.0.1:1", "factories": ["acme", "beta"],
                "origins": [], "milestones": ["acme", "beta"],
                "adapter": {"label": "Example Forge", "web_host": "forge.example.org"},
            }));
            let annexes: Annexes = serde_json::from_value(json!({"annexes": annexes})).unwrap();
            Menu {
                state: State::waiting(&hello.unwrap(), Path::new("/nowhere/ui.sock")),
                plugins: Plugins {
                    read: Read::new(annexes),
                    unread: false,
                    views: Vec::new(),
                    readable: Readable {
                        known: Some(Known {
                            factories: readable.iter().map(|f| (*f).to_owned()).collect(),
                            ..Known::default()
                        }),
                        seen: None,
                    },
                    already: None,
                    rights: Rights::default(),
                },
            }
        }

        fn at(&self, path: &str, login: Option<&str>) -> Vec<(String, String)> {
            let drawn = entries(&self.state, path, login, &self.plugins).into_iter();
            drawn.map(|e| (e.label, e.href)).collect()
        }

        fn of_a_person(&self) -> Vec<(String, String)> {
            self.at("/", Some("person-1"))
        }

        /// The way to its releases in the row of `factory`, and whose it is.
        fn releases(&self, factory: &str) -> Vec<(String, Option<String>)> {
            let at = format!("/factory/{factory}/releases?menu");
            let row = row(&self.state, "/", factory, &self.plugins).entries;
            let of = row.into_iter().filter(|e| e.href == at);
            of.map(|e| (e.label, e.annex)).collect()
        }

        /// What stands in the menu of a person beside the program's own items.
        fn added(&self) -> Vec<String> {
            let known = self.plugins.readable.known.as_ref().unwrap();
            let readable: Vec<&str> = known.factories.iter().map(String::as_str).collect();
            let own = Menu::new(&readable, &[]).of_a_person();
            let labels = self.of_a_person().into_iter().filter(|e| !own.contains(e));
            labels.map(|(label, _)| label).collect()
        }
    }

    fn annex(name: &str, menu: &[Value]) -> Value {
        json!({"name": name, "origin": format!("http://{name}.example"), "view_origin": null,
            "served": false, "pinned": null, "factories": ["acme", "beta"], "menu": menu})
    }

    /// The annex `name`, on for the factories of `on`.
    fn annex_on(name: &str, on: &[&str], menu: &[Value]) -> Value {
        let mut annex = annex(name, menu);
        annex["factories"] = json!(on);
        annex
    }

    fn view(id: &str, order: u64, title: &str, path: &str) -> Value {
        json!({"id": id, "title": title, "order": order, "path": path})
    }

    fn plugin(annex: &str, plugin: &str, id: &str, order: u64) -> PluginView {
        PluginView {
            annex: annex.to_owned(),
            plugin: plugin.to_owned(),
            id: id.to_owned(),
            entry: "dist/view/index.html".to_owned(),
            label: plugin.to_owned(),
            order,
            origin: format!("http://{annex}-view.example"),
            version: "1".to_owned(),
            page: false,
        }
    }

    fn of_an_annex((label, annex): (&str, Option<&str>)) -> (String, Option<String>) {
        (label.to_owned(), annex.map(str::to_owned))
    }

    fn labels(menu: Vec<(String, String)>) -> Vec<String> {
        menu.into_iter().map(|(label, _)| label).collect()
    }

    #[test]
    fn the_annexes_views_stand_among_the_programs_own_by_number() {
        let memo = annex(
            "memo",
            &[
                view("z", 9000, "Last", "/memo/last"),
                view("a", 300, "After chat", "/memo/a"),
                view("b", 50, "First", "/memo/b"),
                view("d", 450, "Of a factory", "/memo/{factory}/list"),
            ],
        );
        let green = annex(
            "green",
            &[
                view("b", 300, "Before chat, too", "/green/b"),
                view("a", 300, "Before chat", "/green/a"),
            ],
        );
        let mut menu = Menu::new(&["acme", "beta"], &[memo, green]);
        menu.plugins.views = vec![
            plugin("memo", "wall", "main", 300),
            plugin("memo", "desk", "two", 550),
            plugin("memo", "desk", "one", 550),
            plugin("green", "none", "main", u64::MAX),
        ];
        let drawn = [
            "Industry",
            "First",
            "Before chat",
            "Before chat, too",
            "Chat",
            "After chat",
            "wall",
            "acme",
            "beta",
            "Of a factory",
            "desk · one",
            "desk · two",
            "Last",
            "none",
        ];
        assert_eq!(labels(menu.of_a_person()), drawn);
        let of = |label: &str| {
            let all = menu.of_a_person();
            all.into_iter().find(|(l, _)| l == label).unwrap().1
        };
        assert_eq!(of("Of a factory"), "/memo/acme/list");
    }

    #[test]
    fn one_view_of_the_annexes_stands_for_a_factorys_releases() {
        let memo = annex_on(
            "memo",
            &["acme", "beta"],
            &[
                view("late", 9, "Too late", "/factory/acme/releases"),
                view("first", 8, "Versions", "/factory/{factory}/releases"),
                view("a-tie", 9, "Tie", "/factory/beta/releases"),
                view("b-tie", 9, "Tie, too", "/factory/beta/releases"),
            ],
        );
        let green = annex_on(
            "green",
            &["acme"],
            &[view("a", 9, "Too late as well", "/factory/acme/releases")],
        );
        let menu = Menu::new(&["acme", "beta"], &[memo, green]);
        assert_eq!(
            menu.releases("acme"),
            [("Versions", Some("memo"))].map(of_an_annex)
        );
        assert_eq!(
            menu.releases("beta"),
            [("Tie", Some("memo"))].map(of_an_annex)
        );
        let drawn = ["Industry", "Chat", "acme", "beta"];
        assert_eq!(labels(menu.of_a_person()), drawn);
    }

    #[test]
    fn an_annex_names_the_releases_only_of_a_factory_it_is_on_for() {
        let ours = |title: &str| {
            [
                view("a", 1, title, "/factory/acme/releases"),
                view("b", 1, title, "/factory/beta/releases"),
            ]
        };
        let memo = annex_on("memo", &["beta"], &ours("Of memo"));
        let green = annex_on("green", &[], &ours("Of green"));
        let menu = Menu::new(&["acme", "beta"], &[green, memo]);
        let drawn = ["Industry", "Chat", "acme", "beta"];
        assert_eq!(labels(menu.of_a_person()), drawn);
        assert_eq!(menu.releases("acme"), [("Releases", None)].map(of_an_annex));
        assert_eq!(
            menu.releases("beta"),
            [("Of memo", Some("memo"))].map(of_an_annex)
        );
    }

    #[test]
    fn each_entry_says_which_annex_it_is_of() {
        let list = [
            view("a", 350, "Memos", "/memo"),
            view("b", 1, "Versions", "/factory/acme/releases"),
        ];
        let both = [annex_on("memo", &["acme"], &list), annex("green", &[])];
        let mut menu = Menu::new(&["acme"], &both);
        menu.plugins.views = vec![plugin("green", "wall", "main", 360)];
        let drawn = entries(&menu.state, "/", Some("person-1"), &menu.plugins);
        let whose: Vec<_> = drawn
            .iter()
            .map(|e| (e.label.as_str(), e.annex.as_deref()))
            .collect();
        let should = [
            ("Industry", None),
            ("Chat", None),
            ("Memos", Some("memo")),
            ("wall", Some("green")),
            ("acme", None),
        ];
        assert_eq!(whose, should);
        assert_eq!(
            menu.releases("acme"),
            [("Versions", Some("memo"))].map(of_an_annex)
        );
    }

    #[test]
    fn no_entry_of_an_annex_has_the_words_of_the_cores_or_a_factorys_name() {
        let with = |name: &str, title: &str| {
            let list = [view("a", 1, title, "/memo"), view("b", 2, "On", "/on")];
            let mut menu = Menu::new(&["acme"], &[annex(name, &list)]);
            let mut framed = plugin(name, "wall", "main", 3);
            framed.label = title.to_owned();
            menu.plugins.views = vec![framed];
            menu.added()
        };
        for title in [
            "Industry",
            "Chat",
            "Sign in",
            "Sign out",
            "Releases",
            "acme · Releases",
            "acme",
            "beta",
            "CHAT",
            " c h a t\u{a0}",
            "signIN",
            "Cha\u{fe0f}t",
            "\u{3164}Chat",
            "Be\u{34f}ta",
        ] {
            assert_eq!(with("memo", title), ["On"], "{title:?}");
        }
        for title in ["Room", "Chats", "Releases of memo", "Memo"] {
            assert_eq!(with("memo", title), [title, "On", title], "{title:?}");
        }
        assert_eq!(with("beta", "Beta"), ["Beta", "On", "Beta"]);
        assert_eq!(with("chat", "Chat"), ["On"]);
    }

    /// The property as Unicode 15.0 has it: 4174 characters in 17 runs, the ends
    /// of which stand here a second time, each run by itself.
    #[test]
    fn every_ignorable_character_is_seen_through() {
        let runs: [(u32, u32); 17] = [
            (0xad, 1),
            (0x34f, 1),
            (0x61c, 1),
            (0x115f, 2),
            (0x17b4, 2),
            (0x180b, 5),
            (0x200b, 5),
            (0x202a, 5),
            (0x2060, 16),
            (0x3164, 1),
            (0xfe00, 16),
            (0xfeff, 1),
            (0xffa0, 1),
            (0xfff0, 9),
            (0x1bca0, 4),
            (0x1d173, 8),
            (0xe0000, 4096),
        ];
        let all = runs.iter().flat_map(|&(first, many)| first..first + many);
        let all: Vec<char> = all.filter_map(char::from_u32).collect();
        assert_eq!(all.len(), 4174);
        let found: Vec<char> = (char::MIN..=char::MAX).filter(|&c| ignorable(c)).collect();
        assert_eq!(found, all);
        let taken = Taken::of(&Menu::new(&["acme"], &[]).state);
        for c in all.into_iter().chain([BRAILLE_BLANK]) {
            assert!(taken.has("memo", &format!("Ch{c}at")), "{:x}", u32::from(c));
        }
    }

    #[test]
    fn a_run_of_white_space_in_a_title_is_one_space() {
        let wide = "\u{2003}".repeat(9);
        let title = format!("{wide}Big\u{3000} \u{a0}memos{wide}·{wide}");
        let list = [view("a", 1, &title, "/memo")];
        let mut menu = Menu::new(&["acme"], &[annex("memo", &list)]);
        let mut framed = plugin("memo", "wall", "main", 3);
        framed.label = title;
        menu.plugins.views = vec![framed.clone()];
        assert_eq!(menu.added(), ["Big memos ·", "Big memos ·"]);
        let other = PluginView {
            id: "two".to_owned(),
            ..framed.clone()
        };
        menu.plugins.views = vec![framed, other];
        let drawn = ["Big memos ·", "Big memos · · main", "Big memos · · two"];
        assert_eq!(menu.added(), drawn);
    }

    #[test]
    fn nothing_of_an_annex_stands_before_industry() {
        // By name, "a" goes before the program's own part and "z" after it.
        let list = |t: &str| {
            [
                view("y", INDUSTRY, &format!("{t} two"), "/y"),
                view("x", 0, &format!("{t} one"), "/x"),
            ]
        };
        let annexes = [annex("z", &list("Z")), annex("a", &list("A"))];
        let mut menu = Menu::new(&[], &annexes);
        menu.plugins.views = vec![plugin("a", "wall", "main", 0)];
        let drawn = [
            "Industry", "wall", "A one", "Z one", "A two", "Z two", "Chat",
        ];
        assert_eq!(labels(menu.of_a_person()), drawn);
    }

    #[test]
    fn one_list_puts_only_so_many_entries_in_the_menu() {
        let id = |n: usize| format!("Memo {n}");
        let many: Vec<_> = (0..=OF_ONE_LIST)
            .rev()
            .map(|n| view(&id(n), n as u64, &id(n), &format!("/memo/{n}")))
            .collect();
        let green = annex("green", &[view("a", 99, "Green", "/green")]);
        let menu = Menu::new(&["acme"], &[annex("memo", &many), green]);
        let mut drawn: Vec<_> = (0..OF_ONE_LIST).map(id).collect();
        drawn.push("Green".to_owned());
        assert_eq!(menu.added(), drawn);
    }

    #[test]
    fn a_long_title_is_cut_between_two_signs() {
        let a = |n: usize| "a".repeat(n);
        let whole = a(TITLE_MAX);
        assert_eq!(short(&whole), whole);
        assert_eq!(short(&a(TITLE_MAX + 1)), a(TITLE_MAX - 1) + "…");
        // What goes on over the cut goes whole: an accent, a skin, half a flag.
        for sign in ["e\u{301}", "\u{1f44d}\u{1f3fd}", "\u{1f1eb}\u{1f1ee}"] {
            let long = a(TITLE_MAX - 2) + sign + "bb";
            assert_eq!(short(&long), a(TITLE_MAX - 2) + "…", "{sign}");
            let long = a(TITLE_MAX - 3) + sign + "bb";
            assert_eq!(short(&long), a(TITLE_MAX - 3) + sign + "…", "{sign}");
        }
        let flags = "\u{1f1eb}\u{1f1ee}".repeat(TITLE_MAX);
        assert_eq!(short(&flags).chars().count(), TITLE_MAX - 1);
        assert_eq!(short(&format!("e{}", "\u{301}".repeat(99))), "…");
        assert_eq!(short(&(a(TITLE_MAX - 3) + "  bbb")), a(TITLE_MAX - 3) + "…");
        let list = [view("a", 1, &a(99), "/memo")];
        let menu = Menu::new(&["acme"], &[annex("memo", &list)]);
        assert_eq!(menu.added(), [short(&a(99))]);
    }

    #[test]
    fn a_view_that_repeats_an_item_is_not_drawn_twice() {
        let memo = annex(
            "memo",
            &[
                view("room", 1, "Room", "/room"),
                view("f", 1, "acme", "/factory/acme"),
                view("one", 7, "Memos", "/memo"),
                view("two", 9000, "Memos", "/memo"),
                view("other", 550, "The room", "/room"),
                view("named", 560, "Room", "/elsewhere"),
            ],
        );
        let menu = Menu::new(&["acme"], &[memo]);
        let drawn = [
            "Industry", "Room", "Memos", "Chat", "acme", "The room", "Room",
        ];
        assert_eq!(labels(menu.of_a_person()), drawn);
    }

    #[test]
    fn nobody_and_the_sign_ins_page_have_none_of_the_annexes_words() {
        let memo = annex_on(
            "memo",
            &["acme"],
            &[
                view("a", 9, "Memos", "/memo"),
                view("b", 9, "Versions", "/factory/acme/releases"),
            ],
        );
        let with = Menu::new(&["acme"], &[memo]);
        let without = Menu::new(&["acme"], &[]);
        for (path, login) in [
            ("/", None),
            ("/signin", None),
            ("/signin", Some("person-1")),
        ] {
            assert_eq!(with.at(path, login), without.at(path, login), "{path}");
        }
        assert_eq!(with.added(), ["Memos"]);
    }

    #[test]
    fn a_page_or_chat_of_a_factory_the_person_may_not_read_has_no_link() {
        let memo = annex(
            "memo",
            &[
                view("a", 1, "Page", "/factory/acme"),
                view("b", 2, "Releases of it", "/factory/acme/releases"),
                view("c", 3, "Chat of it", "/chat/acme?tab=1"),
                view("part", 3, "Part of it", "/factory/acme#x"),
                view("d", 4, "First", "/memo/{factory}"),
                view("e", 5, "Another", "/memo/list"),
            ],
        );
        let menu = Menu::new(&["beta"], std::slice::from_ref(&memo));
        assert_eq!(menu.added(), ["First", "Another"]);
        let first = ("First".to_owned(), "/memo/beta".to_owned());
        assert!(menu.of_a_person().contains(&first));
        assert_eq!(Menu::new(&[], &[memo]).added(), ["Another"]);
    }

    /// However an address writes the name, and one that cannot be read has no link.
    /// The same addresses with a factory of the person's stay, but for those that
    /// are not read whatever they name.
    #[test]
    fn an_address_names_a_factory_wherever_the_site_reads_one() {
        let drawn = |path: &str, readable: &str| {
            let memo = annex("memo", &[view("a", 1, "Memos", path)]);
            let menu = Menu::new(&[readable], &[memo]);
            !menu.added().is_empty()
        };
        for path in [
            "/v/memo/main?factory=beta",
            "/v/memo/main?a=1&factory=beta#x",
            "/v/memo/main?factory=b%65ta",
            "/v/memo/main?f%61ctory=beta",
            "/v/memo/main?factory=beta&a=%C3%A4",
            "/factory/b%65ta",
            "/f%61ctory/beta/milestones",
            "/factory/beta/none/such",
            "/f/beta/t/7",
            "/api/beta/ticket/7",
            "/chat/b%65ta",
            "/chat#beta",
            "/chat#b%65ta/41",
        ] {
            assert!(drawn(path, "beta"), "{path}");
            assert!(!drawn(path, "acme"), "{path}");
        }
        for path in [
            "/v/memo/main?factory=acme&factory=beta",
            "/chat/acme#beta",
            // No factory anybody knows, or one with no chat: which of the two is
            // not known here.
            "/factory/gamma",
        ] {
            assert!(!drawn(path, "acme"), "{path}");
        }
        for path in [
            "/memo/../factory/beta",
            "/memo/%2e%2e/factory/beta",
            "/factory%2Fbeta",
            "/factory/b%2565ta",
            "/factory//beta",
            "/factory/%zz",
            "/v/memo/main?factory=%zz",
            "/v/memo/main?factory=%ff",
            "/chat#%zz",
            "/auth/signin?back=/factory/beta",
            "/%61uth/signin?back=/factory/beta",
        ] {
            assert!(!drawn(path, "beta"), "{path}");
        }
        for path in [
            "/memo/beta",
            "/memo/ä b",
            "/memo?a=beta",
            "/authors",
            "/chat?b=1",
        ] {
            assert!(drawn(path, "acme"), "{path}");
        }
    }

    /// Neither its list nor its plugin: the name of such an annex is not for them.
    #[test]
    fn an_annex_on_for_no_factory_of_the_person_puts_nothing_in_the_menu() {
        let list = [view("a", 1, "Memos", "/memo")];
        for (on, drawn) in [(&["acme"][..], 2), (&[], 0)] {
            let mut menu = Menu::new(&["acme"], &[annex_on("memo", on, &list)]);
            menu.plugins.views = vec![plugin("memo", "wall", "main", 2)];
            assert_eq!(menu.added().len(), drawn, "{on:?}");
        }
    }

    #[test]
    fn an_address_off_the_site_is_left_out_alone() {
        let off = [
            "//elsewhere.example",
            "https://elsewhere.example/",
            "javascript:alert(1)",
            "/\\elsewhere.example",
            "memo",
            "",
        ];
        for path in off {
            let list = [view("off", 1, "Off", path), view("on", 2, "On", "/memo")];
            let menu = Menu::new(&["acme"], &[annex("memo", &list)]);
            assert_eq!(menu.added(), ["On"], "{path:?}");
        }
    }

    /// One such character and the whole list is nothing, as with a list longer
    /// than a list may be. The other annexes' lists stay.
    #[test]
    fn a_list_that_hides_or_is_too_long_gives_nothing() {
        let good = || annex("green", &[view("a", 1, "Good", "/green")]);
        let long = |more: usize| {
            let title = "t".repeat(BODY_MAX - "aa/memo".len() - "Memos/m".len() + more);
            [view("a", 1, &title, "/memo"), view("a", 2, "Memos", "/m")]
        };
        let first = |list: &[Value]| Menu::new(&["acme"], &[annex("memo", list), good()]).added();
        assert_eq!(first(&long(0)).len(), 3);
        let hides = |id: &str, title: &str, path: &str| {
            [view("b", 1, "Fine", "/fine"), view(id, 2, title, path)]
        };
        for list in [
            long(1),
            hides("a\u{1b}", "Memos", "/memo"),
            hides("a", "Me\u{202e}mos", "/memo"),
            hides("a", "Me\nmos", "/memo"),
            hides("a", "Memos", "/\t/elsewhere.example"),
            hides("a", "Memos", "/me\u{200b}mo"),
        ] {
            assert_eq!(first(&list), ["Good"]);
        }
        let fine = [view("a", 1, "Fine", "/fine")];
        let named = |name: &str| Menu::new(&["acme"], &[annex(name, &fine), good()]).added();
        assert_eq!(named("memo"), ["Good", "Fine"]);
        assert_eq!(named("me\u{202e}mo"), ["Good"]);
    }

    #[test]
    fn a_factory_with_no_milestones_has_no_releases() {
        let mut menu = Menu::new(&["acme", "beta"], &[]);
        std::sync::Arc::get_mut(&mut menu.state).unwrap().milestones = ["beta".to_owned()].into();
        let of = |f: &str| {
            let row = row(&menu.state, "/", f, &menu.plugins).entries;
            row.into_iter().map(|e| e.label).collect::<Vec<_>>()
        };
        assert_eq!(of("acme"), ["Overview", "Chat"]);
        assert_eq!(of("beta"), ["Overview", "Milestones", "Releases", "Chat"]);
    }

    /// Not every factory has a chat, and one without it has no way to one: its chat's
    /// address is a 404.
    #[test]
    fn a_factory_with_no_chat_has_no_way_to_one() {
        let mut menu = Menu::new(&["acme", "beta"], &[]);
        std::sync::Arc::get_mut(&mut menu.state).unwrap().factories = vec!["beta".to_owned()];
        let of = |f: &str| {
            let row = row(&menu.state, "/", f, &menu.plugins).entries;
            row.into_iter().map(|e| e.label).collect::<Vec<_>>()
        };
        assert_eq!(of("acme"), ["Overview", "Milestones", "Releases"]);
        assert_eq!(of("beta"), ["Overview", "Milestones", "Releases", "Chat"]);
    }

    /// The row names the milestones by the entry of an annex that is on for the
    /// factory alone, so the entry of another stays in the menu.
    #[test]
    fn an_annexs_milestones_of_a_factory_it_is_not_on_for_are_in_the_menu() {
        let list = [
            view("a", 1, "Of acme", "/factory/acme/milestones"),
            view("b", 1, "Of beta", "/factory/beta/milestones"),
        ];
        let menu = Menu::new(&["acme", "beta"], &[annex_on("memo", &["beta"], &list)]);
        let drawn = ["Industry", "Of acme", "Chat", "acme", "beta"];
        assert_eq!(labels(menu.of_a_person()), drawn);
        let named = |f: &str| {
            let row = row(&menu.state, "/", f, &menu.plugins).entries;
            row.into_iter().map(|e| e.label).nth(1)
        };
        assert_eq!(named("acme").as_deref(), Some("Milestones"));
        assert_eq!(named("beta").as_deref(), Some("Of beta"));
    }

    /// An annex's entry for a page that the factory's row has not is not lost: it
    /// stands in the menu. One that the row has stands there alone.
    #[test]
    fn an_annexs_page_of_a_factory_is_in_the_row_or_in_the_menu() {
        let list = [
            view("a", 1, "Of acme", "/factory/acme/releases"),
            view("b", 1, "Of beta", "/factory/beta/releases"),
        ];
        let mut menu = Menu::new(&["acme", "beta"], &[annex("memo", &list)]);
        std::sync::Arc::get_mut(&mut menu.state).unwrap().milestones = ["beta".to_owned()].into();
        let drawn = ["Industry", "Of acme", "Chat", "acme", "beta"];
        assert_eq!(labels(menu.of_a_person()), drawn);
        assert_eq!(menu.releases("acme"), []);
        assert_eq!(
            menu.releases("beta"),
            [("Of beta", Some("memo"))].map(of_an_annex)
        );
    }

    #[test]
    fn the_item_of_the_page_is_marked() {
        let memo = annex(
            "memo",
            &[
                view("a", 1, "Memos", "/room"),
                view("b", 2, "One", "/factory/acme/milestones"),
                view("c", 3, "Two", "/factory/acme/milestones"),
            ],
        );
        let menu = Menu::new(&["acme"], &[memo]);
        for (path, marked) in [
            ("/", vec!["Industry"]),
            ("/room", vec!["Memos"]),
            ("/chat/acme", vec!["Chat"]),
            ("/chats", vec![]),
        ] {
            let drawn = entries(&menu.state, path, Some("person-1"), &menu.plugins);
            let is = one_marked(drawn)
                .into_iter()
                .filter(|e| e.current)
                .map(|e| e.label);
            assert_eq!(is.collect::<Vec<_>>(), marked, "{path}");
        }
    }
}
