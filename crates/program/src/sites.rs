//! The people's origins and the sites they are (the design's 1). `hello`
//! names each origin and its site; a request's `Host` names one, and only
//! one, site. Caddy has already chosen which address the request came to;
//! the `Host` is what says which person's site it is for.

use std::collections::BTreeSet;

use tehas_interface_auth::names;
use tehas_interface_inside::is_host;
use tehas_interface_model::hello::{self, Hello, OriginSite};

/// The site a request's `Host` picks. The pages of each come with N3 and
/// N5; N1 only picks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Site {
    /// `industry.<domain>`: the landing.
    Landing,
    /// `chat.<domain>`.
    Chat,
    /// `<factory>-host.<domain>`: one factory's host.
    Host {
        /// The factory the host names.
        factory: String,
    },
    /// `<factory>.<domain>`: one factory's own site, its dashboard. Only
    /// `/host/` of it is this listener's, and it holds no session.
    Factory {
        /// The factory.
        factory: String,
    },
    /// `<annex>-view.<domain>`: one annex's own view site (N5).
    AnnexView {
        /// The annex.
        annex: String,
    },
}

/// One origin as the listener knows it: the host name, lowercase and
/// without a port, and the site behind it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    host: String,
    site: Site,
    /// The whole origin, as a browser writes it.
    address: String,
}

/// The origins of `hello`, ready for [`pick`].
pub fn from_hello(hello: &Hello) -> Vec<Origin> {
    hello
        .origins
        .iter()
        .map(|origin| Origin {
            host: bare(&origin.host),
            site: site_of(&origin.site),
            address: origin.origin.clone(),
        })
        .collect()
}

/// The whole origin of `site`, as a browser writes it.
pub(crate) fn address_of<'a>(origins: &'a [Origin], site: &Site) -> Option<&'a str> {
    let mut origins = origins.iter();
    let origin = origins.find(|origin| origin.site == *site)?;
    Some(&origin.address)
}

/// The site the `Host` value names, and none when no origin does. The
/// match is on the name alone: lowercase, with any port left out, as
/// browsers and Caddy write `Host` (the design's 1).
pub fn pick<'a>(origins: &'a [Origin], host: &str) -> Option<&'a Site> {
    let want = bare(host);
    origins
        .iter()
        .find(|origin| origin.host == want)
        .map(|origin| &origin.site)
}

/// The host's name of the one site whose name begins with the first label of
/// `host`. None where no site has it, or more than one.
pub(crate) fn by_first_label<'a>(origins: &'a [Origin], host: &str) -> Option<&'a str> {
    let first = |name: &str| name.split('.').next().unwrap_or(name).to_owned();
    let want = first(&bare(host));
    let mut found = origins.iter().filter(|o| first(&o.host) == want);
    match (found.next(), found.next()) {
        (Some(one), None) => Some(&one.host),
        _ => None,
    }
}

/// What is wrong with the hosts of `hello`, if anything: one with an empty
/// part, one that two sites have, or a web host that is no name. A length is
/// no reason not to start, and neither is a web host left empty.
pub(crate) fn check_hosts(hello: &Hello) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for hello::Origin { host, .. } in &hello.origins {
        if host.split('.').any(str::is_empty) {
            return Err(format!(
                "hello names the host {host:?}, which has an empty part"
            ));
        }
        if !seen.insert(host.to_ascii_lowercase()) {
            return Err(format!("hello names the host {host:?} for two sites"));
        }
    }
    let web_host = &hello.adapter.web_host;
    if !web_host.is_empty() && (web_host.contains(':') || !is_host(web_host)) {
        return Err(format!(
            "hello names the web host {web_host:?}, which is no name"
        ));
    }
    Ok(())
}

/// Whether `origin` is one a browser writes for `host`: `http` or `https`,
/// that name in lower case, and a port only when it is not the scheme's own.
/// Anything more, a path or a `;`, would end up in a page's policy.
pub(crate) fn is_origin_of(origin: &str, host: &str) -> bool {
    let Some((scheme, rest)) = origin.split_once("://") else {
        return false;
    };
    let own = match scheme {
        "http" => 80,
        "https" => 443,
        _ => return false,
    };
    let (name, port) = match rest.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (rest, None),
    };
    let port_stands = port.is_none_or(|port| {
        port.parse::<u16>()
            .is_ok_and(|n| n != 0 && n != own && n.to_string() == port)
    });
    port_stands && is_host(name) && name == host.to_ascii_lowercase()
}

/// Whether the origins of `hello` are of one landing site, as the sign-in takes
/// them to be. It makes the chat's, each host site's and each factory's origin
/// from the landing site's by a rule for names, and it marks its cookies by the
/// scheme: over http, where they have no mark, only a suffix of one label keeps
/// another name from setting one. The answer names the first origin that is not
/// so.
pub(crate) fn check(hello: &Hello) -> Result<(), String> {
    let landing = hello
        .origins
        .iter()
        .find(|origin| origin.site == OriginSite::Landing)
        .ok_or("hello names no landing site")?;
    for hello::Origin { origin, site, .. } in &hello.origins {
        let name = origin.strip_prefix("http://");
        let suffix = name.and_then(|name| name.split_once('.')).map(|(_, s)| s);
        if name.is_some() && suffix.is_none_or(|s| s.is_empty() || s.contains('.')) {
            return Err(format!(
                "hello names origin {origin:?}, which is http and not under a suffix of one label"
            ));
        }
        let made = match site {
            OriginSite::Landing => names::dashboard_origin(&landing.origin, names::INDUSTRY_NAME),
            OriginSite::Chat => names::dashboard_origin(&landing.origin, names::CHAT_NAME),
            OriginSite::Host { factory } => names::host_origin(&landing.origin, factory),
            OriginSite::Factory { factory } => names::dashboard_origin(&landing.origin, factory),
            OriginSite::AnnexView { .. } => continue,
        };
        if made.as_ref() != Some(origin) {
            return Err(format!(
                "hello names origin {origin:?}, which is not the one its landing site {:?} gives: {}",
                landing.origin,
                made.as_deref().unwrap_or("none"),
            ));
        }
    }
    Ok(())
}

/// The host as it matches: lowercase, and with the port left out.
fn bare(host: &str) -> String {
    host.split(':').next().unwrap_or(host).to_ascii_lowercase()
}

fn site_of(site: &OriginSite) -> Site {
    match site {
        OriginSite::Landing => Site::Landing,
        OriginSite::Chat => Site::Chat,
        OriginSite::Host { factory } => Site::Host {
            factory: factory.clone(),
        },
        OriginSite::Factory { factory } => Site::Factory {
            factory: factory.clone(),
        },
        OriginSite::AnnexView { annex } => Site::AnnexView {
            annex: annex.clone(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(hosts: &[&str]) -> Vec<Origin> {
        let origin = |host: &&str| Origin {
            host: (*host).to_owned(),
            site: Site::Landing,
            address: String::new(),
        };
        hosts.iter().map(origin).collect()
    }

    /// The whole first label says one site, and where two begin with it none.
    #[test]
    fn a_first_label_says_one_site_or_none() {
        let origins = named(&["industry.example", "acme.example", "acme-host.example"]);
        for (host, own) in [
            ("industry.tail.proxys", Some("industry.example")),
            ("ACME.proxys:8443", Some("acme.example")),
            ("acme-host", Some("acme-host.example")),
            ("industr.proxys", None),
            ("x.acme.proxys", None),
            (".example", None),
            ("", None),
        ] {
            assert_eq!(by_first_label(&origins, host), own, "{host}");
        }
        let two = named(&["acme.example", "acme.other"]);
        for host in ["acme.proxys", "acme.example"] {
            assert_eq!(by_first_label(&two, host), None, "{host}");
        }
    }
}
