//! Where the plants are.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plant {
    scheme: Scheme,
    authority: Authority,
    host: Option<HeaderValue>,
    pub(crate) key: DoorKey,
}

/// Text that is no plant's address. The text is not repeated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadUrl;

/// A site's origin that is not as a browser writes it, so that no request of
/// the site's own pages would be known by it. The text is not repeated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadOrigin;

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
fn origin(url: &str) -> Result<(Scheme, Authority), BadUrl> {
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

/// The scheme and authority of a site's origin, which is to be, letter for
/// letter, what a browser sends as `origin`.
pub(crate) fn site_origin(url: &str) -> Result<(Scheme, Authority), BadOrigin> {
    let (scheme, authority) = origin(url).map_err(|_| BadOrigin)?;
    let host = authority.host();
    let usual = if scheme == Scheme::HTTPS { 443 } else { 80 };
    let written = match authority.port_u16() {
        Some(port) if port != usual => format!("{scheme}://{host}:{port}"),
        _ => format!("{scheme}://{host}"),
    };
    if url != written || !is_browsers_host(host) {
        return Err(BadOrigin);
    }
    Ok((scheme, authority))
}

/// Whether a browser writes `host` so: in lower case, and an address in its
/// one short form.
fn is_browsers_host(host: &str) -> bool {
    if let Some(v6) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        // One that holds an IPv4 address is printed here with dots, and by a
        // browser without. No site is at such an address, so both are refused.
        let same = |a: Ipv6Addr| a.to_string() == v6;
        return !v6.contains('.') && v6.parse().is_ok_and(same);
    }
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b);
    let word = |label: &str| !label.is_empty() && label.bytes().all(plain);
    // A browser reads a host that ends in a number as an address, however it
    // is spelled. No name's last label begins with a digit.
    let last = host.rsplit('.').next().unwrap_or_default();
    let number = last.starts_with(|c: char| c.is_ascii_digit());
    host.split('.').all(word) && (!number || host.parse::<Ipv4Addr>().is_ok())
}

impl fmt::Display for BadUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not an http or https origin alone")
    }
}

impl std::error::Error for BadUrl {}

impl fmt::Display for BadOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the site's origin is not as a browser writes it: http:// or https://, \
             the host in lower case, a port only where it is not the scheme's own, \
             and nothing after, not even a /",
        )
    }
}

impl std::error::Error for BadOrigin {}
