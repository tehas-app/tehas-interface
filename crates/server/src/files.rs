//! The files the pages load, from the fixed list built into the program
//! (`interface_pages::pages::asset`): tehas-industry's asset arms, copied. The
//! files are industry's too, but for `features.pure.js` and `flags.pure.js` on
//! the chat and landing sites, which the feature flags brought (F2).
//! What each is answered with is on the crate's page.

use axum::extract::Request as AxumRequest;
use bytes::Bytes;
use http_body_util::Full;
use hyper::header::{self, HeaderValue};
use hyper::{Method, Response, StatusCode};
use interface_pages::{assets, pages};
use interface_site::theme;
use tehas_interface_routes::{Audience, Kind, Part, Prefix, Registration};

use crate::gzip::Packed;

type Out = axum::body::Body;

/// The files that keep their names, beside the fonts.
const MARKS: [&str; 2] = ["/favicon.svg", "/tehas-logotype.svg"];

/// The routes of every file [`h_asset`] answers: one core route of `part` for
/// each path, for `GET` and open to all, so that any other path or method
/// stays with the rest of the site.
pub fn asset_routes(part: &Part) -> Vec<Registration> {
    routes(part, pages::asset)
}

/// The routes of every file [`h_ticket_asset`] answers, as [`asset_routes`].
pub fn ticket_asset_routes(part: &Part) -> Vec<Registration> {
    routes(part, pages::ticket_asset)
}

fn routes(part: &Part, lookup: AssetLookup) -> Vec<Registration> {
    let fonts = theme::FONTS.iter().map(|(name, _)| *name);
    let fonts = fonts.chain([theme::LICENCE_NAME]);
    let named = assets::FILES.iter().map(|a| a.path);
    let named = named.chain(assets::PLAIN.iter().map(|(asked, _)| *asked));
    let all = named.chain(MARKS).map(str::to_owned);
    all.chain(fonts.map(|name| format!("/fonts/{name}")))
        .filter(|path| lookup(path).is_some())
        .map(|path| Registration {
            prefix: Prefix::parse(&path).expect("a file's path is a plain one"),
            part: part.clone(),
            kind: Kind::Core,
            methods: [tehas_interface_routes::Method::Get].into_iter().collect(),
            audience: Audience::Public,
            stream: false,
        })
        .collect()
}

/// A reply of `status` and content type `kind`, with no other header.
pub(crate) fn reply(
    status: StatusCode,
    kind: &'static str,
    body: impl Into<Bytes>,
) -> Response<Full<Bytes>> {
    let mut r = Response::new(Full::new(body.into()));
    *r.status_mut() = status;
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    r
}

/// `r` with the workshop's headers: checked before each use, never sniffed.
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
    full(
        StatusCode::NOT_FOUND,
        "text/plain; charset=utf-8",
        "Not found.\n",
    )
}

/// A file a page loads. One named by the hash of its bytes never changes,
/// so a browser keeps it for a year without asking again, and it goes out
/// gzip, compressed once, to a browser that takes that. Any other, such as a
/// script under the plain name an import asks for, is checked before each
/// use, as a page is, and costs a 304 with no body while it reads the same.
fn asset_reply(
    path: &str,
    kind: &'static str,
    bytes: Bytes,
    request: &hyper::HeaderMap,
) -> Response<Out> {
    static PACKED: Packed = Packed::new();
    if !pages::hashed(path) {
        let tag = tag_of(&bytes);
        let mut r = full(StatusCode::OK, kind, bytes);
        r.headers_mut().insert(header::ETAG, tag);
        return unless_held(request.get(header::IF_NONE_MATCH), r);
    }
    let body = PACKED.body(path, request, bytes);
    let mut r = full(StatusCode::OK, kind, body.bytes.clone());
    body.mark(r.headers_mut());
    r.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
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

/// Whether `if_none_match` names `tag`, by the weak comparison the header
/// takes (RFC 9110, 13.1.2): a proxy that compresses may mark it weak.
fn names_tag(if_none_match: &HeaderValue, tag: &HeaderValue) -> bool {
    let (Ok(list), Ok(tag)) = (if_none_match.to_str(), tag.to_str()) else {
        return false;
    };
    let tag = tag.trim_start_matches("W/");
    list.split(',')
        .map(str::trim)
        .any(|t| t == "*" || t.trim_start_matches("W/") == tag)
}

/// `r`, or a 304 with no body when it is a page the client already holds.
fn unless_held(if_none_match: Option<&HeaderValue>, r: Response<Out>) -> Response<Out> {
    let held = r.status() == StatusCode::OK
        && if_none_match
            .zip(r.headers().get(header::ETAG))
            .is_some_and(|(asked, tag)| names_tag(asked, tag));
    if !held {
        return r;
    }
    let (mut parts, _) = r.into_parts();
    parts.status = StatusCode::NOT_MODIFIED;
    parts.headers.remove(header::CONTENT_TYPE);
    Response::from_parts(parts, axum::body::Body::empty())
}

/// A site's asset lookup: the table that turns a path into a kind and
/// bytes.
type AssetLookup = fn(&str) -> Option<(&'static str, &'static [u8])>;

/// The two asset arms' three steps: check GET, look the path up with the
/// site's lookup, answer with [`asset_reply`] or not-found (#2151).
fn asset_arm(req: &AxumRequest, lookup: AssetLookup) -> Response<Out> {
    if req.method() != Method::GET {
        return not_found();
    }
    let path = req.uri().path();
    match lookup(path) {
        Some((kind, bytes)) => asset_reply(path, kind, Bytes::from_static(bytes), req.headers()),
        None => not_found(),
    }
}

/// The answer of the chat and landing sites: any file the pages load, and a
/// plain 404 to another path or method.
pub async fn h_asset(req: AxumRequest) -> Response<Out> {
    asset_arm(&req, pages::asset)
}

/// The answer of a host site: the files of the ticket page alone.
pub async fn h_ticket_asset(req: AxumRequest) -> Response<Out> {
    asset_arm(&req, pages::ticket_asset)
}

#[cfg(test)]
mod tests {
    use axum::body::HttpBody as _;

    use super::*;

    /// What a page is answered with, as far as these tests read it: its
    /// bytes and their tag.
    fn page(body: String) -> Response<Out> {
        let tag = tag_of(body.as_bytes());
        let mut r = full(StatusCode::OK, "text/html; charset=utf-8", body);
        r.headers_mut().insert(header::ETAG, tag);
        r
    }

    #[test]
    fn a_page_carries_a_tag_of_its_bytes() {
        let a = page("<p>a</p>".into());
        let tag = a.headers().get(header::ETAG).unwrap().clone();
        let same = page("<p>a</p>".into());
        assert_eq!(same.headers().get(header::ETAG), Some(&tag));
        let other = page("<p>b</p>".into());
        assert_ne!(other.headers().get(header::ETAG), Some(&tag));
        let t = tag.to_str().unwrap();
        assert!(t.starts_with('"') && t.ends_with('"') && t.len() > 2, "{t}");
    }

    #[test]
    fn a_held_page_is_a_304_with_no_body() {
        let tag = page("<p>a</p>".into())
            .headers()
            .get(header::ETAG)
            .unwrap()
            .clone();
        let h = |v: &str| HeaderValue::from_str(v).unwrap();
        let weak = h(&format!("W/{}", tag.to_str().unwrap()));
        let listed = h(&format!("\"x\", {}", tag.to_str().unwrap()));
        for asked in [tag.clone(), weak, listed, h("*")] {
            let r = unless_held(Some(&asked), page("<p>a</p>".into()));
            assert_eq!(r.status(), StatusCode::NOT_MODIFIED, "{asked:?}");
            assert_eq!(r.headers().get(header::ETAG), Some(&tag));
            assert!(r.headers().get(header::CONTENT_TYPE).is_none());
            assert_eq!(r.body().size_hint().exact(), Some(0));
        }
    }

    #[test]
    fn a_changed_page_or_one_not_held_goes_out_whole() {
        let old = page("<p>a</p>".into())
            .headers()
            .get(header::ETAG)
            .unwrap()
            .clone();
        let r = unless_held(Some(&old), page("<p>b</p>".into()));
        assert_eq!(r.status(), StatusCode::OK);
        let r = unless_held(None, page("<p>a</p>".into()));
        assert_eq!(r.status(), StatusCode::OK);
        // Only a page has a tag: anything else goes out as it is.
        let r = unless_held(
            Some(&HeaderValue::from_static("*")),
            full(StatusCode::OK, "text/plain; charset=utf-8", "ok"),
        );
        assert_eq!(r.status(), StatusCode::OK);
        let mut missing = page("<p>a</p>".into());
        *missing.status_mut() = StatusCode::NOT_FOUND;
        assert_eq!(
            unless_held(Some(&old), missing).status(),
            StatusCode::NOT_FOUND
        );
    }

    /// The vendored element that frames a plugin's view, as the pinned
    /// tehas release ships it (#2528).
    const PLUGIN_VIEW: &[u8] = include_bytes!("../../../vendor/tehas/host/fun/kit/plugin-view.js");

    /// The element that frames a plugin's view is served as the pinned
    /// tehas release vendors it, byte for byte and under the name of its
    /// hash, so the shell frames an annex's view with the very channel,
    /// limits and confirms a factory plugin's view has (#2528).
    #[test]
    fn the_plugin_view_element_is_served_as_vendored() {
        use sha2::Digest;
        let served = interface_pages::assets::FILES
            .iter()
            .find(|a| a.bytes == PLUGIN_VIEW)
            .expect("plugin-view.js is served");
        assert_eq!(served.kind, "text/javascript; charset=utf-8");
        let hash: String = sha2::Sha256::digest(PLUGIN_VIEW)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(served.path, format!("/plugin-view.{}.js", &hash[..8]));
        assert!(pages::hashed(served.path), "{}", served.path);
        let manifest = include_str!("../../../vendor/tehas/host/fun/kit/MANIFEST");
        let line = format!("file {hash} {} plugin-view.js", PLUGIN_VIEW.len());
        assert!(manifest.lines().any(|l| l == line), "{line}");
        assert_eq!(
            include_str!("../../../vendor/tehas/PIN").trim(),
            "v2.1.0-beta.6"
        );
        let text = std::str::from_utf8(PLUGIN_VIEW).unwrap();
        for limit in [
            "export const SANDBOX = \"allow-scripts\";",
            "export const MESSAGE_MAX = 65536;",
            "export const RATE = 20;",
            "export const LOAD_MAX = 2000;",
        ] {
            assert!(text.contains(limit), "{limit}");
        }
    }
}
