//! Where a request comes from, for the shares of the places (the plan's 2.7).
//!
//! The program's listener is behind the people's proxy, so the connection's
//! own address is the proxy's. The proxy writes the address a request came from
//! into a header of its own, and its word beside it. `hello` names the address
//! the proxy connects from and that word, and only with both is a request the
//! proxy's. Other programs of its host connect from the same address, and the
//! word tells the proxy from them. No other header is read.
//!
//! Both headers are taken off every request, believed or not. The address is for
//! counting alone. The word says that the proxy took the request in, and so that
//! its `Host` is a name of the proxy's list. It gives no right.

use std::net::IpAddr;

use axum::extract::Request;
use axum::http::{HeaderMap, HeaderValue};
use tehas_interface_auth::places::Who;
use tehas_interface_auth::same;
use tehas_interface_inside::{CALLER_HEADER, CALLER_WORD};
use tehas_interface_model::hello::Proxy;

/// The other end of the connection a request came on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Peer(pub(crate) IpAddr);

/// The way a request came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// Through the people's proxy.
    Proxy,
    /// From the proxy's address, without its word. Whether there was none,
    /// another or two is not told apart.
    Unproven,
    /// From another address than the proxy's, straight to the program.
    Past,
    /// From this machine itself with the header for the word, where the proxy is
    /// said to connect from another address. What the header says is of no matter.
    Misnamed,
    /// From this machine itself, or no proxy is known: nothing to say of it.
    Own,
}

impl Way {
    /// What the log says of it, without the address.
    pub(crate) fn line(self) -> Option<&'static str> {
        match self {
            Way::Proxy | Way::Own => None,
            Way::Unproven => Some(
                "a request came from the address of the people's proxy and not with its word: \
                 all that come so count as one visitor. sudo industry doctor says whether the \
                 proxy is as it should be",
            ),
            Way::Past => Some(
                "a request came past industry's proxy, from another address than the proxy's: all \
                 that come from there count as one visitor",
            ),
            Way::Misnamed => Some(
                "a request came past industry's proxy, from this machine itself, but with the \
                 header for the proxy's word: if it was the proxy, it does not connect from the \
                 address that hello names, and all that come so count as one visitor. sudo \
                 industry doctor says whether the proxy is as it should be",
            ),
        }
    }
}

/// Who sent a request on a connection from `peer`, as far as their address
/// says, and the way it came. What the proxy says is taken off `headers`.
///
/// It is the address of the connection itself where the proxy does not name
/// one. It is nobody's where no proxy is known, since all may come by one then,
/// and where the proxy names itself: another program of its host passed them on,
/// and all who come by it would count as one.
pub(crate) fn of(peer: Option<Peer>, headers: &mut HeaderMap, proxy: Option<&Proxy>) -> (Who, Way) {
    let has_word = headers.contains_key(CALLER_WORD);
    let caller = one(headers, CALLER_HEADER);
    let word = one(headers, CALLER_WORD);
    let (Some(Peer(peer)), Some(proxy)) = (peer, proxy) else {
        return (Who::Unnamed, Way::Own);
    };
    let is_proxy = |a: IpAddr| a.to_canonical() == proxy.address.to_canonical();
    if !is_proxy(peer) {
        let way = match (peer.to_canonical().is_loopback(), has_word) {
            (false, _) => Way::Past,
            (true, true) => Way::Misnamed,
            (true, false) => Way::Own,
        };
        return (Who::at(peer), way);
    }
    if !word.is_some_and(|w| same(w.as_bytes(), proxy.word.expose().as_bytes())) {
        return (Who::at(peer), Way::Unproven);
    }
    let said = caller.and_then(|c| c.to_str().ok()?.parse::<IpAddr>().ok());
    let who = match said {
        Some(said) if is_proxy(said) => Who::Unnamed,
        Some(said) => Who::at(said),
        None => Who::at(peer),
    };
    (who, Way::Proxy)
}

/// The one value of the header `name`, taken off with any other of the name.
fn one(headers: &mut HeaderMap, name: &str) -> Option<HeaderValue> {
    let many = headers.get_all(name).iter().count();
    headers.remove(name).filter(|_| many == 1)
}

/// Who sent `request`, as it was noted when it came in.
pub(crate) fn noted(request: &Request) -> Who {
    let who = request.extensions().get();
    who.cloned().unwrap_or(Who::Unnamed)
}

#[cfg(test)]
mod tests {
    use tehas_interface_model::hello::Word;

    use super::*;

    const WORD: &str = "5ec2e75ec2e7";

    fn at(address: &str) -> IpAddr {
        address.parse().expect("an address")
    }

    fn proxy(address: &str) -> Proxy {
        let word = Word::new(WORD).expect("a word");
        let address = at(address);
        Proxy { address, word }
    }

    /// [`of`] for a request with these lines, and that neither header is left.
    fn sent(peer: &str, callers: &[&str], words: &[&str], proxy: Option<&Proxy>) -> (Who, Way) {
        let mut headers = HeaderMap::new();
        headers.insert("x-other", HeaderValue::from_static("stays"));
        for (name, lines) in [(CALLER_HEADER, callers), (CALLER_WORD, words)] {
            for line in lines {
                headers.append(name, line.parse().expect("a value"));
            }
        }
        let got = of(Some(Peer(at(peer))), &mut headers, proxy);
        assert_eq!(headers.len(), 1, "{callers:?} {words:?}: {headers:?}");
        assert!(headers.contains_key("x-other"));
        got
    }

    /// The address the proxy names is believed from the proxy's address and with
    /// its word alone. Else the connection's own counts.
    #[test]
    fn an_address_is_believed_from_the_proxy_with_its_word() {
        let v4 = proxy("192.0.2.1");
        let named = (Who::at(at("198.51.100.7")), Way::Proxy);
        for peer in ["192.0.2.1", "::ffff:192.0.2.1"] {
            assert_eq!(sent(peer, &["198.51.100.7"], &[WORD], Some(&v4)), named);
        }
        let v6 = proxy("2001:db8::1");
        assert_eq!(
            sent("2001:db8::1", &["198.51.100.7"], &[WORD], Some(&v6)),
            named
        );
        let own = |peer: &str, way| (Who::at(at(peer)), way);
        let longer = format!("{WORD}0");
        for words in [
            &[][..],
            &[""],
            &["5ec2e7"],
            &["5EC2E75EC2E7"],
            &[&longer],
            &[WORD, WORD],
            &[WORD, "another"],
            &["another", WORD],
        ] {
            assert_eq!(
                sent("192.0.2.1", &["198.51.100.7"], words, Some(&v4)),
                own("192.0.2.1", Way::Unproven),
                "{words:?}"
            );
        }
        assert_eq!(
            sent("192.0.2.2", &["198.51.100.7"], &[WORD], Some(&v4)),
            own("192.0.2.2", Way::Past)
        );
        for here in ["127.0.0.1", "::ffff:127.0.0.1", "::1"] {
            for words in [&[WORD][..], &["another"], &[""], &[WORD, WORD]] {
                let got = sent(here, &["198.51.100.7"], words, Some(&v4));
                assert_eq!(got, own(here, Way::Misnamed), "{words:?}");
            }
            let got = sent(here, &["198.51.100.7"], &[], Some(&v4));
            assert_eq!(got, own(here, Way::Own));
            // Where no proxy is known there is none to be named wrongly.
            let got = sent(here, &[], &[WORD], None);
            assert_eq!(got, (Who::Unnamed, Way::Own));
        }
    }

    /// industry's doctor looks for these words.
    #[test]
    fn the_log_says_what_did_not_come_through_the_proxy() {
        let words = |way: Way| way.line().unwrap_or_default();
        assert!(words(Way::Past).contains("past industry's proxy"));
        assert!(words(Way::Misnamed).contains("past industry's proxy"));
        assert!(words(Way::Unproven).contains("and not with its word"));
        for way in [Way::Past, Way::Misnamed, Way::Unproven] {
            assert!(words(way).contains("count as one visitor"));
        }
        assert_eq!([Way::Proxy, Way::Own].map(Way::line), [None, None]);
    }

    /// What is no one address is none, and one that is the proxy's own is
    /// nobody's.
    #[test]
    fn the_proxy_names_one_address_that_is_not_its_own() {
        let proxy = proxy("192.0.2.1");
        for odd in [
            &[][..],
            &[""],
            &["198.51.100.7:80"],
            &["somebody"],
            &["203.0.113.9, 198.51.100.7"],
            &["203.0.113.9", "198.51.100.7"],
        ] {
            assert_eq!(
                sent("192.0.2.1", odd, &[WORD], Some(&proxy)),
                (Who::at(at("192.0.2.1")), Way::Proxy),
                "{odd:?}"
            );
        }
        for own in ["192.0.2.1", "::ffff:192.0.2.1"] {
            assert_eq!(
                sent("192.0.2.1", &[own], &[WORD], Some(&proxy)),
                (Who::Unnamed, Way::Proxy)
            );
        }
    }

    /// With no proxy known nobody is believed, and nobody is told apart.
    #[test]
    fn with_no_proxy_nobody_has_an_address() {
        assert_eq!(
            sent("192.0.2.1", &["198.51.100.7"], &[WORD], None),
            (Who::Unnamed, Way::Own)
        );
        let mut headers = HeaderMap::new();
        headers.insert(CALLER_WORD, HeaderValue::from_static(WORD));
        let got = of(None, &mut headers, Some(&proxy("192.0.2.1")));
        assert_eq!(got, (Who::Unnamed, Way::Own));
        assert!(headers.is_empty());
    }
}
