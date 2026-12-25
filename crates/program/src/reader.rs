//! Who may read a factory's pages: they follow its repository
//! (tehas-app/tehas-interface#142). The rule is industry's read gate, the
//! `page_gate` of its `crates/workshop/src/web/reader.rs`. A public
//! repository's pages answer anyone, all but the chat and a ticket's data,
//! which want somebody signed in (`Route::wants_person`). A private one's
//! answer its readers, and whatever cannot be found out answers no page.
//!
//! Which routes follow a repository is the route table's to say
//! (`Tables::follows`). The question goes to industry, call 27, each time it
//! comes up: industry keeps the answers, the program none.

use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::Request;
use axum::http::header::{ACCEPT, VARY};
use axum::http::{HeaderValue, Method, StatusCode};
use axum::response::Response;
use tehas_interface_auth::{Reads, Session, wants_data};
use tehas_interface_inside::Error as InsideError;
use tehas_interface_pages::pages;
use tehas_interface_server::Refusal;
use tokio::time::{Instant, sleep_until, timeout_at};

use crate::looks;
use crate::serve::State;
use crate::sessions::{self, Said};
use crate::web;

/// Whether somebody may read what is a factory's, and else what they meet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum May {
    Read,
    /// Nobody is signed in, or nobody is any more: the sign-in's answer. It
    /// says no more than that, whether the repository is private, the factory
    /// is none, or industry could not say.
    SignIn,
    /// The person is signed in and may not read the repository.
    NotReader,
    /// It could not be found out whether the signed-in person may.
    Unsure,
    /// The same, and asking again tells no more ([`Said::Shut`]).
    Shut(Option<(StatusCode, String)>),
    /// Industry is still finding out what the signed-in person may read. It is
    /// said of every name that they are not known to read or not to read, so it
    /// tells nobody whether there is such a factory.
    Awaited,
}

/// How long the answer of 27 is waited for before industry is asked what the person
/// may read. No name is asked about sooner, also when 27 said at once that it is none.
const SOON: Duration = Duration::from_millis(300);
/// How long a name waits for the words that are still to come. Industry waits eight
/// seconds for one of them (27).
const BOUND: Duration = Duration::from_millis(8500);
/// An answer of 5 that took so long waited for a word that is still to come, and a
/// quicker one that lacks words says that none is on its way. Where industry is so
/// busy that such a one takes longer, it is asked again up to [`BOUND`]: every name
/// waits longer then, and none has another answer. After a 5 that failed the next one
/// is asked no sooner than this.
const ROUND: Duration = Duration::from_secs(1);

/// Whether the person of `session`, or anybody where it is `None`, may read
/// what is `factory`'s, and only [`May::Read`] is a yes. Every page, file and
/// stream that the route table says follows a repository asks here, and so does
/// the page of a view for the factory it is opened for. What is of all factories
/// asks nothing here: the bar, the landing page, `/usage.json`, `/live` and the
/// chat's list are drawn from what industry gives the person, which names the
/// factories that they may read.
///
/// A name of which industry says that it is no factory has no rule to follow, so
/// it is open to who is signed in and to nobody else; what stands behind it
/// answers for such a name. A factory whose repository industry does not know has
/// a yes or a no like any other. Every other doubt is no yes, and so is no answer
/// within the limit of its call. When
/// the provider no longer takes the person's credential, their sessions up to
/// this sign-in have ended by the time this returns, or those of this one alone
/// when its end was near.
///
/// A signed-in person has a yes also where 5 names the factory. While industry says
/// that it is still finding out what they may read, the answer is [`May::Awaited`] for
/// every name, after the same time ([`settled`]).
pub(crate) async fn may_read(state: &State, session: Option<&Session>, factory: &str) -> May {
    let reads = match session {
        Some(session) => settled(state, session, factory, NoIs::Told).await,
        None => Some(Said::Word(
            sessions::may_read(&state.inside, None, factory).await,
        )),
    };
    match reads {
        Some(Said::Word(reads)) => judged(state, session, reads),
        Some(Said::Shut(own)) => May::Shut(own),
        None => May::Awaited,
    }
}

/// Whether a page tells a person that they may not read a factory, or answers it as
/// a name that is none.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoIs {
    Told,
    LikeNone,
}

/// What the person of `session` may do with `factory`, or None while industry is
/// still finding out what they may read.
///
/// 27 answers at once for a name that is none, and takes its time over a factory. So
/// it ends the wait with a yes alone, and with a no where that `is` told. All else is
/// for 5 to say, what the person may read, which is asked after the same time for
/// every name and is the same whatever the name:
///
/// - It names the factory: a yes, unless 27 has said since this one was asked that it
///   is none, that they may not read it, or that it cannot tell. That is the newer
///   word.
/// - It has every word and does not name it: the name is none where a no is not told,
///   and else what 27 says, its refusal of the person among it ([`Said::Shut`]).
/// - It lacks words and waited for them: it is asked again, up to [`BOUND`].
/// - It lacks words and waited for none: industry failed to get them, and that is the
///   answer at once.
/// - It fails: it is asked again, unless 27 got no answer either. Then industry is
///   not there, for any name.
pub(crate) async fn settled(
    state: &State,
    session: &Session,
    factory: &str,
    is: NoIs,
) -> Option<Said> {
    let from = Instant::now();
    // What 27 said, or None where it did not answer.
    let ends = |said: &Option<Said>| match said {
        Some(Said::Word(Reads::Yes | Reads::SignedOut)) => true,
        Some(Said::Word(Reads::No)) => is == NoIs::Told,
        Some(Said::Word(Reads::NoFactory | Reads::Unsure) | Said::Shut(_)) | None => false,
    };
    let ask = || sessions::reads_said(&state.inside, Some(&session.person), factory);
    let call = sessions::call_of(Some(session));
    // 5, asked at the moment `at`, and when that was.
    let five = async |at: Instant| {
        sleep_until(at).await;
        (Instant::now(), state.inside.known(&call).await)
    };
    let mut reads = pin!(ask());
    let mut said = None;
    // When it said that the person may not read it, that it is none, or that it
    // cannot tell however often it is asked.
    let mut shut = None;
    // Whether industry said last that it is still finding out.
    let mut open = false;
    let settled = async {
        let mut next = from + SOON;
        loop {
            // 27 may come at any moment, before 5 is asked and while it is.
            let mut five = pin!(five(next));
            let (asked, known) = loop {
                tokio::select! {
                    biased;
                    answer = &mut reads, if said.is_none() => {
                        if ends(&answer) {
                            return answer;
                        }
                        if let Some(
                            Said::Word(Reads::No | Reads::NoFactory) | Said::Shut(_),
                        ) = answer
                        {
                            shut = Some(Instant::now());
                        }
                        said = Some(answer);
                    }
                    answer = &mut five => break answer,
                }
            };
            let newer = is_newer(asked, shut);
            match known {
                Ok((known, _)) if newer && known.factories.contains(factory) => {
                    return Some(Said::Word(Reads::Yes));
                }
                Ok((_, seen)) if seen.waiting => {
                    if asked.elapsed() < ROUND {
                        return None;
                    }
                    open = true;
                    next = Instant::now();
                }
                Ok(_) if is == NoIs::LikeNone => return Some(Said::Word(Reads::NoFactory)),
                Ok(_) => {
                    // What was said before the last word came may not be so any more.
                    let again = std::mem::take(&mut open);
                    let word = match said.take() {
                        Some(_) if again => ask().await,
                        Some(said) => said,
                        None => reads.await,
                    };
                    return Some(word.unwrap_or(Said::Word(Reads::Unsure)));
                }
                Err(InsideError::SignedOut { .. }) => {
                    return Some(Said::Word(Reads::SignedOut));
                }
                Err(_) if said == Some(None) => return Some(Said::Word(Reads::Unsure)),
                Err(_) => {
                    open = false;
                    next = asked + ROUND;
                }
            }
        }
    };
    let settled = timeout_at(from + BOUND, settled).await;
    settled.unwrap_or_else(|_| (!open).then_some(Said::Word(Reads::Unsure)))
}

/// Whether an answer of 5 that was asked at `asked` counts as newer than what 27 said
/// at `shut`. One of the same moment does: 5 was asked with that word in hand.
fn is_newer(asked: Instant, shut: Option<Instant>) -> bool {
    shut.is_none_or(|at| at <= asked)
}

/// [`may_read`] for an open stream's look of `at`, with one question for all the
/// streams that ask the same ([`looks`]).
pub(crate) async fn may_read_on(
    state: &Arc<State>,
    session: Option<&Session>,
    factory: &str,
    at: Instant,
) -> May {
    let reads = looks::reads(state, session.map(|s| &s.person), factory, at).await;
    judged(state, session, reads)
}

/// What follows from `reads`, the answer of 27.
fn judged(state: &State, session: Option<&Session>, reads: Reads) -> May {
    match (reads, session) {
        (Reads::Yes, _) => May::Read,
        (Reads::SignedOut, Some(session)) => {
            if let Some(seats) = &state.seats {
                seats.end_login(&session.person);
            }
            May::SignIn
        }
        (_, None) => May::SignIn,
        (Reads::No, Some(_)) => May::NotReader,
        (Reads::NoFactory, Some(_)) => May::Read,
        (Reads::Unsure, Some(_)) => May::Unsure,
    }
}

/// The 403 of a person who may not see what is the factory's. It is one for a
/// factory with a repository and for one without, since a `no` does not say
/// which it is.
pub(crate) fn not_a_reader() -> Response {
    let title = Refusal::NotReader.title();
    web::refused(StatusCode::FORBIDDEN, "not-a-reader", title)
}

/// The 502 of a question that nobody could answer. The status is industry's.
pub(crate) fn unsure() -> Response {
    let title = "What your account may do could not be checked. Try again; if it stays so, \
                 whoever runs this industry can say why.";
    web::refused(StatusCode::BAD_GATEWAY, "bad-gateway", title)
}

/// What a person is told where it cannot be found out, however often it is asked.
const NO_WAY_TO_TELL: &str =
    "What your account may do could not be checked. Whoever runs this industry can say why.";

/// The answer where asking again tells no more ([`May::Shut`]): what industry's own
/// page says, or else that it could not be checked.
pub(crate) fn shut(own: Option<(StatusCode, String)>) -> Response {
    match own {
        Some((StatusCode::FORBIDDEN, title)) => {
            web::refused(StatusCode::FORBIDDEN, "forbidden", &title)
        }
        Some((status, title)) => web::refused(status, "unavailable", &title),
        None => web::refused(StatusCode::BAD_GATEWAY, "bad-gateway", NO_WAY_TO_TELL),
    }
}

const AWAITED: &str = "What your account may do is still being checked. Try again.";

/// The mark of [`awaited`], by which a browser gets a page in its place.
#[derive(Clone)]
struct IsAwaited;

/// The same while industry is still finding out what the person may read
/// ([`May::Awaited`]).
pub(crate) fn awaited() -> Response {
    let mut answer = web::refused(StatusCode::BAD_GATEWAY, "bad-gateway", AWAITED);
    answer.extensions_mut().insert(IsAwaited);
    answer
}

/// Whether `request` is a browser's for a page: no data, no stream and no press, and
/// not for a frame, which shows a problem but no page of the program.
pub(crate) fn wants_page(request: &Request) -> bool {
    let accept = request.headers().get(ACCEPT).and_then(|a| a.to_str().ok());
    let goes_into = request.headers().get("sec-fetch-dest");
    request.method() == Method::GET
        && goes_into.is_none_or(|d| d == "document")
        && !wants_data(request.uri().path())
        && accept.is_some_and(|a| a.contains("text/html"))
}

/// `answer` for a browser that asked for a page: where it is [`awaited`], the page
/// that says so and loads itself again. It has the same status, and is the same
/// whatever was asked for.
pub(crate) fn checked_again(state: &State, answer: Response) -> Response {
    if answer.extensions().get::<IsAwaited>().is_none() {
        return answer;
    }
    let mut page = web::in_place_of_page(state, answer.status(), pages::checking(AWAITED));
    let by = HeaderValue::from_static("accept, sec-fetch-dest");
    page.headers_mut().insert(VARY, by);
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_asked_with_the_refusal_in_hand_is_newer_than_it() {
        let at = Instant::now();
        let step = std::time::Duration::from_nanos(1);
        assert!(is_newer(at, None));
        assert!(is_newer(at + step, Some(at)));
        assert!(is_newer(at, Some(at)));
        assert!(!is_newer(at, Some(at + step)));
    }
}
