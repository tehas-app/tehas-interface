//! The sessions as the server crate's router and door ask for them.

use std::sync::Arc;

use axum::http::HeaderMap;
use tehas_interface_server::{Sessions, Unsure};

use crate::{Exchange, Person, Readers, Reads, Secret, SignIn, Site};

/// One site's sessions: what [`SignIn`] opened there, and no other.
pub struct SiteSessions<E, R> {
    sign_in: Arc<SignIn<E>>,
    site: Site,
    readers: R,
}

/// A live session of a person. Its id is never printed.
#[derive(Debug)]
pub struct Session {
    pub person: Person,
    pub(crate) id: Secret,
}

impl<E: Exchange, R: Readers> SiteSessions<E, R> {
    /// The sessions of `site`, for a router of that site alone.
    pub fn new(sign_in: Arc<SignIn<E>>, site: Site, readers: R) -> SiteSessions<E, R> {
        SiteSessions {
            sign_in,
            site,
            readers,
        }
    }

    fn judged(&self, session: &Session, reads: Reads) -> Result<bool, Unsure> {
        match reads {
            Reads::Yes => Ok(true),
            Reads::No => Ok(false),
            Reads::Unsure => Err(Unsure),
            Reads::SignedOut => {
                self.sign_in.auth().end_login(&session.person.login);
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
        let reads = self.readers.reads(&session.person, factory).await;
        self.judged(session, reads)
    }

    async fn admin(&self, session: &Session) -> Result<bool, Unsure> {
        let reads = self.readers.admin(&session.person).await;
        self.judged(session, reads)
    }
}
