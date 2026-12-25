//! What a person does in the chat: a message, a choice on what waits, a move in
//! the queue, and taking control. Each names the page's window, since one window
//! at a time has control (tehas-app/tehas-interface#108).

use axum::response::Response;
use bytes::Bytes;

use tehas_interface_inside::PRESS_BODY_MAX;
use tehas_interface_pages::routes::Handler;

use super::press::{PRESS_TIME, Takes, press};
use super::{Asked, InsideError, not_found_of};
use crate::serve::pages_not_served;

pub(super) async fn answer(asked: Asked<'_>, binds: Vec<String>) -> Result<Response, InsideError> {
    let known = |f: &&String| asked.state.factories.contains(f);
    let Some(factory) = binds.first().filter(known).cloned() else {
        return Ok(not_found_of(asked.request.uri().path()));
    };
    let handler = asked.handler;
    let body = match handler {
        Handler::Say | Handler::PressWait | Handler::MoveQueue => PRESS_BODY_MAX,
        // It says all with its window.
        Handler::Control => 0,
        _ => return Ok(pages_not_served()),
    };
    let takes = Takes {
        body,
        time: PRESS_TIME,
        window: true,
    };
    let done = press(asked, takes, move |inside, body: Bytes, call| async move {
        match handler {
            Handler::Say => inside.say(&factory, body, &call).await,
            Handler::PressWait => inside.press_wait(&factory, body, &call).await,
            Handler::MoveQueue => inside.move_queue(&factory, body, &call).await,
            _ => inside.take_control(&factory, &call).await,
        }
    });
    Ok(done.await)
}
