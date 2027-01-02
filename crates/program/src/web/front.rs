//! The way in on the landing site: the sign-in's page and the way to the chat.
//! And the bar of a page on another site, whose links lead back to this one.

use axum::http::StatusCode;
use axum::http::header::{HeaderValue, LOCATION};
use axum::response::Response;

use tehas_interface_auth::Person;
use tehas_interface_pages::pages;
use tehas_interface_pages::routes::Handler;

use super::chat::kept_out;
use super::{
    Asked, InsideError, Plugins, answered, bar, not_found, page_under, person_of, plugin_views,
    shell_policy,
};
use crate::serve::State;
use crate::sites::{Site, address_of};
use crate::view_page::dock_links;

pub(super) async fn answer(asked: Asked<'_>, binds: Vec<String>) -> Result<Response, InsideError> {
    match asked.handler {
        Handler::ShellSignin => signin(asked).await,
        _ => {
            let factory = binds.first().map(String::as_str);
            let kept_out = kept_out(asked.state, asked.session.as_ref(), factory).await?;
            Ok(kept_out.unwrap_or_else(|| to_the_chat(&asked)))
        }
    }
}

/// The sign-in's page for a person who is signed in: the gate has answered
/// everybody else with its own. Its bar frames and links no annex's view.
async fn signin(asked: Asked<'_>) -> Result<Response, InsideError> {
    let session = asked.session.as_ref();
    let mut plugins = plugin_views(asked.state, session, None).await?;
    plugins.views.clear();
    let path = asked.request.uri().path();
    let shell = bar_on(asked.state, asked.site, path, person_of(session), &plugins);
    Ok(page_under(
        asked.state,
        &shell_policy(&shell),
        pages::signin("/auth/signin", Some(&shell)),
    ))
}

/// On to the same path and query of the chat's site, or 404 where there is
/// none.
fn to_the_chat(asked: &Asked<'_>) -> Response {
    let at = asked.request.uri().path_and_query();
    let at = at.map_or("/chat", |at| at.as_str());
    sent_on(asked.state, &Site::Chat, at)
}

/// On to `at`, a path with its query, of the own address of `site`, or 404 where
/// the site has none.
pub(crate) fn sent_on(state: &State, site: &Site, at: &str) -> Response {
    let Some(own) = address_of(&state.origins, site) else {
        return not_found();
    };
    let Ok(to) = HeaderValue::from_str(&format!("{own}{at}")) else {
        return not_found();
    };
    let mut answer = answered(
        StatusCode::SEE_OTHER,
        "text/plain; charset=utf-8",
        String::new(),
    );
    answer.headers_mut().insert(LOCATION, to);
    answer
}

/// The bar of a page of `site` ([`bar`]). The landing site's alone frames views.
/// On another site each stands as a link to its page ([`dock_links`]). What the
/// bar links is on the landing site, so there each link has that site's origin in
/// front.
pub(super) fn bar_on(
    state: &State,
    site: &Site,
    path: &str,
    person: Option<&Person>,
    plugins: &Plugins,
) -> pages::Shell {
    let mut shell = bar(state, path, person, plugins);
    if *site != Site::Landing {
        let landing = state.landing.as_deref().unwrap_or_default();
        shell.entries = dock_links(shell.entries, plugins);
        shell.framed = false;
        let links = shell.entries.iter_mut();
        links.for_each(|e| e.href.insert_str(0, landing));
        shell
            .sign_in
            .iter_mut()
            .for_each(|at| at.insert_str(0, landing));
    }
    shell
}

/// `shell` with the row of `factory`'s pages, whose links have the landing site's
/// origin on every other site, and with the factory marked: the program's own entry
/// for it alone, whatever an annex's leads to. Where the menu has none, for a factory
/// with no chat, the marks stay.
pub(super) fn of_factory(
    state: &State,
    site: &Site,
    mut shell: pages::Shell,
    path: &str,
    factory: &str,
    plugins: &Plugins,
) -> pages::Shell {
    let mut row = super::menu::row(state, path, factory, plugins);
    let front = match *site {
        Site::Landing => "",
        _ => state.landing.as_deref().unwrap_or_default(),
    };
    let own = row.entries.iter_mut().filter(|e| !e.out);
    own.for_each(|e| e.href.insert_str(0, front));
    let home = format!("{front}/factory/{factory}");
    let own = |e: &pages::MenuEntry| e.annex.is_none() && e.href == home;
    if let Some(at) = shell.entries.iter().position(own) {
        let all = shell.entries.iter_mut().enumerate();
        all.for_each(|(i, e)| e.current = i == at);
    }
    shell.row = Some(row);
    shell
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use tehas_interface_auth::Secret;
    use tehas_interface_model::Known;
    use tehas_interface_views::view_lists::PluginView;

    fn view(id: &str, page: bool) -> PluginView {
        PluginView {
            annex: "green".to_owned(),
            plugin: "room".to_owned(),
            id: id.to_owned(),
            entry: "dist/view/index.html".to_owned(),
            label: "Room".to_owned(),
            order: 450,
            origin: "http://green-view.example".to_owned(),
            version: String::new(),
            page,
        }
    }

    /// The bar at `path` of `site`.
    async fn shell_on(site: &Site, path: &str, login: Option<&str>) -> pages::Shell {
        shell_of(
            vec![view("wall", false), view("desk", true)],
            site,
            path,
            login,
        )
        .await
    }

    /// The same where the annex has `views`.
    async fn shell_of(
        views: Vec<PluginView>,
        site: &Site,
        path: &str,
        login: Option<&str>,
    ) -> pages::Shell {
        let (state, plugins) = world(views, &serde_json::json!([])).await;
        let person = login.map(|login| {
            let handle = Secret::new("a".repeat(64));
            Person::new(login.to_owned(), handle, None)
        });
        bar_on(&state, site, path, person.as_ref(), &plugins)
    }

    /// An industry with the factory acme and one annex, which has `views` and the list
    /// `menu` for the menu, as somebody reads it who may read acme.
    async fn world(
        views: Vec<PluginView>,
        menu: &serde_json::Value,
    ) -> (std::sync::Arc<State>, Plugins) {
        let hello = serde_json::json!({
            "industry": "2.3.0",
            "interface": crate::INTERFACE_TAG,
            "api": crate::API_VERSION,
            "listen": "127.0.0.1:1",
            "origins": [{
                "host": "industry.example",
                "origin": "http://industry.example",
                "site": "landing",
            }],
            "factories": ["acme"],
            "milestones": ["acme"],
            "adapter": {"label": "Example Forge", "web_host": "forge.example.org"},
        });
        let hello = serde_json::from_value(hello).expect("a hello");
        let state = State::waiting(&hello, Path::new("/nowhere/ui.sock"));
        let annexes = serde_json::json!({"annexes": [{
            "name": "green", "origin": "http://green-view.example", "served": true,
            "view_origin": "http://green-view.example", "pinned": null, "factories": ["acme"],
            "menu": menu,
        }]});
        let none = plugin_views(&state, None, None).await;
        let mut plugins = none.expect("nobody's views");
        plugins.read = crate::views::Read::new(serde_json::from_value(annexes).expect("annexes"));
        plugins.views = views;
        plugins.readable.known = Some(Known {
            factories: ["acme".to_owned()].into(),
            ..Known::default()
        });
        (state, plugins)
    }

    /// The links of its menu, and which one is marked.
    fn ways(shell: pages::Shell) -> Vec<(String, bool)> {
        let entries = shell.entries.into_iter();
        entries.map(|e| (e.href, e.current)).collect()
    }

    async fn links(site: &Site, path: &str, login: Option<&str>) -> Vec<(String, bool)> {
        ways(shell_on(site, path, login).await)
    }

    /// The way to sign in leads to the landing site too, for only there is its page.
    #[tokio::test]
    async fn the_way_in_of_another_site_leads_to_the_landing_site() {
        let host = Site::Host {
            factory: "acme".to_owned(),
        };
        for (site, path, leads) in [
            (Site::Landing, "/", "/signin"),
            (Site::Chat, "/chat", "http://industry.example/signin"),
            (host, "/ticket/7", "http://industry.example/signin"),
        ] {
            let nobody = shell_on(&site, path, None).await;
            assert_eq!(nobody.sign_in.as_deref(), Some(leads), "{path}");
            let person = shell_on(&site, path, Some("person-1")).await;
            assert_eq!(person.sign_in, None, "{path}");
        }
    }

    /// Off the landing site each link leads back to it, those to an annex's
    /// page among them, and the mark stays as it is. A framed view is a link there.
    #[tokio::test]
    async fn the_bar_of_another_site_leads_back_to_the_landing_site() {
        let host = Site::Host {
            factory: "acme".to_owned(),
        };
        for (site, path) in [(Site::Chat, "/chat"), (host, "/ticket/7")] {
            for login in [Some("person-1"), None] {
                let here = links(&Site::Landing, path, login).await;
                assert_eq!(here.iter().any(|(_, marked)| *marked), path == "/chat");
                let there = here.into_iter().map(|(href, marked)| {
                    let own = if href.starts_with('/') {
                        &href
                    } else {
                        "/v/green/wall"
                    };
                    (format!("http://industry.example{own}"), marked)
                });
                assert_eq!(links(&site, path, login).await, there.collect::<Vec<_>>());
            }
        }
        let all = links(&Site::Chat, "/chat", Some("person-1")).await;
        let all: Vec<&str> = all.iter().map(|(href, _)| href.as_str()).collect();
        assert!(
            all.contains(&"http://industry.example/factory/acme"),
            "{all:?}"
        );
        assert!(
            all.contains(&"http://industry.example/v/green/desk?factory=acme"),
            "{all:?}"
        );
        assert!(
            all.contains(&"http://industry.example/v/green/wall"),
            "{all:?}"
        );
    }

    /// The factory of the page is marked by the program's own entry, and nothing else
    /// is: neither an annex's entry to the same factory nor one to the page itself.
    #[tokio::test]
    async fn a_page_of_a_factory_marks_the_programs_own_entry_alone() {
        let host = Site::Host {
            factory: "acme".to_owned(),
        };
        let menu = serde_json::json!([
            {"id": "a", "order": 1, "title": "Of acme", "path": "/factory/acme"},
            {"id": "b", "order": 2, "title": "The ticket", "path": "/f/acme/t/7"},
        ]);
        for (site, path) in [
            (Site::Landing, "/factory/acme"),
            (Site::Landing, "/factory/acme/milestones"),
            (Site::Landing, "/f/acme/t/7"),
            (host, "/ticket/7"),
        ] {
            let (state, plugins) = world(Vec::new(), &menu).await;
            let person = Person::new("person-1".to_owned(), Secret::new("a".repeat(64)), None);
            let shell = bar_on(&state, &site, path, Some(&person), &plugins);
            let of_annex = shell.entries.iter().filter(|e| e.annex.is_some()).count();
            assert_eq!(of_annex, 2, "{path}");
            let shell = of_factory(&state, &site, shell, path, "acme", &plugins);
            let marked = shell.entries.iter().filter(|e| e.current);
            let marked: Vec<_> = marked.map(|e| (e.label.as_str(), &e.annex)).collect();
            assert_eq!(marked, [("acme", &None)], "{path}");
        }
    }

    /// A link opens the very view it stands for: where another plugin of the annex
    /// names one of its views alike there is none, and the other links stay.
    #[tokio::test]
    async fn no_link_leads_to_another_plugin_s_view() {
        let pin = |id: &str| PluginView {
            plugin: "pin".to_owned(),
            ..view(id, false)
        };
        let views = vec![
            view("wall", false),
            view("desk", true),
            pin("desk"),
            view("shelf", false),
            pin("shelf"),
        ];
        let framed = |all: &[(String, bool)]| {
            let to_view = all.iter().filter(|(href, _)| !href.starts_with('/'));
            to_view.count()
        };
        let here = ways(shell_of(views.clone(), &Site::Landing, "/room", Some("person-1")).await);
        assert_eq!(framed(&here), 4, "{here:?}");
        let there = ways(shell_of(views, &Site::Chat, "/chat", Some("person-1")).await);
        let to_view = there.iter().filter(|(href, _)| href.contains("/v/"));
        let to_view: Vec<&str> = to_view.map(|(href, _)| href.as_str()).collect();
        assert_eq!(
            to_view,
            [
                "http://industry.example/v/green/desk?factory=acme",
                "http://industry.example/v/green/wall"
            ]
        );
    }
}
