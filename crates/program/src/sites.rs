//! The people's origins and the sites they are (the design's 1). `hello`
//! names each origin and its site; a request's `Host` names one, and only
//! one, site. Caddy has already chosen which address the request came to;
//! the `Host` is what says which person's site it is for.

use tehas_interface_model::hello::{Hello, OriginSite};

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
}

/// The origins of `hello`, ready for [`pick`].
pub fn from_hello(hello: &Hello) -> Vec<Origin> {
    hello
        .origins
        .iter()
        .map(|origin| Origin {
            host: bare(&origin.host),
            site: site_of(&origin.site),
        })
        .collect()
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
