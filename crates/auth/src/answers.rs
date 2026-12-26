//! The answers of tehas-industry's workshop the sign-in gives, copied: a
//! page with its policy, the frame's page, a redirect, and a refusal in
//! the one error shape.

use axum::body::Body;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{Response, StatusCode};
use bytes::Bytes;
use interface_pages::pages;
use serde_json::{Value, json};

use crate::places::Full;

pub(crate) type Out = Body;

/// The head of a problem's `type`. It names industry on purpose: the problem
/// types are industry's public names, which the 2.x contract keeps.
const TYPE_PREFIX: &str = "urn:tehas:industry:";

/// A page: no script, style, connection or form target but the site's own,
/// and no frame. The sign-out button is a form that posts to the site.
const POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self'; \
     font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; \
     form-action 'self'; frame-ancestors 'none'";

/// A reply of `status` and content type `kind`, with the workshop's headers:
/// checked before each use, never sniffed.
fn full(status: StatusCode, kind: &'static str, body: impl Into<Bytes>) -> Response<Out> {
    let mut r = Response::new(Body::from(body.into()));
    *r.status_mut() = status;
    let headers = r.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    r
}

/// A page with [`POLICY`], which allows no script inside the page.
pub(crate) fn page(body: String) -> Response<Out> {
    let tag = tag_of(body.as_bytes());
    let mut r = full(StatusCode::OK, "text/html; charset=utf-8", body);
    r.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(POLICY),
    );
    r.headers_mut().insert(header::ETAG, tag);
    r
}

/// A page's entity tag: a hash of its bytes, so `no-cache` costs a 304 and
/// no body while the page reads the same. The page is built per request, so
/// the tag comes from what was built, not from a version.
fn tag_of(body: &[u8]) -> HeaderValue {
    use base64::Engine;
    use sha2::Digest;
    let hash = sha2::Sha256::digest(body);
    let tag = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&hash[..16]);
    HeaderValue::from_str(&format!("\"{tag}\"")).unwrap_or(HeaderValue::from_static("\"\""))
}

/// `s` as a JavaScript string, with nothing that could end the script.
fn js_string(s: &str) -> String {
    Value::from(s)
        .to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

/// The pop-up's page that hands an annex's page its code: one inline
/// script, allowed by its hash alone, that posts the code to `origin` and
/// nowhere else. Never framed, and never kept, as no answer of the sign-in is.
pub(crate) fn frame_page(origin: &str, code: &str) -> Response<Out> {
    use base64::Engine;
    use sha2::Digest;
    let script = format!(
        "if(window.opener)window.opener.postMessage({{code:{}}},{});window.close();",
        js_string(code),
        js_string(origin)
    );
    let hash = base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(&script));
    let body = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <title>Signing in · tehas industry</title>\n</head>\n<body>\n\
         <p>Signed in. This window closes by itself.</p>\n<script>{script}</script>\n</body>\n</html>\n"
    );
    let policy = POLICY.replace("script-src 'self'", &format!("script-src 'sha256-{hash}'"));
    let Ok(policy) = HeaderValue::from_str(&policy) else {
        return error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the page's policy is not a header",
        );
    };
    let mut r = full(StatusCode::OK, "text/html; charset=utf-8", body);
    r.headers_mut()
        .insert(header::CONTENT_SECURITY_POLICY, policy);
    r
}

/// A refusal in the one error shape, RFC 9457: `why` is its title, and its
/// kind its status's.
pub(crate) fn error(status: StatusCode, why: &str) -> Response<Out> {
    let problem = json!({
        "type": format!("{TYPE_PREFIX}{}", kind_of(status)),
        "title": why,
        "status": status.as_u16(),
    });
    full(status, "application/problem+json", problem.to_string())
}

/// The refusal of a sign-in: for a browser, which asks for a page, one that
/// says `why` and links to `again`, where another sign-in begins; for any other
/// caller [`error`].
pub(crate) fn sign_in_failed(
    headers: &HeaderMap,
    status: StatusCode,
    why: &str,
    again: &str,
) -> Response<Out> {
    refusal(headers, status, why, || pages::signin_failed(why, again))
}

/// The refusal of a sign-in that has no place just now, with when to ask again:
/// [`sign_in_failed`], but nothing has failed, and the page's own address is
/// good for another try.
pub(crate) fn busy(headers: &HeaderMap, full: Full) -> Response<Out> {
    let (status, why) = match full {
        Full::Share => (
            StatusCode::TOO_MANY_REQUESTS,
            "Many sign-ins are under way, some of them from your network. Reload this page in a few seconds.",
        ),
        Full::All => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Many sign-ins are under way. Reload this page in a few seconds.",
        ),
    };
    let mut r = refusal(headers, status, why, || pages::busy(why));
    r.headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("5"));
    r
}

/// `page` with `status` for a browser, which asks for one, and [`error`] with
/// `why` for any other caller.
fn refusal(
    headers: &HeaderMap,
    status: StatusCode,
    why: &str,
    body: impl FnOnce() -> String,
) -> Response<Out> {
    let accept = headers.get(header::ACCEPT).and_then(|a| a.to_str().ok());
    if !accept.is_some_and(|a| a.contains("text/html")) {
        return error(status, why);
    }
    let mut r = page(body());
    *r.status_mut() = status;
    let headers = r.headers_mut();
    headers.insert(header::VARY, HeaderValue::from_static("accept"));
    r
}

/// The kind a refusal of `status` is named by. A status no kind names takes
/// its family's: another 5xx is internal, another 4xx a bad request.
fn kind_of(status: StatusCode) -> &'static str {
    match status.as_u16() {
        401 => "sign-in",
        403 => "forbidden",
        404 => "not-found",
        409 => "conflict",
        413 => "too-large",
        429 => "too-many",
        502 => "bad-gateway",
        503 => "unavailable",
        500..=599 => "internal",
        _ => "bad-request",
    }
}

/// `r`, which no cache keeps, the browser's own neither: it has a code, a state, a
/// nonce or a session in it, or answers an address that has one. So there is no
/// tag by which a browser could ask for it again.
pub(crate) fn kept_by_nobody(mut r: Response<Out>) -> Response<Out> {
    let headers = r.headers_mut();
    let nobody = HeaderValue::from_static("private, no-store");
    headers.insert(header::CACHE_CONTROL, nobody);
    headers.remove(header::ETAG);
    r
}

/// `r`, which sets one cookie more.
pub(crate) fn setting(mut r: Response<Out>, cookie: &str) -> Response<Out> {
    if let Ok(c) = HeaderValue::from_str(cookie) {
        r.headers_mut().append(header::SET_COOKIE, c);
    }
    r
}

/// A 303 to `to`, with the cookies to set.
pub(crate) fn redirect(to: &str, cookies: &[String]) -> Response<Out> {
    let mut r = full(StatusCode::SEE_OTHER, "text/plain; charset=utf-8", "");
    if let Ok(v) = HeaderValue::from_str(to) {
        r.headers_mut().insert(header::LOCATION, v);
    }
    for c in cookies.iter().filter_map(|c| HeaderValue::from_str(c).ok()) {
        r.headers_mut().append(header::SET_COOKIE, c);
    }
    r
}

/// A plain 404, for a page or a call alike: a client goes by the status.
pub(crate) fn not_found() -> Response<Out> {
    full(
        StatusCode::NOT_FOUND,
        "text/plain; charset=utf-8",
        "Not found.\n",
    )
}

/// The value of `name` in a query string that has it once. Of two, one could be
/// what was looked at and the other what is used.
pub(crate) fn only<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    let named = |kv: &&str| kv.split('=').next() == Some(name);
    let once = query.split('&').filter(named).count() == 1;
    param(query, name).filter(|_| once)
}

/// The value of `name` in a query string: the first `k=v` pair whose key is
/// `name`, as written. Nothing is decoded here: values are mostly ids and
/// numbers, and a caller that wants an encoded value decodes it on its own.
pub(crate) fn param<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}
