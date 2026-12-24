//! Where a request comes from, for the shares of the places (the plan's 2.7).
//!
//! The program's listener is behind the people's proxy, so the connection's
//! own address is the proxy's. `hello` names the addresses the proxy connects
//! from (`proxies`), and only from those is an address of a visitor believed:
//! the last entry of `X-Forwarded-For`, the one the proxy itself wrote. No
//! other header is read. Whoever comes another way has no address here.

use std::net::IpAddr;

use axum::extract::Request;
use axum::http::HeaderMap;
use tehas_interface_auth::places::Who;

/// The other end of the connection a request came on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Peer(pub(crate) IpAddr);

const FORWARDED: &str = "x-forwarded-for";

/// Who sent `request`, as far as their address says.
pub(crate) fn of(request: &Request, proxies: &[IpAddr]) -> Who {
    let peer = request.extensions().get::<Peer>();
    named(peer.map(|p| p.0), request.headers(), proxies).map_or(Who::Unnamed, Who::at)
}

/// Who sent `request`, as the listener noted it.
pub(crate) fn noted(request: &Request) -> Who {
    let who = request.extensions().get();
    who.cloned().unwrap_or(Who::Unnamed)
}

fn named(peer: Option<IpAddr>, headers: &HeaderMap, proxies: &[IpAddr]) -> Option<IpAddr> {
    let peer = peer?.to_canonical();
    if !proxies.iter().any(|p| p.to_canonical() == peer) {
        return None;
    }
    let last = headers.get_all(FORWARDED).iter().next_back()?;
    // What stands before it is the visitor's own, and may be no text at all.
    let last = last.as_bytes().rsplit(|b| *b == b',').next()?;
    std::str::from_utf8(last).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderName, HeaderValue};

    use super::*;

    #[test]
    fn the_last_entry_is_believed_and_only_from_the_proxy() {
        let address = |s: &str| s.parse::<IpAddr>().expect("an address");
        let proxies = [address("192.0.2.1"), address("2001:db8::1")];
        let from = |peer: &str, sent: &[&str]| {
            let mut headers = HeaderMap::new();
            for line in sent {
                headers.append(FORWARDED, line.parse().expect("a value"));
            }
            named(Some(address(peer)), &headers, &proxies)
        };
        let visitor = Some(address("198.51.100.7"));
        for peer in ["192.0.2.1", "::ffff:192.0.2.1", "2001:db8::1"] {
            assert_eq!(from(peer, &["198.51.100.7"]), visitor, "{peer}");
        }
        assert_eq!(from("192.0.2.2", &["198.51.100.7"]), None);
        // What the visitor wrote stands before what the proxy added.
        for sent in [
            &["203.0.113.9, 198.51.100.7"][..],
            &["203.0.113.9,198.51.100.7"],
            &["203.0.113.9", "198.51.100.7"],
        ] {
            assert_eq!(from("192.0.2.1", sent), visitor, "{sent:?}");
        }
        for odd in ["", "198.51.100.7, ", "198.51.100.7:80", "somebody"] {
            assert_eq!(from("192.0.2.1", &[odd]), None, "{odd:?}");
        }
        assert_eq!(from("192.0.2.1", &[]), None);
        let odd = HeaderValue::from_bytes(b"\xff\xfe, 198.51.100.7").expect("a value");
        let headers = HeaderMap::from_iter([(HeaderName::from_static(FORWARDED), odd)]);
        assert_eq!(named(Some(proxies[0]), &headers, &proxies), visitor);
        let mut headers = HeaderMap::new();
        headers.insert(FORWARDED, "198.51.100.7".parse().expect("a value"));
        assert_eq!(named(None, &headers, &proxies), None);
        assert_eq!(named(Some(proxies[0]), &headers, &[]), None);
    }
}
