//! What the copied tests share: industry's scratch folder and schema check,
//! and fakes of what industry hands in. The copies lie in a folder of the
//! test's, read as industry reads them.

mod schema;
pub(crate) use schema::check;

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;

use crate::ask::Asker;
use crate::{Registry, Vouched};

/// The one annex industry knows.
pub(crate) const NAME: &str = "obeya";

/// A fresh, empty directory under the system temp dir, removed with all it
/// holds when the value drops, so a test leaves nothing behind whether it
/// passes or panics. Runners keep their `/tmp` for weeks: a directory that
/// outlives its test piles up until the disk or its inodes run out.
///
/// It dereferences to its `Path`, so `dir.join("x")` and `&dir` where a
/// `&Path` is wanted both work. Keep the value alive for as long as the test
/// uses the directory: `let _dir = ...`, never `let _ = ...`.
pub(crate) struct TestDir(PathBuf);

impl TestDir {
    /// `<temp>/<prefix>-<pid>-<n>`, made empty. `n` counts the directories
    /// this process has made, since every test of a crate shares one process
    /// id. A runner reuses process ids, so one an earlier run left under the
    /// same name goes first.
    pub(crate) fn new(prefix: &str) -> TestDir {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("TestDir: cannot make the directory");
        TestDir(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl std::ops::Deref for TestDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A write of the poll's file, as plain as a test needs it.
pub(crate) fn write(path: &Path, body: &[u8], mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::write(path, body)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

/// The folder of the view copies, one folder per annex with its set beside
/// it, as the apply writes them. It pins nothing: a test gives the tag.
impl Vouched for PathBuf {
    fn pinned(&self, _annex: &str) -> Option<String> {
        None
    }

    fn plugins(&self, annex: &str) -> Vec<String> {
        let Ok(folders) = std::fs::read_dir(self.join(annex).join("plugin")) else {
            return Vec::new();
        };
        folders
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect()
    }

    fn set(&self, annex: &str) -> Option<Vec<u8>> {
        read_plain(self, &[&format!("{annex}.set.json")])
    }

    fn file(&self, annex: &str, parts: &[&str]) -> Option<Vec<u8>> {
        read_plain(&self.join(annex), parts)
    }
}

/// The bytes of the regular file `parts` names under `copy`, when no part
/// of the way, `copy` itself included, is a link: each is looked at
/// without following it, a folder must be a folder and the file a
/// regular file.
fn read_plain(copy: &Path, parts: &[&str]) -> Option<Vec<u8>> {
    let (last, folders) = parts.split_last()?;
    let mut at = copy.to_path_buf();
    if !std::fs::symlink_metadata(&at).ok()?.is_dir() {
        return None;
    }
    for f in folders {
        at.push(f);
        if !std::fs::symlink_metadata(&at).ok()?.is_dir() {
            return None;
        }
    }
    at.push(last);
    if !std::fs::symlink_metadata(&at).ok()?.is_file() {
        return None;
    }
    std::fs::read(&at).ok()
}

/// A workshop as the two traits see it: the copies in `views`, the annexes
/// whose view site it serves, the tag each annex is pinned at, served or not,
/// and the domain of its sites, which it has with a sign-in set up.
pub(crate) struct Workshop {
    pub(crate) views: PathBuf,
    pub(crate) serving: BTreeSet<String>,
    pub(crate) pins: BTreeMap<String, String>,
    pub(crate) domain: Option<String>,
    pub(crate) url: Option<String>,
    pub(crate) door: Option<SocketAddr>,
}

impl Workshop {
    /// One that serves `annexes`, a name and a tag each, with a sign-in and
    /// no annex to ask.
    pub(crate) fn serving(views: &Path, annexes: &[(&str, &str)]) -> Workshop {
        Workshop {
            views: views.to_path_buf(),
            serving: annexes.iter().map(|(a, _)| (*a).to_owned()).collect(),
            pins: annexes
                .iter()
                .map(|(a, tag)| ((*a).to_owned(), (*tag).to_owned()))
                .collect(),
            domain: Some("tehas".to_owned()),
            url: None,
            door: None,
        }
    }
}

impl Registry for Workshop {
    fn known(&self) -> &[&str] {
        &[NAME]
    }

    fn url(&self, annex: &str) -> Option<String> {
        self.url.clone().filter(|_| annex == NAME)
    }

    fn door(&self) -> Option<SocketAddr> {
        self.door
    }

    fn served(&self) -> BTreeSet<String> {
        self.serving.clone()
    }

    fn view_site(&self, annex: &str) -> Option<String> {
        let domain = self.domain.as_ref()?;
        Some(format!("http://{annex}-view.{domain}"))
    }
}

impl Vouched for Workshop {
    fn pinned(&self, annex: &str) -> Option<String> {
        self.pins.get(annex).cloned()
    }

    fn plugins(&self, annex: &str) -> Vec<String> {
        self.views.plugins(annex)
    }

    fn set(&self, annex: &str) -> Option<Vec<u8>> {
        self.views.set(annex)
    }

    fn file(&self, annex: &str, parts: &[&str]) -> Option<Vec<u8>> {
        self.views.file(annex, parts)
    }
}

/// The client the tests ask with.
pub(crate) fn asker() -> Asker<HttpConnector> {
    Client::builder(TokioExecutor::new()).build(HttpConnector::new())
}
