//! The start of the internal API: what `GET /v1/hello` answers on
//! `ui.sock`, and all the program reads before it binds anything (the
//! design's 2.4 endpoint 1, 2.6 and 4.1). Industry fills it from the
//! workshop's own knowledge; the program reads it once, at its start, and
//! no setting or secret of its own beside that (decision 1, the E6
//! condition).

use serde::{Deserialize, Serialize};

/// What `hello` answers: the versions, the origins, the factories and the
/// limits (the design's 2.4 endpoint 1). Both sides come from one industry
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
    /// The factory names. The host sites read `<factory>-host.<domain>`,
    /// and the chat's pages list these.
    pub factories: Vec<String>,
    /// The caps a request is held to on its way to industry (the design's
    /// 2.2).
    pub limits: Limits,
}

/// One people's origin, and the site it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Origin {
    /// The full host name, as the browser writes it in `Host` and Caddy
    /// keeps it: `chat.example.org`, `acme-host.example.org`. No port, and
    /// the match is case-insensitive.
    pub host: String,
    /// Which site this origin is. It reads beside `host`: the JSON has
    /// `host`, `site`, and for a host or view site the name it names.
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
    /// `<annex>-view.<domain>`, one for each annex that serves its own
    /// view (N5).
    AnnexView {
        /// The annex this view site is.
        annex: String,
    },
}

/// The caps of the internal API (the design's 2.2), as industry's code has
/// them. The program holds a request to these and streams it on; industry
/// keeps its own checks beside them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// The largest body of a `ticket_say`, `SAY_BODY_MAX` as industry's
    /// `attach.rs` `FILES_TOTAL` has it: up to five files in base64,
    /// about 27 MB, from a 20 MiB total.
    pub say_body_max: u64,
}
