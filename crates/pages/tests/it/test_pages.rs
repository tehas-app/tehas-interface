//! The browser runner: a page that passes passes, one that fails fails the
//! test with its report, and every `*.test.html` of the workspace is run by
//! some test. Without a browser the first three are skipped, as the pages
//! are.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::support::bound::bound;
use crate::support::browser::{
    Verdict, find_browser, launch, open_page, run_page, stop, workspace_root,
};

#[test]
fn a_passing_page_passes_at_its_window_width() {
    let Some(v) = run_page("crates/pages/tests/fixtures/pass.test.html", 390, 700) else {
        return;
    };
    assert_eq!(v.title, "PASS");
    assert_eq!(v.report, "ok    a_frame_ran at 390px");
}

#[test]
fn a_failing_page_gives_its_report() {
    let Some(v) = open_page("crates/pages/tests/fixtures/fail.test.html", 800, 600) else {
        return;
    };
    assert!(!v.passed());
    assert_eq!(v.title, "FAIL");
    assert_eq!(v.report, "FAIL  a_check_that_fails: 1 is not 2");
}

#[test]
fn a_failing_page_fails_the_test() {
    if find_browser().is_none() {
        crate::support::browser::skipped("a_failing_page_fails_the_test");
        return;
    }
    let failed = std::panic::catch_unwind(|| {
        run_page("crates/pages/tests/fixtures/fail.test.html", 800, 600);
    })
    .expect_err("a failing page passed");
    let message = failed.downcast_ref::<String>().expect("a message");
    assert!(
        message.contains("a_check_that_fails: 1 is not 2"),
        "{message}"
    );
}

/// A test that gets no verdict says what the browser wrote and whether it
/// still ran. The shell stands in for the browser: it ends at once over the
/// browser's options. The other writes more than is kept, and stays.
#[test]
fn what_a_browser_wrote_and_whether_it_runs_is_told() {
    let stays = workspace_root().join("crates/pages/tests/fixtures/stays.sh");
    for (browser, state, words) in [
        (Path::new("/bin/sh"), "the browser had ended (", "option"),
        (&stays, "the browser still ran; ", "the last word"),
    ] {
        let mut started = launch(browser, "http://127.0.0.1/", 800, 600);
        let until = Instant::now() + Duration::from_secs(20);
        let mut told = started.told();
        while !(told.starts_with(state) && told.contains(words)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
            told = started.told();
        }
        stop(&mut started);
        assert!(told.starts_with(state) && told.contains(words), "{told}");
        assert!(
            told.len() < 4200 && !told.contains("the first word"),
            "{told}"
        );
    }
}

/// A folder with the program `browser`, which is `script`.
fn stand_in(name: &str, script: &str) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;

    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("a folder");
    let browser = dir.join("browser");
    std::fs::write(&browser, script).expect("the script");
    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(&browser, mode).expect("its mode");
    (dir, browser)
}

/// A browser is told a folder of its own, which is there while it runs and goes after
/// it: at the test's end, when the test fails, and when the browser does not end by
/// itself. A script stands in for the browser: it writes down its arguments, and into
/// its folder until it is ended.
#[test]
fn a_browser_has_a_folder_of_its_own_that_goes_after_it() {
    for (name, on_term, fails) in [
        ("ends", "exit 0", false),
        ("fails", "exit 0", true),
        ("stays", ":", false),
    ] {
        let script = format!(
            "#!/bin/sh\ntrap '{on_term}' TERM\nfor a; do case $a in --user-data-dir=*) \
             own=${{a#*=}};; esac; done\nmkdir -p \"$own\"\necho \"$own\" >\"$0.own\"\n\
             while :; do echo a >\"$own/$$\"; sleep 0.02; done\n"
        );
        let (dir, browser) = stand_in(&format!("own-{name}"), &script);
        let own = || std::fs::read_to_string(dir.join("browser.own")).unwrap_or_default();
        let ran = std::panic::catch_unwind(|| {
            let mut child = launch(&browser, "about:blank", 800, 600);
            within("the browser names no folder", || own().ends_with('\n'));
            assert!(Path::new(own().trim()).is_dir(), "{}", own());
            assert!(!fails, "it fails");
            stop(&mut child);
        });
        let own = PathBuf::from(own().trim());
        std::fs::remove_dir_all(&dir).expect("the folder goes");
        assert_eq!(ran.is_err(), fails, "{name}");
        assert!(own.starts_with(std::env::temp_dir()), "{name}: {own:?}");
        let whole = own.parent().expect("the folder of both");
        assert_ne!(whole, std::env::temp_dir(), "{name}");
        assert!(!whole.exists(), "{name}: {whole:?} stays");
    }
}

/// A page run in a browser leaves nothing in the home and nothing in the temporary
/// folder. This test runs itself once more, with an empty folder for each.
#[test]
fn a_browser_leaves_nothing_behind() {
    const INNER: &str = "TEHAS_INTERFACE_TEST_LEAVES";
    if std::env::var_os(INNER).is_some() {
        run_page("crates/pages/tests/fixtures/pass.test.html", 800, 600);
        return;
    }
    let Some(browser) = find_browser() else {
        crate::support::browser::skipped("a_browser_leaves_nothing_behind");
        return;
    };
    // Short names, as the browser's own folder has.
    let [home, tmp] = ["h", "t"].map(|name| {
        let folder = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        std::fs::create_dir(&folder).expect("a folder");
        folder
    });
    let out = Command::new(std::env::current_exe().expect("this test's program"))
        .args(["--exact", "test_pages::a_browser_leaves_nothing_behind"])
        .env(INNER, "1")
        .env("INDUSTRY_TEST_BROWSER", browser)
        .env("HOME", &home)
        .env("TMPDIR", &tmp)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_DATA_HOME")
        .output()
        .expect("it runs");
    let left = [home, tmp].map(|folder| {
        let left = files_in(&folder);
        std::fs::remove_dir_all(&folder).expect("the folder goes");
        left
    });
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && said.contains("1 passed"), "{said}");
    assert!(
        left.iter().all(Vec::is_empty),
        "left in home and tmp: {left:?}"
    );
}

/// What is in `folder`, three folders deep.
fn files_in(folder: &Path) -> Vec<String> {
    let out = Command::new("find")
        .arg(folder)
        .args(["-mindepth", "1", "-maxdepth", "3"])
        .output()
        .expect("find runs");
    assert!(out.status.success(), "find failed");
    let all = String::from_utf8_lossy(&out.stdout);
    all.lines().map(str::to_owned).collect()
}

/// Every browser of the Rust code is started in one place, which gives it its folder.
#[test]
fn a_browser_is_started_in_one_place() {
    let out = Command::new("git")
        .args([
            "grep",
            "--untracked",
            "-lFe",
            concat!("--head", "less"),
            "--",
            "*.rs",
        ])
        .current_dir(workspace_root())
        .output()
        .expect("git runs");
    let found = String::from_utf8_lossy(&out.stdout);
    assert_eq!(found.trim(), "crates/pages/tests/it/support/own_browser.rs");
}

/// A new page that no test opens would be another page the gate never runs.
#[test]
fn every_test_page_is_run_by_a_test() {
    let root = workspace_root();
    let listed = |pattern: &str| -> Vec<String> {
        let out = Command::new("git")
            .args([
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                pattern,
            ])
            .current_dir(&root)
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git ls-files failed");
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    };
    let pages: Vec<String> = listed("*.test.html")
        .into_iter()
        .filter(|p| !p.starts_with("crates/pages/tests/fixtures/"))
        .collect();
    assert!(pages.len() >= 2, "too few test pages: {pages:?}");
    let tests: String = listed("crates/*/tests/**/*.rs")
        .iter()
        .filter_map(|f| std::fs::read_to_string(root.join(f)).ok())
        .collect();
    for page in pages {
        assert!(
            tests.contains(&format!("\"{page}")),
            "{page} is opened by no test under crates/*/tests"
        );
    }
}

/// Both workflows name the browser they fetch and run the gate strict, so the
/// pages run there or the gate fails: a browser that will not start is not a
/// warning and a skip.
#[test]
fn ci_names_the_browser_it_installs() {
    // Each names the architecture test's base too: verify.yml the pull
    // request's base branch, release.yml the tag's commit.
    for (name, gate, base) in [
        (
            "verify.yml",
            "scripts/verify.sh",
            "TEHAS_VERIFY_BASE: origin/${{ github.base_ref || github.ref_name }}",
        ),
        ("release.yml", "the gate, strict", "TEHAS_VERIFY_BASE: HEAD"),
    ] {
        let path = workspace_root().join(".github/workflows").join(name);
        let workflow = std::fs::read_to_string(path).unwrap();
        // The lines of a step, trimmed and without its comments, and its place.
        let step = |title: &str| -> (usize, Vec<&str>) {
            let title = format!("- name: {title}\n");
            let at = workflow
                .find(&title)
                .unwrap_or_else(|| panic!("{name} has the step {title}"));
            let rest = &workflow[at + title.len()..];
            let rest = rest.split("- name: ").next().unwrap_or(rest);
            let lines = rest.lines().map(str::trim);
            (
                at,
                lines
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                    .collect(),
            )
        };
        let (fetched, browser) = step("the browser the page tests run in");
        let (run, gate) = step(gate);
        assert!(
            fetched < run,
            "{name}: the browser is there before the gate"
        );
        // A script that fails, or a browser that will not start, fails the step,
        // and nothing lets the job go on past it.
        let fetch = [
            "run: |",
            "bin=$(scripts/test-browser.sh)",
            r#""$bin" --version"#,
            r#"echo "INDUSTRY_TEST_BROWSER=$bin" >> "$GITHUB_ENV""#,
        ];
        assert_eq!(browser, fetch, "{name}");
        let strict = [
            "env:",
            r#"GATE_STRICT: "1""#,
            base,
            "run: scripts/verify.sh",
        ];
        assert_eq!(gate, strict, "{name}");
        // And no other step unsets or renames either.
        let code: Vec<&str> = workflow
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect();
        for word in ["INDUSTRY_TEST_BROWSER", "GATE_STRICT"] {
            let named = code.iter().filter(|l| l.contains(word)).count();
            assert_eq!(named, 1, "{name}: only one step names {word}");
        }
    }
}

/// A failing page's panic ends with its failed checks, so the gate's tail
/// of a test's output names them however long the report is.
#[test]
fn a_verdict_names_its_failed_checks_last() {
    let mut lines: Vec<String> = (0..60).map(|i| format!("ok    check_{i}")).collect();
    lines.insert(3, "FAIL  the_first: it broke".to_owned());
    lines.push("FAIL  the_last: so did this".to_owned());
    lines.push("2 failed at 390px".to_owned());
    let v = Verdict {
        title: "FAIL".to_owned(),
        report: lines.join("\n"),
    };
    assert_eq!(
        v.failed(),
        "failed:\nFAIL  the_first: it broke\nFAIL  the_last: so did this"
    );
    let none = Verdict {
        title: "FAIL".to_owned(),
        report: "ok    one\n1 failed at 390px".to_owned(),
    };
    assert_eq!(none.failed(), "no check said FAIL");
}

/// Whether process `id` runs. One that has ended and waits to be asked for its
/// end does not.
fn runs(id: &str) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{id}/stat"));
    stat.is_ok_and(|s| !s.rsplit_once(") ").is_some_and(|(_, s)| s.starts_with('Z')))
}

fn within(what: &str, done: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < until, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A run of the tests that is cut off leaves no browser behind. This test runs
/// itself once more, starts a browser there, and kills that run. A script stands
/// in for the browser, so none is needed.
#[test]
fn a_killed_test_takes_its_browser_with_it() {
    const INNER: &str = "TEHAS_INTERFACE_TEST_KILLED";
    if let Some(browser) = std::env::var_os(INNER) {
        let mut child = launch(Path::new(&browser), "about:blank", 800, 600);
        while child.ended().is_none() {
            std::thread::sleep(Duration::from_millis(20));
        }
        return;
    }
    if !Path::new("/proc/self/stat").exists()
        || Command::new("setpriv").arg("--version").output().is_err()
    {
        // Past the harness, which keeps the words of a test that passes.
        let line = "SKIPPED a_killed_test_takes_its_browser_with_it: no /proc or no setpriv \
                    (util-linux), so a browser runs on when its test is killed.\n";
        let _ = std::io::stderr().write_all(line.as_bytes());
        return;
    }
    let script = "#!/bin/sh\necho $$ >\"$0.id\"\nexec sleep 600\n";
    let (dir, browser) = stand_in("bound", script);
    let id = dir.join("browser.id");
    let me = std::env::current_exe().expect("this test's program");
    let mut again = bound(&me)
        .args([
            "--exact",
            "test_pages::a_killed_test_takes_its_browser_with_it",
        ])
        .env(INNER, &browser)
        // The folder of a browser whose test is killed stays, so it is in this one.
        .env("TMPDIR", &dir)
        .stdout(Stdio::null())
        .spawn()
        .expect("it does not run");
    let read = || std::fs::read_to_string(&id).unwrap_or_default();
    within("no browser started", || read().ends_with('\n'));
    let id = read().trim().to_owned();
    assert!(runs(&id));
    again.kill().expect("it is killed");
    again.wait().expect("it ended");
    let gone = Instant::now() + Duration::from_secs(20);
    while runs(&id) && Instant::now() < gone {
        std::thread::sleep(Duration::from_millis(20));
    }
    let left = runs(&id);
    if left {
        let _ = Command::new("kill").arg(&id).status();
    }
    std::fs::remove_dir_all(&dir).expect("the folder goes");
    assert!(!left, "the browser runs on");
}
