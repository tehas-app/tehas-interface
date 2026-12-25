//! The form of the workflows: what starts them, which job may write and on
//! what machine it runs, and that a release is published by one job of known
//! steps after the gate. Read as text, by the spaces before a line, as the
//! files here are written; a file written another way fails, and says so.
//!
//! A change of a workflow changes this file with it: a new event in EVENTS, a
//! new key in HEAD or OWN, a name that `publish` sets in NAMED, and any
//! line of a job of the release, a comment too, in KEPT. A row of KEPT that
//! differs is told whole.

use std::io::Write;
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

/// The sum of each part of each job of a release, its comments too.
const KEPT: [(&str, &str); 16] = [
    (
        "gate: before its steps",
        "c0cdff6660abe319e967ae0227009737d01c6b4cd7dfd98ce7fb49ceee1bf36f",
    ),
    (
        "gate: uses: actions/checkout",
        "980576152c6a374a458e9ada2c80fa6cdfc438981c1d0380dbc13ff135cdc62e",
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
        "bb532ae234206640ee7534012fde71587f367cbc8181b4cb5da82fe919f0e024",
    ),
    (
        "gate: the browser the page tests run in",
        "9fea59bcd41ac98cec507a2df4fff32a34333c810a45035ce5126d2d651ed999",
    ),
    (
        "gate: the type checker the pages' scripts pass",
        "9092352f913c831e43feb96952482be65caa86c60ef71acefb059453169758e4",
    ),
    (
        "gate: the gate, strict",
        "c4e487afb08bb11a6c059fdb0967ea75a94336a746b3aa17322d4f51e6f98282",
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
        "980576152c6a374a458e9ada2c80fa6cdfc438981c1d0380dbc13ff135cdc62e",
    ),
    (
        "publish: the commit is the one the gate ran on",
        "d70c96352c8226de576fb3801cd2060e701dccb7dedc5a8faf9df5d28fecd80c",
    ),
    (
        "publish: the tag is the workspace version",
        "70a38627e860cb8299f658f1010a8b5f20b7e8015ac0a8fccb1577cefa5fe1f6",
    ),
    (
        "publish: publish the release",
        "56706e610c7aea878e7f9b22b2c65051610168c8ac90db7b579fedb250f13264",
    ),
];

/// The names that the job that publishes and its steps set in their environment.
const NAMED: [&str; 3] = ["TAG", "GH_TOKEN", "REPO"];

/// Words by which a step would run a program of the repository.
const PROGRAMS: [&str; 10] = [
    "scripts/", "./", "cargo", "python", "node", "npm", "bash", "source ", "eval", "chmod",
];

struct Workflow {
    file: String,
    /// Its lines before the jobs. Here and in a job the comments are left out
    /// and the spaces before a line are kept.
    head: Vec<String>,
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

fn rights(line: &str) -> bool {
    let bare: String = line
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\''))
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
    for line in lines {
        if line.len() - line.trim_start().len() <= left {
            let key = line.split(':').next().unwrap().trim_start();
            assert!(known.contains(&key), "{at}: a key not known here: {line}");
        }
    }
}

fn read(file: &str) -> Workflow {
    let path = workspace_root().join(".github/workflows").join(file);
    let text = std::fs::read_to_string(path).unwrap();
    let says = |l: &str| !l.trim().is_empty() && !l.trim_start().starts_with('#');
    let mut lines = text.lines().map(str::to_owned);
    let head = lines.by_ref().take_while(|l| l != "jobs:");
    let head: Vec<String> = head.filter(|l| says(l)).collect();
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
                assert_eq!(job.says("runs-on"), Some(HOSTED), "{}", job.at);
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

/// Each job of a release, in its parts: what stands before its steps, and each
/// step, with its comments.
#[test]
fn each_part_of_a_release_is_the_one_kept_here() {
    let flow = read("release.yml");
    let row = |(name, sum): (&str, &str)| format!("    ({name:?}, {sum:?}),\n");
    let found: Vec<(String, String)> = flow.jobs.iter().flat_map(Job::sums).collect();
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

/// Both jobs look at the tag, and the gate does before anything else.
#[test]
fn a_release_begins_with_the_tag() {
    let flow = read("release.yml");
    let (gate, publish) = (flow.jobs[0].steps(), flow.jobs[1].steps());
    let look = &gate[1];
    assert_eq!(look[0], "      - name: the tag is the workspace version");
    let ends = |l: &&&str| l.ends_with(">&2; exit 1; }");
    assert_eq!(look.iter().filter(ends).count(), 3, "{look:?}");
    assert_eq!(look.len(), 6, "{look:?}");
    assert!(
        publish[2].starts_with(look),
        "publish looks as the gate does"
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
        checkout[1..],
        ["        with:", "          persist-credentials: false"],
        "the one checkout, which keeps no token"
    );
    let named: Vec<&str> = steps[1..].iter().map(|s| s[0].trim_start()).collect();
    assert_eq!(
        named,
        [
            "- name: the commit is the one the gate ran on",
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
    holds(1, r#"[ "$(git rev-parse HEAD)" = "$GITHUB_SHA" ] || {"#);
    holds(2, "[[ $TAG =~ ^v[0-9]+");
    holds(2, r#"[ "v$version" = "$TAG" ] || {"#);
}
