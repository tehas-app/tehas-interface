//! The start of the internal API: what `GET /v1/hello` answers on
//! `ui.sock`, and all the program reads before it binds anything (the
//! design's 2.4 endpoint 1, 2.6 and 4.1). Industry fills it from the
//! workshop's own knowledge; the program reads it once, at its start, and
//! no setting of its own beside that, and the one secret in it is the word of
//! the people's proxy (decision 1, the E6 condition).

use std::fmt;
use std::net::IpAddr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// What `hello` answers: the versions, the origins, the factories and the
/// code host (the design's 2.4 endpoint 1). Both sides come from one industry
/// tarball and one pinned Interface tag (the design's 4.3), so
/// [`Hello::interface`] and [`Hello::api`] matching the program's own is
/// the rule, and a mismatch is a broken install — which the program
/// answers by exiting 78 (the design's 2.6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Industry's version, as its release names it. The program logs it and
    /// binds nothing by it: industry's version belongs to industry, and
    /// both come of the same tarball (the design's 4.3).
    pub industry: String,
    /// The Interface tag this release pins. The program is built from that
    /// tag; if `hello` names another, the two sides do not come of one
    /// install (the design's 4.3).
    pub interface: String,
    /// The internal API's version. It is internal and changes in any
    /// release, with both sides (the design's 2.6).
    pub api: u32,
    /// The people's listener: the address `[workshop] listen` names, which
    /// `hello` hands over so the program needs no setting (the design's
    /// 4.1). The same address Caddy sends `industry.`, `chat.`,
    /// `<factory>-host.` and `<annex>-view.` to.
    pub listen: String,
    /// Every origin the program serves and the site each is: what a
    /// request's `Host` names (the design's 1, and the names of industry's
    /// `service-containers/names.rs`).
    pub origins: Vec<Origin>,
    /// The factories of `[workshop]`, the ones with a chat: the menu and
    /// the chat links name these, in this order. Not every known factory is
    /// one ([`Known::factories`](crate::Known) has them all).
    pub factories: Vec<String>,
    /// The factories with a Milestones view, and so with a Releases page.
    /// Industry fixes them at its own start, as it does
    /// [`factories`](Hello::factories), so they are said here once and not
    /// with each page's reads.
    pub milestones: Vec<String>,
    /// The code host, as the pages name it and link to it.
    pub adapter: Adapter,
    /// The people's proxy, by its address and its word. The program believes
    /// what a request says of where a visitor comes from, and by which name of
    /// the proxy's, only from that address and with that word. Optional: left
    /// out, there is none.
    #[serde(default, skip_serializing_if = "Proxied::is_unnamed")]
    pub proxy: Proxied,
}

/// What `hello` says of the people's proxy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Proxied {
    /// Nothing.
    #[default]
    Unnamed,
    /// Something that is no address with a word. It is read as this and is no
    /// error, so that people are answered all the same, and it is told apart
    /// from [`Proxied::Unnamed`] so that the log can say so.
    Odd,
    /// The proxy.
    By(Proxy),
}

impl Proxied {
    /// The proxy, where one is named whole.
    pub fn proxy(&self) -> Option<&Proxy> {
        match self {
            Proxied::By(proxy) => Some(proxy),
            Proxied::Unnamed | Proxied::Odd => None,
        }
    }

    fn is_unnamed(&self) -> bool {
        *self == Proxied::Unnamed
    }
}

/// [`Proxied::Odd`] is written as `null`, which reads as itself again.
impl Serialize for Proxied {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.proxy().serialize(to)
    }
}

impl<'de> Deserialize<'de> for Proxied {
    /// Whatever stands there reads, and no error quotes it.
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Proxied, D::Error> {
        let said = Value::deserialize(from)?;
        let address = said["address"].as_str().and_then(|a| a.parse().ok());
        let word = said["word"].as_str().and_then(Word::new);
        Ok(match (address, word) {
            (Some(address), Some(word)) => Proxied::By(Proxy { address, word }),
            _ => Proxied::Odd,
        })
    }
}

/// The people's proxy: where its connections come from, and the word it sends
/// with each request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Proxy {
    /// A plain IPv4 or IPv6 address, with no port.
    pub address: IpAddr,
    /// The word.
    pub word: Word,
}

/// The word a proxy is known by. It is a secret: `Debug` shows `Word(..)`,
/// there is no `Display`, and it is written in a `hello` alone.
#[derive(Clone, Serialize)]
#[serde(transparent)]
pub struct Word(String);

impl Word {
    /// `word`, where it is one as industry makes them: hex digits.
    pub fn new(word: &str) -> Option<Word> {
        let hex = !word.is_empty() && word.bytes().all(|b| b.is_ascii_hexdigit());
        hex.then(|| Word(word.to_owned()))
    }

    /// The word, for the one place that compares it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// Every byte is compared. What a request brings is not compared by this,
/// which says whether the lengths differ.
impl PartialEq for Word {
    fn eq(&self, other: &Word) -> bool {
        let (a, b) = (self.0.as_bytes(), other.0.as_bytes());
        a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
    }
}

impl Eq for Word {}

impl fmt::Debug for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Word(..)")
    }
}

/// The code host industry's release is built for: the label and the web
/// host of its shipped entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adapter {
    /// The word a person reads for it, as on the sign-in button.
    pub label: String,
    /// The host of its pages, lower case, with no scheme and no port: a
    /// ticket's text links to issues and pull requests on this host alone.
    pub web_host: String,
}

/// One people's origin, and the site it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// The full host name, as the browser writes it in `Host` and Caddy
    /// keeps it: `chat.example.org`, `acme-host.example.org`. No port, and
    /// the match is case-insensitive.
    pub host: String,
    /// The whole origin, as a browser writes it: `https://chat.example.org`,
    /// or `http://industry.example:8490`. Lower case, `http` or `https`,
    /// the name of [`host`](Origin::host), and the port when it is not the
    /// scheme's own. Links, redirects, cookies and framing go by it.
    pub origin: String,
    /// Which site this origin is. It reads beside `host`: the JSON has
    /// `host`, `origin`, `site`, and for a host or view site the name it names.
    #[serde(flatten)]
    pub site: OriginSite,
}

/// The sites of the people's listener (the design's 1). N1 only picks
/// among them; the pages of each land behind `ui-program` with N3 and N5.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "site")]
pub enum OriginSite {
    /// `industry.<domain>`: the landing.
    Landing,
    /// `chat.<domain>`.
    Chat,
    /// `<factory>-host.<domain>`, one for each factory. The host names the
    /// factory; no path does (as in the pages' `Site::Host`).
    Host {
        /// The factory this host is.
        factory: String,
    },
    /// `<factory>.<domain>`, one for each factory: its dashboard. Only
    /// `/host/` of it comes to this listener, and it holds no session.
    Factory {
        /// The factory this site is.
        factory: String,
    },
    /// `<annex>-view.<domain>`, one for each annex that serves its own
    /// view (N5).
    AnnexView {
        /// The annex this view site is.
        annex: String,
    },
}
