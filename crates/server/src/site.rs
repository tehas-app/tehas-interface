//! One site: its table, who may ask each route, and who answers it.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock};

use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderMap, Method, Uri};
use axum::response::Response;
use axum::routing::MethodRouter;
use hyper_util::client::legacy::connect::Connect;
use tehas_interface_routes::{Audience, Found, Kind, Registration, Table, is_plain};
use tower_service::Service;

use crate::door::{Door, Pass};
use crate::headers::changes;
use crate::stream::Watch;
use crate::{BadOrigin, Given, Plant, Plants, Refusal, Sessions, Unsure};

/// What each `{name}` of the route's prefix stands for, in order, as the
/// path spells it. It is in the extensions of a handler's request, where
/// axum's own `Path` finds nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Binds(Vec<(String, String)>);

impl Binds {
    /// What `{name}` stands for.
    pub fn get(&self, name: &str) -> Option<&str> {
        let bound = self.0.iter().find(|(n, _)| n == name);
        bound.map(|(_, got)| got.as_str())
    }
}

/// Who answers the routes that are not a door's. A registration names no
/// handler, so a handler is bound to the whole registration. Each is a
/// [`MethodRouter`] with its state in it, as
/// `axum::routing::any(page).with_state(app)`.
#[derive(Clone, Default)]
pub struct Handlers {
    bound: BTreeMap<Registration, MethodRouter>,
    /// A route that was bound twice.
    repeated: Option<Registration>,
    refused: Option<MethodRouter>,
    otherwise: Option<MethodRouter>,
}

impl Handlers {
    pub fn new() -> Handlers {
        Handlers::default()
    }

    /// `handler` answers `route`. It is called only for the methods and the
    /// audience the route names. A route bound twice, and a core route bound
    /// that is not in the table, are refused with the table.
    pub fn bind(mut self, route: Registration, handler: MethodRouter) -> Handlers {
        if self.bound.insert(route.clone(), handler).is_some() {
            self.repeated = Some(route);
        }
        self
    }

    /// `handler` answers who may not ask a bound route, with the [`Refusal`]
    /// among the request's extensions: a page's way to the sign-in. Without
    /// it, and at a door always, the refusal is a problem.
    pub fn refused(mut self, handler: MethodRouter) -> Handlers {
        self.refused = Some(handler);
        self
    }

    /// `handler` answers what no route does, but for paths under `/annex/`.
    /// Nothing was checked before it. Without it that is a problem, 404.
    pub fn otherwise(mut self, handler: MethodRouter) -> Handlers {
        self.otherwise = Some(handler);
        self
    }
}

/// Why a table is not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadTable {
    /// No handler is bound to this route, and it is no door's.
    Unbound(Box<Registration>),
    /// A handler is bound to this route and would never be called: the table
    /// does not hold it, or it is a door's. An annex's view may be missing,
    /// as annexes come and go.
    Extra(Box<Registration>),
    /// Two handlers are bound to this route.
    Repeated(Box<Registration>),
    /// The route is for a repository's readers, or follows the repository,
    /// and neither its prefix nor the site ([`Site::of_factory`]) names a
    /// factory, so nobody could be let in.
    NoFactory(Box<Registration>),
}

/// One web origin: its table, its handlers and its door.
pub struct Site<S, P, C> {
    sessions: S,
    plants: P,
    door: Door<C>,
    handlers: Handlers,
    /// The factory whose own site this is, and none on a site of them all.
    factory: Option<String>,
    table: RwLock<Arc<Table>>,
}

impl<S, P, C> Site<S, P, C>
where
    S: Sessions,
    P: Plants,
    C: Connect + Clone + Send + Sync + 'static,
{
    /// A site with no route yet. `connector` is what reaches the plants, so
    /// it holds the rules of where their requests may go. It refuses an
    /// origin that is not as a browser writes it.
    pub fn new(
        sessions: S,
        plants: P,
        connector: C,
        given: Given,
        handlers: Handlers,
    ) -> Result<Site<S, P, C>, BadOrigin> {
        let none = tehas_interface_routes::build([]).expect("no route clashes with none");
        Ok(Site {
            sessions,
            plants,
            door: Door::new(connector, given)?,
            handlers,
            factory: None,
            table: RwLock::new(Arc::new(none)),
        })
    }

    /// The same site as one factory's own, as its host site is: the host
    /// names the factory and no path does. A route here that is for a
    /// repository's readers, or follows the repository, and has no
    /// `{factory}` in its prefix is held for this factory's.
    pub fn of_factory(self, factory: String) -> Site<S, P, C> {
        Site {
            factory: Some(factory),
            ..self
        }
    }

    /// Takes `table` in place of the one before, from the next request on:
    /// at start, and when a plant's door document changes. A refused table
    /// leaves the one before.
    pub fn serve(&self, table: Table) -> Result<(), BadTable> {
        if let Some(route) = &self.handlers.repeated {
            return Err(BadTable::Repeated(Box::new(route.clone())));
        }
        let extra = |route: &&Registration| match route.kind {
            Kind::Core => !table.routes().contains(route),
            Kind::Door => true,
            Kind::AnnexView => false,
        };
        if let Some(route) = self.handlers.bound.keys().find(extra) {
            return Err(BadTable::Extra(Box::new(route.clone())));
        }
        for route in table.routes() {
            let bad = if route.kind != Kind::Door && !self.handlers.bound.contains_key(route) {
                BadTable::Unbound
            } else if matches!(
                route.audience,
                Audience::RepositoryReaders | Audience::FollowsRepository
            ) && self.factory.is_none()
                && !route.prefix.names("factory")
            {
                BadTable::NoFactory
            } else {
                continue;
            };
            return Err(bad(Box::new(route.clone())));
        }
        *self.table.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(table);
        Ok(())
    }

    /// The table served now.
    fn table(&self) -> Arc<Table> {
        Arc::clone(&self.table.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// The router of this site. It reads the whole path from the site's
    /// root, so it is merged or used as a fallback, never nested under a
    /// prefix.
    pub fn router(self: &Arc<Self>) -> Router {
        let site = Arc::clone(self);
        Router::new().fallback(move |request: Request| {
            let site = Arc::clone(&site);
            async move { site.answer(request).await }
        })
    }

    async fn answer(self: Arc<Self>, request: Request) -> Response {
        let uri = request.uri().clone();
        let path = uri.path();
        if !is_plain(path) {
            return self.door.own(Refusal::Unplain);
        }
        let table = self.table();
        let answer = match table.find(request.method().as_str(), path) {
            Some(found) if found.route.kind == Kind::Door => self.through(found, request).await,
            Some(found) => self.call(found, request).await,
            None if path.starts_with("/annex/") => {
                // What is registered is told only to who is signed in.
                let person = self.person(request.headers()).await;
                Err(person.err().unwrap_or(Refusal::NoRoute))
            }
            None => match &self.handlers.otherwise {
                Some(handler) => Ok(run(handler, request).await),
                None => Err(Refusal::NoRoute),
            },
        };
        answer.unwrap_or_else(|refusal| self.door.own(refusal))
    }

    /// A bound route.
    async fn call(&self, found: Found<'_>, mut request: Request) -> Result<Response, Refusal> {
        let handler = self.handlers.bound.get(found.route);
        let handler = handler.ok_or(Refusal::NoRoute)?;
        let may = match found.route.audience {
            Audience::Public => Ok(()),
            audience => match self.person(request.headers()).await {
                Ok(person) => self.allow(&person, audience, self.factory(&found)).await,
                Err(refusal) => Err(refusal),
            },
        };
        match (may, &self.handlers.refused) {
            (Ok(()), _) => {
                let own = |(name, got): &(&str, &str)| ((*name).to_owned(), (*got).to_owned());
                let binds = Binds(found.binds.iter().map(own).collect());
                request.extensions_mut().insert(binds);
                Ok(run(handler, request).await)
            }
            (Err(refusal), Some(refused)) => {
                request.extensions_mut().insert(refusal);
                Ok(run(refused, request).await)
            }
            (Err(refusal), None) => Err(refusal),
        }
    }

    /// A door's route.
    async fn through(
        self: &Arc<Self>,
        found: Found<'_>,
        request: Request,
    ) -> Result<Response, Refusal> {
        let route = found.route;
        let person = Arc::new(self.person(request.headers()).await?);
        self.allow(&person, route.audience, self.factory(&found))
            .await?;
        if changes(request.method()) && !self.door.came_from_here(request.headers()) {
            return Err(Refusal::Elsewhere);
        }
        let plant = self.plants.plant(&route.part).ok_or(Refusal::NoRoute)?;
        let pass = Pass {
            route,
            plant: &plant,
            login: self.sessions.login(&person),
        };
        let reading = Reading {
            site: Arc::clone(self),
            person: Arc::clone(&person),
            method: request.method().clone(),
            uri: request.uri().clone(),
            route: route.clone(),
            plant: plant.clone(),
        };
        let (parts, body) = request.into_parts();
        self.door.forward(pass, &parts, body, reading).await
    }

    /// The factory a request is about: the one its path names, and else the
    /// one whose own site this is.
    fn factory<'a>(&'a self, found: &Found<'a>) -> Option<&'a str> {
        let bound = found.binds.iter().find(|(name, _)| *name == "factory");
        bound.map(|(_, got)| *got).or(self.factory.as_deref())
    }

    async fn person(&self, headers: &HeaderMap) -> Result<S::Session, Refusal> {
        match self.sessions.signed_in(headers).await {
            Ok(Some(person)) => Ok(person),
            Ok(None) => Err(Refusal::SignIn),
            Err(Unsure) => Err(Refusal::Unsure),
        }
    }

    /// Whether the person is of the route's audience.
    async fn allow(
        &self,
        person: &S::Session,
        audience: Audience,
        factory: Option<&str>,
    ) -> Result<(), Refusal> {
        let (may, refusal) = match audience {
            Audience::Public | Audience::SignedIn => return Ok(()),
            // [`Sessions`] cannot say yet that a repository is public, so a
            // route that follows its repository is held as a private one's:
            // for its readers, signed in.
            Audience::RepositoryReaders | Audience::FollowsRepository => {
                let factory = factory.ok_or(Refusal::NotReader)?;
                let reads = self.sessions.reads(person, factory).await;
                (reads, Refusal::NotReader)
            }
            Audience::Admins => (self.sessions.admin(person).await, Refusal::NotAdmin),
        };
        match may {
            Ok(true) => Ok(()),
            Ok(false) => Err(refusal),
            Err(Unsure) => Err(Refusal::Unsure),
        }
    }
}

async fn run(handler: &MethodRouter, request: Request) -> Response {
    let Ok(answer) = handler.clone().call(request).await;
    answer
}

/// A person who reads a stream, and what it was opened by.
struct Reading<S: Sessions, P, C> {
    site: Arc<Site<S, P, C>>,
    person: Arc<S::Session>,
    method: Method,
    uri: Uri,
    route: Registration,
    plant: Plant,
}

impl<S, P, C> Watch for Reading<S, P, C>
where
    S: Sessions,
    P: Plants,
    C: Connect + Clone + Send + Sync + 'static,
{
    fn live(&self) -> bool {
        self.site.sessions.live(&self.person)
    }

    /// Whether the same request would now go to the same plant by the same
    /// registration, and the person may still make it. After any change the
    /// browser connects again, and is judged by what holds then.
    async fn allowed(&self) -> bool {
        let table = self.site.table();
        let Some(found) = table.find(self.method.as_str(), self.uri.path()) else {
            return false;
        };
        let plant = self.site.plants.plant(&self.route.part);
        if *found.route != self.route || plant.as_ref() != Some(&self.plant) {
            return false;
        }
        let may = self
            .site
            .allow(&self.person, self.route.audience, self.site.factory(&found));
        may.await.is_ok()
    }
}

impl fmt::Display for BadTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (route, why) = match self {
            BadTable::Unbound(route) => (route, "has no handler"),
            BadTable::Extra(route) => (route, "has a handler that would never be called"),
            BadTable::Repeated(route) => (route, "has two handlers"),
            BadTable::NoFactory(route) => (
                route,
                "goes by a factory's repository, and nothing names one",
            ),
        };
        write!(f, "{} of {} {why}", route.prefix, route.part)
    }
}

impl std::error::Error for BadTable {}
