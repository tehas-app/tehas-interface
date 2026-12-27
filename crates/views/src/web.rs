//! What the copied files of industry's `web` share.

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::task::{Context, Poll};

use axum::extract::Request as AxumRequest;
use axum::http::header::{self, HeaderValue};
use axum::http::{Method, Response, StatusCode};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::connect::Connect;

use crate::{Registry, Vouched, settings, wire};

#[cfg(test)]
use {crate::testing, axum::http::Request, serde_json::json, std::sync::Arc};

pub mod annex_view;
pub mod ask;
pub mod view_lists;

/// The body every arm answers with: axum's boxed body, which is what the
/// route table answers with too, so an answer passes through it unchanged
/// (#2090). No arm can fail to answer.
type Out = axum::body::Body;

/// A std mutex's guard, poison or not: every value behind one here is whole
/// between statements.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A reply of `status` and content type `kind`, with no other header.
fn reply(status: StatusCode, kind: &'static str, body: impl Into<Bytes>) -> Response<Full<Bytes>> {
    let mut r = Response::new(Full::new(body.into()));
    *r.status_mut() = status;
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    r
}

/// `r` with the workshop's headers: checked before each use, never sniffed.
/// The reply's shape is site's.
fn kit(r: Response<Full<Bytes>>) -> Response<Out> {
    let mut r = r.map(axum::body::Body::new);
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    r.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    r
}

fn full(status: StatusCode, kind: &'static str, body: impl Into<Bytes>) -> Response<Out> {
    kit(reply(status, kind, body))
}

/// A plain 404, for a page or a call alike: a client goes by the status.
fn not_found() -> Response<Out> {
    kit(reply(
        StatusCode::NOT_FOUND,
        "text/plain; charset=utf-8",
        "Not found.\n",
    ))
}
