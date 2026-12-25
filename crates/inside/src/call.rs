//! What the program sends with a call (the design's 2.3): the request id
//! with every call, "made when absent", and the person and the window with
//! the calls the design's 2.4 names them for. A person or a window in the
//! bag of any other call is not sent.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// The words one call carries along. All are None of a call that names
/// nothing of its own: the client then makes what must be there and sends
/// only what must.
#[derive(Clone, Debug, Default)]
pub struct Call {
    /// The request id to send. None: the client makes one (the design's
    /// 2.3). A call that came in through the people's listener brings the
    /// id its log knows it by, so the two logs name one request.
    pub request_id: Option<String>,
    /// Who the call is for, sent as `x-industry-person`. None, nobody is
    /// signed in: a read goes with no such header, since the pages of a
    /// public repository, all but its chat, are open to all.
    pub person: Option<PersonHandle>,
    /// The window that asks, sent as `x-industry-viewer`: the id a page
    /// makes for itself. It names a window, never a person, and industry
    /// checks its shape.
    pub window: Option<String>,
    /// Whose share of the places a read of this call takes. It is not sent.
    pub share: Share,
}

/// Whose share of the places of the reads a call is counted against.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Share {
    /// That of all together who are not signed in.
    #[default]
    Visitors,
    /// That of a person: one text for all their sign-ins.
    Person(String),
    /// None: the program asks for itself, for whoever comes.
    Program,
}

impl Call {
    /// A call that names nothing: the request id is made.
    pub fn none() -> Call {
        Call::default()
    }

    /// A call that carries the id a people's request came in with.
    pub fn with_request_id(request_id: impl Into<String>) -> Call {
        Call {
            request_id: Some(request_id.into()),
            ..Call::default()
        }
    }

    /// The same call, for `person`.
    pub fn person(mut self, person: PersonHandle) -> Call {
        self.person = Some(person);
        self
    }

    /// `answer`, or for a call with no person what `nobodys` leaves of it.
    pub(crate) fn kept<T>(&self, answer: T, nobodys: impl FnOnce(T) -> T) -> T {
        match self.person {
            Some(_) => answer,
            None => nobodys(answer),
        }
    }

    /// The same call, from `window`.
    pub fn window(mut self, window: impl Into<String>) -> Call {
        self.window = Some(window.into());
        self
    }

    /// The same call, counted against `share`.
    pub fn share(mut self, share: Share) -> Call {
        self.share = share;
        self
    }
}

/// The random handle industry gave for a person at sign-in (the design's
/// 3.2). Whoever sends it acts as that person, so it is never printed:
/// `Debug` shows `PersonHandle(..)`, and there is no `Display`.
#[derive(Clone, PartialEq, Eq)]
pub struct PersonHandle(String);

impl PersonHandle {
    /// Holds `handle`.
    pub fn new(handle: impl Into<String>) -> PersonHandle {
        PersonHandle(handle.into())
    }

    /// The handle, for the places that send it or keep it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PersonHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PersonHandle(..)")
    }
}

/// The id to send: the one the call brought, or a made one. The shape is
/// the program's own — no rule asks for the shape of a `x-request-id`
/// industry will only log (the design's 2.3) — and it reads the same in
/// both logs beside the time it was made.
pub(crate) fn request_id(call: &Call) -> String {
    match &call.request_id {
        Some(id) => id.clone(),
        None => {
            static MADE: AtomicU64 = AtomicU64::new(1);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            format!("i-{nanos}-{}", MADE.fetch_add(1, Ordering::Relaxed))
        }
    }
}
