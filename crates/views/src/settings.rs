//! What an origin and a name are, by industry's settings' one rule, under
//! the paths the copied files name them by.

#[cfg(test)]
pub(crate) mod view {
    pub(crate) mod annex;
}

/// A name that can be a DNS label: the project's name is its dashboard's
/// (`<project>.<domain>`).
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
/// slash, so it can go in a `frame-ancestors` header as it is. An IPv6
/// literal is refused too: nothing here needs one.
pub(crate) fn is_origin(s: &str) -> bool {
    origin_host(s).is_some_and(|h| h.len() <= 253 && h.split('.').all(is_name))
}

#[cfg(test)]
mod tests {
    use crate::settings;

    #[test]
    fn origins() {
        for good in [
            "https://concierge.example.org",
            "http://concierge.tehas",
            "http://localhost:8491",
            "https://a.example.org:65535",
            "http://192.0.2.1:8491",
        ] {
            assert!(settings::is_origin(good), "{good:?}");
        }
        for bad in [
            "",
            "example.org",
            "ftp://example.org",
            "HTTPS://example.org",
            "https://",
            "https://:443",
            "https://example.org/",
            "https://example.org/path",
            "https://example.org?x=1",
            "https://example.org#top",
            "https://me@example.org",
            "https://me:pw@example.org",
            "https://example.org:",
            "https://example.org:0",
            "https://example.org:65536",
            "https://example.org:0443",
            "https://example.org:+443",
            "https://example.org:http",
            "https://Example.org",
            "https://exa mple.org",
            "https://example.org.",
            "https://.example.org",
            "https://*.example.org",
            "https://[::1]:8491",
            "https://example.org\n",
            "https://example.org; script-src *",
        ] {
            assert!(!settings::is_origin(bad), "{bad:?}");
        }
    }
}
