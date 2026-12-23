//! The data that a page's script reads, handed on as industry wrote it.

use axum::http::StatusCode;
use axum::response::Response;
use bytes::Bytes;

use super::{InsideError, answered};

/// The answer of a read whose JSON goes on as it is, and so does a refusal of
/// industry's, with its status and its sentence. A refusal that is no JSON
/// object has nothing for the script, and is as no answer. The end of a
/// person's sign-in and an industry that is quiet stay errors, which every page
/// answers alike.
pub(super) fn as_written(read: Result<Bytes, InsideError>) -> Result<Response, InsideError> {
    match read {
        Ok(json) => Ok(answered(StatusCode::OK, "application/json", json)),
        Err(InsideError::Problem { status, body, .. }) if is_object(&body) => {
            Ok(answered(status, "application/problem+json", body))
        }
        Err(e) => Err(e),
    }
}

fn is_object(body: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(body).is_ok()
}
