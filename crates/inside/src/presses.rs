//! What a signed-in person presses, 18 and 20 to 24 (the design's 2.4). Each
//! names the person, and 21 to 24 the window too.
//!
//! A press changes something, so what sets these calls apart is what is known
//! of one that went wrong:
//!
//! - each goes out once, on a connection of its own, and is never tried again
//!   here: a press that was sent twice could be done twice;
//! - [`PressError`] keeps apart a press of which nothing was done and one of
//!   which that is not known;
//! - the body is the JSON the page wrote and the answer the JSON its script
//!   reads. Both go on as they were written, so a field more in either changes
//!   nothing here;
//! - the contract of industry's answers: a 4xx, or a 503 with a title, means that
//!   nothing was done. Whatever may have begun is a 502 or a 504, whose title
//!   says what to do;
//! - no error says a word of what was sent or answered, but for a status.

use std::fmt;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::header::{CONTENT_TYPE, HeaderValue};
use hyper::{Request, StatusCode};

use crate::call::{self, Call};
use crate::calls::{
    ACT_ON_TICKET, Endpoint, MOVE_QUEUE, PRESS_MILESTONE, PRESS_WAIT, SAY, TAKE_CONTROL,
};
use crate::client::{Inside, X_REQUEST_ID, carried, is_name, person, window};
use crate::error;
use crate::people::is_shown;

/// The most bytes of a press's body, but for [`ACT_BODY_MAX`].
pub const PRESS_BODY_MAX: usize = 64 << 10;
/// The most bytes of the body of 20, which can hold a text for the logbook:
/// 60,000 characters, each written as JSON's longest escape. Industry holds
/// every other act on a ticket to [`PRESS_BODY_MAX`].
pub const ACT_BODY_MAX: usize = 60_000 * 12 + PRESS_BODY_MAX;
/// How long a press may take, from the connection to the last byte of the
/// answer. Industry may need 120 seconds for one at the code host.
const PRESS_LIMIT: Duration = Duration::from_secs(150);

/// The longest answer that is read, as long as a read's.
const ANSWER_MAX: usize = 64 << 20;
/// The most characters of a sentence that is shown. It can quote the code host.
const TITLE_MAX: usize = 1000;
/// The longest key of 21, in bytes, as industry has it.
const KEY_MAX: usize = 200;

/// One of these calls.
struct Press {
    name: &'static str,
    endpoint: Endpoint,
    body_max: usize,
    /// Whether it names the window.
    window: bool,
}

const fn press(name: &'static str, endpoint: Endpoint, body_max: usize, window: bool) -> Press {
    Press {
        name,
        endpoint,
        body_max,
        window,
    }
}

const MILESTONE: Press = press("18 milestone press", PRESS_MILESTONE, PRESS_BODY_MAX, false);
const ACT: Press = press("20 ticket act", ACT_ON_TICKET, ACT_BODY_MAX, false);
const WORD: Press = press("21 say", SAY, PRESS_BODY_MAX, true);
const WAIT: Press = press("22 wait press", PRESS_WAIT, PRESS_BODY_MAX, true);
const MOVE: Press = press("23 queue move", MOVE_QUEUE, PRESS_BODY_MAX, true);
const CONTROL: Press = press("24 control", TAKE_CONTROL, 0, true);

/// Why a press has no good answer. Of [`NotKnown`](PressError::NotKnown) alone
/// it cannot be said that nothing was done. Neither `Display` nor `Debug` shows
/// anything that was sent or answered but a status.
///
/// A caller takes a variant it does not know for `NotKnown`.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum PressError {
    /// Nothing was done: the call was not sent.
    NotSent {
        endpoint: &'static str,
        why: &'static str,
    },
    /// Nothing was done: `ui.sock` took no connection.
    NotReached { endpoint: &'static str },
    /// Industry did not take the press: a 4xx, or a 503 that says why.
    Refused(PressAnswer),
    /// Industry did not take the press, since the provider no longer takes the
    /// person's credential ([`is_signed_out`](crate::is_signed_out)).
    SignedOut(PressAnswer),
    /// The press was sent, and whether it was done is not known: the answer was
    /// lost or late, does not read or is too long, or it is any other 5xx. That one is in
    /// `answer`, since its sentence can say what to do.
    NotKnown {
        endpoint: &'static str,
        why: &'static str,
        answer: Option<PressAnswer>,
    },
}

/// What industry answered to a press that it did not say was done.
#[derive(Clone)]
pub struct PressAnswer(Box<Answered>);

#[derive(Clone)]
struct Answered {
    endpoint: &'static str,
    status: StatusCode,
    content_type: Option<HeaderValue>,
    body: Bytes,
    /// The title and the holder, where they are fit to show.
    title: Option<String>,
    holder: Option<String>,
    /// Whether the whole body is.
    shown: bool,
}

impl PressAnswer {
    pub fn status(&self) -> StatusCode {
        self.0.status
    }

    /// The sentence for the person, as industry wrote it: the title of its
    /// problem. None when the answer has none, and when it is none to show:
    /// too long, with a control character, or in an answer that has the person's
    /// handle in it. It is text, not markup.
    pub fn title(&self) -> Option<&str> {
        self.0.title.as_deref()
    }

    /// Who has control of the chat, as a 423 names them, by the same rule.
    pub fn holder(&self) -> Option<&str> {
        self.0.holder.as_deref()
    }

    /// The whole answer, as industry wrote it, for the page's script. None when
    /// it has no [`title`](PressAnswer::title), or when what it names as a
    /// holder is none to show.
    pub fn shown(&self) -> Option<&Bytes> {
        self.0.shown.then_some(&self.0.body)
    }

    /// The content type, as industry wrote it.
    pub fn content_type(&self) -> Option<&HeaderValue> {
        self.0.content_type.as_ref()
    }

    /// The whole answer, as industry wrote it, fit to show or not.
    pub fn body(&self) -> &Bytes {
        &self.0.body
    }
}

impl Answered {
    /// An answer to a press of the person of `handle`.
    fn new(
        endpoint: &'static str,
        status: StatusCode,
        content_type: Option<HeaderValue>,
        body: Bytes,
        handle: &str,
    ) -> Answered {
        let told = body
            .windows(handle.len().max(1))
            .any(|part| part == handle.as_bytes());
        let fit = |text: &str| !told && is_shown(text, TITLE_MAX, &[handle]);
        let title = error::problem_title(content_type.as_ref(), &body).filter(|t| fit(t));
        let read: Option<serde_json::Value> = serde_json::from_slice(&body).ok();
        let named = read.as_ref().and_then(|v| v.get("holder"));
        let named = named.filter(|holder| !holder.is_null());
        let holder = named.and_then(|h| h.as_str()).filter(|h| fit(h));
        Answered {
            endpoint,
            status,
            shown: title.is_some() && holder.is_some() == named.is_some(),
            holder: holder
                .filter(|_| status == StatusCode::LOCKED)
                .map(str::to_owned),
            title,
            content_type,
            body,
        }
    }
}

impl fmt::Debug for PressAnswer {
    /// The words are for the person. A log gets the status.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PressAnswer")
            .field("endpoint", &self.0.endpoint)
            .field("status", &self.0.status)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for PressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PressError::NotSent { endpoint, why } => write!(f, "{endpoint}: not sent: {why}"),
            PressError::NotReached { endpoint } => {
                write!(f, "{endpoint}: not sent: ui.sock took no connection")
            }
            PressError::Refused(a) => {
                write!(f, "{}: industry refused, {}", a.0.endpoint, a.0.status)
            }
            PressError::SignedOut(a) => write!(
                f,
                "{}: the provider no longer takes this credential",
                a.0.endpoint
            ),
            PressError::NotKnown {
                endpoint,
                why,
                answer,
            } => {
                write!(f, "{endpoint}: not known whether it was done: {why}")?;
                match answer {
                    Some(answer) => write!(f, ", {}", answer.0.status),
                    None => Ok(()),
                }
            }
        }
    }
}

impl std::error::Error for PressError {}

impl Inside {
    /// Endpoint 18, `POST f/{f}/milestones`: a press on the Milestones view.
    /// `body` is the press as the page wrote it.
    pub async fn press_milestone(
        &self,
        factory: &str,
        body: Bytes,
        call: &Call,
    ) -> Result<Bytes, PressError> {
        self.press(&MILESTONE, factory, None, body, call).await
    }

    /// Endpoint 20, `POST f/{f}/ticket/{n}/act`: a press on a ticket's page, a
    /// text for the logbook among them. `body` is the act as the page wrote it.
    pub async fn act_on_ticket(
        &self,
        factory: &str,
        number: u64,
        body: Bytes,
        call: &Call,
    ) -> Result<Bytes, PressError> {
        self.press(&ACT, factory, Some(number), body, call).await
    }

    /// Endpoint 21, `POST f/{f}/say`: the operator's word in the chat. `body`
    /// is the whole object the page wrote, `{"text", "key"?}`.
    ///
    /// `key` is a word of 200 bytes at the most, which the page makes once for
    /// each text. Industry answers a second press with it as it answered the
    /// first and posts nothing more, so a text whose answer was lost can be
    /// pressed again. Nothing here does that. A longer key is not sent.
    pub async fn say(&self, factory: &str, body: Bytes, call: &Call) -> Result<Bytes, PressError> {
        if has_long_key(&body) {
            return Err(PressError::NotSent {
                endpoint: WORD.name,
                why: "the key is too long",
            });
        }
        self.press(&WORD, factory, None, body, call).await
    }

    /// Endpoint 22, `POST f/{f}/waits`: a wait's row pressed. `body` names its
    /// issue, as the page wrote it.
    pub async fn press_wait(
        &self,
        factory: &str,
        body: Bytes,
        call: &Call,
    ) -> Result<Bytes, PressError> {
        self.press(&WAIT, factory, None, body, call).await
    }

    /// Endpoint 23, `POST f/{f}/queue`: a move in the queue by a person, as the
    /// page wrote it. The answer is the whole queue.
    pub async fn move_queue(
        &self,
        factory: &str,
        body: Bytes,
        call: &Call,
    ) -> Result<Bytes, PressError> {
        self.press(&MOVE, factory, None, body, call).await
    }

    /// Endpoint 24, `POST f/{f}/control`: the window of `call` takes control of
    /// the chat.
    pub async fn take_control(&self, factory: &str, call: &Call) -> Result<Bytes, PressError> {
        self.press(&CONTROL, factory, None, Bytes::new(), call)
            .await
    }

    /// Sends one press, once, and reads what industry says of it within
    /// [`PRESS_LIMIT`].
    async fn press(
        &self,
        press: &Press,
        factory: &str,
        number: Option<u64>,
        body: Bytes,
        call: &Call,
    ) -> Result<Bytes, PressError> {
        let request =
            press
                .request(factory, number, body, call)
                .map_err(|why| PressError::NotSent {
                    endpoint: press.name,
                    why,
                })?;
        let answered = async {
            let answer = self.once.request(request).await.map_err(|e| {
                if e.is_connect() {
                    let endpoint = press.name;
                    PressError::NotReached { endpoint }
                } else {
                    press.not_known("the connection ended with no answer")
                }
            })?;
            let (head, body) = answer.into_parts();
            let body = Limited::new(body, ANSWER_MAX).collect().await;
            let body = body.map_err(|e| {
                press.not_known(if e.is::<LengthLimitError>() {
                    "the answer is too long"
                } else {
                    "the answer broke off"
                })
            })?;
            Ok((head, body.to_bytes()))
        };
        let (head, body) = tokio::time::timeout(PRESS_LIMIT, answered)
            .await
            .map_err(|_| press.not_known("the time limit passed"))??;
        let kind = head.headers.get(CONTENT_TYPE).cloned();
        let handle = call.person.as_ref().map_or("", |who| who.expose());
        press.read(head.status, kind, body, handle)
    }
}

impl Press {
    /// The request, or why there is none to send.
    fn request(
        &self,
        factory: &str,
        number: Option<u64>,
        body: Bytes,
        call: &Call,
    ) -> Result<Request<Full<Bytes>>, &'static str> {
        let who = call.person.as_ref().ok_or("it names no person")?;
        let from = match (self.window, &call.window) {
            (true, Some(from)) => Some(window(from)),
            (true, None) => return Err("it names no window"),
            (false, _) => None,
        };
        if !is_name(factory) {
            return Err("the factory is no name a path can carry");
        }
        if number == Some(0) {
            return Err("a ticket's number starts from 1");
        }
        if body.len() > self.body_max {
            return Err("the body is too long");
        }
        let mut path = self.endpoint.path.replace("{f}", factory);
        if let Some(number) = number {
            path = path.replace("{n}", &number.to_string());
        }
        let mut request = Request::builder()
            .method(self.endpoint.method)
            .uri(format!("http://ui.sock{path}"))
            .header(X_REQUEST_ID, call::request_id(call));
        if !body.is_empty() {
            request = request.header(CONTENT_TYPE, "application/json");
        }
        let mut request = request
            .body(Full::new(body))
            .map_err(|_| "the request id is none a header can carry")?;
        let with = carried(self.name, [person(who)].into_iter().chain(from))
            .map_err(|_| "the handle or the window is none a header can carry")?;
        request.headers_mut().extend(with);
        Ok(request)
    }

    fn not_known(&self, why: &'static str) -> PressError {
        PressError::NotKnown {
            endpoint: self.name,
            why,
            answer: None,
        }
    }

    /// The JSON of a press that was done, or what is known of one that was not.
    fn read(
        &self,
        status: StatusCode,
        kind: Option<HeaderValue>,
        body: Bytes,
        handle: &str,
    ) -> Result<Bytes, PressError> {
        if status == StatusCode::OK {
            let json = error::is_type(kind.as_ref(), "application/json")
                && serde_json::from_slice::<serde::de::IgnoredAny>(&body).is_ok();
            return if json {
                Ok(body)
            } else {
                Err(self.not_known("the answer does not read"))
            };
        }
        let out = error::is_signed_out(status, kind.as_ref(), &body);
        // By a title that is none to show too: it says what was done all the same.
        let speaks = status == StatusCode::SERVICE_UNAVAILABLE
            && error::problem_title(kind.as_ref(), &body).is_some();
        let answer = Answered::new(self.name, status, kind, body, handle);
        let answer = PressAnswer(Box::new(answer));
        if out {
            return Err(PressError::SignedOut(answer));
        }
        if status.is_client_error() || speaks {
            return Err(PressError::Refused(answer));
        }
        if status.is_server_error() {
            return Err(PressError::NotKnown {
                endpoint: self.name,
                why: "industry answered with a server error",
                answer: Some(answer),
            });
        }
        Err(self.not_known("the status is none a press is answered with"))
    }
}

/// Whether the body of 21 has a key that is too long. One that does not read is
/// industry's to refuse.
fn has_long_key(body: &[u8]) -> bool {
    let body: Option<serde_json::Value> = serde_json::from_slice(body).ok();
    let key = body.as_ref().and_then(|b| b.get("key")?.as_str());
    key.is_some_and(|key| key.trim().len() > KEY_MAX)
}
