//! The router over the table: the core's routes and their handlers.

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Extension, State};
use axum::http::{Request, StatusCode};
use axum::routing::{MethodRouter, any};
use hyper_util::client::legacy::connect::HttpConnector;
use tehas_interface_routes::{Audience, Kind, Method, Prefix, Registration, Table, build};
use tehas_interface_server::{BadTable, Binds, Handlers, Refusal, Site};
use tower_service::Service;

use crate::{FakeSite, People, Registered, asks, given, limits, part, refused, text};

fn core(prefix: &str, methods: &[Method], audience: Audience) -> Registration {
    Registration {
        prefix: Prefix::parse(prefix).expect(prefix),
        part: part("industry"),
        kind: Kind::Core,
        methods: methods.iter().copied().collect(),
        audience,
        stream: false,
    }
}

/// A handler as industry writes them, with its state in it.
fn says(words: &'static str) -> MethodRouter {
    async fn page(State(words): State<&'static str>, Extension(binds): Extension<Binds>) -> String {
        format!("{words} {}", binds.get("factory").unwrap_or("-"))
    }
    any(page).with_state(words)
}

fn site(handlers: Handlers) -> Arc<FakeSite> {
    let site = Site::new(
        People::default(),
        Registered::default(),
        HttpConnector::new(),
        given(limits()),
        handlers,
    );
    Arc::new(site.expect("the site's origin"))
}

fn table(routes: &[Registration]) -> Table {
    build(routes.to_vec()).expect("a table")
}

async fn ask(router: &mut Router, request: Request<Body>) -> axum::response::Response {
    router.call(request).await.expect("an answer")
}

fn routes() -> [Registration; 4] {
    use Method::{Get, Head, Post};
    [
        core("/", &[Get, Head], Audience::Public),
        core("/factory/{factory}", &[Get], Audience::RepositoryReaders),
        core("/auth/", &[Get, Post], Audience::Public),
        core("/auth/take", &[Get], Audience::SignedIn),
    ]
}

fn handlers() -> Handlers {
    let words = ["front", "factory", "auth", "take"];
    let both = routes().into_iter().zip(words);
    both.fold(Handlers::new(), |h, (route, words)| {
        h.bind(route, says(words))
    })
}

#[tokio::test]
async fn a_handler_gets_the_requests_its_route_names() {
    let site = site(handlers());
    site.serve(table(&routes())).expect("a good table");
    let mut router = site.router();
    let asked = [
        ("GET", "/", 200, "front -"),
        ("GET", "/factory/f1", 200, "factory f1"),
        ("GET", "/auth/take", 200, "take -"),
        ("POST", "/auth/take", 200, "auth -"),
        ("GET", "/auth/any/thing", 200, "auth -"),
    ];
    for (method, path, status, words) in asked {
        let answer = ask(&mut router, asks(method, path, "alice", "")).await;
        assert_eq!(answer.status(), status, "{method} {path}");
        assert_eq!(text(answer).await, words, "{method} {path}");
    }
    for (method, path) in [("HEAD", "/factory/f1"), ("POST", "/"), ("GET", "/nope")] {
        let answer = ask(&mut router, asks(method, path, "alice", "")).await;
        assert_eq!(answer.status(), 404, "{method} {path}");
    }
    let answer = ask(&mut router, asks("GET", "/auth/../factory/f1", "alice", "")).await;
    refused(answer, Refusal::Unplain, 400, "bad-request").await;
}

#[tokio::test]
async fn a_bound_route_is_held_to_its_audience() {
    let site = site(handlers());
    site.serve(table(&routes())).expect("a good table");
    let answer = ask(&mut site.router(), asks("GET", "/factory/f1", "bob", "")).await;
    refused(answer, Refusal::NotReader, 403, "forbidden").await;

    async fn way_in(Extension(refusal): Extension<Refusal>) -> (StatusCode, String) {
        (refusal.status(), format!("a page: {}", refusal.title()))
    }
    async fn other(request: Request<Body>) -> String {
        format!("industry's {}", request.uri())
    }
    let with_pages = handlers().refused(any(way_in)).otherwise(any(other));
    let site = self::site(with_pages);
    site.serve(table(&routes())).expect("a good table");
    let mut router = site.router();
    let mut nobody = asks("GET", "/factory/f1", "alice", "");
    nobody.headers_mut().remove("cookie");
    let answer = ask(&mut router, nobody).await;
    assert_eq!(answer.status(), 401);
    assert_eq!(text(answer).await, "a page: sign in first");
    let answer = ask(&mut router, asks("GET", "/nope?a=1", "alice", "")).await;
    assert_eq!(text(answer).await, "industry's /nope?a=1");
    let answer = ask(&mut router, asks("GET", "/annex/nope", "alice", "")).await;
    refused(answer, Refusal::NoRoute, 404, "not-found").await;
}

/// Nobody here can say that a repository is public, so a route that follows
/// its repository opens to its readers alone, and never without a sign-in.
#[tokio::test]
async fn a_route_that_follows_its_repository_is_held_as_a_private_ones() {
    let route = core(
        "/factory/{factory}",
        &[Method::Get],
        Audience::FollowsRepository,
    );
    let site = site(Handlers::new().bind(route.clone(), says("factory")));
    site.serve(table(&[route])).expect("a good table");
    let mut router = site.router();
    let answer = ask(&mut router, asks("GET", "/factory/f1", "alice", "")).await;
    assert_eq!(text(answer).await, "factory f1");
    let answer = ask(&mut router, asks("GET", "/factory/f1", "bob", "")).await;
    refused(answer, Refusal::NotReader, 403, "forbidden").await;
    let mut nobody = asks("GET", "/factory/f1", "alice", "");
    nobody.headers_mut().remove("cookie");
    let answer = ask(&mut router, nobody).await;
    assert_eq!(answer.status(), 401);
}

#[tokio::test]
async fn a_table_is_taken_whole_or_not_at_all() {
    let site = site(handlers());
    let mut router = site.router();
    let front = || asks("GET", "/", "alice", "");
    assert_eq!(ask(&mut router, front()).await.status(), 404);
    site.serve(table(&routes())).expect("a good table");
    assert_eq!(ask(&mut router, front()).await.status(), 200);

    let unbound = core("/new", &[Method::Get], Audience::Public);
    let more: Vec<_> = routes().into_iter().chain([unbound.clone()]).collect();
    let refused = site.serve(table(&more));
    assert_eq!(refused, Err(BadTable::Unbound(Box::new(unbound))));

    for audience in [Audience::RepositoryReaders, Audience::FollowsRepository] {
        let readers = core("/new", &[Method::Get], audience);
        let bound = self::site(Handlers::new().bind(readers.clone(), says("new")));
        let refused = bound.serve(table(std::slice::from_ref(&readers)));
        assert_eq!(refused, Err(BadTable::NoFactory(Box::new(readers))));
    }

    let fewer = site.serve(table(&routes()[1..]));
    let front_route = Box::new(routes()[0].clone());
    assert_eq!(fewer, Err(BadTable::Extra(front_route)));

    // Each refused table left the one before.
    assert_eq!(ask(&mut router, front()).await.status(), 200);
}

#[test]
fn a_binding_that_is_never_called_is_refused() {
    let [front, ..] = routes();
    let twice = handlers().bind(front.clone(), says("again"));
    let refused = site(twice).serve(table(&routes()));
    assert_eq!(refused, Err(BadTable::Repeated(Box::new(front.clone()))));

    // The same paths for other people are another route.
    let other = Registration {
        audience: Audience::SignedIn,
        ..front
    };
    let refused = site(handlers().bind(other.clone(), says("x"))).serve(table(&routes()));
    assert_eq!(refused, Err(BadTable::Extra(Box::new(other))));

    let door = crate::door_of("obeya").remove(0);
    let site = self::site(Handlers::new().bind(door.clone(), says("x")));
    let refused = site.serve(table(std::slice::from_ref(&door)));
    assert_eq!(refused, Err(BadTable::Extra(Box::new(door))));

    // An annex that was taken out, and its view with it.
    let view = Registration {
        kind: Kind::AnnexView,
        part: part("obeya"),
        ..core("/view/", &[Method::Get], Audience::SignedIn)
    };
    let site = self::site(Handlers::new().bind(view.clone(), says("view")));
    site.serve(table(&[view])).expect("with the view");
    site.serve(table(&[])).expect("and without it");
}
