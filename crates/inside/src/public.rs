//! Endpoint 32, the public family: a public route of industry's carried to
//! `ui.sock` and back byte for byte (the design's 2.5). `/host/*` keeps its
//! address on a factory's own site, so the words that leave must be the words
//! that came: the method, the path and the headers go as they
//! stand, with no body, of which only the headers of [`PublicRequest::is_stripped`] are
//! left out (the design's 2.3), and the answer comes back as it stands too. The
//! `Host` is the site's own name, under whichever name the people asked for it.

use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use http_body_util::BodyExt;
use hyper::body::{Frame, Incoming};
use hyper::header::{HeaderMap, HeaderName, HeaderValue};
use hyper::{Method, StatusCode};

use crate::error::Error;
use crate::relay::FACTORY_HEADER;

/// The header in which a press of a page names whom the page was drawn for
/// (tehas-app/tehas-interface#149). The program compares it with the session's
/// person and passes it on to nobody.
pub const LOGIN_HEADER: &str = "x-industry-login";

/// The header in which a press of a page names the number of the account that the
/// page was drawn for, where the page has it. The program compares it as it does
/// [`LOGIN_HEADER`], and passes it on to nobody.
pub const ACCOUNT_HEADER: &str = "x-industry-account";

/// The header, `true`, by which the program says to a page that its 409 is for
/// somebody else being signed in than the page's person. It is the program's to say
/// alone, so no answer that it passes on has it.
pub const OTHER_PERSON_HEADER: &str = "x-industry-other-person";

/// The header in which a page gives each of its presses an id, so that one which
/// the browser sends again is known. It is said to the program alone.
pub const PRESS_HEADER: &str = "x-industry-press";

/// The header in which the people's proxy names the address a request came from.
/// It says it to the program alone.
pub const CALLER_HEADER: &str = "x-industry-caller";

/// The header beside it with the proxy's word, which is a secret of the two.
pub const CALLER_WORD: &str = "x-industry-caller-word";

/// The headers of endpoint 32's request that never pass: the person and
/// the window are the program's to say, and a caller cannot send them
/// through a public route (the design's 2.3); [`LOGIN_HEADER`],
/// [`ACCOUNT_HEADER`], [`FACTORY_HEADER`] and [`PRESS_HEADER`] are said to the program alone, and
/// [`CALLER_HEADER`] and [`CALLER_WORD`] too. A visitor's address goes no further,
/// so neither does the one a proxy writes by itself. Every other
/// `x-industry-*` belongs to the caller and goes on.
const STRIPPED: [&str; 9] = [
    "x-industry-person",
    "x-industry-viewer",
    LOGIN_HEADER,
    ACCOUNT_HEADER,
    FACTORY_HEADER,
    PRESS_HEADER,
    CALLER_HEADER,
    CALLER_WORD,
    "x-forwarded-for",
];

/// The headers of endpoint 32's request that the transport owns, and
/// that never ride along either: the client reframes the body it sends
/// (a brought `content-length` or `transfer-encoding` would conflict
/// with the body's real shape), and the `Host` goes as the URI's
/// authority, which is what [`PublicRequest::host`] says it is — a
/// brought one could only disagree with it.
const FRAMING: [&str; 6] = [
    "content-length",
    "transfer-encoding",
    "connection",
    "keep-alive",
    "upgrade",
    "host",
];

/// Whether `host` is a `Host` as browsers write one: a name of letters,
/// digits, `-` and `.`, and behind a `:` a port in digits, if any.
pub fn is_host(host: &str) -> bool {
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'.';
    let digits = |port: &str| {
        (1..=5).contains(&port.len())
            && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u16>().is_ok()
    };
    !name.is_empty() && name.bytes().all(plain) && port.is_none_or(digits)
}

/// The header by which industry's proxy marks an answer as its own. It is
/// the proxy's to say alone, so no answer of the public family has it.
const PROXY_STATUS: HeaderName = HeaderName::from_static("proxy-status");

/// Takes out of `headers`, an answer's own or those after its body, what is
/// not the answer's to say to the people: [`PROXY_STATUS`] and
/// [`OTHER_PERSON_HEADER`], as often as they are there.
pub(crate) fn clear(headers: &mut HeaderMap) {
    headers.remove(PROXY_STATUS);
    headers.remove(OTHER_PERSON_HEADER);
}

/// One public call, as the people's listener received it.
pub struct PublicRequest {
    /// The method, as it came: this family is `ANY` (the design's 2.4).
    pub method: Method,
    /// The site's own name, as `hello` has it, also where a browser asked for
    /// another name of the people's proxy's. It leaves as the request's
    /// authority (the design's 2.5), and the socket itself is the same
    /// wherever it is.
    pub host: String,
    /// The industry route, its path with its leading `/` and its query:
    /// `/host/ticket/5`, `/host/bridge.json?v=1`. It leaves under the
    /// family's own head, `/v1/public`.
    pub path: String,
    /// The headers as they came, their values the bytes of the wire: a
    /// header value is bytes, not text, and one that is no UTF-8 goes on
    /// whole like every other (the design's 2.5). What is the program's alone is stripped
    /// by the client; the rest go as they stand, and the `x-request-id`
    /// is made when none came (the design's 2.3).
    pub headers: Vec<(String, Vec<u8>)>,
}

impl PublicRequest {
    /// A call with no headers of its own.
    pub fn new(method: Method, host: impl Into<String>, path: impl Into<String>) -> PublicRequest {
        PublicRequest {
            method,
            host: host.into(),
            path: path.into(),
            headers: Vec::new(),
        }
    }

    /// The headers of the call, as the people's listener received them.
    /// What is the program's alone is stripped on the way, whatever the
    /// caller brings, and so are the framing and connection headers —
    /// those belong to the transport between this client and industry,
    /// which remakes them from what it actually sends (the design's
    /// 2.3). The rest go on whole.
    pub fn headers(mut self, headers: Vec<(String, Vec<u8>)>) -> PublicRequest {
        self.headers = headers;
        self
    }

    /// Whether a header of a public call is one of those this family
    /// strips (the design's 2.3). Public where the fake's tests check the
    /// same rule from the other side.
    pub fn is_stripped(name: &str) -> bool {
        STRIPPED.iter().any(|s| name.eq_ignore_ascii_case(s))
    }

    /// Whether a header of a public call is one the transport owns: it
    /// never rides, whatever the caller brings — see [`FRAMING`] for the
    /// list and the why. Public for the same test reason as
    /// [`is_stripped`](PublicRequest::is_stripped).
    pub fn is_framing(name: &str) -> bool {
        FRAMING.iter().any(|s| name.eq_ignore_ascii_case(s))
    }
}

/// The answer of the public family: as it stands, but for `proxy-status`,
/// which is industry's proxy's own word, and [`OTHER_PERSON_HEADER`], which is the
/// program's. Neither is in an answer, before the body or after it. The statuses the pages
/// read pass — 403, 404, 409, 423, 429 (the design's 2.6) — and so does a
/// 5xx with its words. No answer at all is the quiet one, which the caller
/// draws plain.
#[derive(Debug)]
pub struct PublicResponse {
    /// The status, as industry answered it.
    pub status: StatusCode,
    /// The headers, lowercased as hyper reads them, in the order of its
    /// map (the wire's order is the map's to keep or lose — nothing of
    /// this family reads order), with their values as the bytes industry
    /// wrote: a value that is no UTF-8 — a Latin-1
    /// `content-disposition`, say — reaches the page and is not silently
    /// dropped (the design's 2.5, byte for byte). The framing headers
    /// are the transport's to remake on the way out; the rest of them
    /// are the route's own.
    pub headers: Vec<(String, HeaderValue)>,
    /// The body, streaming: read it chunk by chunk and pass each on.
    pub body: PublicBody,
}

/// The body of a public answer, taken chunk by chunk (the design's 2.2:
/// bodies are streamed, not buffered).
///
/// It is also a body of the transport: [`hyper::body::Body`] is
/// implemented here, forwarding frame by frame from the `Incoming` of the
/// answer, so a caller that has the people's listener in front of it can
/// hand an answer on without holding any of these futures across its own
/// polls.
#[derive(Debug)]
pub struct PublicBody {
    body: Incoming,
}

impl hyper::body::Body for PublicBody {
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Error>>> {
        let this = self.get_mut();
        match Pin::new(&mut this.body).poll_frame(cx) {
            Poll::Ready(Some(Ok(frame))) => match frame.into_trailers() {
                Ok(mut trailers) => {
                    clear(&mut trailers);
                    let left = (!trailers.is_empty()).then(|| Frame::trailers(trailers));
                    Poll::Ready(left.map(Ok))
                }
                Err(frame) => Poll::Ready(Some(Ok(frame))),
            },
            Poll::Ready(Some(Err(e))) => Poll::Ready(Some(Err(Error::Quiet(format!(
                "the answer broke off: {e}"
            ))))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl PublicBody {
    pub(crate) fn new(body: Incoming) -> PublicBody {
        PublicBody { body }
    }

    /// The next chunk of the body, None when it ended. A body that dies
    /// midway is quiet, like every unanswer (the design's 2.6): the page
    /// keeps what arrived and says industry stopped answering.
    pub async fn next_chunk(&mut self) -> Result<Option<Bytes>, Error> {
        match self.body.frame().await {
            Some(Ok(frame)) => match frame.into_data() {
                Ok(chunk) => Ok(Some(chunk)),
                Err(_) => Ok(None), // a trailers-only frame: the body is done
            },
            Some(Err(e)) => Err(Error::Quiet(format!("the answer broke off: {e}"))),
            None => Ok(None),
        }
    }

    /// The whole body at once, for the caller that truly must hold it
    /// whole. The pass-through does not: it hands on chunk by chunk.
    pub async fn bytes(mut self) -> Result<Bytes, Error> {
        let mut whole = Vec::new();
        while let Some(chunk) = self.next_chunk().await? {
            whole.extend_from_slice(&chunk);
        }
        Ok(Bytes::from(whole))
    }
}
