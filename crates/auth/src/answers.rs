//! The answers of tehas-industry's workshop the sign-in gives, copied: a
//! page with its policy, the frame's page, a redirect, a refusal in the one
//! error shape, and the read of a small body.

use axum::body::Body;
use axum::extract::Request;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{Response, StatusCode};
use bytes::Bytes;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use interface_pages::pages;
use serde_json::{Value, json};

pub(crate) type Out = Body;

/// The most of a body [`read_body`] takes.
pub(crate) const BODY_MAX: usize = 64 << 10;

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

/// The pop-up's page that hands a program's frame its code: one inline
/// script, allowed by its hash alone, that posts the code to `origin` and
/// nowhere else. Never framed and never kept, since the code is in it.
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
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    r
}

/// `v` as a JSON reply.
pub(crate) fn json_answer(status: StatusCode, v: &Value) -> Response<Out> {
    full(status, "application/json", v.to_string())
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
    let accept = headers.get(header::ACCEPT).and_then(|a| a.to_str().ok());
    if !accept.is_some_and(|a| a.contains("text/html")) {
        return error(status, why);
    }
    let mut r = page(pages::signin_failed(why, again));
    *r.status_mut() = status;
    let headers = r.headers_mut();
    headers.remove(header::ETAG);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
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

/// The request's body, or the refusal of one over [`BODY_MAX`] or broken off.
pub(crate) async fn read_body(req: Request) -> Result<Bytes, Box<Response<Out>>> {
    let refuse = |status, why| Box::new(error(status, why));
    let too_big = || refuse(StatusCode::PAYLOAD_TOO_LARGE, "the request is too big");
    let declared = req
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok());
    if declared.is_some_and(|n| n > BODY_MAX) {
        return Err(too_big());
    }
    match Limited::new(req.into_body(), BODY_MAX).collect().await {
        Ok(b) => Ok(b.to_bytes()),
        Err(e) if e.is::<LengthLimitError>() => Err(too_big()),
        Err(_) => Err(refuse(
            StatusCode::BAD_REQUEST,
            "the request could not be read",
        )),
    }
}
