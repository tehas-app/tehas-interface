//! The page of a view an annex's embedded plugin opens as a page:
//! `/v/<part>/<view>` on the landing site, the part being the annex whose
//! package embeds the plugin (industry's `web/view_page.rs`). The page holds
//! one frame the size of the page, from the copy industry vouched for, told
//! the factory it was opened for by the `factory` query, when the annex is on
//! for that factory. The bar never frames such a view: it links to this page
//! once for each factory the annex is on for ([`page_links`]).
//!
//! The gate asked for a signed-in person before any of this. A factory that
//! this person may not read is here as one that does not exist: the bar has
//! no link that names it, and `?factory=` answers for it what it answers for
//! a name nobody knows (tehas-app/tehas-interface#142).

use std::sync::Arc;

use axum::response::Response;
use tehas_interface_auth::Session;
use tehas_interface_inside::Error as InsideError;
use tehas_interface_pages::pages;
use tehas_interface_views::view_lists::PluginView;

use crate::serve::State;
use crate::web::{Plugins, bar, framing_policy, login_of, not_found_of, page_under, plugin_views};

/// The landing's address of the view `view` of the annex `part`, as the
/// route table has it.
fn address(part: &str, view: &str) -> String {
    format!("/v/{part}/{view}")
}

/// The one view of `views` that `part` and `view` name and that its
/// manifest opens as a page: the annex's, by the view's id. None when no
/// view is one, and when two plugins of the annex both give one by that
/// id, so an address never picks one of two.
fn page_view<'v>(views: &'v [PluginView], part: &str, view: &str) -> Option<&'v PluginView> {
    let mut named = views
        .iter()
        .filter(|v| v.page && v.annex == part && v.id == view);
    let one = named.next()?;
    named.next().is_none().then_some(one)
}

/// The page of view `view` of annex `part` for the person signed in as
/// `session`, or 404: a view that is not one the bar may frame now or that its
/// manifest does not open as a page, and a `factory` that is empty, not
/// known here, not one the annex is on for or not one the person may read,
/// with one answer for them all. The same is asked of industry for each.
pub(crate) async fn view_page(
    state: &Arc<State>,
    part: &str,
    view: &str,
    query: &str,
    session: Option<&Session>,
) -> Result<Response, InsideError> {
    let login = login_of(session);
    let path = address(part, view);
    let plugins = plugin_views(state, session, None).await?;
    let Some(v) = page_view(&plugins.views, part, view) else {
        return Ok(not_found_of(&path));
    };
    let factory = match param(query, "factory") {
        None => None,
        Some(f) if annex_on_for(state, &plugins, part, f) => Some(f),
        Some(_) => return Ok(not_found_of(&path)),
    };
    let frame = pages::PluginFrame {
        name: v.plugin.clone(),
        origin: v.origin.clone(),
        version: v.version.clone(),
        src: v.src(),
        annex: v.annex.clone(),
        view: v.id.clone(),
    };
    let shell = bar(state, &path, login, &plugins);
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

/// Whether annex `annex` is on for factory `f`: one of the factories with a
/// chat, as `hello` names them, that industry's answer lists for the annex.
/// An answer that did not come lists none. One the person may not read is
/// none for them.
fn annex_on_for(state: &State, plugins: &Plugins, annex: &str, f: &str) -> bool {
    state.factories.iter().any(|known| known == f)
        && plugins.readable.contains(f)
        && plugins.read.on_for(annex, f)
}

/// The value of `name` in a query string: the first `k=v` pair whose key is
/// `name`, as written, nothing decoded (industry's `site::param`).
fn param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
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
    fn an_address_names_one_page_view_of_its_annex_or_none() {
        let views = [
            view("plant-a", "room", "room", true),
            view("plant-a", "room", "wall", false),
            view("plant-b", "room", "room", true),
            view("plant-a", "till", "main", true),
            view("plant-a", "pin", "main", true),
        ];
        let got = |part: &str, id: &str| {
            page_view(&views, part, id).map(|v| (v.annex.as_str(), v.plugin.as_str()))
        };
        assert_eq!(got("plant-a", "room"), Some(("plant-a", "room")));
        assert_eq!(got("plant-b", "room"), Some(("plant-b", "room")));
        // Not a page, not this annex's, or two plugins giving one id.
        assert_eq!(got("plant-a", "wall"), None);
        assert_eq!(got("plant-c", "room"), None);
        assert_eq!(got("plant-a", "main"), None);
        assert_eq!(got("plant-a", "ghost"), None);
    }
}
