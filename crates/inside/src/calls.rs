//! Every call this client can make, in one list. A test asks each function of
//! [`Inside`](crate::Inside) and holds what leaves it against the list, both
//! ways: a call that is not in it fails, and so does a line no function asks. A
//! build with debug assertions, as every test's is, also stops at any call that
//! is not in the list, whoever makes it.

use hyper::Request;

/// One call of the internal API. The number is the design's (2.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Endpoint {
    pub number: u8,
    /// The method, or `ANY` of a call that goes with whatever method it is
    /// given. A call with a few methods has a line for each.
    pub method: &'static str,
    /// The path, with no query. `{f}` is a factory's name, `{n}` a ticket's
    /// number and `{annex}` an annex's name, one segment each. `{*rest}` is all that follows.
    pub path: &'static str,
}

const fn call(number: u8, method: &'static str, path: &'static str) -> Endpoint {
    Endpoint {
        number,
        method,
        path,
    }
}

pub(crate) const PRESS_MILESTONE: Endpoint = call(18, "POST", "/v1/f/{f}/milestones");
pub(crate) const ACT_ON_TICKET: Endpoint = call(20, "POST", "/v1/f/{f}/ticket/{n}/act");
pub(crate) const SAY: Endpoint = call(21, "POST", "/v1/f/{f}/say");
pub(crate) const PRESS_WAIT: Endpoint = call(22, "POST", "/v1/f/{f}/waits");
pub(crate) const MOVE_QUEUE: Endpoint = call(23, "POST", "/v1/f/{f}/queue");
pub(crate) const TAKE_CONTROL: Endpoint = call(24, "POST", "/v1/f/{f}/control");

const RELAY: &str = "/v1/relay/{annex}/{*rest}";

/// Every call this client can make, by its number.
pub const CALLS: &[Endpoint] = &[
    call(1, "GET", "/v1/hello"),
    call(2, "GET", "/v1/status"),
    call(3, "GET", "/v1/usage"),
    call(4, "GET", "/v1/live"),
    call(5, "GET", "/v1/known"),
    call(6, "GET", "/v1/activity"),
    call(8, "GET", "/v1/line"),
    call(9, "GET", "/v1/factories"),
    call(10, "GET", "/v1/f/{f}/milestones"),
    call(11, "GET", "/v1/f/{f}/releases"),
    call(12, "GET", "/v1/f/{f}/ticket/{n}"),
    call(13, "GET", "/v1/f/{f}/ticket/{n}/events"),
    call(14, "GET", "/v1/f/{f}/lines"),
    call(15, "GET", "/v1/f/{f}/events"),
    call(16, "GET", "/v1/f/{f}/queue"),
    call(17, "GET", "/v1/f/{f}/waits"),
    PRESS_MILESTONE,
    ACT_ON_TICKET,
    SAY,
    PRESS_WAIT,
    MOVE_QUEUE,
    TAKE_CONTROL,
    call(25, "POST", "/v1/people/link"),
    call(26, "POST", "/v1/people/exchange"),
    call(27, "GET", "/v1/people/reads/{f}"),
    call(28, "DELETE", "/v1/people"),
    call(29, "POST", "/v1/people/frame"),
    call(30, "GET", "/v1/annexes"),
    call(32, "ANY", "/v1/public/{*rest}"),
    call(33, "GET", RELAY),
    call(33, "POST", RELAY),
    call(33, "PUT", RELAY),
    call(33, "PATCH", RELAY),
    call(33, "DELETE", RELAY),
    call(34, "GET", "/v1/f/{f}/held"),
];

/// Stops a build with debug assertions at a call that is not in [`CALLS`]. Each
/// way to the socket asks this first.
pub(crate) fn listed<B>(request: &Request<B>) {
    debug_assert!(
        CALLS.iter().any(|line| line.is_of(request)),
        "a call that is not in CALLS"
    );
}

impl Endpoint {
    fn is_of<B>(&self, request: &Request<B>) -> bool {
        let mut path = request.uri().path().split('/');
        let mut same = true;
        for part in self.path.split('/') {
            if part == "{*rest}" {
                path.by_ref().for_each(drop);
                break;
            }
            let here = path.next();
            same &= here == Some(part) || (part.starts_with('{') && here.is_some());
        }
        same && path.next().is_none() && ["ANY", request.method().as_str()].contains(&self.method)
    }
}
