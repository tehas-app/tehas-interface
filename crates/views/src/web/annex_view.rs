//! An annex's view site, `<annex>-view` (tehas-app/tehas-industry#2528):
//! the annex's embedded plugin files, served read only from the copy
//! industry vouched for, on one exact origin per annex, so a later step
//! can frame them. Nothing frames them yet.
//!
//! `industry annex apply` pushes the copy into the workshop's container,
//! root's and read only, one folder per annex: the annex's vouched
//! set, the tag it was vouched at among it, and its `plugin/<name>/`
//! files. Beside each copy,
//! not in it, the apply writes the copy's set in the same swap, root's and
//! read only. The folder of the copies is root's and outside the
//! workshop's state, so the workshop's user, who runs the sessions, can
//! neither change a copy or its set nor rename either aside. The copy is
//! never trusted on its own: every serve reads the set beside it, never
//! the one inside it, serves only while that set names the tag the
//! workshop's settings clone pins now, read from the clone's
//! `industry.toml` at serve time, not at boot, checks the
//! plugin's index against its package digest there and the file against
//! its line in the index, and refuses a link anywhere on the way. The
//! reading, the refusal of a link and the pin are industry's, behind
//! [`Vouched`]; every other check is here. So once
//! the pin moves, the old copy is not served; once the apply has swapped
//! in the copy of the new tag and the clone pins that tag, that copy is
//! served at once, with no restart (the apply pulls the clone, reads its
//! pin and names one that is not its tag). A clone whose `industry.toml`
//! cannot be read or parsed serves nothing.
//!
//! The site reads no session and sets no cookie: it never reaches the
//! gate, the sign-in or a table. It answers `GET` alone, with
//! `default-src 'self'`, `nosniff`, a type from `KINDS` and a
//! `frame-ancestors` of the landing site alone. Anything else, an
//! annex this industry does not serve, one off or removed when the
//! workshop started, a copy of a release the clone's pin moved away from,
//! a clone that cannot be read, a path that is not plain, a path not in the index, a digest that does not match, a
//! link, a type not listed, a file larger than [`LARGEST`]: 404, with the
//! one body every other unknown path has.
//!
//! Each file is served at `/plugin/<name>/<path>` and under its version,
//! `/_v/<version>/plugin/<name>/<path>` (#2582), the scheme the factory's
//! plugin gate has (tehas-app/tehas-factory#4617). The version is the
//! first 16 hex digits of the plugin's package digest in the set beside
//! the copy, so it changes whenever a byte of the plugin does. A file
//! that is not a page, under that version, is kept for good; a page and
//! a file on a plain path are `no-store`, and a refusal keeps
//! `no-cache`; no answer has an `ETag`. Another version
//! is the one 404, never the bytes installed now, so a room left open
//! across an apply fails where it shows and a reload gets the new version
//! whole. A navigation to a plain path is a 303 to the same path and
//! query under the version, and the view's relative URLs then resolve
//! under it by themselves. A plugin whose vouched manifest declares view
//! modules may compile WebAssembly; no other may.
//!
//! The site serves no kit. If it comes to serve one for a 2.x view, it
//! serves it at `/_kit/_v/<kit version>/<file>`, the version being the
//! first 16 hex digits of the sha256 of the kit's `MANIFEST`, and the
//! page's import map names the kit there, as the factory does
//! (tehas-app/tehas-factory#4618).

use std::collections::BTreeMap;

use super::*;

/// The index of a plugin folder: every other file of it, one `sha256sum`
/// line each (plugin standard std4, section 3a).
const INDEX: &str = "tehas-package.sha256";

/// The first part of every path the site serves: the copy's layout,
/// `plugin/<name>/`.
const PLUGIN: &str = "plugin";

/// The types the site serves, by the file's extension; any other is not
/// served.
const KINDS: [(&str, &str); 18] = [
    ("html", "text/html; charset=utf-8"),
    ("htm", "text/html; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("json", "application/json"),
    ("map", "application/json"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("ico", "image/x-icon"),
    ("woff2", "font/woff2"),
    ("woff", "font/woff"),
    ("txt", "text/plain; charset=utf-8"),
    // A view's modules, under `dist/view/wasm/` (#2582).
    ("wasm", "application/wasm"),
];

/// The first part of a path under a version, `/_v/<version>/` (#2582).
const VERSIONED: &str = "_v";

/// How long a file under its version is kept: for good, by anyone. Public,
/// as the site reads no session and sets no cookie, so every person gets
/// the same bytes (#2582).
const KEPT: &str = "public, max-age=31536000, immutable";

/// A page, a plain path and a redirect: never kept (#2582).
const NOT_KEPT: &str = "no-store";

/// The most bytes the site reads of one file of a copy, its set or an
/// index (#2557). Every serve reads and hashes the file it answers with,
/// so this bounds the cost of one; a larger file is refused, with its
/// reason in the log, and never read whole. The reading is the
/// supplier's, behind [`Vouched`], and so is this limit.
pub const LARGEST: u64 = 16 * 1024 * 1024;

/// The annex of the registry whose view site `first`, a host's first
/// label, names: `<annex>-view` (`VIEW_LABEL`).
pub fn annex_of(registry: &dyn Registry, first: &str) -> Option<String> {
    registry
        .known()
        .iter()
        .find(|a| first.strip_prefix(**a) == Some(settings::view::annex::VIEW_LABEL))
        .map(|a| (*a).to_owned())
}

/// The policy of every file the site serves: its own origin alone, by its
/// name, `own`, beside `'self'`, since the page that frames a view gives it no
/// origin of its own and a browser may go by that for `'self'`; no
/// connection at all (a view reaches nothing but its host, over its port),
/// framed only by `ancestors`, the landing site, or by none, and no form to
/// post to and no base to resolve against, which neither falls back to
/// `default-src` (a view opened on its own sends no form). A plugin whose
/// vouched manifest declares view modules (`modules`) may also compile
/// WebAssembly, and no other (#2582).
pub(crate) fn policy(own: Option<&str>, ancestors: &[String], modules: bool) -> String {
    let own = own.map(|o| format!(" {o}")).unwrap_or_default();
    let framed = if ancestors.is_empty() {
        "'none'".to_owned()
    } else {
        ancestors.join(" ")
    };
    let wasm = if modules { " 'wasm-unsafe-eval'" } else { "" };
    format!(
        "default-src 'self'{own}{wasm}; connect-src 'none'; frame-ancestors {framed}; \
         form-action 'none'; base-uri 'none'"
    )
}

/// The path on the view site under which plugin `plugin`'s files are
/// served at `version`, on the site `origin` (empty for a path alone):
/// `<origin>/_v/<version>/plugin/<plugin>/`. The version sits above the
/// plugin's folder, so a relative URL in the view resolves under it
/// (#2582).
pub fn scope(origin: &str, version: &str, plugin: &str) -> String {
    format!("{origin}/{VERSIONED}/{version}/{PLUGIN}/{plugin}/")
}

/// The version plugin `plugin` of `annex`'s copy in `views` is served
/// under while the set beside it names `pinned`: the first 16 hex digits
/// of its package digest there. None when the set does not name the pin
/// or the plugin, or the digest is not one.
pub(crate) fn version(
    views: &dyn Vouched,
    pinned: &str,
    annex: &str,
    plugin: &str,
) -> Option<String> {
    let set = set_of(views, annex, pinned)?;
    versioned(set.digest(plugin)?).map(str::to_owned)
}

/// Whether some plugin of `annex`'s copy in `views` is served under
/// `version` while the set beside it names `pinned`: what a page framed
/// from that version may still call (#2586).
pub fn serves_version(views: &dyn Vouched, pinned: &str, annex: &str, version: &str) -> bool {
    set_of(views, annex, pinned).is_some_and(|set| {
        set.plugins
            .iter()
            .any(|p| versioned(&p.package_sha256) == Some(version))
    })
}

/// The version a plugin whose package digest is `digest` is served
/// under: its first 16 hex digits, or None when the digest is not one.
fn versioned(digest: &str) -> Option<&str> {
    let hex = digest.len() == 64
        && digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    hex.then(|| &digest[..16])
}

/// What the site is asked: the method, the raw path and query as they
/// came, and whether the browser says it is a navigation.
pub(crate) struct Ask<'a> {
    pub(crate) method: Method,
    pub(crate) path: &'a str,
    pub(crate) query: Option<&'a str>,
    pub(crate) navigate: bool,
}

impl<'a> Ask<'a> {
    /// `req` as the site reads it.
    pub(crate) fn of(req: &'a AxumRequest) -> Ask<'a> {
        Ask {
            method: req.method().clone(),
            path: req.uri().path(),
            query: req.uri().query(),
            navigate: req
                .headers()
                .get(SEC_FETCH_MODE)
                .is_some_and(|m| m.as_bytes() == b"navigate"),
        }
    }

    /// A `GET` of `path` that is not a navigation.
    pub(crate) fn get(path: &'a str) -> Ask<'a> {
        Ask {
            method: Method::GET,
            path,
            query: None,
            navigate: false,
        }
    }
}

/// The header by which a browser says what a request is for.
const SEC_FETCH_MODE: &str = "sec-fetch-mode";

/// The answer of annex `annex`'s view site (#2528): read from its copy
/// in `views` when this workshop serves it, at the tag
/// the settings clone pins now, framed only by `ancestors`, the landing
/// site. No session is read and no cookie set. It reads the copy as it
/// answers, and blocks for as long as `views` does.
///
/// The site's own origin in the policy is the one `registry` says, as in the
/// address of a view's frame, and nothing of `req`. One that is no plain origin
/// is not written there, so it adds no word to the policy.
pub fn site(
    registry: &dyn Registry,
    views: &dyn Vouched,
    annex: &str,
    req: &AxumRequest,
    ancestors: &[String],
) -> Response<Out> {
    let pinned = registry
        .served()
        .contains(annex)
        .then(|| views.pinned(annex))
        .flatten();
    let views = pinned.as_deref().map(|pinned| (views, pinned));
    let own = registry.view_site(annex).filter(|o| settings::is_origin(o));
    answer(views, annex, &Ask::of(req), own.as_deref(), ancestors)
}

/// The answer to `ask` of the view site of `annex`, whose copy and set
/// are in `views` when this workshop serves it, with the tag the settings
/// clone pins it at now.
pub(crate) fn answer(
    views: Option<(&dyn Vouched, &str)>,
    annex: &str,
    ask: &Ask,
    own: Option<&str>,
    ancestors: &[String],
) -> Response<Out> {
    match serve(views, annex, ask) {
        Some(Served::Moved(to)) => {
            let Ok(to) = HeaderValue::from_str(&to) else {
                return not_found();
            };
            let mut r = full(
                StatusCode::SEE_OTHER,
                "text/plain; charset=utf-8",
                Bytes::new(),
            );
            r.headers_mut().insert(header::LOCATION, to);
            r.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static(NOT_KEPT));
            r
        }
        Some(Served::File {
            kind,
            bytes,
            kept,
            modules,
        }) => {
            let mut r = full(StatusCode::OK, kind, bytes);
            if let Ok(p) = HeaderValue::from_str(&policy(own, ancestors, modules)) {
                r.headers_mut().insert(header::CONTENT_SECURITY_POLICY, p);
            }
            let cache = if kept { KEPT } else { NOT_KEPT };
            r.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
            // The shell frames a view opaque (`allow-scripts` alone), so
            // its module scripts are CORS fetches from origin `null`, and
            // without this none of them runs. The files are public bytes,
            // served with no session; no credentials header goes with it.
            r.headers_mut().insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_static("*"),
            );
            r
        }
        None => not_found(),
    }
}

/// The set beside `annex`'s copy in `views`, when it names `pinned`.
fn set_of(views: &dyn Vouched, annex: &str, pinned: &str) -> Option<Set> {
    let set: Set = serde_json::from_slice(&views.set(annex)?).ok()?;
    (set.annex == annex && set.tag == pinned).then_some(set)
}

/// What the site answers a request it serves.
enum Served {
    /// A file of the copy, with its type; `kept` when it is not a page
    /// and was asked under the set's version, and `modules` when its
    /// plugin's vouched manifest declares view modules.
    File {
        kind: &'static str,
        bytes: Vec<u8>,
        kept: bool,
        modules: bool,
    },
    /// A navigation to a plain path, moved to the same path and query
    /// under the set's version.
    Moved(String),
}

/// What of the copy `ask` names, once every check holds; None for
/// anything else. A path is `/plugin/<name>/<path>` or the same under
/// `/_v/<version>/`, where the version must be the one of the set beside
/// the copy for that plugin (#2582).
fn serve(views: Option<(&dyn Vouched, &str)>, annex: &str, ask: &Ask) -> Option<Served> {
    if ask.method != Method::GET {
        return None;
    }
    let (views, pinned) = views?;
    let parts = plain_parts(ask.path)?;
    // A version is never decoded or climbed out of: `plain_parts` took
    // no `%`, `\`, `.` or `..` part, and the part after it must be the
    // plugin folder's, so one starting with `_` is refused.
    let (asked, parts) = match parts.as_slice() {
        [VERSIONED, version, rest @ ..] => (Some(*version), rest),
        all => (None, all),
    };
    let [first, plugin, rest @ ..] = parts else {
        return None;
    };
    if *first != PLUGIN || rest.is_empty() {
        return None;
    }
    let kind = kind_of(rest.last()?)?;
    // The set beside the copy, which the workshop's user cannot write,
    // never the copy's own. A copy of a release the clone's pin moved
    // away from is never served, even one a clear missed (#2528).
    let set = set_of(views, annex, pinned)?;
    let digest = set.digest(plugin)?;
    let folder = [PLUGIN, plugin];
    let index = views.file(annex, &[&folder[..], &[INDEX]].concat())?;
    if hex(&index) != digest {
        return None;
    }
    // The digest is the index's sha256 now, 64 lower case hex digits.
    let version = &digest[..16];
    if asked.is_some_and(|a| a != version) {
        return None;
    }
    let bytes = indexed(views, annex, &folder, &index, rest)?;
    if asked.is_none() && ask.navigate {
        let query = ask.query.map(|q| format!("?{q}")).unwrap_or_default();
        return Some(Served::Moved(format!(
            "/{VERSIONED}/{version}{}{query}",
            ask.path
        )));
    }
    let modules = indexed(
        views,
        annex,
        &folder,
        &index,
        &[super::view_lists::MANIFEST],
    )
    .and_then(|m| serde_json::from_slice::<Modules>(&m).ok())
    .is_some_and(|m| m.view_wasm.is_some_and(|w| !w.is_empty()));
    let page = kind.starts_with("text/html");
    Some(Served::File {
        kind,
        bytes,
        kept: asked.is_some() && !page,
        modules,
    })
}

/// The bytes of the file `rest` names in the plugin `folder` of `annex`'s
/// copy, when `index`, the plugin's vouched index, names it with their digest.
fn indexed(
    views: &dyn Vouched,
    annex: &str,
    folder: &[&str],
    index: &[u8],
    rest: &[&str],
) -> Option<Vec<u8>> {
    let wanted = rest.join("/");
    let line = std::str::from_utf8(index)
        .ok()?
        .lines()
        .filter_map(|l| l.split_once("  "))
        .find(|(_, p)| *p == wanted)?;
    let bytes = views.file(annex, &[folder, rest].concat())?;
    (hex(&bytes) == line.0).then_some(bytes)
}

/// What the site reads of a plugin's vouched manifest: whether it
/// declares view modules, `view_wasm`, a name to each module under
/// `dist/view/wasm/` (the vendored `api/plugin-manifest.schema.json`, and
/// the plugin standard's views section). A manifest that does not read
/// declares none.
#[derive(serde::Deserialize)]
struct Modules {
    #[serde(default)]
    view_wasm: Option<BTreeMap<String, serde::de::IgnoredAny>>,
}

/// The set beside a copy as the apply writes it: the annex, the tag it
/// was vouched at and each plugin with its package digest.
#[derive(serde::Deserialize)]
struct Set {
    annex: String,
    tag: String,
    plugins: Vec<SetPlugin>,
}

#[derive(serde::Deserialize)]
struct SetPlugin {
    name: String,
    package_sha256: String,
}

impl Set {
    /// The package digest the set names for `plugin`.
    fn digest(&self, plugin: &str) -> Option<&str> {
        self.plugins
            .iter()
            .find(|p| p.name == plugin)
            .map(|p| p.package_sha256.as_str())
    }
}

/// The parts of `path`, the raw path as it came, when it is plain: no
/// percent at all (nothing the site serves is named with one, so nothing
/// encoded is decoded), no backslash, and no empty, `.` or `..` part.
fn plain_parts(path: &str) -> Option<Vec<&str>> {
    let rest = path.strip_prefix('/')?;
    if rest.contains(['%', '\\', '\0']) {
        return None;
    }
    let parts: Vec<&str> = rest.split('/').collect();
    parts
        .iter()
        .all(|p| !p.is_empty() && *p != "." && *p != "..")
        .then_some(parts)
}

/// The type of a file named `name`, by its extension in [`KINDS`].
fn kind_of(name: &str) -> Option<&'static str> {
    let (_, ext) = name.rsplit_once('.')?;
    KINDS
        .iter()
        .find(|(e, _)| e.eq_ignore_ascii_case(ext))
        .map(|(_, k)| *k)
}

/// The lowercase hex of the SHA-256 of `bytes`, as `sha256sum` writes it.
fn hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Workshop;
    use std::path::{Path, PathBuf};

    const ANNEX: &str = settings::view::annex::NAME;
    /// The tag the settings pin the annex at in these tests.
    const PINNED: &str = "v1.1.0-beta.2";
    const SCRIPT: &[u8] = b"export const room = 1;\n";
    /// The view site's own origin.
    const OWN: &str = "http://obeya-view.tehas";
    /// The copy's own set, as the apply writes it in the copy.
    const SET: &str = "vouched.json";
    /// The view's page, which loads its script by a relative URL.
    const PAGE: &[u8] = b"<!doctype html>\n<script type=\"module\" src=\"./app.js\"></script>\n";
    /// The view's script, which imports another by a relative URL.
    const APP: &[u8] = b"import { room } from \"../main.js\";\nimport \"./lib/util.js\";\n";
    const UTIL: &[u8] = b"export {};\n";
    /// A view's module, where the plugin standard places one.
    const WASM: &[u8] = b"\0asm\x01\0\0\0";
    /// The files of `room` its index names, with their bytes.
    const FILES: [(&str, &[u8]); 6] = [
        ("dist/main.js", SCRIPT),
        ("dist/view/app.js", APP),
        ("dist/view/index.html", PAGE),
        ("dist/view/lib/util.js", UTIL),
        ("dist/view/wasm/main.wasm", WASM),
        ("tehas-plugin.json", b"{}"),
    ];

    /// A copy as the apply writes it, in `dir`, with its set beside it as
    /// the swap copies it: one plugin, `room`, with a manifest, a script
    /// and an index naming both; a file `stray.js` in the folder that the
    /// index does not name.
    fn copy_in(dir: &Path) -> PathBuf {
        let copy = copy_alone(dir);
        std::fs::copy(copy.join(SET), beside(&copy)).unwrap();
        copy
    }

    /// The set beside `copy`.
    fn beside(copy: &Path) -> PathBuf {
        copy.with_file_name(format!("{ANNEX}.set.json"))
    }

    /// [`copy_in`]'s copy with no set beside it.
    fn copy_alone(dir: &Path) -> PathBuf {
        let copy = dir.join(ANNEX);
        let room = copy.join("plugin/room");
        for (p, bytes) in FILES {
            let at = room.join(p);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, bytes).unwrap();
        }
        std::fs::write(room.join("stray.js"), b"stray").unwrap();
        index(&copy);
        copy
    }

    /// The index of `room` over the files of [`FILES`], and the set
    /// naming its digest.
    fn index(copy: &Path) {
        let room = copy.join("plugin/room");
        let mut lines = Vec::new();
        for (p, _) in FILES {
            lines.push(format!(
                "{}  {p}\n",
                hex(&std::fs::read(room.join(p)).unwrap())
            ));
        }
        let index = lines.concat();
        std::fs::write(room.join(INDEX), &index).unwrap();
        let set = json!({
            "annex": ANNEX,
            "tag": PINNED,
            "annex_release": "1.1",
            "plugins": [{"name": "room", "package_sha256": hex(index.as_bytes())}],
        });
        std::fs::write(copy.join(SET), set.to_string()).unwrap();
    }

    fn ancestors() -> Vec<String> {
        vec![
            "http://industry.tehas".to_owned(),
            "http://acme-web.tehas".to_owned(),
        ]
    }

    /// `path` asked of the view site whose copy is `copy`.
    fn get(copy: Option<&Path>, path: &str) -> Response<Out> {
        ask(copy, &Ask::get(path))
    }

    /// `ask` of the view site whose copy is `copy`.
    fn ask(copy: Option<&Path>, ask: &Ask) -> Response<Out> {
        let views = copy.and_then(Path::parent).map(Path::to_path_buf);
        answer(
            views.as_ref().map(|v| (v as &dyn Vouched, PINNED)),
            ANNEX,
            ask,
            Some(OWN),
            &ancestors(),
        )
    }

    /// A navigation to `path` with `query`.
    fn navigate<'a>(path: &'a str, query: Option<&'a str>) -> Ask<'a> {
        Ask {
            query,
            navigate: true,
            ..Ask::get(path)
        }
    }

    /// The version `room` of `copy` is served under: the first 16 hex
    /// digits of its package digest in the set beside the copy.
    fn version_of(copy: &Path) -> String {
        let set: serde_json::Value =
            serde_json::from_slice(&std::fs::read(beside(copy)).unwrap()).unwrap();
        set["plugins"][0]["package_sha256"].as_str().unwrap()[..16].to_owned()
    }

    /// `room`'s index and set written again over its files as they are,
    /// and the set copied beside the copy, as an apply of them would.
    fn vouch(copy: &Path) {
        index(copy);
        std::fs::copy(copy.join(SET), beside(copy)).unwrap();
    }

    fn header(r: &Response<Out>, name: header::HeaderName) -> Option<&str> {
        r.headers().get(name).map(|v| v.to_str().unwrap())
    }

    async fn body(r: Response<Out>) -> Vec<u8> {
        r.into_body().collect().await.unwrap().to_bytes().to_vec()
    }

    /// The one refusal: a 404 with the body every unknown path has, and no
    /// cookie.
    async fn refused(r: Response<Out>, why: &str) {
        assert_eq!(r.status(), StatusCode::NOT_FOUND, "{why}");
        assert!(r.headers().get(header::SET_COOKIE).is_none(), "{why}");
        // Only a served file is open to other origins.
        assert!(
            r.headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none(),
            "{why}"
        );
        let want = body(not_found()).await;
        assert_eq!(body(r).await, want, "{why}: not the one body");
    }

    #[tokio::test]
    async fn a_file_the_index_names_with_its_digest_is_served() {
        let d = testing::TestDir::new("workshop-annex-view-good");
        let copy = copy_in(d.path());
        let r = get(Some(&copy), "/plugin/room/dist/main.js");
        assert_eq!(r.status(), StatusCode::OK);
        let h = r.headers().clone();
        assert_eq!(h[header::CONTENT_TYPE], "text/javascript; charset=utf-8");
        assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
        let csp = h[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
        assert!(
            csp.starts_with("default-src 'self' http://obeya-view.tehas; connect-src 'none'"),
            "{csp}"
        );
        assert!(
            csp.ends_with(
                "; frame-ancestors http://industry.tehas http://acme-web.tehas; \
                 form-action 'none'; base-uri 'none'"
            ),
            "{csp}"
        );
        assert!(h.get(header::SET_COOKIE).is_none());
        // An opaque frame loads the view's modules only with this, and
        // never with credentials.
        assert_eq!(h[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
        assert!(h.get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS).is_none());
        assert_eq!(body(r).await, SCRIPT);
    }

    #[tokio::test]
    async fn a_tampered_byte_is_not_served() {
        let d = testing::TestDir::new("workshop-annex-view-tampered");
        let copy = copy_in(d.path());
        let mut bytes = SCRIPT.to_vec();
        bytes[0] ^= 1;
        std::fs::write(copy.join("plugin/room/dist/main.js"), bytes).unwrap();
        refused(
            get(Some(&copy), "/plugin/room/dist/main.js"),
            "tampered file",
        )
        .await;
    }

    /// A whole copy as the workshop's user could build it, its own set,
    /// index and files agreeing, put where the copy was: the digest the
    /// serve checks comes from the set the apply wrote beside the copy,
    /// never from the copy, so nothing of it is served (#2528).
    #[tokio::test]
    async fn a_forged_copy_that_agrees_with_itself_is_not_served() {
        let d = testing::TestDir::new("workshop-annex-view-forged");
        let copy = copy_in(d.path());
        std::fs::write(copy.join("plugin/room/dist/main.js"), b"alert(1);\n").unwrap();
        index(&copy);
        refused(get(Some(&copy), "/plugin/room/dist/main.js"), "forged copy").await;
        refused(
            get(Some(&copy), "/plugin/room/tehas-plugin.json"),
            "forged copy",
        )
        .await;
    }

    /// A copy whose set beside it names another tag than the one the
    /// settings clone pins now serves nothing, so a copy of a release the pin
    /// moved away from is never served, even one a clear missed (#2528).
    #[tokio::test]
    async fn a_copy_whose_set_names_another_tag_is_not_served() {
        let d = testing::TestDir::new("workshop-annex-view-moved");
        let copy = copy_in(d.path());
        let mut set: serde_json::Value =
            serde_json::from_slice(&std::fs::read(beside(&copy)).unwrap()).unwrap();
        for other in [json!("v1.1.0-beta.1"), json!(""), serde_json::Value::Null] {
            set["tag"] = other.clone();
            std::fs::write(beside(&copy), set.to_string()).unwrap();
            refused(
                get(Some(&copy), "/plugin/room/dist/main.js"),
                &format!("a set of {other}"),
            )
            .await;
        }
        set.as_object_mut().unwrap().remove("tag");
        std::fs::write(beside(&copy), set.to_string()).unwrap();
        refused(get(Some(&copy), "/plugin/room/dist/main.js"), "no tag").await;
    }

    /// A copy with no set beside it, or a set beside it that is a link,
    /// serves nothing: its own set is never enough (#2528).
    #[tokio::test]
    async fn a_copy_with_no_set_beside_it_is_not_served() {
        let d = testing::TestDir::new("workshop-annex-view-alone");
        let copy = copy_alone(d.path());
        refused(
            get(Some(&copy), "/plugin/room/dist/main.js"),
            "no set beside",
        )
        .await;
        let elsewhere = d.path().join("elsewhere.json");
        std::fs::copy(copy.join(SET), &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, beside(&copy)).unwrap();
        refused(
            get(Some(&copy), "/plugin/room/dist/main.js"),
            "a linked set",
        )
        .await;
    }

    #[tokio::test]
    async fn an_index_that_is_not_the_vouched_one_serves_nothing() {
        let d = testing::TestDir::new("workshop-annex-view-index");
        let copy = copy_in(d.path());
        let at = copy.join("plugin/room").join(INDEX);
        let mut index = std::fs::read(&at).unwrap();
        index.extend_from_slice(format!("{}  stray.js\n", hex(b"stray")).as_bytes());
        std::fs::write(&at, index).unwrap();
        refused(get(Some(&copy), "/plugin/room/stray.js"), "index changed").await;
        refused(
            get(Some(&copy), "/plugin/room/dist/main.js"),
            "index changed",
        )
        .await;
    }

    #[tokio::test]
    async fn a_path_not_in_the_index_is_not_served() {
        let d = testing::TestDir::new("workshop-annex-view-unlisted");
        let copy = copy_in(d.path());
        for path in [
            "/plugin/room/stray.js",
            "/plugin/room/tehas-package.sha256",
            "/plugin/room/",
            "/plugin/room",
            "/plugin/",
            "/",
            "/vouched.json",
            "/plugin/other/dist/main.js",
            "/dist/main.js",
        ] {
            refused(get(Some(&copy), path), path).await;
        }
    }

    #[tokio::test]
    async fn a_path_that_climbs_or_hides_a_part_is_not_served() {
        let d = testing::TestDir::new("workshop-annex-view-traversal");
        let copy = copy_in(d.path());
        for path in [
            "/plugin/room/../room/dist/main.js",
            "/plugin/room/./dist/main.js",
            "/plugin/room/dist/../dist/main.js",
            "/plugin/room//dist/main.js",
            "/plugin/room/%2e%2e/room/dist/main.js",
            "/plugin/room/%2E%2E/room/dist/main.js",
            "/plugin/room/dist%2fmain.js",
            "/plugin/room/dist/%6dain.js",
            "/plugin/room/dist\\main.js",
            "/plugin/room%2F..%2Fwall/dist/main.js",
            "/plugin/../vouched.json",
        ] {
            refused(get(Some(&copy), path), path).await;
        }
    }

    #[tokio::test]
    async fn an_annex_off_or_removed_serves_nothing() {
        let d = testing::TestDir::new("workshop-annex-view-off");
        let copy = copy_in(d.path());
        // Off: the workshop does not serve it, whatever the copy holds.
        refused(get(None, "/plugin/room/dist/main.js"), "annex off").await;
        // Removed: the apply took the copy away.
        std::fs::remove_dir_all(&copy).unwrap();
        refused(
            get(Some(&copy), "/plugin/room/dist/main.js"),
            "annex removed",
        )
        .await;
    }

    #[tokio::test]
    async fn only_get_is_answered() {
        let d = testing::TestDir::new("workshop-annex-view-method");
        let copy = copy_in(d.path());
        for m in [Method::POST, Method::PUT, Method::DELETE, Method::HEAD] {
            let name = m.as_str().to_owned();
            let r = ask(
                Some(&copy),
                &Ask {
                    method: m,
                    ..Ask::get("/plugin/room/dist/main.js")
                },
            );
            refused(r, &name).await;
        }
    }

    #[tokio::test]
    async fn a_type_not_listed_is_not_served() {
        let d = testing::TestDir::new("workshop-annex-view-kind");
        let copy = copy_in(d.path());
        let room = copy.join("plugin/room");
        std::fs::write(room.join("dist/run.sh"), b"echo").unwrap();
        let mut index = std::fs::read_to_string(room.join(INDEX)).unwrap();
        index.push_str(&format!("{}  dist/run.sh\n", hex(b"echo")));
        std::fs::write(room.join(INDEX), &index).unwrap();
        let set = json!({
            "annex": ANNEX,
            "tag": PINNED,
            "annex_release": "1.1",
            "plugins": [{"name": "room", "package_sha256": hex(index.as_bytes())}],
        });
        std::fs::write(beside(&copy), set.to_string()).unwrap();
        refused(get(Some(&copy), "/plugin/room/dist/run.sh"), "no type").await;
        assert_eq!(
            get(Some(&copy), "/plugin/room/dist/main.js").status(),
            StatusCode::OK
        );
    }

    #[test]
    fn the_view_site_is_the_registrys_annex_with_its_label() {
        let workshop = Workshop::serving(Path::new("views"), &[]);
        let annex_of = |first: &str| annex_of(&workshop, first);
        let name = format!("{ANNEX}{}", settings::view::annex::VIEW_LABEL);
        assert_eq!(annex_of(&name).as_deref(), Some(ANNEX));
        assert_eq!(annex_of("acme-view"), None);
        assert_eq!(annex_of(ANNEX), None);
        assert_eq!(annex_of(&format!("x{name}")), None);
        assert_eq!(
            policy(None, &[], false),
            "default-src 'self'; connect-src 'none'; frame-ancestors 'none'; \
             form-action 'none'; base-uri 'none'"
        );
        assert_eq!(
            policy(None, &[], true),
            "default-src 'self' 'wasm-unsafe-eval'; connect-src 'none'; \
             frame-ancestors 'none'; form-action 'none'; base-uri 'none'"
        );
        assert_eq!(
            policy(Some(OWN), &[], false),
            "default-src 'self' http://obeya-view.tehas; connect-src 'none'; \
             frame-ancestors 'none'; form-action 'none'; base-uri 'none'"
        );
        assert_eq!(
            policy(Some(OWN), &[], true),
            "default-src 'self' http://obeya-view.tehas 'wasm-unsafe-eval'; \
             connect-src 'none'; frame-ancestors 'none'; form-action 'none'; base-uri 'none'"
        );
    }

    /// The view site whole, as the door calls it: it
    /// reads no session and sets no cookie, the sign-in's
    /// routes and the landing's included, and a served file comes from
    /// the copy in the folder of the view copies, while its set names the
    /// pinned tag.
    #[tokio::test]
    async fn the_door_serves_the_view_site_with_no_session_and_no_cookie() {
        let d = testing::TestDir::new("workshop-annex-view-door");
        let views = d.path().join("views");
        copy_in(&views);
        let app = Workshop::serving(&views, &[(ANNEX, PINNED)]);
        let host = format!("{ANNEX}{}.tehas", settings::view::annex::VIEW_LABEL);
        let ask = |path: &str, cookie: Option<&str>| {
            let mut b = Request::builder()
                .uri(path)
                .header(header::HOST, host.as_str());
            if let Some(c) = cookie {
                b = b.header(header::COOKIE, c);
            }
            b.body(axum::body::Body::empty()).unwrap()
        };
        let r = door(
            &app,
            &ask("/plugin/room/dist/main.js", Some("industry-session=x")),
        );
        assert_eq!(r.status(), StatusCode::OK);
        assert!(r.headers().get(header::SET_COOKIE).is_none());
        // Framed by the origins handed in, and no other.
        assert_eq!(
            header(&r, header::CONTENT_SECURITY_POLICY),
            Some(policy(Some(OWN), &ancestors(), false).as_str())
        );
        assert_eq!(body(r).await, SCRIPT);
        for path in [
            "/auth/signin",
            "/auth/take?code=x",
            "/",
            "/health",
            "/api/x/messages",
        ] {
            let r = door(&app, &ask(path, None));
            refused(r, path).await;
        }
        // Not served: the same site answers nothing.
        let off = Workshop::serving(&views, &[]);
        let r = door(&off, &ask("/plugin/room/dist/main.js", None));
        refused(r, "annex off").await;
        // Off while the settings still pin it at the copy's tag.
        let off = Workshop {
            serving: Default::default(),
            ..Workshop::serving(&views, &[(ANNEX, PINNED)])
        };
        assert_eq!(off.pinned(ANNEX).as_deref(), Some(PINNED));
        let r = door(&off, &ask("/plugin/room/dist/main.js", None));
        refused(r, "annex off, still pinned").await;
        // Pinned at another tag than the copy's: the same site answers
        // nothing (#2528).
        let moved = Workshop::serving(&views, &[(ANNEX, "v1.2.0")]);
        let r = door(&moved, &ask("/plugin/room/dist/main.js", None));
        refused(r, "pin moved").await;
    }

    /// `req` answered by the view site of `app`.
    fn door(app: &Workshop, req: &AxumRequest) -> Response<Out> {
        site(app, app, ANNEX, req, &ancestors())
    }

    /// The set beside `copy` naming `tag`, as an apply of that tag writes it.
    fn set_tag(copy: &Path, tag: &str) {
        let mut set: serde_json::Value =
            serde_json::from_slice(&std::fs::read(beside(copy)).unwrap()).unwrap();
        set["tag"] = json!(tag);
        std::fs::write(beside(copy), set.to_string()).unwrap();
    }

    /// The headers of a file served for good (#2582).
    const KEPT: &str = "public, max-age=31536000, immutable";

    /// A file that is not a page, under the version of the set beside the
    /// copy, is kept by the browser for good, with every header a served
    /// file has, no `ETag` and no cookie (#2582).
    #[tokio::test]
    async fn a_file_under_the_sets_version_is_kept_for_good() {
        let d = testing::TestDir::new("workshop-annex-view-kept");
        let copy = copy_in(d.path());
        let v = version_of(&copy);
        assert_eq!(v.len(), 16);
        let r = get(Some(&copy), &format!("/_v/{v}/plugin/room/dist/main.js"));
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(header(&r, header::CACHE_CONTROL), Some(KEPT));
        assert_eq!(
            header(&r, header::CONTENT_TYPE),
            Some("text/javascript; charset=utf-8")
        );
        assert_eq!(header(&r, header::X_CONTENT_TYPE_OPTIONS), Some("nosniff"));
        assert_eq!(header(&r, header::ACCESS_CONTROL_ALLOW_ORIGIN), Some("*"));
        assert!(header(&r, header::CONTENT_SECURITY_POLICY).is_some());
        assert!(r.headers().get(header::ETAG).is_none());
        assert!(r.headers().get(header::SET_COOKIE).is_none());
        assert!(r.headers().get(header::VARY).is_none());
        assert_eq!(body(r).await, SCRIPT);
    }

    /// A page, under the version or at its plain path, is not kept and
    /// carries no `ETag` (#2582).
    #[tokio::test]
    async fn a_page_is_not_kept_and_has_no_etag() {
        let d = testing::TestDir::new("workshop-annex-view-page");
        let copy = copy_in(d.path());
        let v = version_of(&copy);
        for path in [
            format!("/_v/{v}/plugin/room/dist/view/index.html"),
            "/plugin/room/dist/view/index.html".to_owned(),
        ] {
            let r = get(Some(&copy), &path);
            assert_eq!(r.status(), StatusCode::OK, "{path}");
            assert_eq!(
                header(&r, header::CACHE_CONTROL),
                Some("no-store"),
                "{path}"
            );
            assert!(r.headers().get(header::ETAG).is_none(), "{path}");
            assert_eq!(body(r).await, PAGE, "{path}");
        }
    }

    /// A plain path that is not a navigation, such as a script named
    /// from the root, is still served, never kept (#2582).
    #[tokio::test]
    async fn a_plain_path_that_is_not_a_navigation_is_served_not_kept() {
        let d = testing::TestDir::new("workshop-annex-view-plain");
        let copy = copy_in(d.path());
        let r = get(Some(&copy), "/plugin/room/dist/main.js");
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(header(&r, header::CACHE_CONTROL), Some("no-store"));
        assert!(r.headers().get(header::ETAG).is_none());
        assert_eq!(body(r).await, SCRIPT);
    }

    /// The version a view was framed at is one the annex still serves only
    /// while the set beside the copy names the pin and a plugin of that
    /// digest (#2586).
    #[test]
    fn a_version_is_served_only_as_the_set_and_the_pin_name_it() {
        let d = testing::TestDir::new("workshop-annex-view-serves");
        let copy = copy_in(d.path());
        let views = d.path().to_path_buf();
        let v = version_of(&copy);
        let serves = |pinned: &str, annex: &str, v: &str| serves_version(&views, pinned, annex, v);
        assert!(serves(PINNED, ANNEX, &v));
        for other in [
            "",
            "_",
            &v[..15],
            &v.to_ascii_uppercase(),
            "0000000000000000",
        ] {
            assert!(!serves(PINNED, ANNEX, other), "{other:?}");
        }
        assert!(!serves("v0.0.1", ANNEX, &v), "another pin");
        assert!(!serves(PINNED, "other", &v), "another annex");
        // A digest that is none serves no version, whatever it begins with.
        let set = std::fs::read_to_string(beside(&copy)).unwrap();
        let digest = set.split(&v).nth(1).unwrap()[..48].to_owned();
        std::fs::write(beside(&copy), set.replace(&digest, "")).unwrap();
        assert!(!serves(PINNED, ANNEX, &v), "a digest cut short");
    }

    /// A version that is not the set's for the plugin is the one refusal,
    /// never the bytes of the copy installed now; so is any version once
    /// the set no longer names the pinned tag (#2582).
    #[tokio::test]
    async fn a_file_under_another_version_is_refused() {
        let d = testing::TestDir::new("workshop-annex-view-other");
        let copy = copy_in(d.path());
        let v = version_of(&copy);
        let other = if v.starts_with('0') { "1" } else { "0" };
        let others = [
            format!("{other}{}", &v[1..]),
            v.to_ascii_uppercase(),
            v[..15].to_owned(),
            format!("{v}0"),
            "0000000000000000".to_owned(),
            "v1.1.0-beta.2".to_owned(),
            "latest".to_owned(),
            "_".to_owned(),
        ];
        for o in &others {
            if *o == v {
                continue;
            }
            for file in ["dist/main.js", "dist/view/index.html", "tehas-plugin.json"] {
                let path = format!("/_v/{o}/plugin/room/{file}");
                refused(get(Some(&copy), &path), &path).await;
                refused(ask(Some(&copy), &navigate(&path, None)), &path).await;
            }
        }
        // A copy whose bytes changed, its set beside it written again: the
        // old version is refused, the new one served.
        std::fs::write(
            copy.join("plugin/room/dist/main.js"),
            b"export const room = 2;\n",
        )
        .unwrap();
        vouch(&copy);
        let new = version_of(&copy);
        assert_ne!(new, v);
        let old = format!("/_v/{v}/plugin/room/dist/main.js");
        refused(get(Some(&copy), &old), "the version before the apply").await;
        let r = get(Some(&copy), &format!("/_v/{new}/plugin/room/dist/main.js"));
        assert_eq!(r.status(), StatusCode::OK);
        // A set that no longer names the pinned tag serves no version.
        set_tag(&copy, "v1.2.0");
        refused(
            get(Some(&copy), &format!("/_v/{new}/plugin/room/dist/main.js")),
            "the pin moved",
        )
        .await;
    }

    /// A navigation to a plain path is a 303 to the same path under the
    /// set's version, with its query, not kept and with no `<base>`
    /// written anywhere; a navigation under the version is served; a
    /// navigation to what the site does not serve is the one refusal
    /// (#2582).
    #[tokio::test]
    async fn a_navigation_to_a_plain_path_moves_to_the_versioned_path() {
        let d = testing::TestDir::new("workshop-annex-view-navigate");
        let copy = copy_in(d.path());
        let v = version_of(&copy);
        for (path, query, to) in [
            (
                "/plugin/room/dist/view/index.html",
                None,
                format!("/_v/{v}/plugin/room/dist/view/index.html"),
            ),
            (
                "/plugin/room/dist/view/index.html",
                Some("at=wall&x=%20y"),
                format!("/_v/{v}/plugin/room/dist/view/index.html?at=wall&x=%20y"),
            ),
            (
                "/plugin/room/dist/main.js",
                Some(""),
                format!("/_v/{v}/plugin/room/dist/main.js?"),
            ),
        ] {
            let r = ask(Some(&copy), &navigate(path, query));
            assert_eq!(r.status(), StatusCode::SEE_OTHER, "{path}");
            assert_eq!(header(&r, header::LOCATION), Some(to.as_str()), "{path}");
            assert_eq!(
                header(&r, header::CACHE_CONTROL),
                Some("no-store"),
                "{path}"
            );
            assert!(r.headers().get(header::ETAG).is_none(), "{path}");
            assert!(r.headers().get(header::SET_COOKIE).is_none(), "{path}");
            assert!(body(r).await.is_empty(), "{path}");
        }
        let at = format!("/_v/{v}/plugin/room/dist/view/index.html");
        let r = ask(Some(&copy), &navigate(&at, Some("at=wall")));
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(header(&r, header::CACHE_CONTROL), Some("no-store"));
        let page = body(r).await;
        assert_eq!(page, PAGE);
        assert!(!String::from_utf8_lossy(&page).contains("<base"));
        for path in [
            "/plugin/room/stray.js",
            "/plugin/room/dist/missing.html",
            "/plugin/other/dist/view/index.html",
            "/plugin/room/../room/dist/view/index.html",
        ] {
            refused(ask(Some(&copy), &navigate(path, Some("a=b"))), path).await;
        }
    }

    /// No part of a path under a version climbs out of it, plain or
    /// encoded, and no next part starting with `_` is served (#2582).
    #[tokio::test]
    async fn a_path_that_climbs_out_of_a_version_is_refused() {
        let d = testing::TestDir::new("workshop-annex-view-climb");
        let copy = copy_in(d.path());
        let v = version_of(&copy);
        let paths = [
            format!("/_v/{v}/plugin/room/../../../plugin/room/dist/main.js"),
            format!("/_v/{v}/../plugin/room/dist/main.js"),
            format!("/_v/{v}/./plugin/room/dist/main.js"),
            format!("/_v/{v}//plugin/room/dist/main.js"),
            format!("/_v/{v}/plugin/room/./dist/main.js"),
            format!("/_v/{v}/plugin/room/dist/../dist/main.js"),
            format!("/_v/{v}/%2e%2e/plugin/room/dist/main.js"),
            format!("/_v/{v}/plugin/room/%2E%2E/room/dist/main.js"),
            format!("/_v/{v}%2Fplugin/room/dist/main.js"),
            format!("/_v/{v}/plugin%2froom/dist/main.js"),
            format!("/_v/{v}/plugin/room/dist%2fmain.js"),
            format!("/_v/{v}\\plugin/room/dist/main.js"),
            format!("/_v/{v}/plugin/room/dist\\main.js"),
            format!("/_v/%{v}/plugin/room/dist/main.js"),
            format!("/_v/{v}/_v/{v}/plugin/room/dist/main.js"),
            format!("/_v/{v}/_kit/kit.js"),
            format!("/_v/{v}/_plugin/room/dist/main.js"),
            format!("/_v/{v}/plugin/room"),
            format!("/_v/{v}/plugin/room/"),
            format!("/_v/{v}/plugin/"),
            format!("/_v/{v}/"),
            format!("/_v/{v}"),
            "/_v/".to_owned(),
            "/_v".to_owned(),
            format!("/_v/{v}/vouched.json"),
            format!("/_v/{v}/plugin/room/tehas-package.sha256"),
            format!("/_v/{v}/plugin/room/stray.js"),
            format!("/plugin/room/_v/{v}/dist/main.js"),
            format!("/_V/{v}/plugin/room/dist/main.js"),
        ];
        for path in &paths {
            refused(get(Some(&copy), path), path).await;
            refused(ask(Some(&copy), &navigate(path, None)), path).await;
        }
    }

    /// A `.wasm` the index names is served as `application/wasm`, checked
    /// as every file is, so a tampered one is refused (#2582).
    #[tokio::test]
    async fn a_wasm_file_the_index_names_is_served_and_a_tampered_one_is_not() {
        let d = testing::TestDir::new("workshop-annex-view-wasm");
        let copy = copy_in(d.path());
        let v = version_of(&copy);
        let path = format!("/_v/{v}/plugin/room/dist/view/wasm/main.wasm");
        let r = get(Some(&copy), &path);
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(header(&r, header::CONTENT_TYPE), Some("application/wasm"));
        assert_eq!(header(&r, header::CACHE_CONTROL), Some(KEPT));
        assert_eq!(body(r).await, WASM);
        let at = copy.join("plugin/room/dist/view/wasm/main.wasm");
        let mut bytes = WASM.to_vec();
        bytes[7] ^= 1;
        std::fs::write(&at, bytes).unwrap();
        refused(get(Some(&copy), &path), "tampered wasm").await;
        refused(
            get(Some(&copy), "/plugin/room/dist/view/wasm/main.wasm"),
            "tampered wasm, plain path",
        )
        .await;
    }

    /// A page may compile WebAssembly only when its plugin's vouched
    /// manifest declares view modules (`view_wasm`, plugin standard's
    /// views section); a manifest that declares none, an empty one, one
    /// that is not an object, or a manifest the index does not vouch for
    /// gives no such right (#2582).
    #[tokio::test]
    async fn only_a_manifest_that_declares_view_modules_lets_a_page_compile_wasm() {
        let d = testing::TestDir::new("workshop-annex-view-modules");
        let copy = copy_in(d.path());
        let csp = |copy: &Path| {
            let v = version_of(copy);
            let r = get(
                Some(copy),
                &format!("/_v/{v}/plugin/room/dist/view/index.html"),
            );
            assert_eq!(r.status(), StatusCode::OK);
            header(&r, header::CONTENT_SECURITY_POLICY)
                .unwrap()
                .to_owned()
        };
        assert!(!csp(&copy).contains("wasm-unsafe-eval"), "no modules");
        let manifest = copy.join("plugin/room/tehas-plugin.json");
        let declares =
            br#"{"label": "Room", "view_wasm": {"main": {"path": "dist/view/wasm/main.wasm"}}}"#;
        for (bytes, allowed) in [
            (&declares[..], true),
            (br#"{"label": "Room", "view_wasm": {}}"#, false),
            (br#"{"label": "Room", "view_wasm": []}"#, false),
            (br#"{"label": "Room", "view_wasm": null}"#, false),
            (
                br#"{"label": "Room", "wasm": {"e": {"path": "dist/wasm/e.wasm"}}}"#,
                false,
            ),
            (b"not json", false),
        ] {
            std::fs::write(&manifest, bytes).unwrap();
            vouch(&copy);
            let p = csp(&copy);
            let why = String::from_utf8_lossy(bytes).into_owned();
            assert_eq!(p.contains("'wasm-unsafe-eval'"), allowed, "{why}: {p}");
            if allowed {
                assert!(
                    p.starts_with(
                        "default-src 'self' http://obeya-view.tehas 'wasm-unsafe-eval'; \
                         connect-src 'none'"
                    ),
                    "{p}"
                );
            }
            assert!(p.ends_with("; form-action 'none'; base-uri 'none'"), "{p}");
        }
        // A manifest that declares modules but is not the vouched one.
        std::fs::write(&manifest, declares).unwrap();
        vouch(&copy);
        assert!(csp(&copy).contains("'wasm-unsafe-eval'"));
        std::fs::write(
            &manifest,
            br#"{"label": "Room", "view_wasm": {"m": {"path": "dist/view/wasm/x.wasm"}}}"#,
        )
        .unwrap();
        let v = version_of(&copy);
        refused(
            get(
                Some(&copy),
                &format!("/_v/{v}/plugin/room/tehas-plugin.json"),
            ),
            "a changed manifest",
        )
        .await;
        let r = get(
            Some(&copy),
            &format!("/_v/{v}/plugin/room/dist/view/index.html"),
        );
        assert_eq!(r.status(), StatusCode::OK);
        assert!(
            !header(&r, header::CONTENT_SECURITY_POLICY)
                .unwrap()
                .contains("wasm-unsafe-eval"),
            "an unvouched manifest gives no right"
        );
    }

    /// `reference` resolved against the URL path `base` as a browser
    /// resolves a relative URL (RFC 3986, 5.2.2 to 5.2.4), for a
    /// reference that is a path alone.
    fn resolve(base: &str, reference: &str) -> String {
        let merged = match reference.strip_prefix('/') {
            Some(_) => reference.to_owned(),
            None => format!("{}/{reference}", &base[..base.rfind('/').unwrap()]),
        };
        let mut out: Vec<&str> = Vec::new();
        let parts: Vec<&str> = merged.split('/').skip(1).collect();
        for (i, p) in parts.iter().enumerate() {
            let last = i + 1 == parts.len();
            match *p {
                "." => {
                    if last {
                        out.push("");
                    }
                }
                ".." => {
                    out.pop();
                    if last {
                        out.push("");
                    }
                }
                p => out.push(p),
            }
        }
        format!("/{}", out.join("/"))
    }

    /// The view's page names its script and the script its imports by
    /// relative URLs, and each resolves under the version the page was
    /// served at, where it is served and kept (#2582).
    #[tokio::test]
    async fn a_relative_import_in_the_view_resolves_under_the_version() {
        let d = testing::TestDir::new("workshop-annex-view-relative");
        let copy = copy_in(d.path());
        let v = version_of(&copy);
        let page = format!("/_v/{v}/plugin/room/dist/view/index.html");
        assert_eq!(resolve("/a/b/c.html", "../d.js"), "/a/d.js");
        assert_eq!(resolve("/a/b/c.html", "./e/f.js"), "/a/b/e/f.js");
        let app = resolve(&page, "./app.js");
        assert_eq!(app, format!("/_v/{v}/plugin/room/dist/view/app.js"));
        let main = resolve(&app, "../main.js");
        let util = resolve(&app, "./lib/util.js");
        let wasm = resolve(&app, "./wasm/main.wasm");
        for (at, bytes) in [(&app, APP), (&main, SCRIPT), (&util, UTIL), (&wasm, WASM)] {
            assert!(at.starts_with(&format!("/_v/{v}/plugin/room/")), "{at}");
            let r = get(Some(&copy), at);
            assert_eq!(r.status(), StatusCode::OK, "{at}");
            assert_eq!(header(&r, header::CACHE_CONTROL), Some(KEPT), "{at}");
            assert_eq!(body(r).await, bytes, "{at}");
        }
        // The page and the script hold those relative names as written.
        assert!(String::from_utf8_lossy(PAGE).contains("src=\"./app.js\""));
        assert!(String::from_utf8_lossy(APP).contains("\"../main.js\""));
    }

    /// Through the site whole: the versioned path and the redirect go by
    /// the browser's `Sec-Fetch-Mode` alone, and no answer depends on a
    /// cookie (#2582).
    #[tokio::test]
    async fn the_door_serves_versions_and_moves_navigations_whatever_the_cookie() {
        let d = testing::TestDir::new("workshop-annex-view-door-version");
        let views = d.path().join("views");
        let copy = copy_in(&views);
        let app = Workshop::serving(&views, &[(ANNEX, PINNED)]);
        let v = version_of(&copy);
        let host = format!("{ANNEX}{}.tehas", settings::view::annex::VIEW_LABEL);
        let plain = "/plugin/room/dist/view/index.html?at=wall";
        let kept = format!("/_v/{v}/plugin/room/dist/main.js");
        for cookie in [None, Some("industry-session=x")] {
            let ask = |path: &str, mode: Option<&str>| {
                let mut b = Request::builder()
                    .uri(path)
                    .header(header::HOST, host.as_str());
                if let Some(m) = mode {
                    b = b.header("sec-fetch-mode", m);
                }
                if let Some(c) = cookie {
                    b = b.header(header::COOKIE, c);
                }
                b.body(axum::body::Body::empty()).unwrap()
            };
            let r = door(&app, &ask(plain, Some("navigate")));
            assert_eq!(r.status(), StatusCode::SEE_OTHER, "{cookie:?}");
            assert_eq!(
                header(&r, header::LOCATION),
                Some(format!("/_v/{v}{plain}").as_str())
            );
            assert!(r.headers().get(header::SET_COOKIE).is_none());
            for mode in [None, Some("cors"), Some("no-cors"), Some("same-origin")] {
                let r = door(&app, &ask(plain, mode));
                assert_eq!(r.status(), StatusCode::OK, "{mode:?}");
                assert_eq!(header(&r, header::CACHE_CONTROL), Some("no-store"));
            }
            let r = door(&app, &ask(&kept, Some("cors")));
            assert_eq!(r.status(), StatusCode::OK);
            assert_eq!(header(&r, header::CACHE_CONTROL), Some(KEPT));
            assert!(r.headers().get(header::SET_COOKIE).is_none());
            assert!(r.headers().get(header::VARY).is_none());
            assert_eq!(body(r).await, SCRIPT);
        }
    }
}
