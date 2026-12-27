//! The client: one call, one answer of `crates/model` (the design's 2.2
//! "Everything else is a type of `crates/model`"). Both sides compile the
//! same crate at the same tag, so there is no schema file and nothing to
//! drift beside the types themselves — the drift risk is the fake's, and
//! the design's N9 holds it to the real server's recordings.
//!
//! The reads 9 to 17 and 34 are the exception: a page's own script reads their
//! answers, so the client hands on the JSON industry wrote, unread but for
//! being JSON, and the two streams event by event.
//!
//! All the reads but `hello` go for a person or for nobody ([`Call::person`]). What
//! industry says of all factories comes with a [`Seen`], which the client demands:
//! an answer that does not say for whose rights it was made is no answer.
//!
//! What a read of a person's work or words answers for nobody goes through
//! `nobody` first, which keeps of it what anybody may read.
//!
//! The people's calls, 25 to 29, are in `people`, and the presses, 18 and 20 to
//! 24, in `presses`. 7, 19 and 31 stay unused.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Empty, LengthLimitError, Limited};
use hyper::header::{ACCEPT, AGE, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use hyper::{Response, StatusCode};
use hyper_util::client::legacy::Client;
use hyper_util::rt::{TokioExecutor, TokioTimer};
use tehas_interface_model::Known;
use tehas_interface_model::LineRows;
use tehas_interface_model::activity;
use tehas_interface_model::annexes;
use tehas_interface_model::hello::Hello;
pub(crate) use tehas_interface_model::is_name;
use tehas_interface_model::reading::{Failure, NOT_READ_YET, Reading};
use tehas_interface_model::seen::Seen;
use tehas_interface_model::status;
use tehas_interface_model::usage;
use tokio::sync::Semaphore;
use tokio::time::{Instant, timeout_at};

use crate::CallBody;
use crate::call::{self, Call, PersonHandle, Share};
use crate::calls::listed;
use crate::connect::UiConnector;
use crate::error::{self, Error};
use crate::live::{Events, Live};
use crate::nobody;
use crate::people::Once;
use crate::public::{self, PublicBody, PublicRequest, PublicResponse, is_host};

/// `x-request-id`, "made when absent" (the design's 2.3).
pub(crate) const X_REQUEST_ID: hyper::header::HeaderName =
    hyper::header::HeaderName::from_static("x-request-id");
/// `last-event-id`, passed on so industry replays from it (the design's 2.2).
const LAST_EVENT_ID: hyper::header::HeaderName =
    hyper::header::HeaderName::from_static("last-event-id");
/// The person a call is for (the design's 2.3).
const X_PERSON: HeaderName = HeaderName::from_static("x-industry-person");
/// The window a call comes from (the design's 2.3).
const X_VIEWER: HeaderName = HeaderName::from_static("x-industry-viewer");
/// Industry's word on 3 and 6 that the last try of the read failed: a
/// [`Failure`] as JSON. It is not there when the last try went well.
pub const READ_FAILED: HeaderName = HeaderName::from_static("x-industry-read-failed");

/// The rights an answer of all factories was made by, a [`Seen`]. Every such
/// answer has it that is not a refusal.
const SEEN: HeaderName = HeaderName::from_static("x-industry-seen");

/// A [`Reading`], and by which rights it was made where it has something.
pub type ReadingSeen<T> = (Reading<T>, Option<Seen>);

/// The gate's answer with the seconds that came last and the models' colours.
#[derive(Clone, Debug)]
pub struct UsageRead {
    /// The gate's `usage --json`.
    pub usage: usage::Usage,
    /// The last line of the gate's `live --json`, while industry has one that
    /// is new enough to draw.
    pub live: Option<usage::LiveLine>,
    /// The colours that industry keeps for the models of both, or None where
    /// it sends none.
    pub colours: Option<usage::Book>,
}

/// Where a factory's event stream starts for a page that has no last event
/// yet. A `last-event-id` wins over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// With the line after this one.
    After(u64),
    /// With this many of the last lines.
    Tail(u32),
}

/// How long a read may take, from the connection to the last byte of its answer,
/// or to the head of the answer where that is a stream. The public family (32)
/// has none.
const READ_LIMIT: Duration = Duration::from_secs(10);

/// How many reads are under way at once. A read past them waits
/// [`PLACE_WAIT`] for a place, so that a burst of pages takes longer and does
/// not use up the program's open files. The landing page makes six reads at
/// once, so this is the first round of 21 of them.
const READS_AT_ONCE: usize = 128;

/// How many of them one person has at the most, however many sign-ins and pages.
/// The page that reads most has nine at once.
const READS_OF_ONE: usize = 16;

/// How many of them all who are not signed in have together at the most.
const READS_OF_VISITORS: usize = 64;

/// How long a read waits for its place among all, before its own [`READ_LIMIT`] begins.
/// One that gets none counts as not answered. For a visitor's read the share of the
/// visitors is within it, so that a crowd of them does not pile up here.
const PLACE_WAIT: Duration = Duration::from_secs(2);

/// How long a read waits before that for a place in its person's share, which costs
/// nobody else one. A person's eight landing pages ask for 48 reads at once, so for
/// three rounds of [`READS_OF_ONE`]. Industry may hold each for two seconds, so the
/// last round begins after four: twice that is enough on a busy machine too.
const SHARE_WAIT: Duration = Duration::from_secs(8);

/// The most bytes of one read's answer, which is held whole. A page's script
/// may ask for a long chat in one, so it is far more than a page needs.
const READ_MAX: usize = 64 << 20;

/// How many connections of ended reads stay open for the next ones.
const IDLE_MAX: usize = 32;

/// The most connections of the reads: those under way and those kept.
pub const READ_CONNECTIONS: usize = READS_AT_ONCE + IDLE_MAX;

/// How long one of them stays with nothing to do. The client looks once in
/// each such span, so it is closed within twice of it.
const IDLE_FOR: Duration = Duration::from_secs(30);

/// The client of the internal API, over one `ui.sock`. Cheap to clone? It
/// is not built to be: one per program, its hyper pool inside, holding the
/// pool's share of sockets to the one socket.
pub struct Inside {
    path: PathBuf,
    /// The way of the reads.
    client: Client<UiConnector, CallBody>,
    /// The places of the reads.
    places: Semaphore,
    /// The places of each person with a read under way or waiting.
    shares: Mutex<HashMap<String, Weak<Semaphore>>>,
    /// The places of all who are not signed in.
    visitors: Arc<Semaphore>,
    /// The way of the public family (32), with a connection for each call:
    /// one kept would be kept for its `Host` alone.
    passing: Client<UiConnector, CallBody>,
    /// The way of the people's calls and of the presses.
    pub(crate) once: Once,
}

impl Inside {
    /// A client over `ui.sock` at `path`. The production path is compiled
    /// in by the program (`crates/program`'s `UI_SOCK`); the tests name
    /// the fake's. No setting names it (the design's 2.1).
    pub fn new(ui_sock: impl AsRef<Path>) -> Inside {
        let path = ui_sock.as_ref().to_path_buf();
        Inside {
            client: Client::builder(TokioExecutor::new())
                .pool_timer(TokioTimer::new())
                .pool_idle_timeout(IDLE_FOR)
                .pool_max_idle_per_host(IDLE_MAX)
                .build(UiConnector::new(&path)),
            places: Semaphore::new(READS_AT_ONCE),
            shares: Mutex::default(),
            visitors: Arc::new(Semaphore::new(READS_OF_VISITORS)),
            passing: Client::builder(TokioExecutor::new())
                .pool_max_idle_per_host(0)
                .build(UiConnector::new(&path)),
            once: Once::new(&path),
            path,
        }
    }

    /// The path this client calls, for the words of an error.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Endpoint 1, `GET hello`: the versions, the origins, the factories,
    /// the code host (the design's 2.4). The start of the program checks the
    /// versions itself (N1); this call is the API's own, and it checks
    /// nothing of what it reads.
    pub async fn hello(&self, call: &Call) -> Result<Hello, Error> {
        const ENDPOINT: &str = "1 hello";
        let answer = self.in_place(ENDPOINT, call, async {
            let answer = self
                .get(ENDPOINT, "/v1/hello", HeaderMap::new(), call)
                .await?;
            let answer = unless_refused(ENDPOINT, answer, Passes::Models).await?;
            collect(ENDPOINT, answer.into_body()).await
        });
        read(ENDPOINT, answer.await?)
    }

    /// Endpoint 2, `GET status`: industry's public status document as it
    /// is (the design's 2.2), the `"api": 2` reader of `crates/model`.
    pub async fn status(&self, call: &Call) -> Result<(status::View, Seen), Error> {
        let (view, seen) = self.ask("2 status", "/v1/status", call).await?;
        Ok((call.kept(view, nobody::status), seen))
    }

    /// Endpoint 3, `GET usage`: the gateway's `usage --json` as it is,
    /// read into the model, which is also where an answer whose times do
    /// not read is refused. The document goes over as it is, so how old it
    /// is stands beside it, in the answer's headers ([`Reading`]).
    pub async fn usage(&self, call: &Call) -> Result<ReadingSeen<UsageRead>, Error> {
        const ENDPOINT: &str = "3 usage";
        self.reading(ENDPOINT, "/v1/usage", call, |body| {
            let live = usage::sent_line(&body);
            let colours = usage::sent_colours(&body);
            let usage = read(ENDPOINT, body)?;
            let read = UsageRead {
                usage,
                live,
                colours,
            };
            if call.person.is_some() {
                return Ok(read);
            }
            nobody::usage(read).map_err(|why| Error::Answer {
                endpoint: ENDPOINT,
                why,
            })
        })
        .await
    }

    /// Endpoint 4, `GET live` (the stream, `?factory=`): the lines of the
    /// gate's `live --json`, one event each, event by event (the design's
    /// 2.2). A browser's `last-event-id` is passed on, so industry replays
    /// from it. The waiting on an open stream belongs to the caller: the page's
    /// comment and the door's 15 s rule come with N3a, and the same holds
    /// what hangs here.
    pub async fn live(
        &self,
        factory: Option<&str>,
        last_event_id: Option<&str>,
        call: &Call,
    ) -> Result<Live, Error> {
        const ENDPOINT: &str = "4 live";
        let mut path = "/v1/live".to_owned();
        if let Some(factory) = factory {
            path.push_str(&format!("?factory={}", plain_name(ENDPOINT, factory)?));
        }
        let answer = self
            .stream(
                ENDPOINT,
                &path,
                last_event_id,
                person_of(call),
                call,
                Passes::Models,
            )
            .await?;
        // The stream of one factory is of no other, so it has no [`SEEN`].
        if factory.is_none() {
            seen(ENDPOINT, answer.headers())?;
        }
        Ok(Live::seconds(answer.into_body(), call.person.is_none()))
    }

    /// Endpoint 5, `GET known`: the factories, the repositories, the pools
    /// — every page's bar and the ticket setups.
    pub async fn known(&self, call: &Call) -> Result<(Known, Seen), Error> {
        self.ask("5 known", "/v1/known", call).await
    }

    /// Endpoint 6, `GET activity`: millwright's actions for the landing,
    /// newest first as industry worked them out: those of its last good read,
    /// with what [`Reading`] says of it.
    pub async fn activity(&self, call: &Call) -> Result<ReadingSeen<Vec<activity::Act>>, Error> {
        const ENDPOINT: &str = "6 activity";
        self.reading(ENDPOINT, "/v1/activity", call, |body| {
            Ok(call.kept(read(ENDPOINT, body)?, nobody::acts))
        })
        .await
    }

    /// Endpoint 8, `GET line`: the landing's line panel, computed by
    /// industry from the status's records.
    pub async fn line(&self, call: &Call) -> Result<(LineRows, Seen), Error> {
        self.ask("8 line", "/v1/line", call).await
    }

    /// Endpoint 9, `GET factories`: the chat's tabs.
    pub async fn factories(&self, call: &Call) -> Result<(Bytes, Seen), Error> {
        const ENDPOINT: &str = "9 factories";
        let who = carried(ENDPOINT, person_of(call))?;
        let answer = self.in_place(ENDPOINT, call, async {
            let answer = self.get(ENDPOINT, "/v1/factories", who, call).await?;
            let answer = unless_refused(ENDPOINT, answer, Passes::AsWritten).await?;
            let seen = seen(ENDPOINT, answer.headers())?;
            Ok((collect(ENDPOINT, answer.into_body()).await?, seen))
        });
        let (body, seen) = answer.await?;
        Ok((is_json(ENDPOINT, body)?, seen))
    }

    /// Endpoint 10, `GET f/{f}/milestones`: a factory's Milestones view.
    pub async fn milestones(&self, factory: &str, call: &Call) -> Result<Bytes, Error> {
        const ENDPOINT: &str = "10 milestones";
        let who = person_of(call);
        let read = self
            .of_factory(ENDPOINT, factory, "milestones", who, call)
            .await?;
        Ok(call.kept(read, nobody::milestones))
    }

    /// Endpoint 11, `GET f/{f}/releases`: a factory's Releases view. A
    /// private repository's are for those who may see it, so the call names
    /// the person when there is one.
    pub async fn releases(&self, factory: &str, call: &Call) -> Result<Bytes, Error> {
        self.of_factory("11 releases", factory, "releases", person_of(call), call)
            .await
    }

    /// Endpoint 12, `GET f/{f}/ticket/{n}`: a ticket's page as JSON.
    pub async fn ticket(&self, factory: &str, number: u64, call: &Call) -> Result<Bytes, Error> {
        const ENDPOINT: &str = "12 ticket";
        let rest = format!("ticket/{}", plain_number(ENDPOINT, number)?);
        self.of_factory(ENDPOINT, factory, &rest, person_of(call), call)
            .await
    }

    /// Endpoint 13, `GET f/{f}/ticket/{n}/events` (stream): the parts of a
    /// ticket's page as they change.
    pub async fn ticket_events(
        &self,
        factory: &str,
        number: u64,
        last_event_id: Option<&str>,
        call: &Call,
    ) -> Result<Events, Error> {
        const ENDPOINT: &str = "13 ticket events";
        let factory = plain_name(ENDPOINT, factory)?;
        let number = plain_number(ENDPOINT, number)?;
        let path = format!("/v1/f/{factory}/ticket/{number}/events");
        let answer = self
            .stream(
                ENDPOINT,
                &path,
                last_event_id,
                person_of(call),
                call,
                Passes::AsWritten,
            )
            .await?;
        Ok(Events::new(answer.into_body(), last_event_id))
    }

    /// Endpoint 14, `GET f/{f}/lines?after=`: the chat's lines after the
    /// one numbered `after`, or from the first. An answer with a line that does not
    /// come after it, or that has no whole number, is none: who asks until none
    /// come would never end.
    pub async fn lines(
        &self,
        factory: &str,
        after: Option<u64>,
        call: &Call,
    ) -> Result<Bytes, Error> {
        const ENDPOINT: &str = "14 lines";
        let rest = match after {
            Some(after) => format!("lines?after={after}"),
            None => "lines".to_owned(),
        };
        let lines = self
            .of_factory(ENDPOINT, factory, &rest, person_of(call), call)
            .await?;
        if after.is_some_and(|after| !all_come_after(&lines, after)) {
            return Err(Error::Answer {
                endpoint: ENDPOINT,
                why: "the answer is not all lines that come after the one named".to_owned(),
            });
        }
        Ok(lines)
    }

    /// Endpoint 15, `GET f/{f}/events` (stream): the chat's lines as they
    /// come, with the queue, the waits and who is here. The window of
    /// `call` is present for as long as the stream is held.
    pub async fn events(
        &self,
        factory: &str,
        start: Option<Start>,
        last_event_id: Option<&str>,
        call: &Call,
    ) -> Result<Events, Error> {
        const ENDPOINT: &str = "15 events";
        let factory = plain_name(ENDPOINT, factory)?;
        let query = match start {
            Some(Start::After(line)) => format!("?after={line}"),
            Some(Start::Tail(lines)) => format!("?tail={lines}"),
            None => String::new(),
        };
        let path = format!("/v1/f/{factory}/events{query}");
        let window = call.window.as_deref().map(window);
        let who = person_of(call).into_iter().chain(window);
        let answer = self
            .stream(ENDPOINT, &path, last_event_id, who, call, Passes::AsWritten)
            .await?;
        Ok(Events::new(answer.into_body(), last_event_id))
    }

    /// Endpoint 16, `GET f/{f}/queue`: the queue as the chat draws it.
    pub async fn queue(&self, factory: &str, call: &Call) -> Result<Bytes, Error> {
        self.of_factory("16 queue", factory, "queue", person_of(call), call)
            .await
    }

    /// Endpoint 17, `GET f/{f}/waits`: what waits for a person.
    pub async fn waits(&self, factory: &str, call: &Call) -> Result<Bytes, Error> {
        self.of_factory("17 waits", factory, "waits", person_of(call), call)
            .await
    }

    /// Endpoint 34, `GET f/{f}/held`: what a factory holds for a person, for
    /// those of its labellers who may read its repository. Whoever else asks is
    /// refused by industry, in the same words whatever it holds.
    pub async fn held(&self, factory: &str, call: &Call) -> Result<Bytes, Error> {
        self.of_factory("34 held", factory, "held", person_of(call), call)
            .await
    }

    /// Endpoint 30, `GET annexes`: names, origins, served, pins, factories — the
    /// words of the design's 2.4, and the asks of the views' seams (the
    /// `Registry` and the `Vouched`).
    pub async fn annexes(&self, call: &Call) -> Result<(annexes::Annexes, Seen), Error> {
        self.ask("30 annexes", "/v1/annexes", call).await
    }

    /// [`annexes`](Inside::annexes) for the look that the open streams of a person
    /// share: it takes no place and waits for none.
    pub async fn annexes_at_once(&self, call: &Call) -> Result<(annexes::Annexes, Seen), Error> {
        const ENDPOINT: &str = "30 annexes";
        within(ENDPOINT, self.document(ENDPOINT, "/v1/annexes", call)).await
    }

    /// Endpoint 32, `ANY public/...`: a public route of industry's, byte for
    /// byte (the design's 2.5). The method, the `Host`, the path and the
    /// headers go as they came, with no body, of which only
    /// `x-industry-person`, `x-industry-viewer`, `x-industry-login`,
    /// `x-industry-account`, `x-industry-factory`, `x-industry-press`,
    /// `x-industry-caller`, `x-industry-caller-word` and `x-forwarded-for` are
    /// stripped — the other `x-industry-*` headers belong to the callers (the design's
    /// 2.3) — and the `x-request-id` is made when absent. The answer comes
    /// back as it stands, but for `proxy-status` and `x-industry-other-person`:
    /// 4xx pass to the page as they do everywhere; a 5xx goes on with its words,
    /// and no answer at all is the quiet one (the design's 2.6).
    pub async fn public(&self, request: PublicRequest) -> Result<PublicResponse, Error> {
        const ENDPOINT: &str = "32 public";
        if !is_host(&request.host)
            || !request.path.starts_with('/')
            || request.path.chars().any(|c| c <= ' ' || c == '\u{7f}')
        {
            return Err(Error::Answer {
                endpoint: ENDPOINT,
                why: format!(
                    "the public call names {} over {}",
                    request.host, request.path
                ),
            });
        }
        let uri = format!("http://{}/v1/public{}", request.host, request.path);
        let mut builder = hyper::Request::builder().method(request.method).uri(uri);
        let mut has_request_id = false;
        for (name, value) in &request.headers {
            // What is the program's alone never passes (the design's 2.3),
            // and neither do the framing headers: no body leaves,
            // and the `Host` rides as the authority of the URI just
            // built — a brought one could only conflict with both.
            if PublicRequest::is_stripped(name) || PublicRequest::is_framing(name) {
                continue;
            }
            if name.eq_ignore_ascii_case("x-request-id") {
                has_request_id = true;
            }
            let name =
                hyper::header::HeaderName::try_from(name.clone()).map_err(|e| Error::Answer {
                    endpoint: ENDPOINT,
                    why: format!("a header of the request reads as nothing: {e}"),
                })?;
            // The value is bytes, not text: what is no header value at
            // all is no call, and a value that is no UTF-8 is still a
            // value (the design's 2.5).
            let value =
                hyper::header::HeaderValue::from_bytes(value).map_err(|e| Error::Answer {
                    endpoint: ENDPOINT,
                    why: format!("a header of the request reads as nothing: {e}"),
                })?;
            builder = builder.header(name, value);
        }
        if !has_request_id {
            builder = builder.header(X_REQUEST_ID, call::request_id(&Call::none()));
        }
        let request = builder.body(empty()).map_err(|e| Error::Answer {
            endpoint: ENDPOINT,
            why: e.to_string(),
        })?;
        listed(&request);
        let answer = self
            .passing
            .request(request)
            .await
            .map_err(|e| match self.quiet(&e) {
                Error::Quiet(why) if !e.is_connect() => Error::Broken(why),
                quiet => quiet,
            })?;
        let status = answer.status();
        // The headers as industry wrote them, bytes kept: a value that
        // is no UTF-8 still reaches the page (the design's 2.5).
        let (mut head, body) = answer.into_parts();
        public::clear(&mut head.headers);
        let mut headers = Vec::new();
        for (name, value) in &head.headers {
            headers.push((name.as_str().to_owned(), value.clone()));
        }
        Ok(PublicResponse {
            status,
            headers,
            body: PublicBody::new(body),
        })
    }

    /// One typed `GET` of what is of all factories, made for the person of `call`
    /// or for nobody, with the rights it was made by. The silence it cannot answer
    /// with: no socket, or no answer, is quiet, and nothing on these endpoints is a
    /// person's doing (the design's 2.6).
    async fn ask<T: serde::de::DeserializeOwned>(
        &self,
        endpoint: &'static str,
        path: &str,
        call: &Call,
    ) -> Result<(T, Seen), Error> {
        self.in_place(endpoint, call, self.document(endpoint, path, call))
            .await
    }

    /// The document one typed `GET` answers, with no limit of its own.
    async fn document<T: serde::de::DeserializeOwned>(
        &self,
        endpoint: &'static str,
        path: &str,
        call: &Call,
    ) -> Result<(T, Seen), Error> {
        let who = carried(endpoint, person_of(call))?;
        let answer = self.get(endpoint, path, who, call).await?;
        let answer = unless_refused(endpoint, answer, Passes::Models).await?;
        let seen = seen(endpoint, answer.headers())?;
        let body = collect(endpoint, answer.into_body()).await?;
        Ok((read(endpoint, body)?, seen))
    }

    /// The places of `share`, the same for all its reads, where it is counted. A
    /// person of whom nothing is under way is forgotten.
    fn share_of(&self, share: &Share) -> Option<Arc<Semaphore>> {
        let whose = match share {
            Share::Visitors => return Some(Arc::clone(&self.visitors)),
            Share::Program => return None,
            Share::Person(whose) => whose,
        };
        let mut shares = self.shares.lock().unwrap_or_else(PoisonError::into_inner);
        shares.retain(|_, share| share.strong_count() > 0);
        if let Some(share) = shares.get(whose).and_then(Weak::upgrade) {
            return Some(share);
        }
        let share = Arc::new(Semaphore::new(READS_OF_ONE));
        shares.insert(whose.clone(), Arc::downgrade(&share));
        Some(share)
    }

    /// `answered` [`within`] its limit, once one of the [`READS_AT_ONCE`]
    /// places is free, and one of the [`Share`] of `call`. Who waits for that one holds
    /// none of all the places. The place is free again when this future ends or is
    /// dropped; a stream gives it back when it has begun.
    async fn in_place<T>(
        &self,
        endpoint: &'static str,
        call: &Call,
        answered: impl Future<Output = Result<T, Error>>,
    ) -> Result<T, Error> {
        let share = self.share_of(&call.share);
        let none = |wait: Duration| {
            let wait = wait.as_secs();
            let why = format!("{endpoint} found no place among the reads in {wait} seconds");
            Error::Quiet(why)
        };
        let mut until = Instant::now() + PLACE_WAIT;
        let _own = match &share {
            Some(share) => {
                let person = matches!(call.share, Share::Person(_));
                let wait = if person { SHARE_WAIT } else { PLACE_WAIT };
                let own = timeout_at(Instant::now() + wait, share.acquire()).await;
                let Ok(Ok(own)) = own else {
                    return Err(none(wait));
                };
                if person {
                    until = Instant::now() + PLACE_WAIT;
                }
                Some(own)
            }
            None => None,
        };
        let Ok(Ok(_place)) = timeout_at(until, self.places.acquire()).await else {
            return Err(none(PLACE_WAIT));
        };
        within(endpoint, answered).await
    }

    /// One typed `GET` of what industry reads on its own clock: the last good
    /// read, by `model`, or that there is none, and how the last try went. Where
    /// there is one it says by which rights it was made.
    async fn reading<T>(
        &self,
        endpoint: &'static str,
        path: &str,
        call: &Call,
        model: impl FnOnce(Bytes) -> Result<T, Error>,
    ) -> Result<ReadingSeen<T>, Error> {
        let who = carried(endpoint, person_of(call))?;
        self.in_place(endpoint, call, async {
            let answer = self.get(endpoint, path, who, call).await?;
            let headers = answer.headers();
            let age = headers.get(AGE).and_then(whole_seconds);
            let failed = headers.get(&READ_FAILED);
            let failed = failed.map(|v| Failure::read(v.as_bytes()));
            if answer.status() == StatusCode::SERVICE_UNAVAILABLE {
                let status = answer.status();
                let kind = headers.get(CONTENT_TYPE).cloned();
                let body = collect(endpoint, answer.into_body()).await?;
                if !error::is_problem_of(NOT_READ_YET, kind.as_ref(), &body) {
                    return Err(Error::Quiet(format!("industry answered {status}")));
                }
                let none = Reading {
                    last: None,
                    age: None,
                    failed,
                };
                return Ok((none, None));
            }
            let answer = unless_refused(endpoint, answer, Passes::Models).await?;
            let seen = seen(endpoint, answer.headers())?;
            let last = model(collect(endpoint, answer.into_body()).await?)?;
            let read = Reading {
                last: Some(last),
                age,
                failed,
            };
            Ok((read, Some(seen)))
        })
        .await
    }

    /// [`json`](Inside::json) of what `rest` names of `factory`.
    async fn of_factory(
        &self,
        endpoint: &'static str,
        factory: &str,
        rest: &str,
        who: Option<Carried<'_>>,
        call: &Call,
    ) -> Result<Bytes, Error> {
        let path = format!("/v1/f/{}/{rest}", plain_name(endpoint, factory)?);
        self.json(endpoint, &path, who, call).await
    }

    /// One `GET` whose answer goes on as industry wrote it. It is read only
    /// as far as to know that it is JSON.
    async fn json(
        &self,
        endpoint: &'static str,
        path: &str,
        who: Option<Carried<'_>>,
        call: &Call,
    ) -> Result<Bytes, Error> {
        let with = carried(endpoint, who)?;
        let body = self
            .in_place(endpoint, call, async {
                let answer = self.get(endpoint, path, with, call).await?;
                let answer = unless_refused(endpoint, answer, Passes::AsWritten).await?;
                collect(endpoint, answer.into_body()).await
            })
            .await?;
        is_json(endpoint, body)
    }

    /// One `GET` of a stream: its body once industry opened it, with the
    /// browser's `last-event-id` on the way there.
    async fn stream<'a>(
        &self,
        endpoint: &'static str,
        path: &str,
        last_event_id: Option<&'a str>,
        who: impl IntoIterator<Item = Carried<'a>>,
        call: &Call,
        passes: Passes,
    ) -> Result<Response<hyper::body::Incoming>, Error> {
        let last = last_event_id
            .filter(|id| !id.is_empty())
            .map(|id| (LAST_EVENT_ID, id));
        let mut with = carried(endpoint, who.into_iter().chain(last))?;
        with.insert(ACCEPT, HeaderValue::from_static("text/event-stream"));
        let answer = self
            .in_place(endpoint, call, async {
                let answer = self.get(endpoint, path, with, call).await?;
                unless_refused(endpoint, answer, passes).await
            })
            .await?;
        if !answer
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.starts_with("text/event-stream"))
        {
            // A 200 that is not a stream is industry answering an
            // endpoint with the wrong thing: a bug to name, not quiet.
            return Err(Error::Answer {
                endpoint,
                why: "the answer is not a text/event-stream".to_owned(),
            });
        }
        Ok(answer)
    }

    /// One `GET` on the socket, with the headers `with` and the request id.
    async fn get(
        &self,
        endpoint: &'static str,
        path: &str,
        with: HeaderMap,
        call: &Call,
    ) -> Result<Response<hyper::body::Incoming>, Error> {
        let mut request = hyper::Request::get(format!("http://ui.sock{path}"))
            .header(X_REQUEST_ID, call::request_id(call))
            .body(empty())
            .map_err(|e| Error::Answer {
                endpoint,
                why: e.to_string(),
            })?;
        request.headers_mut().extend(with);
        listed(&request);
        self.client
            .request(request)
            .await
            .map_err(|e| self.quiet(e))
    }

    /// The quiet of a call that reached no answer: the socket that took no
    /// connection, and the answer that died on its way, both say industry
    /// is not answering, which is the line of the plain page (the design's
    /// 2.6). The tried path rides along in the words.
    fn quiet<B: std::fmt::Display>(&self, e: B) -> Error {
        Error::Quiet(format!("{}: {e}", self.path.display()))
    }
}

/// `answered` by [`READ_LIMIT`]. What is not is quiet, and its connection is
/// closed.
async fn within<T>(
    endpoint: &'static str,
    answered: impl Future<Output = Result<T, Error>>,
) -> Result<T, Error> {
    let said = tokio::time::timeout(READ_LIMIT, answered).await;
    said.unwrap_or_else(|_| {
        let limit = READ_LIMIT.as_secs();
        let why = format!("industry did not answer {endpoint} within {limit} seconds");
        Err(Error::Quiet(why))
    })
}

/// The body of a typed call: no bytes. `Empty`'s error is the uninhabited
/// one; the box wants the house's, and mapping from nothing is the one
/// mapping that never runs.
pub(crate) fn empty() -> CallBody {
    CallBody::new(Empty::<Bytes>::new().map_err(|never| match never {}))
}

/// One header of a call and its value.
pub(crate) type Carried<'a> = (HeaderName, &'a str);

/// The header that names the person of `call`, when it is for one.
fn person_of(call: &Call) -> Option<Carried<'_>> {
    call.person.as_ref().map(person)
}

/// The header that names `who`.
pub(crate) fn person(who: &PersonHandle) -> Carried<'_> {
    (X_PERSON, who.expose())
}

/// The header that names the window `from`.
pub(crate) fn window(from: &str) -> Carried<'_> {
    (X_VIEWER, from)
}

/// The headers `who` names. A value no header can carry stops the call, and
/// the error does not repeat it: it may be a person's handle.
pub(crate) fn carried<'a>(
    endpoint: &'static str,
    who: impl IntoIterator<Item = Carried<'a>>,
) -> Result<HeaderMap, Error> {
    let mut with = HeaderMap::new();
    for (name, value) in who {
        let mut value = match HeaderValue::from_str(value) {
            Ok(v) if !v.is_empty() => v,
            _ => {
                return Err(Error::Answer {
                    endpoint,
                    why: format!("the value for {name} is none a header can carry"),
                });
            }
        };
        value.set_sensitive(name == X_PERSON);
        with.insert(name, value);
    }
    Ok(with)
}

/// Whether a call's answers are read into models here or go on as industry
/// wrote them, and the refusals of its own among the 5xx with them.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Passes {
    Models,
    AsWritten,
}

/// `answer` when industry gave one, or the refusal it is. Any 5xx is quiet
/// (the design's 2.6), but where answers pass as written: there a 503 that is
/// a JSON object passes, and any other that is a problem with a title.
async fn unless_refused(
    endpoint: &'static str,
    answer: Response<hyper::body::Incoming>,
    passes: Passes,
) -> Result<Response<hyper::body::Incoming>, Error> {
    let status = answer.status();
    if status.is_success() {
        return Ok(answer);
    }
    let quiet = || Error::Quiet(format!("industry answered {status}"));
    let server_error = status.is_server_error();
    if server_error && passes == Passes::Models {
        return Err(quiet());
    }
    let content_type = answer.headers().get(CONTENT_TYPE).cloned();
    let body = collect(endpoint, answer.into_body()).await?;
    let says_why = if status == StatusCode::SERVICE_UNAVAILABLE {
        serde_json::from_slice::<serde_json::Value>(&body).is_ok_and(|v| v.is_object())
    } else {
        error::problem_title(content_type.as_ref(), &body).is_some()
    };
    if server_error && !says_why {
        return Err(quiet());
    }
    if passes == Passes::AsWritten && no_such_call(status, content_type.as_ref(), &body) {
        return Err(Error::Answer {
            endpoint,
            why: format!("industry has no such call ({status})"),
        });
    }
    Err(error::from_answer(status, content_type.as_ref(), body))
}

/// Whether industry refused the call itself and not what it asks for. A page
/// would take that for its ticket or its chat not being there.
fn no_such_call(status: StatusCode, content_type: Option<&HeaderValue>, body: &[u8]) -> bool {
    status == StatusCode::METHOD_NOT_ALLOWED
        || (status == StatusCode::NOT_FOUND
            && error::is_problem_of("no-such-call", content_type, body))
}

/// An `Age` header's value: whole seconds, digits alone.
fn whole_seconds(value: &HeaderValue) -> Option<u64> {
    let text = value.to_str().ok()?;
    text.bytes().all(|b| b.is_ascii_digit()).then_some(())?;
    text.parse().ok()
}

/// The whole of an answer's body. Typed calls answer documents; the
/// streams and the public family read theirs chunk by chunk (the design's
/// 2.2 — bodies are streamed where they must be).
async fn collect(endpoint: &'static str, body: hyper::body::Incoming) -> Result<Bytes, Error> {
    let whole = Limited::new(body, READ_MAX).collect().await;
    whole.map(|b| b.to_bytes()).map_err(|e| {
        if e.is::<LengthLimitError>() {
            let most = READ_MAX >> 20;
            let why = format!("the answer is over {most} MiB");
            return Error::Answer { endpoint, why };
        }
        Error::Quiet(format!(
            "industry answered {endpoint} and then stopped: {e}"
        ))
    })
}

/// Whether `lines` is a list of lines with a number each, all of them higher than
/// `after`. Only the numbers are read: the lines go on as industry wrote them.
fn all_come_after(lines: &[u8], after: u64) -> bool {
    #[derive(serde::Deserialize)]
    struct Line {
        seq: u64,
    }
    serde_json::from_slice::<Vec<Line>>(lines).is_ok_and(|all| all.iter().all(|l| l.seq > after))
}

/// `body` when it is JSON, unread but for that.
fn is_json(endpoint: &'static str, body: Bytes) -> Result<Bytes, Error> {
    serde_json::from_slice::<serde::de::IgnoredAny>(&body).map_err(|e| Error::Answer {
        endpoint,
        why: format!("the answer is no JSON: {e}"),
    })?;
    Ok(body)
}

/// By which rights an answer of all factories was made. One that does not say
/// so, or says two things, counts as no answer: nobody knows for whom it is.
fn seen(endpoint: &'static str, headers: &HeaderMap) -> Result<Seen, Error> {
    let mut all = headers.get_all(&SEEN).iter();
    let one = all.next().filter(|_| all.next().is_none());
    let seen = one.and_then(|v| Seen::read(v.to_str().ok()?));
    seen.ok_or_else(|| Error::Answer {
        endpoint,
        why: format!("the answer has not one {SEEN} that reads"),
    })
}

/// An answer as its model, or the named bug of an answer that is not one.
fn read<T: serde::de::DeserializeOwned>(endpoint: &'static str, body: Bytes) -> Result<T, Error> {
    serde_json::from_slice(&body).map_err(|e| Error::Answer {
        endpoint,
        why: format!("the answer does not read: {e}"),
    })
}

/// `name` when a path or a query can carry it, so a caller cannot push a
/// second segment or field through one.
fn plain_name<'a>(endpoint: &'static str, name: &'a str) -> Result<&'a str, Error> {
    if is_name(name) {
        return Ok(name);
    }
    Err(Error::Answer {
        endpoint,
        why: format!("the factory {name:?} is no name a path or a query can carry"),
    })
}

/// `number` when it can be a ticket's: from 1, as the pages' links read one.
fn plain_number(endpoint: &'static str, number: u64) -> Result<u64, Error> {
    if number > 0 {
        return Ok(number);
    }
    Err(Error::Answer {
        endpoint,
        why: "a ticket's number starts from 1".to_owned(),
    })
}
