//! The form of the workflows: what starts them, which job may write and on
//! what machine it runs, and that a release is published by one job of known
//! steps after the gate. Read as text, by the spaces before a line, as the
//! files here are written; a file written another way fails, and says so.
//!
//! A change of a workflow changes this file with it: a new event in EVENTS, a
//! new key in HEAD or OWN, a name that `publish` sets in NAMED, and any
//! line of release.yml, a comment too, in KEPT. A row of KEPT that
//! differs is told whole.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::support::browser::workspace_root;

/// The one machine a job with rights of its own names.
const HOSTED: &str = "ubuntu-24.04";

/// When a job that a pull request starts runs on a runner of the org.
const OF_OURS: &str = "github.event_name == 'push' || github.event.pull_request.head.repo.full_name == github.repository";

/// What may start a workflow.
const EVENTS: [&str; 2] = ["push:", "pull_request:"];

/// The keys a workflow has, and the keys a job has.
const HEAD: [&str; 5] = ["name", "on", "permissions", "defaults", "concurrency"];
const OWN: [&str; 8] = [
    "needs",
    "if",
    "runs-on",
    "environment",
    "permissions",
    "timeout-minutes",
    "env",
    "steps",
];

/// The sum of the head of a release and of each part of each of its jobs, their
/// comments too.
const KEPT: [(&str, &str); 20] = [
    (
        "before the jobs",
        "0226e0278abc234f8803f159646847302e0158b97c38b7912711529b688717c7",
    ),
    (
        "gate: before its steps",
        "c0cdff6660abe319e967ae0227009737d01c6b4cd7dfd98ce7fb49ceee1bf36f",
    ),
    (
        "gate: uses: actions/checkout",
        "4f630420cf88bf21ae47e39dc365549512483646288e0c0ea3abdfd87356381d",
    ),
    (
        "gate: the tag is a commit on main, or an alpha, a beta or a patch of an older minor on its minor's branch, pushed by an admin of the repository",
        "d6e8a649151f5c8b0eaf40fbc36dfd4d6025e21fe6983455e70ef9411923f563",
    ),
    (
        "gate: the commit is the one the run is of",
        "8ada106531bc3ef264529950c61beeadb534751072f2c30e9f5130c8207f9f89",
    ),
    (
        "gate: the tag is the workspace version",
        "ab207873ef7df207cd6273ecc8b16112629a7b01df913c3496dc412725783f8e",
    ),
    (
        "gate: the tehas-industry checkout for the sync check",
        "992532eb211b5ab4e200853e19dc1381899eaaf7265404a2356d1bbda4a9da23",
    ),
    (
        "gate: the cargo build kept between runs",
        "9d533665d7351306d714a69e605ffc5ae470bba301c41b7dbd80bb45f4837c88",
    ),
    (
        "gate: node at the pinned version",
        "24d4b168bec7261430c1d6d95fe62b89f7bf26af0d4508e56250e7915ecd3aef",
    ),
    (
        "gate: the browser the page tests run in",
        "9fea59bcd41ac98cec507a2df4fff32a34333c810a45035ce5126d2d651ed999",
    ),
    (
        "gate: the type checker the pages' scripts pass",
        "0c54a496aeaf89a7b4f5b403bdd604077b8ca6e3bebdaf4c75fd0b088592ed7e",
    ),
    (
        "gate: the gate, strict",
        "359209e590b566fd7e7efbcc8204324f81544a29740858bc37cf1378e4c951f9",
    ),
    (
        "gate: the property tests at their larger numbers, at an rc or the final",
        "fe08f39b7d2af38266c6cebaeb29e4384880c5bef43b8a33239c536e8a5a1335",
    ),
    (
        "gate: every entry of the changelog is in its section",
        "2fddcb736afda62f105f5e834da360691a61278698a3fc261d24e228f3b7a5ad",
    ),
    (
        "publish: before its steps",
        "d1a037901077aa9f282d6e9ad68062c1549aa3f0ca0ca47352e5a7c9ef2d6b23",
    ),
    (
        "publish: uses: actions/checkout",
        "4f630420cf88bf21ae47e39dc365549512483646288e0c0ea3abdfd87356381d",
    ),
    (
        "publish: the tag is a commit on main, or an alpha, a beta or a patch of an older minor on its minor's branch, pushed by an admin of the repository",
        "d6e8a649151f5c8b0eaf40fbc36dfd4d6025e21fe6983455e70ef9411923f563",
    ),
    (
        "publish: the commit is the one the run is of",
        "8ada106531bc3ef264529950c61beeadb534751072f2c30e9f5130c8207f9f89",
    ),
    (
        "publish: the tag is the workspace version",
        "70a38627e860cb8299f658f1010a8b5f20b7e8015ac0a8fccb1577cefa5fe1f6",
    ),
    (
        "publish: publish the release",
        "37204b5c7f5cf11a3f3cf02c806e2f0cffa9cee1261ab6405d8cbe94388e641f",
    ),
];

/// The names that the job that publishes and its steps set in their environment.
const NAMED: [&str; 4] = ["TAG", "ACTOR", "GH_TOKEN", "REPO"];

/// The first steps of each job of a release, after its checkout. Neither runs anything
/// of the repository.
const STANDS: &str = "the tag is a commit on main, or an alpha, a beta or a patch of an older minor on its minor's branch, pushed by an admin of the repository";
const COMMIT: &str = "the commit is the one the run is of";

/// Words by which a step would run a program of the repository.
const PROGRAMS: [&str; 10] = [
    "scripts/", "./", "cargo", "python", "node", "npm", "bash", "source ", "eval", "chmod",
];

struct Workflow {
    file: String,
    /// Its lines before the jobs. Here and in a job the comments are left out
    /// and the spaces before a line are kept.
    head: Vec<String>,
    /// The same with nothing left out.
    whole: Vec<String>,
    jobs: Vec<Job>,
}

struct Job {
    /// The file and the job, for what a failure says.
    at: String,
    name: String,
    lines: Vec<String>,
    /// The same with nothing left out.
    whole: Vec<String>,
}

impl Job {
    /// What the job itself says under a key, and not one of its steps.
    fn says(&self, key: &str) -> Option<&str> {
        let key = format!("    {key}:");
        self.lines
            .iter()
            .find_map(|l| l.strip_prefix(&key))
            .map(str::trim)
    }

    /// Whether it can write, has an environment or takes a secret.
    fn has_rights(&self) -> bool {
        self.says("environment").is_some()
            || (self.lines.iter().any(|l| rights(l))
                || self.whole.iter().any(|l| l.contains("${{") && rights(l)))
    }

    /// The sum of each part of the job, whole: what stands before its steps,
    /// and each step.
    fn sums(&self) -> Vec<(String, String)> {
        let mut parts = vec![("before its steps", Vec::new())];
        for line in &self.whole {
            if let Some(step) = line.strip_prefix("      - ") {
                let name = step.strip_prefix("name: ").unwrap_or(step);
                parts.push((name.split('@').next().unwrap(), Vec::new()));
            }
            parts.last_mut().unwrap().1.push(line.as_str());
        }
        let named =
            |(part, lines): &(&str, Vec<&str>)| (format!("{}: {part}", self.name), sum(lines));
        parts.iter().map(named).collect()
    }

    /// Its steps, each with its lines, the first with its dash.
    fn steps(&self) -> Vec<Vec<&str>> {
        let from = self.lines.iter().position(|l| l == "    steps:");
        let from = from.unwrap_or_else(|| panic!("{}: it has steps", self.at));
        let mut steps: Vec<Vec<&str>> = Vec::new();
        for line in &self.lines[from + 1..] {
            if line.starts_with("      - ") {
                steps.push(Vec::new());
            }
            let step = steps.last_mut();
            step.unwrap_or_else(|| panic!("{}: a step has a dash: {line}", self.at))
                .push(line);
        }
        steps
    }
}

/// The name of a step, or the action it uses.
fn named<'a>(step: &[&'a str]) -> &'a str {
    let first = step[0].strip_prefix("      - ").unwrap();
    first.strip_prefix("name: ").unwrap_or(first)
}

/// The script of a step, as the runner gives it to bash.
fn script(step: &[&str]) -> String {
    let run = step.iter().position(|l| *l == "        run: |");
    let run = run.unwrap_or_else(|| panic!("{}: it runs a script", step[0]));
    let lines = step[run + 1..].iter();
    lines.map(|l| format!("{}\n", &l[10..])).collect()
}

/// GitHub reads the names in an expression in small letters and in capitals alike.
fn rights(line: &str) -> bool {
    let bare: String = line
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\''))
        .flat_map(char::to_lowercase)
        .collect();
    bare.contains(":write") || bare.contains("secrets")
}

/// The lines under a key, up to the next one that stands as far left.
fn under<'a>(lines: &'a [String], key: &str) -> Vec<&'a str> {
    let left = key.len() - key.trim_start().len();
    let at = lines.iter().position(|l| l == key);
    lines[at.map_or(lines.len(), |at| at + 1)..]
        .iter()
        .take_while(|l| l.len() - l.trim_start().len() > left)
        .map(String::as_str)
        .collect()
}

/// Fails where one of `lines` stands at `left` and is no key of `known`.
fn only_keys(at: &str, lines: &[String], left: usize, known: &[&str]) {
    let mut keys = Vec::new();
    for line in lines {
        if line.len() - line.trim_start().len() <= left {
            let key = line.split(':').next().unwrap().trim_start();
            assert!(known.contains(&key), "{at}: a key not known here: {line}");
            assert!(!keys.contains(&key), "{at}: a key twice: {line}");
            keys.push(key);
        }
    }
}

fn read(file: &str) -> Workflow {
    let path = workspace_root().join(".github/workflows").join(file);
    let text = std::fs::read_to_string(path).unwrap();
    // YAML ends a line, and a comment with it, at characters where `lines` does not.
    let odd = |c: char| c != '\n' && (c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'));
    assert!(!text.contains(odd), "{file}: a character that is no text");
    for escape in ["\\x", "\\u", "\\U"] {
        assert!(
            !text.contains(escape),
            "{file}: a letter written as {escape}"
        );
    }
    let says = |l: &str| !l.trim().is_empty() && !l.trim_start().starts_with('#');
    let mut lines = text.lines().map(str::to_owned);
    let whole = lines.by_ref().take_while(|l| l != "jobs:");
    let whole: Vec<String> = whole.collect();
    let head: Vec<String> = whole.iter().filter(|l| says(l)).cloned().collect();
    only_keys(file, &head, 0, &HEAD);
    let mut jobs: Vec<Job> = Vec::new();
    for line in lines {
        if says(&line) && line.len() - line.trim_start().len() <= 2 {
            let name = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':'));
            let name = name.unwrap_or_else(|| panic!("{file}: no job's name: {line}"));
            jobs.push(Job {
                at: format!("{file}, {name}"),
                name: name.to_owned(),
                lines: Vec::new(),
                whole: Vec::new(),
            });
        } else {
            let job = jobs.last_mut();
            let job = job.unwrap_or_else(|| panic!("{file}: a line before a job: {line}"));
            if says(&line) {
                job.lines.push(line.clone());
            }
            job.whole.push(line);
        }
    }
    assert!(!jobs.is_empty(), "{file} has jobs");
    for job in &jobs {
        only_keys(&job.at, &job.lines, 4, &OWN);
    }
    Workflow {
        file: file.to_owned(),
        head,
        whole,
        jobs,
    }
}

fn every_workflow() -> Vec<Workflow> {
    let folder = std::fs::read_dir(workspace_root().join(".github/workflows")).unwrap();
    let mut files: Vec<String> = folder
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    files.iter().map(|f| read(f)).collect()
}

#[test]
fn a_push_or_a_pull_request_starts_a_workflow_and_nothing_else() {
    for flow in every_workflow() {
        let events: Vec<&str> = under(&flow.head, "on:")
            .into_iter()
            .filter(|l| !l.starts_with("   "))
            .collect();
        assert!(
            !events.is_empty(),
            "{}: `on:` stands alone on its line, with the events as keys under it",
            flow.file
        );
        for event in events {
            assert!(
                EVENTS.contains(&event.trim_start()),
                "{}: only push and pull_request start a workflow, not {event}",
                flow.file
            );
        }
    }
}

#[test]
fn only_the_job_that_publishes_has_rights_and_it_runs_on_a_hosted_machine() {
    let mut with = Vec::new();
    for flow in every_workflow() {
        assert_eq!(
            under(&flow.head, "permissions:"),
            ["  contents: read"],
            "{}: a job that needs more than reading says so itself",
            flow.file
        );
        assert!(!flow.head.iter().any(|l| rights(l)), "{}", flow.file);
        let set = under(&flow.head, "defaults:");
        assert!(
            set == ["  run:", "    shell: bash"]
                || !flow.head.iter().any(|l| l.starts_with("defaults")),
            "{}: the one default is a step's shell, bash",
            flow.file
        );
        for job in &flow.jobs {
            if job.says("permissions").is_some() {
                let given = under(&job.lines, "    permissions:");
                assert!(
                    given == ["      contents: read"] || given == ["      contents: write"],
                    "{}: its permissions are contents, read or write: {given:?}",
                    job.at
                );
            }
            if job.has_rights() {
                assert_eq!(
                    job.says("runs-on"),
                    Some(HOSTED),
                    "{}: it can write, has an environment or takes a secret",
                    job.at
                );
                with.push(job.at.clone());
            }
        }
    }
    assert_eq!(
        with,
        ["release.yml, publish"],
        "the jobs that can write, have an environment or take a secret"
    );
    let publish = &read("release.yml").jobs[1];
    assert_eq!(publish.says("environment"), Some("release"));
}

#[test]
fn a_pull_request_of_this_repository_starts_the_jobs_and_so_does_a_push() {
    let mut held = 0;
    for flow in every_workflow() {
        if !flow.head.iter().any(|l| l == "  pull_request:") {
            continue;
        }
        for job in &flow.jobs {
            if job.says("runs-on") != Some(HOSTED) {
                assert_eq!(job.says("if"), Some(OF_OURS), "{}", job.at);
                held += 1;
            }
        }
    }
    assert!(held > 0, "a pull request starts the gate");
}

/// The jobs `jigs` and `types` have these steps. Each program comes at one version,
/// from one address, and is held to its sum before anything is done with it.
#[test]
fn the_checkers_of_the_standard_are_held_to_their_sums_before_they_run() {
    let sum = "sha256sum -c -";
    let gets: [(&str, &str, &[&str]); 3] = [
        (
            "jigs",
            "tehas-jig at the pinned version",
            &["curl -q ", sum, "chmod 755 ", "--version"],
        ),
        (
            "types",
            "mypy at the pinned version",
            &["curl -q ", sum, "--without-pip", "--require-hashes"],
        ),
        (
            "types",
            "shellcheck at the pinned version",
            &["curl -q ", sum, "tar -xJf ", "--version"],
        ),
    ];
    let runs: [(&str, &[&str], &[&str]); 2] = [
        ("jigs", &["tehas-jig check"], &["tehas-jig check"]),
        (
            "types",
            &["mypy, strict", "shellcheck"],
            &["mypy --strict ", "shellcheck -x "],
        ),
    ];
    for (name, last, commands) in runs {
        let flow = read(&format!("{name}.yml"));
        let [job] = &flow.jobs[..] else {
            panic!("{}: one job", flow.file);
        };
        assert_eq!(job.name, name);
        let own = gets.iter().filter(|(of, ..)| *of == name);
        let mut steps: Vec<&str> = own.map(|(_, step, _)| *step).collect();
        steps.extend(last);
        let there = job.steps();
        let names: Vec<&str> = there.iter().map(|s| named(s)).collect();
        let checkout = names[0].starts_with("uses: actions/checkout@");
        assert!(checkout, "{}: {}", job.at, names[0]);
        assert_eq!(names[1..], steps, "{}", job.at);
        for (step, command) in last.iter().zip(commands) {
            let step = there.iter().find(|s| named(s) == *step).unwrap().join("\n");
            assert!(step.contains(command), "{}: {step}", job.at);
        }
        for line in &job.lines {
            assert!(!line.contains("|| true"), "{}: {line}", job.at);
            assert!(!line.contains("continue-on-error"), "{}: {line}", job.at);
        }
    }
    for (name, step, order) in gets {
        let flow = read(&format!("{name}.yml"));
        let steps = flow.jobs[0].steps();
        let script = script(steps.iter().find(|s| named(s) == step).unwrap());
        assert_eq!(script.matches("curl ").count(), 1, "{step}: {script}");
        let at = order.iter().map(|word| {
            let at = script.find(word);
            at.unwrap_or_else(|| panic!("{step}: no {word}: {script}"))
        });
        let at: Vec<usize> = at.collect();
        assert!(at.is_sorted(), "{step}: {order:?} in this order: {script}");
    }
}

#[test]
fn a_release_is_published_after_the_gate_passed() {
    let flow = read("release.yml");
    let names: Vec<&str> = flow.jobs.iter().map(|j| j.name.as_str()).collect();
    assert_eq!(names, ["gate", "publish"]);
    let (gate, publish) = (&flow.jobs[0], &flow.jobs[1]);

    let runs = |line: &str| gate.lines.iter().any(|l| l.trim() == line);
    assert!(runs("run: scripts/verify.sh") && runs(r#"GATE_STRICT: "1""#));
    // GitHub starts a job without an `if:` only when what it needs passed.
    assert_eq!(gate.says("if"), None);
    assert_eq!(publish.says("if"), None);
    assert_eq!(publish.says("needs"), Some("gate"));
    for job in &flow.jobs {
        let goes_on = |l: &String| l.contains("continue-on-error");
        assert!(!job.lines.iter().any(goes_on), "{}", job.at);
        let passed = |l: &&str| l.starts_with("      - if:") || l.starts_with("        if:");
        assert!(!job.steps().concat().iter().any(passed), "{}", job.at);
    }
}

/// The head of a release, and each of its jobs in its parts: what stands before its
/// steps, and each step, with its comments.
#[test]
fn each_part_of_a_release_is_the_one_kept_here() {
    let flow = read("release.yml");
    let row = |(name, sum): (&str, &str)| format!("    ({name:?}, {sum:?}),\n");
    let head: Vec<&str> = flow.whole.iter().map(String::as_str).collect();
    let mut found = vec![("before the jobs".to_owned(), sum(&head))];
    found.extend(flow.jobs.iter().flat_map(Job::sums));
    let found: Vec<String> = found.iter().map(|(n, s)| row((n, s))).collect();
    let kept = KEPT.map(row);
    let new: String = found
        .iter()
        .filter(|r| !kept.contains(r))
        .cloned()
        .collect();
    let old: String = kept
        .iter()
        .filter(|r| !found.contains(r))
        .cloned()
        .collect();
    assert!(
        found == kept,
        "release.yml does not say what KEPT in this file holds. Is the change \
         meant, write these rows there, in the order of the workflow:\n{new}\
         in place of these:\n{old}"
    );
}

/// The sha256 of a step's lines.
fn sum(step: &[&str]) -> String {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = child.stdin.take().unwrap();
    to.write_all(step.join("\n").as_bytes()).unwrap();
    drop(to);
    let said = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    said.split(' ').next().unwrap().to_owned()
}

/// Both jobs look at the tag, and the gate does before it runs anything of the
/// repository.
#[test]
fn a_release_begins_with_the_tag() {
    let flow = read("release.yml");
    let (gate, publish) = (flow.jobs[0].steps(), flow.jobs[1].steps());
    let look = &gate[3];
    assert_eq!(look[0], "      - name: the tag is the workspace version");
    let ends = |l: &&&str| l.ends_with(">&2; exit 1; }");
    assert_eq!(look.iter().filter(ends).count(), 3, "{look:?}");
    assert_eq!(look.len(), 6, "{look:?}");
    assert!(
        publish[3].starts_with(look),
        "publish looks as the gate does"
    );
}

/// No step of a workflow has a name twice, and one that uses an action says what the
/// action is given and nothing else: no environment.
#[test]
fn each_step_has_its_own_name_and_an_action_has_no_environment() {
    for flow in every_workflow() {
        for job in &flow.jobs {
            let steps = job.steps();
            let mut names: Vec<&str> = steps.iter().map(|s| named(s)).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), steps.len(), "{}: a name twice", job.at);
            for step in steps {
                let keys = step.iter().filter_map(|l| {
                    let key = l.strip_prefix("      - ").or(l.strip_prefix("        "));
                    key.filter(|k| !k.starts_with(' '))
                });
                let keys: Vec<&str> = keys.map(|k| k.split(':').next().unwrap()).collect();
                if keys.contains(&"uses") {
                    let known = ["name", "id", "uses", "with"];
                    let all = keys.iter().all(|k| known.contains(k));
                    assert!(all, "{}: {}: {keys:?}", job.at, step[0]);
                }
            }
        }
    }
}

/// The gate of a pull request is the whole of scripts/verify.sh, strict, in every run.
#[test]
fn a_pull_request_runs_the_gate_strict() {
    let verify = &read("verify.yml").jobs[0];
    let steps = verify.steps();
    let gate = [
        "      - name: scripts/verify.sh",
        "        env:",
        r#"          GATE_STRICT: "1""#,
        "          TEHAS_VERIFY_BASE: origin/${{ github.base_ref || github.ref_name }}",
        "        run: scripts/verify.sh",
    ];
    assert_eq!(steps.last().unwrap()[..], gate, "{}", verify.at);
}

/// A folder of a test's own, which goes with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("workflows-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("bin")).unwrap();
        Folder(path)
    }

    /// Puts `script` in the place of the program `name`.
    fn stand_in(&self, name: &str, script: &str) {
        let path = self.0.join("bin").join(name);
        std::fs::write(&path, format!("#!/bin/bash\n{script}")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Runs `script` here as the runner does, with the stand-ins before the programs of
    /// the computer: whether it ended well, and what it said.
    fn runs(&self, script: &str, env: &[(&str, &str)]) -> (bool, String) {
        let path = std::env::var("PATH").unwrap();
        let out = Command::new("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script])
            .current_dir(&self.0)
            .env("PATH", format!("{}:{path}", self.0.join("bin").display()))
            .envs(env.iter().copied())
            .output()
            .unwrap();
        let said = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(said).unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const ONE: &str = "1111111111111111111111111111111111111111";
const TWO: &str = "2222222222222222222222222222222222222222";

/// Every job of a release, whatever its name: first the checkout, then the look where
/// the tag stands, then the comparison with the run's commit, which stops it for another.
#[test]
fn each_job_of_a_release_works_on_the_tagged_commit() {
    let at = Folder::new("commit");
    at.stand_in("git", "[ \"$*\" = 'rev-parse HEAD' ] && echo \"$HERE\"");
    for job in &read("release.yml").jobs {
        let steps = job.steps();
        let whole = [
            "        with:",
            "          persist-credentials: false",
            "          fetch-depth: 0",
        ];
        assert!(named(&steps[0]).starts_with("uses: actions/checkout@"));
        assert_eq!(steps[0][1..], whole, "{}", job.at);
        assert_eq!([named(&steps[1]), named(&steps[2])], [STANDS, COMMIT]);
        assert_eq!(steps[2].len(), 3, "{}: {:?}", job.at, steps[2]);
        let script = script(&steps[2]);
        for (here, well) in [(ONE, true), (TWO, false), ("", false)] {
            let (ended, said) = at.runs(&script, &[("GITHUB_SHA", ONE), ("HERE", here)]);
            assert_eq!(ended, well, "{}: {here}: {said}", job.at);
        }
    }
}

/// The token that the stand-ins look for, and what one that asks GitHub does first: the
/// token comes in on standard input and is no argument.
const TOKEN: &str = "made-up-token";
const ASKS: &str = r#"[[ $* != *made-up-token* ]] || { echo "the token is an argument" >&2; exit 90; }
[ "$(cat)" = 'header = "Authorization: Bearer made-up-token"' ] || { echo "no token" >&2; exit 91; }
"#;

/// Where a tag stands: tag, commit, main, the branch of a minor and its commit, the
/// published finals, and whether it goes on.
type Place<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str, bool);

/// A commit on main has any tag, and one elsewhere none. On its minor's branch it has an
/// alpha's or a beta's, and a patch's once main holds a tag of a higher minor, an alpha's
/// too, and the patch holds the last published final of its own. A commit that holds a
/// tag of a higher minor has none of a lower one.
#[test]
fn a_release_is_of_a_commit_on_main_or_on_its_minors_branch() {
    let at = Folder::new("stands");
    let answers = r#"case "$*" in
  *"/$REPO/collaborators/$ACTOR/permission") [ "$ROLE" != none ] || exit 22; printf '{"permission": "%s"}' "$ROLE" ;;
  *"/$REPO/releases?per_page=100&page=1") [ "$FINALS" != none ] || exit 22; printf '%s' "$FINALS" ;;
  *"/$REPO/releases?per_page=100&page=2") echo '[]' ;;
  *) exit 22 ;;
esac"#;
    at.stand_in("curl", &format!("{ASKS}{answers}"));
    let git = "git init -q . && git config user.name a && git config user.email a@example.com
        new() { git commit -q --allow-empty -m \"$1\"; git update-ref \"refs/at/$1\" HEAD; [ $# = 1 ] || git tag -a -m x \"$2\"; }
        on() { git checkout -q --detach \"refs/at/$1\"; }
        new base; new first v2.3.0; new seed v2.4.0-alpha.0.1; new early v2.4.0-alpha.1; new candidate v2.4.0-rc.1
        new second v2.4.0; new ninth v2.9.0; new tenth v2.10.0
        on first; new patch v2.3.1; new next v2.3.10; on first; new again
        on ninth; new patch-9; on tenth; new patch-10; on base; new other";
    let (made, said) = at.runs(git, &[]);
    assert!(made, "{said}");
    let run = |look: &str, (tag, commit, main, branch, finals, _): Place, who: (&str, &str)| {
        let (line, tip) = branch.split_once(' ').unwrap();
        let put = format!(
            "git for-each-ref --format='delete %(refname)' refs/remotes | git update-ref --stdin
             git update-ref refs/remotes/origin/main refs/at/{main}
             git update-ref refs/remotes/origin/{line} refs/at/{tip}
             git checkout -q --detach refs/at/{commit}"
        );
        let (out, said) = at.runs(&put, &[]);
        assert!(out, "{said}");
        let row = |t: &str| {
            let (t, kind) = t.split_once('=').unwrap_or((t, ""));
            let (draft, pre) = (kind == "draft", t.contains('-') || kind == "prerelease");
            format!(r#"{{"tag_name": "{t}", "draft": {draft}, "prerelease": {pre}}}"#)
        };
        let list = finals.split(' ').map(row).collect::<Vec<_>>().join(", ");
        let list = match finals {
            "none" | "{}" => finals.to_owned(),
            "" => "[]".to_owned(),
            _ => format!("[{list}]"),
        };
        let env = [
            ("TAG", tag),
            ("ACTOR", who.0),
            ("ROLE", who.1),
            ("REPO", "o/r"),
            ("GH_TOKEN", TOKEN),
            ("FINALS", &list),
        ];
        at.runs(look, &env)
    };
    let person = ("person-1", "admin");
    let (own, both) = ("v2.3 next", "v2.3.0 v2.3.1 v2.4.0");
    let places: [Place; 45] = [
        ("v2.3.0", "first", "second", own, "none", true),
        ("v2.4.0-rc.1", "candidate", "tenth", own, "none", true),
        ("v2.4.0-alpha.1", "early", "second", own, "none", true),
        ("v2.3.2-alpha.1", "next", "first", own, "none", true),
        ("v2.3.2-beta.2", "next", "first", own, "none", true),
        ("v2.4.0-alpha.1", "next", "first", own, "none", false),
        ("v2.3.2-alpha.1", "other", "tenth", own, "none", false),
        // A patch, once main holds a tag of a higher minor.
        ("v2.3.1", "patch", "first", own, "v2.3.0", false),
        ("v2.3.1", "patch", "early", own, "v2.3.0", true),
        ("v2.3.1", "patch", "candidate", own, "v2.3.0", true),
        ("v2.3.1-rc.1", "patch", "candidate", own, "v2.3.0", true),
        ("v2.3.1", "patch", "second", own, "v2.3.0 v2.4.0", true),
        (
            "v2.9.1",
            "patch-9",
            "ninth",
            "v2.9 patch-9",
            "v2.9.0",
            false,
        ),
        ("v2.9.1", "patch-9", "tenth", "v2.9 patch-9", "v2.9.0", true),
        (
            "v2.10.1",
            "patch-10",
            "ninth",
            "v2.10 patch-10",
            "v2.10.0",
            false,
        ),
        (
            "v2.10.1",
            "patch-10",
            "tenth",
            "v2.10 patch-10",
            "v2.10.0",
            false,
        ),
        ("v2.3.1", "patch", "second", "v2.4 next", "v2.3.0", false),
        // The first final of a minor stands on main alone.
        ("v2.3.0", "patch", "second", own, "v2.3.0", false),
        ("v2.3.0-rc.1", "patch", "second", own, "v2.3.0", false),
        ("v2.4.1", "patch", "tenth", own, "v2.4.0", false),
        ("v2.4.1", "patch", "tenth", "v2.4 second", "v2.4.0", false),
        // It holds the last published final of its minor.
        ("v2.3.1", "other", "second", "v2.3 other", "v2.3.0", false),
        ("v2.3.2", "next", "second", own, both, true),
        ("v2.3.2", "again", "second", "v2.3 again", both, false),
        ("v2.3.1", "patch", "second", own, both, true),
        ("v2.3.11", "next", "second", own, "v2.3.9 v2.3.10", true),
        ("v2.3.1", "patch", "second", own, "v2.4.0", false),
        ("v2.3.1", "patch", "second", own, "v2.3.0-rc.1", false),
        // What cannot be read stops it.
        ("v2.3.1", "patch", "second", own, "", false),
        ("v2.3.1", "patch", "second", own, "none", false),
        ("v2.3.1", "patch", "second", own, "{}", false),
        ("v2.3.01", "patch", "second", own, "v2.3.0", false),
        // Main is on a later minor from its first tag, one before the first alpha too.
        ("v2.3.1", "patch", "seed", own, "v2.3.0", true),
        ("v2.3.1-rc.1", "patch", "seed", own, "v2.3.0", true),
        // A commit that holds a tag of a higher minor has none of a lower one.
        ("v2.3.0", "seed", "second", own, "none", false),
        ("v2.3.1", "early", "second", own, "v2.3.0", false),
        ("v2.3.1", "early", "first", "v2.3 early", "v2.3.0", false),
        (
            "v2.3.1-alpha.1",
            "early",
            "first",
            "v2.3 early",
            "v2.3.0",
            false,
        ),
        ("v2.9.1", "tenth", "tenth", own, "v2.9.0", false),
        ("v2.10.1", "tenth", "tenth", own, "none", true),
        // A tag of another shape stands nowhere.
        ("v2.10.0-other.1", "tenth", "tenth", own, "none", false),
        ("v2.10", "tenth", "tenth", own, "none", false),
        (
            "v2.3.1",
            "patch",
            "second",
            own,
            "v2.3.0 v2.3.10=draft",
            true,
        ),
        (
            "v2.3.1",
            "patch",
            "second",
            own,
            "v2.3.0 v2.3.10=prerelease",
            true,
        ),
        ("v2.3.1", "patch", "second", own, "v2.3.0=draft", false),
    ];
    let people = [
        ("person-1", "write"),
        ("person-1", "none"),
        ("", "admin"),
        ("made-up[bot]", "admin"),
    ];
    for job in &read("release.yml").jobs {
        let look = script(&job.steps()[1]);
        assert!(look.lines().any(|l| l.trim() == PLAIN), "{}", job.at);
        for ask in ["git merge-base", "git tag", "git show-ref"] {
            assert!(!look.contains(ask), "{}: {ask} by itself", job.at);
        }
        for place in places {
            let (ended, said) = run(&look, place, person);
            assert_eq!(ended, place.5, "{}: {place:?}: {said}", job.at);
        }
        // The person who sees the tag stand there reads why it does not count.
        let (_, said) = run(&look, places[26], person);
        assert!(said.contains("v2.3.0 is not published"), "{said}");
        for who in people {
            let (ended, said) = run(&look, places[0], who);
            assert!(!ended, "{}: {who:?}: {said}", job.at);
        }
        // One who can put it right reads how.
        let (_, said) = run(&look, places[23], person);
        let words = "merge the tag v2.3.1 into v2.3, not main, and tag the next version";
        assert!(said.contains(words), "{said}");
        // A tag that has a missing branch's whole name is not that branch.
        let named = "refs/remotes/origin/v2.3";
        let (made, said) = at.runs(&format!("git tag {named} refs/at/next"), &[]);
        assert!(made, "{said}");
        for (tag, finals) in [("v2.3.2-alpha.1", "none"), ("v2.3.2", both)] {
            let place = (tag, "next", "second", "v9.9 base", finals, false);
            let (ended, said) = run(&look, place, person);
            assert!(!ended, "{}: {tag} without its branch: {said}", job.at);
            let taken = format!("git merge-base --is-ancestor HEAD {named}");
            let (taken, said) = at.runs(&taken, &[]);
            assert!(taken, "git alone takes the tag for the branch: {said}");
        }
        assert!(at.runs(&format!("git tag -d {named}"), &[]).0);
        // Nor is a tag with the whole name of a final's missing tag that final.
        let place = ("v2.3.11", "next", "second", own, "v2.3.0 v2.3.10", true);
        let (ended, said) = run(&look, place, person);
        assert!(ended, "{}: the final's own tag is there: {said}", job.at);
        let gone = "git update-ref refs/kept/last refs/tags/v2.3.10 && git tag -d v2.3.10 &&
             git tag refs/tags/v2.3.10 refs/at/next";
        let (made, said) = at.runs(gone, &[]);
        assert!(made, "{said}");
        let (ended, said) = run(&look, place, person);
        assert!(!ended, "{}: without the final's own tag: {said}", job.at);
        let words = "v2.3.11 does not hold the last published final of v2.3 (v2.3.10)";
        assert!(said.contains(words), "{said}");
        let taken = "git merge-base --is-ancestor 'refs/tags/v2.3.10^{commit}' HEAD";
        let (taken, said) = at.runs(taken, &[]);
        assert!(taken, "git alone takes the one tag for the other: {said}");
        let back =
            "git tag -d refs/tags/v2.3.10 && git update-ref refs/tags/v2.3.10 refs/kept/last";
        let (made, said) = at.runs(back, &[]);
        assert!(made, "{said}");
        // Tags that cannot be read stop it on main too.
        at.stand_in(
            "git",
            "for a; do [ \"$a\" != --merged ] || exit 1; done; PATH=${PATH#*:} exec git \"$@\"",
        );
        let (ended, said) = run(&look, places[0], person);
        assert!(!ended, "{}: tags that cannot be read: {said}", job.at);
        assert!(said.contains("cannot read the tags"), "{said}");
        std::fs::remove_file(at.0.join("bin/git")).unwrap();
        // What an earlier run left in the clone puts no commit on main.
        let place = ("v9.0.0", "other", "second", own, "none", false);
        for (forge, back) in [
            (
                "git replace --graft refs/at/second refs/at/other",
                "git replace -d $(git rev-parse refs/at/second)",
            ),
            (
                "echo $(git rev-parse refs/at/second refs/at/other) >.git/info/grafts",
                "rm .git/info/grafts",
            ),
        ] {
            let seen = "git merge-base --is-ancestor refs/at/other refs/at/second";
            let (forged, said) = at.runs(&format!("{forge}\n{seen}"), &[]);
            assert!(forged, "{forge}: {said}");
            let (ended, said) = run(&look, place, person);
            assert!(!ended, "{}: {forge}: {said}", job.at);
            assert!(at.runs(back, &[]).0, "{back}");
        }
        assert!(at.runs("git tag -l 'v*' | xargs git tag -d", &[]).0);
        let (ended, said) = run(&look, places[11], person);
        assert!(!ended, "{}: a clone without tags: {said}", job.at);
        let tags = "git tag -a -m x v2.3.0 refs/at/first; git tag -a -m x v2.4.0-alpha.0.1 refs/at/seed; git tag -a -m x v2.4.0-rc.1 refs/at/candidate
            git tag -a -m x v2.4.0-alpha.1 refs/at/early; git tag -a -m x v2.4.0 refs/at/second
            git tag -a -m x v2.9.0 refs/at/ninth; git tag -a -m x v2.10.0 refs/at/tenth; git tag -a -m x v2.3.1 refs/at/patch; git tag -a -m x v2.3.10 refs/at/next";
        assert!(at.runs(tags, &[]).0);
    }
}

/// git as the look where the tag stands asks it: by the commits themselves.
const PLAIN: &str = "GIT_GRAFT_FILE=/dev/null git --no-replace-objects -c core.commitGraph=false -c advice.graftFileDeprecated=false \"$@\"";

/// Each call of curl goes where it says: none passes over a certificate, by a proxy or by
/// settings kept in a file, and one that an answer may send on stays at https. In a
/// release the token goes in on standard input, no answer sends it on, and there and in
/// its gate each call begins with `-q`, the one place where it keeps curl from the file
/// of settings in the home folder. A question to GitHub has an end, 60 seconds.
#[test]
fn the_calls_of_a_workflow_go_where_they_say() {
    for flow in every_workflow() {
        for job in &flow.jobs {
            let text = job.lines.join("\n").replace("\\\n", " ");
            for line in text.lines() {
                let small = line.to_lowercase();
                for word in ["prox", "curlrc", "curl_home", "--ins"] {
                    assert!(!small.contains(word), "{}: {line}", job.at);
                }
                if flow.file == "release.yml" && line.contains("$GH_TOKEN") {
                    let sent = r#"printf 'header = "Authorization: Bearer %s"\n' "$GH_TOKEN" | curl -q -sS "#;
                    let one = line.split_whitespace().collect::<Vec<_>>().join(" ");
                    assert!(
                        one.contains(sent) && one.contains(" -K - "),
                        "{}: {line}",
                        job.at
                    );
                    assert_eq!(line.matches("GH_TOKEN").count(), 1, "{}: {line}", job.at);
                }
                let words: Vec<&str> = line.split_whitespace().collect();
                // Behind a `#` stands a comment.
                let said = words.iter().take_while(|w| **w != "#");
                for (at, word) in said.enumerate() {
                    if ["release.yml", "verify.yml", "jigs.yml", "types.yml"].contains(&&*flow.file)
                        && word.rsplit(['(', '"', '`', '=', ';']).next() == Some("curl")
                    {
                        let next = words.get(at + 1);
                        assert_eq!(next, Some(&"-q"), "{}: {line}", job.at);
                    }
                }
                let call = |w: &&str| {
                    ["curl", "github"]
                        .iter()
                        .any(|c| w.trim_start_matches(|c| "$(\"".contains(c)).ends_with(c))
                };
                let Some(from) = words.iter().position(call) else {
                    continue;
                };
                let given = words[from..].iter().skip(1).take_while(|w| **w != "|");
                let given: Vec<&str> = given.copied().collect();
                let has = |letter: char| {
                    let short = |w: &&str| w.starts_with('-') && !w.starts_with("--");
                    given
                        .iter()
                        .filter(|w| short(w))
                        .any(|w| w.contains(letter))
                };
                assert!(!has('k') && !has('x'), "{}: {line}", job.at);
                let asks = ["api.github.com", "uploads.github.com", "$api"];
                if flow.file == "release.yml" && asks.iter().any(|a| line.contains(a)) {
                    let by =
                        words[from].ends_with("github") || line.contains(r#""$GH_TOKEN" | curl "#);
                    assert!(by, "{}: a question without `github`: {line}", job.at);
                    let sends = ["-X", "--data-binary"].iter().any(|w| given.contains(w));
                    let time = given.windows(2).any(|w| w == ["--max-time", "60"]);
                    assert!(
                        sends || time,
                        "{}: a question without a time: {line}",
                        job.at
                    );
                }
                if has('L') || given.iter().any(|w| w.starts_with("--loc")) {
                    let https = given.windows(2).any(|w| w == ["--proto", "'=https'"]);
                    let token = has('K') || words[from].ends_with("github");
                    let release = flow.file == "release.yml";
                    assert!(https && !(release && token), "{}: {line}", job.at);
                }
            }
        }
    }
}

/// GitHub is asked for the tag's commit right before the one request that makes the
/// release, and without an answer that is the run's commit nothing is sent. The request
/// names no commit. A final is the latest release unless a higher one is published, and
/// where the published ones cannot be read nothing is sent.
#[test]
fn a_release_is_published_only_while_its_tag_names_the_commit_of_the_run() {
    let at = Folder::new("publish");
    let answers = r#"case "$*" in
  *"application/vnd.github.sha"*"/$REPO/commits/refs/tags/$TAG") [ "$ANSWER" != none ] || exit 22; printf '%s' "$ANSWER" ;;
  *"/$REPO/releases?per_page=100&page=1") [ "$FINALS" != none ] || exit 22; printf '%s' "$FINALS" ;;
  *"/$REPO/releases?per_page=100&page=2") echo '[]' ;;
  *) printf '%s\n' "$*" >>sent ;;
esac"#;
    at.stand_in("curl", &format!("{ASKS}{answers}"));
    let changes = "# Changelog\n\n## [2.10.0]\n\n- one\n\n## [2.10.0-rc.1]\n\n- one\n";
    std::fs::write(at.0.join("CHANGELOG.md"), changes).unwrap();
    let publish = &read("release.yml").jobs[1];
    let script = script(publish.steps().last().unwrap());
    let sent = |at: &Path| std::fs::read_to_string(at.join("sent")).unwrap_or_default();
    let run = |tag: &str, finals: &str, answer: &str| {
        let _ = std::fs::remove_file(at.0.join("sent"));
        let pre = tag.contains('-');
        let row = |t: &str| {
            let (t, kind) = t.split_once('=').unwrap_or((t, ""));
            let (draft, pre) = (kind == "draft", kind == "prerelease");
            format!(r#"{{"tag_name": "{t}", "draft": {draft}, "prerelease": {pre}}}"#)
        };
        let list = match finals {
            "none" | "{}" => finals.to_owned(),
            "" => "[]".to_owned(),
            _ => format!("[{}]", row(finals)),
        };
        let env = [
            ("TAG", tag),
            ("REPO", "o/r"),
            ("GH_TOKEN", TOKEN),
            ("PRERELEASE", if pre { "true" } else { "false" }),
            ("MAKE_LATEST", if pre { "false" } else { "true" }),
            ("GITHUB_SHA", ONE),
            ("ANSWER", answer),
            ("FINALS", &list),
        ];
        let (ended, said) = at.runs(&script, &env);
        (ended, said, sent(&at.0))
    };
    let (tag, long) = ("v2.10.0", format!("{ONE}1"));
    for answer in [TWO, "none", "", "1111111", &long, "no commit"] {
        let (ended, said, sent) = run(tag, "", answer);
        assert!(!ended && sent.is_empty(), "{answer}: {sent}");
        let named = if answer == TWO { TWO } else { "unknown" };
        let words =
            format!("the commit of {tag} is {named}, the run is of {ONE}; nothing was published");
        assert!(said.contains(&words), "{answer}: {said}");
    }
    for (tag, finals, latest) in [
        (tag, "", "true"),
        (tag, "v2.9.9", "true"),
        (tag, "v2.11.0", "false"),
        (tag, "v2.11.0=draft", "true"),
        (tag, "v2.11.0=prerelease", "true"),
        ("v2.10.0-rc.1", "none", "false"),
    ] {
        let (ended, said, sent) = run(tag, finals, ONE);
        assert!(ended, "{tag}, {finals}: {said}");
        assert_eq!(sent.matches("-X POST").count(), 1, "{sent}");
        let pre = tag.contains('-');
        for has in [
            "- one".to_owned(),
            format!(r#""tag_name": "{tag}""#),
            r#""draft": false"#.to_owned(),
            format!(r#""prerelease": {pre}"#),
            format!(r#""make_latest": "{latest}""#),
        ] {
            assert!(sent.contains(&has), "{tag}, {finals}: {has}: {sent}");
        }
        assert!(!sent.contains("target_commitish"), "{sent}");
    }
    for finals in ["none", "{}"] {
        let (ended, said, sent) = run(tag, finals, ONE);
        assert!(!ended && sent.is_empty(), "{finals}: {sent}");
        assert!(said.contains("nothing was published"), "{said}");
    }
    let lines = script.lines().map(str::trim).collect::<Vec<_>>();
    let look = lines
        .iter()
        .position(|l| *l == "same \"nothing was published\"");
    let send = lines.iter().position(|l| l.contains("-X POST"));
    assert_eq!(
        look.map(|n| n + 1),
        send,
        "the look stands right before the request"
    );
}

#[test]
fn the_job_that_publishes_has_these_steps_and_runs_no_program_of_the_repository() {
    let flow = read("release.yml");
    let publish = flow.jobs.iter().find(|j| j.name == "publish").unwrap();
    let steps = publish.steps();

    let mut left = None;
    for line in &publish.lines {
        let at = line.len() - line.trim_start().len();
        if left.is_some_and(|left| at > left) {
            let name = line.trim_start().split(':').next().unwrap();
            assert!(NAMED.contains(&name), "a name not known here: {line}");
        } else {
            left = line.trim_start().starts_with("env:").then_some(at);
            assert!(
                left.is_none() || line.ends_with("env:"),
                "one a line: {line}"
            );
        }
    }

    let checkout = &steps[0];
    assert!(checkout[0].starts_with("      - uses: actions/checkout@"));
    assert_eq!(
        checkout[2], "          persist-credentials: false",
        "the one checkout, which keeps no token"
    );
    let named: Vec<&str> = steps[1..].iter().map(|s| s[0].trim_start()).collect();
    assert_eq!(
        named,
        [
            &format!("- name: {STANDS}"),
            &format!("- name: {COMMIT}"),
            "- name: the tag is the workspace version",
            "- name: publish the release",
        ]
    );
    for step in &steps[1..] {
        for line in &step[1..] {
            let key = line.strip_prefix("        ").expect("a step's line");
            assert!(
                key.starts_with(' ') || key == "env:" || key == "run: |",
                "a step here has an env and a run: {line}"
            );
            for word in PROGRAMS {
                assert!(!line.contains(word), "a program of the repository: {line}");
            }
        }
    }
    let holds = |step: usize, line: &str| {
        let ends = |l: &&str| l.trim_start().starts_with(line) && l.ends_with("exit 1; }");
        assert!(steps[step].iter().any(ends), "{line}");
    };
    holds(2, r#"[ "$(git rev-parse HEAD)" = "$GITHUB_SHA" ] || {"#);
    holds(3, "[[ $TAG =~ ^v[0-9]+");
    holds(3, r#"[ "v$version" = "$TAG" ] || {"#);
}
