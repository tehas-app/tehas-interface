//! The sessions as the server crate's router and door ask for them.

use std::fmt;
use std::sync::Arc;

use axum::http::HeaderMap;
use tehas_interface_server::{self as server, Sessions, Unsure};

use crate::{Asked, Exchange, Person, Readers, Reads, Secret, SignIn, Site};

/// One site's sessions: what [`SignIn`] opened there, and no other.
pub struct SiteSessions<E, R> {
    sign_in: Arc<SignIn<E>>,
    site: Site,
    readers: R,
}

/// The server crate's site has another origin than the site of its sessions,
/// or that site holds no session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherOrigin;

impl fmt::Display for OtherOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the site's origin is not the one its sessions are of")
    }
}

impl std::error::Error for OtherOrigin {}

/// A live session of a person. Its id is never printed.
#[derive(Debug)]
pub struct Session {
    pub person: Person,
    pub(crate) id: Secret,
}

impl<E: Exchange, R: Readers> SiteSessions<E, R> {
    /// The sessions of `site`, for the server crate's site made of `given`
    /// and no other. `given.origin` is to be the origin of `site`: the one
    /// says whose cookie is read, and the other which pages may press.
    pub fn new(
        sign_in: Arc<SignIn<E>>,
        site: Site,
        readers: R,
        given: &server::Given,
    ) -> Result<SiteSessions<E, R>, OtherOrigin> {
        if sign_in.here(&site).as_deref() != Some(given.origin.as_str()) {
            return Err(OtherOrigin);
        }
        Ok(SiteSessions {
            sign_in,
            site,
            readers,
        })
    }

    /// `asked` is from before the question that `reads` answers.
    fn judged(&self, session: &Session, reads: Reads, asked: Asked) -> Result<bool, Unsure> {
        match reads {
            Reads::Yes => Ok(true),
            Reads::No => Ok(false),
            Reads::Unsure => Err(Unsure),
            Reads::SignedOut => {
                self.sign_in.end_login(&session.person.login, asked);
                Err(Unsure)
            }
        }
    }
}

impl<E: Exchange, R: Readers> Sessions for SiteSessions<E, R> {
    type Session = Session;

    /// Starts the session's idle time again, as each request does.
    async fn signed_in(&self, headers: &HeaderMap) -> Result<Option<Session>, Unsure> {
        Ok(self.sign_in.session(&self.site, headers))
    }

    fn login<'a>(&self, session: &'a Session) -> &'a str {
        &session.person.login
    }

    /// Leaves the idle time as it is.
    fn live(&self, session: &Session) -> bool {
        self.sign_in.alive(session)
    }

    async fn reads(&self, session: &Session, factory: &str) -> Result<bool, Unsure> {
        let asked = self.sign_in.asked();
        let reads = self.readers.reads(&session.person, factory).await;
        self.judged(session, reads, asked)
    }

    async fn admin(&self, session: &Session) -> Result<bool, Unsure> {
        let asked = self.sign_in.asked();
        let reads = self.readers.admin(&session.person).await;
        self.judged(session, reads, asked)
    }
}
