//! The one start of a browser in the tests. Each has a folder of its own in the
//! temporary folder, for its profile and all else it writes, and both end with the
//! test, also when it fails. Without it a headless Chrome leaves two folders in the home
//! of whoever runs the tests, and one in the temporary folder. A run that is killed
//! ends its browser and leaves the folder. The program's tests read this file too.

use std::ffi::OsStr;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use super::bound::bound;

/// How long a browser has to end by itself, and its folder to go.
const ENDS: Duration = Duration::from_secs(10);

/// What names the folders that a browser writes in beside its profile.
const FOLDERS: [&str; 4] = [
    "TMPDIR",
    "XDG_CONFIG_HOME",
    "XDG_CACHE_HOME",
    "XDG_DATA_HOME",
];

/// The folder of a browser's own. It goes with the last that holds it: the browser
/// does, and so does a test that starts a second one with the tabs of the first.
pub struct Profile(PathBuf);

impl Profile {
    pub fn new() -> Arc<Profile> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        // Short, for Chrome puts a socket in it, whose whole path has at most 107 signs.
        let name = format!("b-{}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        // One of a run that was killed, whose process id this one has.
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir(&path).expect("a folder for the browser");
        Arc::new(Profile(path))
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        // The last processes of the browser may still be ending.
        let until = Instant::now() + ENDS;
        while let Err(e) = std::fs::remove_dir_all(&self.0) {
            if e.kind() == std::io::ErrorKind::NotFound {
                return;
            }
            if Instant::now() > until {
                eprintln!("{} stays: {e}", self.0.display());
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// A browser of its own group, which ends with the test.
pub struct Started {
    pub child: Child,
    ended: bool,
    /// Dropped after the browser has ended.
    _profile: Arc<Profile>,
}

/// Starts `browser` with `profile` and the arguments `more`; what it writes on its
/// standard error goes to `errors`.
pub fn start_browser<A: AsRef<OsStr>>(
    browser: &Path,
    profile: &Arc<Profile>,
    more: impl IntoIterator<Item = A>,
    errors: Stdio,
) -> Started {
    // It ends with this test, also when the test is killed.
    let child = bound(browser)
        // The pages are the tests' own, served on 127.0.0.1; runners and
        // containers often cannot give Chrome its sandbox.
        .args(["--headless", "--no-sandbox", "--disable-gpu"])
        .arg("--no-first-run")
        .arg(format!("--user-data-dir={}/profile", profile.0.display()))
        .args(more)
        // Its crash reports, its certificates and the fonts' cache go there too.
        .envs(FOLDERS.map(|name| (name, &profile.0)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(errors)
        // Its own group, so stopping it stops the processes it starts.
        .process_group(0)
        .spawn()
        .unwrap_or_else(|e| panic!("cannot start {}: {e}", browser.display()));
    Started {
        child,
        ended: false,
        _profile: Arc::clone(profile),
    }
}

impl Started {
    /// Ends the browser and every process of its group: TERM first and to the first of
    /// them alone, which writes its tabs down and ends the rest, then KILL.
    pub fn end(&mut self) {
        if std::mem::replace(&mut self.ended, true) {
            return;
        }
        let own = self.child.id().to_string();
        let kill = |signal: &str, whom: &str| {
            let _ = Command::new("kill")
                .args([signal, "--", whom])
                .stderr(Stdio::null())
                .status();
        };
        if let Ok(None) = self.child.try_wait() {
            kill("-TERM", &own);
        }
        let until = Instant::now() + ENDS;
        while let Ok(None) = self.child.try_wait() {
            if Instant::now() > until {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        kill("-KILL", &format!("-{own}"));
        let _ = self.child.wait();
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        self.end();
    }
}
