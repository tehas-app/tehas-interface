//! The ticket page on each site, its data, its events and its acts. They wait (tehas-app/tehas-interface#108).

use axum::response::Response;

use super::{Asked, InsideError};
use crate::serve::pages_not_served;

pub(super) async fn answer(_: Asked<'_>, _: Vec<String>) -> Result<Response, InsideError> {
    Ok(pages_not_served())
}
