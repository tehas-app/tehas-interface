//! The router over the table: the core's routes and their handlers.

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Extension, State};
use axum::http::{Request, StatusCode};
use axum::routing::{MethodRouter, any};
use hyper_util::client::legacy::connect::HttpConnector;
use tehas_interface_routes::{Audience, Kind, Method, Methods, Prefix, Registration, Table, build};
use tehas_interface_server::{BadTable, Binds, Handlers, Refusal, Site};
use tower_service::Service;

use crate::{FakeSite, People, Registered, asks, door_of, given, limits, part, refused, text};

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

#[tokio::test]
async fn a_table_is_taken_whole_or_not_at_all() {
    let site = site(handlers());
    let mut router = site.router();
    let front = || asks("GET", "/", "alice", "");
    assert_eq!(ask(&mut router, front()).await.status(), 404);
    site.serve(table(&routes())).expect("a good table");
    assert_eq!(ask(&mut router, front()).await.status(), 200);

    let unbound = core("/new", &[Method::Get], Audience::Public);
    let refused = site.serve(table(std::slice::from_ref(&unbound)));
    assert_eq!(refused, Err(BadTable::Unbound(Box::new(unbound))));

    let mut readers = door_of("obeya").remove(0);
    readers.prefix = Prefix::parse("/annex/obeya/x/").expect("a prefix");
    let refused = site.serve(table(std::slice::from_ref(&readers)));
    assert_eq!(refused, Err(BadTable::NoFactory(Box::new(readers.clone()))));

    readers.audience = Audience::Public;
    let refused = site.serve(table(std::slice::from_ref(&readers)));
    assert_eq!(refused, Err(BadTable::OpenDoor(Box::new(readers))));

    // Each refused table left the one before.
    assert_eq!(ask(&mut router, front()).await.status(), 200);
    site.serve(table(&[])).expect("an empty table");
    assert_eq!(ask(&mut router, front()).await.status(), 404);
}

/// A door made by hand for every method still forwards only those a door
/// document can name.
#[tokio::test]
async fn a_door_for_any_method_is_not_one_for_every_word() {
    let mut route = door_of("obeya").remove(2);
    route.methods = Methods::Any;
    let site = site(Handlers::new());
    site.serve(table(&[route])).expect("a good table");
    for method in ["TRACE", "OPTIONS", "PURGE"] {
        let request = asks(method, "/annex/obeya/me", "alice", "");
        let answer = ask(&mut site.router(), request).await;
        refused(answer, Refusal::NoRoute, 404, "not-found").await;
    }
}
