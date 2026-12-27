//! How a site's origin is made from the landing site's, as industry's
//! settings make it. What a setting may hold is checked there.

/// What follows a factory's name in the first label of its host site,
/// `<factory>-host.<suffix>`, where its ticket pages and their session are
/// (spec `2026-11-08-host-bridge.md`, "The host site"). A factory's own site
/// holds no session, so its ticket pages have no other home. It is a sibling
/// of the factory's site, never a name under it.
pub const HOST_LABEL: &str = "-host";

/// The chat's name, `chat.<domain>`. No project may take it.
pub const CHAT_NAME: &str = "chat";
/// The landing page's name, `industry.<domain>`. No project may take it.
pub const INDUSTRY_NAME: &str = "industry";

/// Where `factory`'s host site is: [`dashboard_origin`] of
/// `<factory>-host` ([`HOST_LABEL`]). None when `url` has no first label `industry`.
pub fn host_origin(url: &str, factory: &str) -> Option<String> {
    dashboard_origin(url, &format!("{factory}{HOST_LABEL}"))
}

/// Where `factory`'s dashboard is if it is where `init` puts it: `url`, the
/// `[workshop]` one, with its first label `industry` replaced by the factory's
/// name. None when `url` has no such first label.
pub fn dashboard_origin(url: &str, factory: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let rest = rest.strip_prefix(INDUSTRY_NAME)?;
    (rest.is_empty() || rest.starts_with(['.', ':'])).then(|| format!("{scheme}://{factory}{rest}"))
}

/// A name that can be a DNS label.
fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

/// The host of an origin, see [`is_origin`]: without its scheme and port.
fn origin_host(s: &str) -> Option<&str> {
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))?;
    match rest.split_once(':') {
        Some((host, port)) => {
            let whole = !port.starts_with('0') && port.bytes().all(|b| b.is_ascii_digit());
            (whole && port.parse::<u16>().is_ok()).then_some(host)
        }
        None => Some(rest),
    }
}

/// An origin as a browser writes it: `http` or `https`, a host of lowercase
/// labels, and a port if any. No path, query, user, wildcard or trailing
/// slash. It is what industry's settings take for an annex's `url`, so an
/// origin of another shape is no annex's.
pub(crate) fn is_origin(s: &str) -> bool {
    origin_host(s).is_some_and(|h| h.len() <= 253 && h.split('.').all(is_name))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_host_site_is_the_factory_s_name_and_the_host_label() {
        assert_eq!(
            super::host_origin("http://industry.tehas:8490", "acme-web").as_deref(),
            Some("http://acme-web-host.tehas:8490")
        );
        assert_eq!(super::host_origin("http://chat.tehas", "acme-web"), None);
    }

    #[test]
    fn a_dashboard_origin_is_the_url_with_the_factorys_name_for_its_first_label() {
        let cases = [
            ("http://industry.tehas", "http://acme-web.tehas"),
            ("http://industry.tehas:8490", "http://acme-web.tehas:8490"),
            ("https://industry.tehas", "https://acme-web.tehas"),
            // Only the first label, whatever the rest says.
            (
                "http://industry.industry.tehas",
                "http://acme-web.industry.tehas",
            ),
        ];
        for (url, want) in cases {
            assert_eq!(
                super::dashboard_origin(url, "acme-web").as_deref(),
                Some(want)
            );
        }
        assert_eq!(
            super::dashboard_origin("http://chat.tehas", "acme-web"),
            None
        );
    }
}
