//! Where a visitor comes from is for counting their places and for nothing else:
//! no right, no answer to a question of rights and no line of the log takes it.

use std::path::{Path, PathBuf};

/// The files that count. What they are given is held below, and that they
/// write no log.
const COUNTING: [&str; 2] = ["auth/src/places.rs", "program/src/door.rs"];

/// The Rust files under `dir`.
pub(super) fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// Every line of the code that has a visitor's address in its hands, the proxy's
/// address and word, or what stands for any of them. A new one is a new use: it belongs
/// here only when it takes or hands on a place.
#[test]
fn a_visitor_s_address_is_for_counting_alone() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in std::fs::read_dir(&crates).unwrap() {
        let src = krate.unwrap().path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    let mut found = Vec::new();
    for file in files {
        let name = file.strip_prefix(&crates).unwrap().display().to_string();
        if name.ends_with("tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let code = text.split("#[cfg(test)]\nmod ").next().unwrap();
        let lines = code.lines().map(str::trim);
        let lines = lines.filter(|l| !l.starts_with("//") && !l.starts_with("use "));
        let lines: Vec<&str> = lines.collect();
        let has = |line: &str, words: &[&str]| {
            let mut own = line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            own.any(|w| words.contains(&w))
        };
        if COUNTING.contains(&name.as_str()) || name == "program/src/visitor.rs" {
            let logs = ["println", "eprintln", "print", "eprint", "dbg"];
            assert!(!lines.iter().any(|l| has(l, &logs)), "{name} writes a log");
        }
        // `who` is a common word: it counts where the address is spoken of.
        let speaks = |l: &&str| has(l, &["Who", "Peer", "Proxied", "Proxy", "noted"]);
        if COUNTING.contains(&name.as_str())
            || !lines
                .iter()
                .any(|l| speaks(l) || l.contains("x-industry-caller"))
        {
            continue;
        }
        let words = [
            "Who",
            "who",
            "who_of",
            "Peer",
            "Proxy",
            "Proxied",
            "noted",
            "CALLER_HEADER",
            "CALLER_WORD",
        ];
        let of_proxy = [".proxy", "proxy.word", "proxy.address", "x-industry-caller"];
        let header = |l: &str| of_proxy.iter().any(|w| l.contains(w));
        // A sentence for a person that begins with `Who`, and no use of an address.
        let sentence = r#"Who runs this industry can say which one does. Nothing was done.""#;
        let named = lines.iter().filter(|l| has(l, &words) || header(l));
        let named = named.filter(|l| **l != sentence);
        found.extend(named.map(|l| format!("{name}: {l}")));
    }
    found.sort();
    assert_eq!(
        found,
        [
            "auth/src/sign_in.rs: .finish(&here, code, state, cookie.as_deref(), &who)",
            "auth/src/sign_in.rs: fn who_of(req: &AxumRequest) -> Who {",
            "auth/src/sign_in.rs: let _place = match on.sign_in.starts.take(&who_of(&req)) {",
            "auth/src/sign_in.rs: let nobody = || \"the sign-in's answer of who signed in has no login\".to_owned();",
            "auth/src/sign_in.rs: let place = self.trades.take(who).map_err(|full| {",
            "auth/src/sign_in.rs: let who = who_of(&req);",
            "auth/src/sign_in.rs: req.extensions().get().cloned().unwrap_or(Who::Unnamed)",
            "auth/src/sign_in.rs: self.sign_in.refused(\"the person, who has no login\");",
            "auth/src/sign_in.rs: who: &Who,",
            "inside/src/public.rs: CALLER_HEADER,",
            "inside/src/public.rs: CALLER_WORD,",
            "inside/src/public.rs: pub const CALLER_HEADER: &str = \"x-industry-caller\";",
            "inside/src/public.rs: pub const CALLER_WORD: &str = \"x-industry-caller-word\";",
            "model/src/hello.rs: #[serde(default, skip_serializing_if = \"Proxied::is_unnamed\")]",
            "model/src/hello.rs: (Some(address), Some(word)) => Proxied::By(Proxy { address, word }),",
            "model/src/hello.rs: *self == Proxied::Unnamed",
            "model/src/hello.rs: By(Proxy),",
            "model/src/hello.rs: Proxied::By(proxy) => Some(proxy),",
            "model/src/hello.rs: Proxied::Unnamed | Proxied::Odd => None,",
            "model/src/hello.rs: _ => Proxied::Odd,",
            "model/src/hello.rs: fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Proxied, D::Error> {",
            "model/src/hello.rs: impl Proxied {",
            "model/src/hello.rs: impl Serialize for Proxied {",
            "model/src/hello.rs: impl<'de> Deserialize<'de> for Proxied {",
            "model/src/hello.rs: pub enum Proxied {",
            "model/src/hello.rs: pub fn proxy(&self) -> Option<&Proxy> {",
            "model/src/hello.rs: pub proxy: Proxied,",
            "model/src/hello.rs: pub struct Proxy {",
            "model/src/hello.rs: self.proxy().serialize(to)",
            "program/src/lib.rs: Proxied::By(_) => None,",
            "program/src/lib.rs: Proxied::Odd => Some(",
            "program/src/lib.rs: Proxied::Unnamed => Some(",
            "program/src/lib.rs: fn no_proxy(named: &Proxied) -> Option<&'static str> {",
            "program/src/lib.rs: if let Some(line) = no_proxy(&hello.proxy) {",
            "program/src/listen.rs: let (served, asked) = connection(stream, Peer(peer.ip()), router.clone());",
            "program/src/listen.rs: let noted = leaving.clone();",
            "program/src/listen.rs: peer: Peer,",
            "program/src/listen.rs: request.extensions_mut().insert(noted.clone());",
            "program/src/relay.rs: let who = Asker::of(Some(&session.person), factory);",
            "program/src/relay.rs: match state.door.stream(Some(person), &Who::Unnamed) {",
            "program/src/relay.rs: watched(state.looks.ticks(&who), &tx, over, shut, pieces).await;",
            "program/src/serve.rs: None => large_place(state, &who, waits).await,",
            "program/src/serve.rs: async fn large_place(state: &Arc<State>, who: &Who, waits: bool) -> Result<Place, Full> {",
            "program/src/serve.rs: if way == Way::Proxy {",
            "program/src/serve.rs: let (who, way) = visitor::of(peer, request.headers_mut(), state.proxy.as_ref());",
            "program/src/serve.rs: let place = match state.passing.take(&who) {",
            "program/src/serve.rs: let who = parts.extensions.get().cloned().unwrap_or(Who::Unnamed);",
            "program/src/serve.rs: let who = visitor::noted(&request);",
            "program/src/serve.rs: let who = visitor::noted(&request);",
            "program/src/serve.rs: let who = visitor::noted(&request);",
            "program/src/serve.rs: match large_place(state, &who, waits).await {",
            "program/src/serve.rs: match state.door.page(person, &visitor::noted(&request)).await {",
            "program/src/serve.rs: match state.door.page(person, &who).await {",
            "program/src/serve.rs: proxy: Option<Proxy>,",
            "program/src/serve.rs: proxy: hello.proxy.proxy().cloned(),",
            "program/src/serve.rs: request.extensions_mut().insert(who);",
            "program/src/serve.rs: state.door.file(&who).await",
            "program/src/serve.rs: state.door.file(who).await",
            "program/src/serve.rs: state.door.file_now(&who)",
            "program/src/serve.rs: state.door.file_now(who)",
            "program/src/visitor.rs: (who, Way::Proxy)",
            "program/src/visitor.rs: None => Who::at(peer),",
            "program/src/visitor.rs: Proxy,",
            "program/src/visitor.rs: Some(said) => Who::at(said),",
            "program/src/visitor.rs: Some(said) if is_proxy(said) => Who::Unnamed,",
            "program/src/visitor.rs: Way::Proxy | Way::Own => None,",
            "program/src/visitor.rs: if !word.is_some_and(|w| same(w.as_bytes(), proxy.word.expose().as_bytes())) {",
            "program/src/visitor.rs: let (Some(Peer(peer)), Some(proxy)) = (peer, proxy) else {",
            "program/src/visitor.rs: let caller = one(headers, CALLER_HEADER);",
            "program/src/visitor.rs: let has_word = headers.contains_key(CALLER_WORD);",
            "program/src/visitor.rs: let is_proxy = |a: IpAddr| a.to_canonical() == proxy.address.to_canonical();",
            "program/src/visitor.rs: let who = match said {",
            "program/src/visitor.rs: let who = request.extensions().get();",
            "program/src/visitor.rs: let word = one(headers, CALLER_WORD);",
            "program/src/visitor.rs: pub(crate) fn noted(request: &Request) -> Who {",
            "program/src/visitor.rs: pub(crate) fn of(peer: Option<Peer>, headers: &mut HeaderMap, proxy: Option<&Proxy>) -> (Who, Way) {",
            "program/src/visitor.rs: pub(crate) struct Peer(pub(crate) IpAddr);",
            "program/src/visitor.rs: return (Who::Unnamed, Way::Own);",
            "program/src/visitor.rs: return (Who::at(peer), Way::Unproven);",
            "program/src/visitor.rs: return (Who::at(peer), way);",
            "program/src/visitor.rs: who.cloned().unwrap_or(Who::Unnamed)",
            "program/src/web.rs: Handler::FactoryLive => factory_live(state, last_event_id, binds, session, &who).await,",
            "program/src/web.rs: Handler::LandingLive => live_stream(state, None, last_event_id, session, &who).await,",
            "program/src/web.rs: let place = match state.door.stream(person_of(session.as_ref()), who) {",
            "program/src/web.rs: let who = Asker::of(",
            "program/src/web.rs: let who = noted(&request);",
            "program/src/web.rs: live_stream(state, Some(name), last_event_id, session, who).await",
            "program/src/web.rs: watched(state.looks.ticks(&who), &tx, &over, shut, blocks).await;",
            "program/src/web.rs: who: &Who,",
            "program/src/web.rs: who: &Who,",
            "program/src/web/chat.rs: handed_on(asked.state, factory, asked.session, &who, opening, rules).await",
            "program/src/web/chat.rs: let who = noted(asked.request);",
            "program/src/web/stream.rs: let place = match state.door.stream(person_of(session.as_ref()), who) {",
            "program/src/web/stream.rs: who: &Who,",
            "program/src/web/tickets.rs: handed_on(asked.state, factory, asked.session, &who, opening, rules).await",
            "program/src/web/tickets.rs: let who = noted(asked.request);",
        ]
    );
}
