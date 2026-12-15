//! Where the plants are.

use std::fmt;

use axum::http::uri::{Authority, PathAndQuery, Scheme};
use axum::http::{HeaderValue, Uri};
use tehas_interface_routes::Part;

use crate::DoorKey;

/// The registered annexes. Industry supplies it; every forwarded request
/// asks, many at once, so it answers from memory.
pub trait Plants: Send + Sync + 'static {
    /// The plant of `part`, or None when no such annex is registered now.
    fn plant(&self, part: &Part) -> Option<Plant>;
}

/// One annex's plant: where it is, and the key its requests are signed with.
#[derive(Clone, Debug)]
pub struct Plant {
    scheme: Scheme,
    authority: Authority,
    host: Option<HeaderValue>,
    pub(crate) key: DoorKey,
}

/// Text that is no plant's address. The text is not repeated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadUrl;

impl Plant {
    /// The plant at `url`, an http or https origin with no path, query or
    /// user in it. Where plain http may go is the connector's to hold.
    pub fn new(url: &str, key: DoorKey) -> Result<Plant, BadUrl> {
        let (scheme, authority) = origin(url)?;
        Ok(Plant {
            scheme,
            authority,
            host: None,
            key,
        })
    }

    /// The same plant asked for as `host`, where it is reached through a
    /// proxy at another address, as industry's bridge is.
    pub fn named(self, host: &str) -> Result<Plant, BadUrl> {
        let host = host.parse::<Authority>().map_err(|_| BadUrl)?;
        if host.as_str().contains('@') {
            return Err(BadUrl);
        }
        let host = HeaderValue::from_str(host.as_str()).map_err(|_| BadUrl)?;
        Ok(Plant {
            host: Some(host),
            ..self
        })
    }

    pub(crate) fn uri(&self, target: PathAndQuery) -> Option<Uri> {
        let whole = Uri::builder()
            .scheme(self.scheme.clone())
            .authority(self.authority.clone());
        whole.path_and_query(target).build().ok()
    }

    pub(crate) fn host(&self) -> Option<&HeaderValue> {
        self.host.as_ref()
    }
}

/// The scheme and authority of an http or https origin, and nothing else.
pub(crate) fn origin(url: &str) -> Result<(Scheme, Authority), BadUrl> {
    let parts = url.parse::<Uri>().map_err(|_| BadUrl)?.into_parts();
    let (Some(scheme), Some(authority)) = (parts.scheme, parts.authority) else {
        return Err(BadUrl);
    };
    let bare = parts.path_and_query.is_none_or(|p| p.as_str() == "/");
    let web = scheme == Scheme::HTTP || scheme == Scheme::HTTPS;
    // A fragment is cut off by the parser, so it is looked for in the text.
    if !bare || !web || authority.as_str().contains('@') || url.contains('#') {
        return Err(BadUrl);
    }
    Ok((scheme, authority))
}

impl fmt::Display for BadUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not an http or https origin alone")
    }
}

impl std::error::Error for BadUrl {}
