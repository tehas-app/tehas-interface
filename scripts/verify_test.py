#!/usr/bin/env python3
# Copyright 2026 Jani Tarvainen
# SPDX-License-Identifier: Apache-2.0
"""The laws of verify.sh's skips and of test-browser.sh.

Each script runs as a copy in a folder of its own, with programs of the test's
making first on its PATH, so nothing is built and nothing is fetched.
"""
import hashlib
import io
import os
import re
import shutil
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
STUB = "#!/bin/sh\nexit 0\n"


class Scripts(unittest.TestCase):
    def setUp(self) -> None:
        self.root = Path(tempfile.mkdtemp(prefix="gate-"))
        self.addCleanup(shutil.rmtree, self.root)
        (self.root / "scripts").mkdir()
        (self.root / "bin").mkdir()

    def program(self, name: str, text: str, folder: str = "bin") -> None:
        path = self.root / folder / name
        path.write_text(text)
        path.chmod(0o755)

    def run_it(self, script: str, **env: str) -> subprocess.CompletedProcess[str]:
        path = f"{self.root / 'bin'}:{os.environ['PATH']}"
        base = {k: v for k, v in os.environ.items() if k not in ("GATE_STRICT", "TEHAS_VERIFY_BASE")}
        return subprocess.run(
            [self.root / "scripts" / script], capture_output=True, text=True, timeout=60,
            env=base | {"PATH": path, "HOME": str(self.root)} | env)


class Gate(Scripts):
    """A gate whose every step passes, but for what cargo says."""

    PASSED = "all 23 scenarios pass"

    def git(self, *args: str) -> None:
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", *args],
                       cwd=self.root, check=True, capture_output=True)

    def gate(self, cargo: str, oracle: str = PASSED, setting: str | None = "enforced\n",
             **env: str) -> subprocess.CompletedProcess[str]:
        self.tree(cargo, oracle, setting)
        return self.run_it("verify.sh", **env)

    def tree(self, cargo: str = "", oracle: str = PASSED, setting: str | None = "enforced\n") -> None:
        """The gate's tree, committed, with origin/HEAD at that commit: the
        architecture test's base."""
        shutil.copy(HERE / "verify.sh", self.root / "scripts")
        self.program("check-generic.sh", STUB, "scripts")
        for name in ("collect_changelog_test.py", "verify_test.py"):
            (self.root / "scripts" / name).write_text("")
        # The script's own heading, which the gate wants of a run that ends well.
        (self.root / "scripts/architecture.py").write_text("print('## Architecture test')\n")
        (self.root / "sync.toml").write_text("")
        (self.root / "prototype/oracle").mkdir(parents=True)
        (self.root / "prototype/oracle/package.json").write_text("{}")
        if setting is not None:
            (self.root / "prototype/oracle/enforcement").write_text(setting)
        (self.root / "crates/a/assets").mkdir(parents=True)
        (self.root / "crates/a/assets/a.test.js").write_text("")
        self.program("node", STUB)
        self.program("npm", f"#!/bin/sh\n[ \"$1\" = ci ] || echo '{oracle}'\n")
        self.program("cargo", f"#!/bin/sh\n{cargo}\nexit 0\n")
        self.git("init", "-q")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "tree")
        self.git("update-ref", "refs/remotes/origin/HEAD", "HEAD")


class Skips(Gate):
    """The skips of the gate's steps and tests, and the oracle's floor."""

    # As cargo's harness prints it: the test's own line falls into another's.
    TEST = """[ "$1" = test ] && [ "$2" = --workspace ] && {
      printf 'test one ... SKIPPED the page: no browser\\nok\\n' >&2; echo 'test result: ok.'; }"""
    TYPES = """[ "$2" = web ] && echo 'SKIPPED the type check: no tsc'"""

    def test_a_whole_run_passes_strict(self) -> None:
        got = self.gate("", GATE_STRICT="1")
        self.assertEqual((got.returncode, "SKIPPED" in got.stdout), (0, False), got.stdout)

    def test_a_skipped_test_is_named_and_passes(self) -> None:
        for cargo, said in ((self.TEST, "SKIPPED the page: no browser"),
                            (self.TYPES, "SKIPPED the type check: no tsc")):
            for strict in ({}, {"GATE_STRICT": "0"}):
                with self.subTest(said=said, strict=strict):
                    self.setUp()
                    got = self.gate(cargo, **strict)
                    self.assertEqual(got.returncode, 0, got.stdout)
                    self.assertIn(said, got.stdout)
                    self.assertNotIn("FAIL", got.stdout)

    def test_a_skipped_test_fails_strict_and_is_named(self) -> None:
        for cargo, step, said in (
                (self.TEST, "tests (cargo test)", "SKIPPED the page: no browser"),
                (self.TYPES, "the generated assets (cargo xtask web check)",
                 "SKIPPED the type check: no tsc")):
            with self.subTest(said=said):
                self.setUp()
                got = self.gate(cargo, GATE_STRICT="1")
                self.assertEqual(got.returncode, 1, got.stdout)
                self.assertIn(f"FAIL  {step}\n", got.stdout)
                self.assertIn(said, got.stdout)
                self.assertEqual(got.stdout.count("FAIL"), 1, got.stdout)

    def test_every_skip_is_named_however_many(self) -> None:
        many = """[ "$1$2" = test--workspace ] && seq -f "SKIPPED page %g: x" 100 199"""
        got = self.gate(many, GATE_STRICT="1")
        self.assertEqual(got.returncode, 1)
        self.assertEqual(len(re.findall(r"SKIPPED page \d+", got.stdout)), 100)

    def test_a_test_that_fails_says_why_strict(self) -> None:
        broken = """[ "$1" = test ] && { echo 'SKIPPED a: x'; echo 'it broke'; exit 101; }"""
        got = self.gate(broken, GATE_STRICT="1")
        self.assertEqual(got.returncode, 1)
        self.assertIn("it broke", got.stdout)

    def test_the_oracle_wants_as_many_scenarios_as_its_floor(self) -> None:
        step = "FAIL  the prototype oracle (prototype/oracle)\n"
        rest = " designed in the prototype only, not run on the built pages"
        for said, ran, code in ((self.PASSED, "23 scenarios ran on both, 0 designed", 0),
                                ("ok   one\n\nall 25 scenarios pass; 2" + rest, "23 scenarios ran on both, 2 designed", 0),
                                ("all 23 scenarios pass; 1" + rest, "22 scenarios ran on both, 1 designed", 1),
                                ("all 22 scenarios pass", "fewer than 23 scenarios ran on both (enforced)", 1),
                                ("all 0 scenarios pass", "0 scenarios ran on both", 1),
                                ("ok   one", "did not say how many scenarios passed (enforced)", 1),
                                ("", "did not say how many scenarios passed (enforced)", 1)):
            with self.subTest(said=said):
                self.setUp()
                got = self.gate("", oracle=said)
                self.assertEqual((got.returncode, step in got.stdout), (code, code == 1), got.stdout)
                self.assertIn(ran, got.stdout)
                self.assertEqual(got.stdout.count("FAIL"), code, got.stdout)

    def test_the_oracle_fails_the_gate_where_it_is_enforced(self) -> None:
        few = "all 1 scenarios pass"
        for setting, code in (("enforced\n", 1), ("disabled\n", 0), (None, 0), ("enforce\n", 1)):
            with self.subTest(setting=setting):
                self.setUp()
                got = self.gate("", oracle=few, setting=setting)
                self.assertEqual(got.returncode, code, got.stdout)
                self.assertIn("neither enforced nor disabled" if setting == "enforce\n" else "fewer than 23", got.stdout)


class Architecture(Gate):
    """The real architecture test over a standard of one check, R1's /api/ at 0,
    at v2, which fetches nothing."""

    STEP = "architecture (scripts/architecture.py --base)"

    def standard(self, version: str = "v2") -> None:
        self.tree()
        shutil.copy(HERE / "architecture.py", self.root / "scripts")
        (self.root / "tehas.toml").write_text(
            f'[standard]\nurl = "https://github.com/tehas-app/tehas-standard"\nversion = "{version}"\n')
        (self.root / "architecture.toml").write_text(
            'version = 1\n[[check]]\nid = "routes"\nrule = "R1"\nwhat = "no route"\n'
            "pattern = '/api/'\nfiles = [\"src/**\"]\nmax = 0\n")
        (self.root / "src").mkdir()
        (self.root / "src/a.rs").write_text("fn a() {}\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "standard")
        self.git("update-ref", "refs/remotes/origin/HEAD", "HEAD")

    def check(self, code: int, said: str, **env: str) -> None:
        got = self.run_it("verify.sh", **env)
        self.assertEqual(got.returncode, code, got.stdout)
        self.assertIn(f"{'FAIL' if code else 'ok  '}  {self.STEP}\n", got.stdout)
        self.assertIn(said, got.stdout)
        self.assertEqual(got.stdout.count("FAIL"), code, got.stdout)

    def test_a_clean_change_passes(self) -> None:
        self.standard()
        (self.root / "src/b.rs").write_text("fn b() {}\n")
        self.check(0, f"ok    {self.STEP}")

    def test_a_planted_breach_fails_untracked_yet(self) -> None:
        self.standard()
        (self.root / "src/b.rs").write_text('call("/api/x");\n')
        self.check(1, "routes (R1): 1 places, 0 allowed")

    def test_a_base_that_is_not_here_fails_never_passes(self) -> None:
        self.standard()
        self.check(1, "no merge base of HEAD with origin/gone here", TEHAS_VERIFY_BASE="origin/gone")
        self.git("update-ref", "-d", "refs/remotes/origin/HEAD")
        self.check(1, "no merge base of HEAD with origin/HEAD here")

    def test_a_standard_neither_fetched_nor_cached_fails(self) -> None:
        self.standard("std5")
        self.check(1, "cannot read the line's head", XDG_CACHE_HOME=str(self.root / "cache"),
                   TEHAS_STANDARD_FROM=str(self.root / "none"))

    def follow(self, source: Path) -> None:
        """A standard of one line, std5, at `source`, which the tree follows."""
        subprocess.run(["git", "init", "-q", source], check=True, capture_output=True)
        for args in (("commit", "-q", "--allow-empty", "-m", "std5"),
                     ("tag", "-a", "std5", "-m", "tehas-standard std5 head at 2026-12-27")):
            subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", *args],
                           cwd=source, check=True, capture_output=True)
        self.standard("std5")
        # What std5 requires of a tree of these languages, each at 0.
        with (self.root / "architecture.toml").open("a") as toml:
            for cid, rule in (("kit-solid-import", "R11"), ("kit-copy", "R11"), ("kit-own-fetch", "R11"),
                              ("kit-raw-html", "R11"), ("vendor-unlisted", "R11"), ("ts-strict", "R12"),
                              ("ts-escape", "R12"), ("rs-escape", "R12"), ("py-escape", "R12"),
                              ("sh-escape", "R12"), ("model-pure", "R13"), ("kit-dom-outside-render", "R11"),
                              ("model-imports", "R13"), ("model-property-test", "R13")):
                toml.write(f'[[check]]\nid = "{cid}"\nrule = "{rule}"\nwhat = "x"\n'
                           f"pattern = 'never-here'\nfiles = [\"src/**\"]\nmax = 0\n")
        (self.root / "AGENTS.md").write_text("This repository follows tehas-standard std5 (`tehas.toml`).\n")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "std5")
        self.git("update-ref", "refs/remotes/origin/HEAD", "HEAD")

    def test_a_standard_that_never_answers_fails_in_time(self) -> None:
        # ssh that connects and never says a word: the fetch waits for good.
        self.standard("std5")
        self.check(1, "no answer in 2 s", XDG_CACHE_HOME=str(self.root / "cache"),
                   TEHAS_STANDARD_FROM="ssh://standard.invalid/std", GIT_SSH_COMMAND="sleep 50;:",
                   TEHAS_ARCHITECTURE_TIMEOUT="2")

    def test_a_standard_read_from_the_cache_passes_and_says_so(self) -> None:
        source = self.root / "std"
        self.follow(source)
        cache = {"XDG_CACHE_HOME": str(self.root / "cache"), "TEHAS_STANDARD_FROM": str(source)}
        got = self.run_it("verify.sh", **cache)
        self.assertEqual(got.returncode, 0, got.stdout)
        self.assertNotIn("could not be reached", got.stdout)
        shutil.rmtree(source)
        self.check(0, f"ok    {self.STEP}\n      note: Warning: {source} could not be reached; "
                      "the checks ran at the last resolution of std5", **cache)

    def test_a_tree_that_names_no_enforced_standard_is_a_skip_and_fails_strict(self) -> None:
        skipped = f"skip  {self.STEP} — the tree names no standard the script enforces, so none of its checks ran: "
        failed = f"FAIL  {self.STEP} — a step is missing where no skip is allowed: "
        for case, said in (("none", "Skipped: this repository's standard is not set (no tehas.toml)"),
                           ("v1", "Skipped: this repository's standard is v1"),
                           ("gone", "Skipped: this repository's standard is not set (no tehas.toml)")):
            with self.subTest(case=case):
                self.setUp()
                self.standard("v1" if case == "v1" else "v2")
                if case != "v1":
                    (self.root / "tehas.toml").unlink()
                    self.git("add", "-A")
                    self.git("commit", "-q", "-m", "no standard")
                if case == "none":
                    self.git("update-ref", "refs/remotes/origin/HEAD", "HEAD")
                (self.root / "src/b.rs").write_text('call("/api/x");\n')
                # The release gate names the tagged commit itself as the base.
                base = {"TEHAS_VERIFY_BASE": "HEAD"} if case == "gone" else {}
                got = self.run_it("verify.sh", **base)
                self.assertEqual(got.returncode, 0, got.stdout)
                self.assertIn(skipped + said + "\n", got.stdout)
                self.assertNotIn("FAIL", got.stdout)
                got = self.run_it("verify.sh", GATE_STRICT="1", **base)
                self.assertNotEqual(got.returncode, 0, got.stdout)
                self.assertIn(failed + skipped.removeprefix(f"skip  {self.STEP} — ") + said + "\n", got.stdout)
                self.assertEqual(got.stdout.count("FAIL"), 1, got.stdout)

    def test_the_base_is_the_merge_base_with_the_named_branch_not_head(self) -> None:
        # The change takes the standard away and breaks R1: only a base that
        # still names v2 sees it. HEAD as the base names none and checks nothing.
        self.standard()
        self.git("update-ref", "refs/remotes/origin/v2", "HEAD")
        (self.root / "tehas.toml").unlink()
        (self.root / "src/b.rs").write_text('call("/api/x");\n')
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "no standard")
        self.check(1, "the standard goes down from v2 at ")
        self.git("update-ref", "refs/remotes/origin/HEAD", "HEAD")
        self.check(1, "the standard goes down from v2 at ", TEHAS_VERIFY_BASE="origin/v2")

    LIMIT = "TEHAS_ARCHITECTURE_TIMEOUT is not a whole number of seconds from 1 to 99999: "

    def limits(self, *limits: str, **env: str) -> None:
        """Each limit fails the step before the script runs."""
        for limit in limits:
            with self.subTest(limit=limit):
                self.check(1, f"{self.LIMIT}'{limit}'\n", TEHAS_ARCHITECTURE_TIMEOUT=limit, **env)

    def test_the_time_limit_is_a_whole_number_of_seconds_above_0(self) -> None:
        # timeout takes 0 and infinity as no limit at all, and --help or
        # --version as its own word, which ends well without a look.
        self.standard()
        self.limits("0", "00", "012", "x", "1.5", "-3", "2s", "--help", "--version", "infinity", "1 x", "")
        self.check(0, f"ok    {self.STEP}", TEHAS_ARCHITECTURE_TIMEOUT="30")

    def test_the_time_limit_is_at_most_99999_seconds(self) -> None:
        # A huge number would be no limit in all but name.
        self.standard()
        self.limits("100000", "999999", "99999999999999999999")
        self.check(0, f"ok    {self.STEP}", TEHAS_ARCHITECTURE_TIMEOUT="99999")

    def test_the_time_limit_takes_only_ascii_digits(self) -> None:
        # In such a locale bash's [0-9] takes these digits too, and timeout
        # cannot read them.
        self.standard()
        self.limits("\uff11\uff12", "\u0661\u0662", "\u06f1\u06f2", "1\u00b2", LC_ALL="en_US.UTF-8")

    def test_a_tree_without_the_script_fails(self) -> None:
        self.standard()
        (self.root / "scripts/architecture.py").unlink()
        self.check(1, "can't open file")

    def test_a_script_that_does_not_print_its_heading_fails(self) -> None:
        # An emptied script, or one that answers something else and ends well,
        # ran no test of the standard.
        for text in ("", "print('usage: architecture.py [-h]')\n",
                     "print('architecture: std5 resolved to std5.0')\n"):
            with self.subTest(text=text):
                self.setUp()
                self.standard()
                (self.root / "scripts/architecture.py").write_text(text)
                self.check(1, "the script did not print its heading (## Architecture test)")

    def test_the_heading_must_be_a_whole_line(self) -> None:
        # Part of the heading, or the heading inside another line, is no
        # proof that the script's report began.
        for line in ("Architecture", "## Architecture", "## Architecture test, almost",
                     "x ## Architecture test", "## Architecture test ", "## architecture test"):
            with self.subTest(line=line):
                self.setUp()
                self.standard()
                (self.root / "scripts/architecture.py").write_text(f"print({line!r})\n")
                self.check(1, "the script did not print its heading (## Architecture test)")


class Browser(Scripts):
    """The script with the sum of a small archive in place of the browser's."""

    TEXT = (HERE / "test-browser.sh").read_text()
    FOUND = re.search(r"^version=(\S+)$", TEXT, re.M)
    assert FOUND
    VERSION = FOUND[1]

    def fetch(self, says: str | None = None, other: bytes = b"") -> subprocess.CompletedProcess[str]:
        says = says or f"Google Chrome for Testing {self.VERSION} "
        packed = io.BytesIO()
        with zipfile.ZipFile(packed, "w") as archive:
            for name, mode in (("chrome", 0o755), ("chrome_crashpad_handler", 0o755), ("ABOUT", 0o644)):
                entry = zipfile.ZipInfo(f"chrome-linux64/{name}")
                entry.external_attr = (0o100000 | mode) << 16
                archive.writestr(entry, f"#!/bin/sh\necho '{says}'\n")
        text, changed = re.subn(r"(?m)^sha256=[0-9a-f]{64}$",
                                "sha256=" + hashlib.sha256(packed.getvalue()).hexdigest(), self.TEXT)
        self.assertEqual(changed, 1, "one sha256, in full")
        self.program("test-browser.sh", text, "scripts")
        (self.root / "sent").write_bytes(packed.getvalue() + other)
        self.program("curl", f"""#!/bin/sh
for last; do :; done
echo "$last" >> '{self.root}/asked'
while [ "$1" != -o ]; do shift; done
cp '{self.root}/sent' "$2"
""")
        return self.run_it("test-browser.sh")

    def kept(self) -> list[str]:
        return sorted(p.name for p in (self.root / ".cache/tehas-interface-chrome").iterdir())

    def test_it_fetches_a_whole_browser_once_and_prints_its_path(self) -> None:
        for _ in range(2):
            got = self.fetch()
            self.assertEqual(got.returncode, 0, got.stderr)
            path = Path(got.stdout.removesuffix("\n"))
            # The tests tell a whole browser from the headless shell by its path.
            self.assertEqual(path.parts[-3:], (self.VERSION, "chrome-linux64", "chrome"))
            self.assertNotIn("headless", str(path.relative_to(self.root)))
            for name, runs in (("chrome", True), ("chrome_crashpad_handler", True), ("ABOUT", False)):
                self.assertEqual(os.access(path.with_name(name), os.X_OK), runs, name)
        self.assertEqual((self.root / "asked").read_text().splitlines(), [
            "https://storage.googleapis.com/chrome-for-testing-public/"
            f"{self.VERSION}/linux64/chrome-linux64.zip"])
        self.assertEqual(self.kept(), [self.VERSION])

    def test_another_archive_is_refused_and_not_kept(self) -> None:
        got = self.fetch(other=b"x")
        self.assertNotEqual(got.returncode, 0)
        self.assertEqual((got.stdout, self.kept()), ("", []))

    def test_a_browser_of_another_version_is_refused_and_not_kept(self) -> None:
        got = self.fetch(says="Google Chrome for Testing 1.2.3.4")
        self.assertNotEqual(got.returncode, 0)
        self.assertEqual((got.stdout, self.kept()), ("", []))


if __name__ == "__main__":
    unittest.main()
