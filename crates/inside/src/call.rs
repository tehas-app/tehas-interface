//! What the program sends with a call, as far as these endpoints take it
//! (the design's 2.3). Endpoints 1 to 8, 30 and 32 carry no person and no
//! window (the design's 2.4): those arrive with the calls of N2b, which
//! grow this bag. What every call carries is the request id, "made when
//! absent".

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
        }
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
