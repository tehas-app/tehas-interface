//! The page of a view of an annex's embedded plugin:
//! `/v/<part>/<view>` on the landing site, the part being the annex whose
//! package embeds the plugin (industry's `web/view_page.rs`). The page holds
//! one frame the size of the page, from the copy industry vouched for, told
//! the factory it was opened for by the `factory` query, when the annex is on
//! for that factory. The bar never frames a view that its manifest opens as a
//! page: it links to this page once for each factory the annex is on for
//! ([`page_links`]). A factory's row on the landing page links Obeya's room so
//! ([`row_links`]). Any other view is framed in the bar of the landing site, and
//! the bars of the chat's and the host sites link to its page here
//! ([`dock_links`]). It is told no factory in either place.
//!
//! Obeya's room opens at one place of its own by the `at` query:
//! `at=ticket-<n>` at that ticket, `at=milestones` at the milestones, and at its
//! front with no `at` or any other ([`room_place`]). The place goes in the
//! fragment of the frame's address, the one word the plugin standard leaves a host
//! for it: a view's context takes no field of a host's own. No text of the query
//! goes into the page.
//!
//! The gate asked for a signed-in person before any of this. A factory that
//! this person may not read is here as one that does not exist: the bar has
//! no link that names it, and `?factory=` answers for it what it answers for
//! a name nobody knows (tehas-app/tehas-interface#142).

use std::sync::Arc;

use axum::response::Response;
use bytes::Bytes;
use tehas_interface_auth::{Reads, Session};
use tehas_interface_inside::Error as InsideError;
use tehas_interface_model::AnnexPage;
use tehas_interface_pages::pages;
use tehas_interface_views::view_lists::PluginView;

use crate::reader::{self, May, NoIs, awaited, unsure};
use crate::serve::State;
use crate::views::Read;
use crate::web::{
    Plugins, bar, framing_policy, is_taken, may_frame, not_found_of, page_under, person_of,
    plugin_views,
};

/// The landing's address of the view `view` of the annex `part`, as the
/// route table has it.
fn address(part: &str, view: &str) -> String {
    format!("/v/{part}/{view}")
}

/// The one view of `views` that `part` and `view` name: the annex's, by the
/// view's id. One that its manifest opens as a page comes before one that it
/// does not. None when no view is one, and when two plugins of the annex both
/// give such a one by that id, so an address never picks one of two.
fn page_view<'v>(views: &'v [PluginView], part: &str, view: &str) -> Option<&'v PluginView> {
    let named = || views.iter().filter(|v| v.annex == part && v.id == view);
    let page = named().any(|v| v.page);
    let mut named = named().filter(|v| v.page == page);
    let one = named.next()?;
    named.next().is_none().then_some(one)
}

/// The page of view `view` of annex `part` for the person signed in as
/// `session`, or 404: a view to which the landing page shows them no way, a `factory`
/// for one that its manifest does not open as a page, and a `factory` that is
/// empty, not known here, not one the annex is on for or not one the person may
/// read, with one answer for them all. Where
/// industry does not say which views there are, the answer is that it is not
/// answering, and where it does not say whether the person may read the
/// factory, that this could not be found out, whatever view is named. The factory
/// is asked about by itself: the bar's list, which is short when industry is slow,
/// decides nothing.
pub(crate) async fn view_page(
    state: &Arc<State>,
    part: &str,
    view: &str,
    query: &str,
    session: Option<&Session>,
) -> Result<Response, InsideError> {
    let path = address(part, view);
    let factory = param(query, "factory");
    let may = match (factory, session) {
        (Some(f), Some(s)) => may_open(state, s, f).await?,
        _ => May::NotReader,
    };
    let already = factory.filter(|_| may == May::Read);
    let plugins = plugin_views(state, session, already).await?;
    // Of a view that nobody could say anything about it is not said that there
    // is none.
    if plugins.unread {
        return Err(InsideError::Quiet("30 annexes".to_owned()));
    }
    let named = |f: &str| opens_for(state, &plugins.read, part, f);
    let opens = |v: &&PluginView| match factory {
        Some(_) => v.page && is_linked(state, v),
        None => is_shown(state, &plugins, v),
    };
    let Some(v) = page_view(&plugins.views, part, view).filter(opens) else {
        // One that the person may see may be missing for now, and the answer is
        // the same for a name that is none.
        let waiting = plugins.read.waiting() || plugins.readable.waiting();
        return Ok(match (factory, may) {
            (None, _) if waiting => awaited(),
            (None, _) if plugins.readable.may_miss() => unsure(),
            (Some(f), May::Read) if plugins.read.waiting() && !named(f) => awaited(),
            (Some(_), May::Awaited) => awaited(),
            (Some(_), May::Unsure) => unsure(),
            _ => not_found_of(&path),
        });
    };
    match factory {
        Some(_) if may == May::Awaited => return Ok(awaited()),
        Some(_) if may == May::Unsure => return Ok(unsure()),
        // They may read it, and the annexes do not name it to them yet.
        Some(f) if may == May::Read && plugins.read.waiting() && !named(f) => return Ok(awaited()),
        Some(f) if may != May::Read || !named(f) => {
            return Ok(not_found_of(&path));
        }
        _ => {}
    }
    let frame = pages::PluginFrame {
        name: v.plugin.clone(),
        origin: v.origin.clone(),
        version: v.version.clone(),
        src: match (v.annex.as_str(), v.id.as_str()) {
            ROOM => format!("{}#{}", v.src(), room_place(param(query, "at"))),
            _ => v.src(),
        },
        annex: v.annex.clone(),
        view: v.id.clone(),
    };
    let shell = bar(state, &path, person_of(session), &plugins);
    let frames = shell
        .entries
        .iter()
        .filter_map(|e| e.view.as_ref())
        .chain(std::iter::once(&frame));
    Ok(page_under(
        state,
        &framing_policy(frames),
        pages::view_page(&frame, &v.label, factory, Some(&shell)),
    ))
}

/// Whether the landing page shows its person the way to view `v`: its frame, or a
/// link to its page for some factory.
fn is_shown(state: &State, plugins: &Plugins, v: &PluginView) -> bool {
    if !v.page {
        return may_frame(state, plugins, v);
    }
    let on = |f: &String| annex_on_for(state, plugins, &v.annex, f);
    is_linked(state, v) && state.factories.iter().any(on)
}

/// Whether the landing page links view `v`, which opens as a page, where its annex
/// is on: a factory's row has Obeya's room whatever its label is.
fn is_linked(state: &State, v: &PluginView) -> bool {
    (v.annex.as_str(), v.id.as_str()) == ROOM || !is_taken(state, v)
}

/// Whether the person of `session` may read factory `f`, which is any text
/// somebody put into an address. A name nobody knows and a factory they may not
/// read meet the same one question, so that neither the answer nor its time tells
/// the one from the other. Only where industry itself says that it cannot tell is
/// that the answer, as it is on the factory's own page
/// ([`crate::reader::may_read`]).
async fn may_open(state: &State, session: &Session, f: &str) -> Result<May, InsideError> {
    let ours = state.factories.iter().any(|k| k == f);
    let Some(reads) = reader::settled(state, session, f, NoIs::LikeNone).await else {
        return Ok(May::Awaited);
    };
    Ok(match reads.reads() {
        Reads::SignedOut => {
            let body = Bytes::new();
            return Err(InsideError::SignedOut { body });
        }
        Reads::Yes if ours => May::Read,
        Reads::Unsure => May::Unsure,
        Reads::Yes | Reads::No | Reads::NoFactory => May::NotReader,
    })
}

/// `entries`, the bar's, with each frame of a view that its manifest opens
/// as a page, one of `plugins`, put as links to its own route in its place:
/// one for each factory that the annex is on for and that the person may read.
/// The link names the factory, and the page tells it to the view. A page view is
/// never drawn inline in the bar, and with no factory it has no link.
pub(crate) fn page_links(
    state: &State,
    entries: Vec<pages::MenuEntry>,
    plugins: &Plugins,
    path: &str,
) -> Vec<pages::MenuEntry> {
    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let page = e.view.as_ref().filter(|f| {
            plugins
                .views
                .iter()
                .any(|p| p.page && p.annex == f.annex && p.plugin == f.name && p.id == f.view)
        });
        let Some(frame) = page else {
            out.push(e);
            continue;
        };
        let at = address(&frame.annex, &frame.view);
        let on: Vec<&String> = state
            .factories
            .iter()
            .filter(|f| annex_on_for(state, plugins, &frame.annex, f))
            .collect();
        let several = on.len() > 1;
        for f in on {
            let label = if several {
                format!("{f} · {}", e.label)
            } else {
                e.label.clone()
            };
            out.push(pages::MenuEntry {
                label,
                href: format!("{at}?factory={f}"),
                current: !several && path == at,
                annex: e.annex.clone(),
                view: None,
            });
        }
    }
    out
}

/// `entries`, a bar's, with each framed view put as a link to its page in its
/// place, for a site that no view site lets frame it. One whose address does not
/// open that very view is left out.
pub(crate) fn dock_links(
    entries: Vec<pages::MenuEntry>,
    plugins: &Plugins,
) -> Vec<pages::MenuEntry> {
    let entries = entries.into_iter().filter_map(|mut e| {
        if let Some(frame) = e.view.take() {
            let opened = page_view(&plugins.views, &frame.annex, &frame.view)?;
            if opened.page || opened.plugin != frame.name {
                return None;
            }
            e.href = address(&frame.annex, &frame.view);
        }
        Some(e)
    });
    entries.collect()
}

/// The annex whose room a factory's row on the landing page links, and the room.
const ROOM: (&str, &str) = ("obeya", "room");

/// The place in Obeya's room that `at` names, as the room's own address has it
/// (Obeya's decision D51): `ticket-<n>`, a ticket by its number, and `milestones`.
/// Anything else is its front, and so is no `at`: the front is said too, since a
/// room up to Obeya 2.1.0 that is told no place opens at a chat it does not have.
fn room_place(at: Option<&str>) -> String {
    let ticket = |at: &str| {
        let n = at.strip_prefix("ticket-")?;
        let digits = (1..=9).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
        (digits && !n.starts_with('0')).then(|| format!("/t/{n}?view=ticket"))
    };
    match at {
        Some("milestones") => "/?view=milestones".to_owned(),
        Some(at) => ticket(at).unwrap_or_else(|| "/".to_owned()),
        None => "/".to_owned(),
    }
}

/// What a factory's row on the landing page links of the annexes: the page each has
/// for people, and Obeya's room, which is a view with a page on this site, for the
/// factories that the page opens for. Obeya has no other page, so where the room
/// does not open there is no link.
pub(crate) fn row_links(state: &State, plugins: &Plugins) -> Vec<AnnexPage> {
    let mut links = plugins.read.pages(|f| plugins.may_name(f));
    let (annex, view) = ROOM;
    links.retain(|l| l.name != annex);
    if page_view(&plugins.views, annex, view).is_some_and(|v| v.page) {
        let on = state.factories.iter();
        let on = on.filter(|f| annex_on_for(state, plugins, annex, f));
        links.push(AnnexPage {
            name: annex.to_owned(),
            url: format!("{}?factory={{factory}}", address(annex, view)),
            factories: on.cloned().collect(),
        });
    }
    links
}

/// Whether the bar links to a view of annex `annex` for factory `f`: one of the factories with a
/// chat, as `hello` names them, that industry's answer lists for the annex.
/// An answer that did not come lists none. One the person may not read is
/// none for them.
fn annex_on_for(state: &State, plugins: &Plugins, annex: &str, f: &str) -> bool {
    plugins.may_name(f) && opens_for(state, &plugins.read, annex, f)
}

/// Whether a view of annex `annex` opens for factory `f`, whoever asks.
fn opens_for(state: &State, read: &Read, annex: &str, f: &str) -> bool {
    state.factories.iter().any(|known| known == f) && read.on_for(annex, f)
}

/// The value of `name` in a query string: the first `k=v` pair whose key is
/// `name`, as written, nothing decoded (industry's `site::param`).
pub(crate) fn param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(annex: &str, plugin: &str, id: &str, page: bool) -> PluginView {
        PluginView {
            annex: annex.to_owned(),
            plugin: plugin.to_owned(),
            id: id.to_owned(),
            entry: "dist/view/index.html".to_owned(),
            label: "Room".to_owned(),
            order: 450,
            origin: "http://plant-a-view.tehas".to_owned(),
            version: String::new(),
            page,
        }
    }

    #[test]
    fn the_room_opens_at_a_ticket_at_the_milestones_or_at_its_front() {
        assert_eq!(room_place(Some("ticket-431")), "/t/431?view=ticket");
        assert_eq!(room_place(Some("ticket-1")), "/t/1?view=ticket");
        assert_eq!(
            room_place(Some("ticket-999999999")),
            "/t/999999999?view=ticket"
        );
        assert_eq!(room_place(Some("milestones")), "/?view=milestones");
        assert_eq!(room_place(None), "/");
        for at in [
            "",
            "ticket",
            "ticket-",
            "ticket-0",
            "ticket-042",
            "ticket-1000000000",
            "ticket--1",
            "ticket-+1",
            "ticket-4 2",
            "ticket-42/",
            "ticket-42?view=commands",
            "ticket-%34%32",
            "ticket-\u{0664}\u{0662}",
            "Ticket-42",
            "milestones&plan=auto",
            "Milestones",
            "commands",
            "/t/42",
            "//elsewhere.example",
            "https://elsewhere.example/",
            "javascript:alert(1)",
            "\"><script>",
        ] {
            assert_eq!(room_place(Some(at)), "/", "{at}");
        }
    }

    #[test]
    fn an_address_names_one_view_of_its_annex_or_none() {
        let views = [
            view("plant-a", "room", "room", true),
            view("plant-a", "room", "wall", false),
            view("plant-b", "room", "room", true),
            view("plant-a", "till", "main", true),
            view("plant-a", "pin", "main", true),
            view("plant-a", "pin", "door", false),
            view("plant-a", "till", "door", true),
            view("plant-a", "pin", "shelf", false),
            view("plant-a", "till", "shelf", false),
        ];
        let got = |part: &str, id: &str| {
            page_view(&views, part, id).map(|v| (v.annex.as_str(), v.plugin.as_str()))
        };
        assert_eq!(got("plant-a", "room"), Some(("plant-a", "room")));
        assert_eq!(got("plant-b", "room"), Some(("plant-b", "room")));
        assert_eq!(got("plant-a", "wall"), Some(("plant-a", "room")));
        // One that opens as a page comes before one that does not.
        assert_eq!(got("plant-a", "door"), Some(("plant-a", "till")));
        // Not this annex's, or two plugins giving one id.
        assert_eq!(got("plant-a", "shelf"), None);
        assert_eq!(got("plant-c", "room"), None);
        assert_eq!(got("plant-a", "main"), None);
        assert_eq!(got("plant-a", "ghost"), None);
    }
}
