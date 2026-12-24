//! The form of the workflows: what starts them, which job may write and on
//! what machine it runs, and that a release is published by one job of known
//! steps after the gate. Read as text, by the spaces before a line, as the
//! files here are written; a file written another way fails, and says so.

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
        self.says("environment").is_some() || self.lines.iter().any(|l| rights(l))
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
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(str::to_owned);
    let head: Vec<String> = lines.by_ref().take_while(|l| l != "jobs:").collect();
    only_keys(file, &head, 0, &HEAD);
    let mut jobs: Vec<Job> = Vec::new();
    for line in lines {
        if line.len() - line.trim_start().len() <= 2 {
            let name = line.strip_prefix("  ").and_then(|l| l.strip_suffix(':'));
            let name = name.unwrap_or_else(|| panic!("{file}: no job's name: {line}"));
            jobs.push(Job {
                at: format!("{file}, {name}"),
                name: name.to_owned(),
                lines: Vec::new(),
            });
        } else {
            let job = jobs.last_mut();
            let job = job.unwrap_or_else(|| panic!("{file}: a line before a job: {line}"));
            job.lines.push(line);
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
    }
}

#[test]
fn the_job_that_publishes_has_these_steps_and_runs_no_program_of_the_repository() {
    let flow = read("release.yml");
    let publish = flow.jobs.iter().find(|j| j.name == "publish").unwrap();
    let steps = publish.steps();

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
