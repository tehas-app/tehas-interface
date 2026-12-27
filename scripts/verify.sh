#!/usr/bin/env bash
# The gate of this repository: what must pass before a change is proposed
# (docs/plans/2026-12-13-implementation.md section 4.5).
#
#   scripts/verify.sh    the name lint (scripts/check-generic.sh), the
#                        format (rustfmt), the lints (clippy, every
#                        warning an error), every test of the workspace,
#                        the node tests of the assets and their tests,
#                        the generated assets (cargo xtask web check),
#                        the vendored tehas files (cargo xtask tehas
#                        check), the sync against the recorded industry
#                        tag (cargo xtask sync check), the architecture
#                        test (scripts/architecture.py) and the prototype
#                        oracle (prototype/oracle).
#
# A step whose file does not exist yet is skipped with a line that names
# the ticket that brings it: the crates join with A2 to A7 and A9, the
# architecture test with A8, the oracle with A7. An xtask step whose
# target folder is not in the repository yet prints a line with
# XTASK-SKIP (A3's protocol: web and types wait for crates/pages/assets,
# which A5 brings), and this script counts that line as a skip as well.
# A test that cannot run for want of a browser or another tool passes with a
# line that starts with SKIPPED, and this script prints that line.
# With GATE_STRICT=1 either skip is a failure: both workflows set it, so
# nothing is merged or tagged on a step or a test that did not run. The browser
# is the one INDUSTRY_TEST_BROWSER names; scripts/test-browser.sh fetches it.
#
# Needs cargo with rustfmt and clippy, and node once the assets' tests are
# here (A6): the workflow puts a pinned node on the PATH, and a test that
# cannot run its node fails rather than skips. Cargo fetches the crates
# the first time it builds. Prints one line per step.
#
# The property tests run at their small numbers with the node tests, and at
# the larger number each names in a step of their own, as in industry's gate.
#
# Exit: 0 everything passed or was a declared skip, 1 a step failed.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root" || exit 1
failed=0
strict=${GATE_STRICT:-0}

no_skip="did not run, and GATE_STRICT=1 allows no skip:"

# Runs a command. Where no skip is allowed it fails when a test of it says that it
# did not run, and prints those tests alone: every other one passed.
whole() { # command...
  local out rc=0 skips
  out=$("$@" 2>&1) || rc=$?
  skips=$(printf '%s\n' "$out" | grep -ao 'SKIPPED .*' | sort -u)
  if [ "$strict" = 1 ] && [ "$rc" = 0 ] && [ -n "$skips" ]; then
    printf '%s\n%s\n' "$no_skip" "$skips"
    return 1
  fi
  printf '%s\n' "$out"
  return "$rc"
}

# What a step that failed says: its last lines, or each test that did not run.
ending() { # output
  if [[ $1 == "$no_skip"* ]]; then printf '%s\n' "$1"; else printf '%s\n' "$1" | tail -n 40; fi
}

step() { # name command...
  local name=$1 out
  shift
  set -- whole "$@"
  if out=$("$@" 2>&1); then
    echo "ok    $name"
    # What a test says that it did not run, for want of a browser or another tool,
    # and how many of the prototype's scenarios ran.
    printf '%s\n' "$out" | grep -oE 'SKIPPED .*|^oracle: .*' | sed 's/^/      /'
  else
    echo "FAIL  $name"
    ending "$out" | sed 's/^/      /'
    failed=1
  fi
}

# The name lint says when it has no private list and read the addresses alone.
# That is a note beside its ok and no skip: the list is never in the
# repository, so a checkout without it is a whole one.
names_step() { # name command...
  local name=$1 out note
  shift
  if out=$("$@" 2>&1); then
    note=$(printf '%s\n' "$out" | grep "names not checked" | head -n 1)
    echo "ok    $name${note:+ (note: $note)}"
  else
    echo "FAIL  $name"
    printf '%s\n' "$out" | tail -n 40 | sed 's/^/      /'
    failed=1
  fi
}

skip() { # name reason
  if [ "$strict" = 1 ]; then
    echo "FAIL  $1 — a step is missing where no skip is allowed: $2"
    failed=1
  else
    echo "skip  $1 — $2"
  fi
}

xtask_step() { # name command...
  local name=$1 out rc
  shift
  out=$(whole "$@" 2>&1) && rc=0 || rc=1
  if [ "$rc" -ne 0 ]; then
    echo "FAIL  $name"
    ending "$out" | sed 's/^/      /'
    failed=1
  elif printf '%s' "$out" | grep -q "XTASK-SKIP"; then
    skip "$name" "$(printf '%s\n' "$out" | grep "XTASK-SKIP" | head -n 1)"
  else
    echo "ok    $name"
    printf '%s\n' "$out" | grep -o 'SKIPPED .*' | sed 's/^/      /'
  fi
}

# The prototype's scenarios, on the prototype and on the program's pages. The
# runner ends well with no scenario at all, and counts one that is `designed`
# in the prototype only with those that pass. So its last line is read: as many
# as ORACLE_FLOOR have to have run on both. prototype/oracle/enforcement says
# whether a red run fails the gate (std5 R15); without the file it does not.
ORACLE_FLOOR=23
oracle() {
  local out setting=disabled all designed why
  if [ -e prototype/oracle/enforcement ]; then setting=$(cat prototype/oracle/enforcement); fi
  case $setting in
    enforced | disabled) ;;
    *)
      echo "prototype/oracle/enforcement says neither enforced nor disabled: $setting"
      return 1
      ;;
  esac
  (cd prototype/oracle && npm ci --silent) || return 1
  if ! out=$(cd prototype/oracle && npm run --silent test:both 2>&1); then
    why="the scenarios are red"
  elif ! [[ $out =~ (^|$'\n')all\ ([0-9]+)\ scenarios\ pass(\;\ ([0-9]+)\ designed[^$'\n']*)?($'\n'|$) ]]; then
    why="the oracle did not say how many scenarios passed"
  else
    all=${BASH_REMATCH[2]} designed=${BASH_REMATCH[4]:-0}
    out+=$'\n'"oracle: $((all - designed)) scenarios ran on both, $designed designed in the prototype only"
    [ $((all - designed)) -ge "$ORACLE_FLOOR" ] || why="fewer than $ORACLE_FLOOR scenarios ran on both"
  fi
  printf '%s\n' "$out"
  [ -n "${why:-}" ] || return 0
  echo "oracle: $why ($setting)"
  [ "$setting" = disabled ]
}

names_step "names and addresses (scripts/check-generic.sh)" scripts/check-generic.sh
step "format (cargo fmt --check)" cargo fmt --all --check
step "lints (cargo clippy -D warnings)" \
  cargo clippy --workspace --all-targets --locked -- -D warnings
step "tests (cargo test)" cargo test --workspace --all-targets --locked
# Each property of the page models' tests at the larger number it names. The
# runner takes only this word for the setting and refuses any other.
step "the changelog's collector (scripts/collect_changelog_test.py)" \
  python3 -I scripts/collect_changelog_test.py
step "this gate's skips and its browser (scripts/verify_test.py)" \
  python3 -I scripts/verify_test.py
step "the property tests at their larger numbers (node)" \
  env INDUSTRY_PROPERTY_RUNS=release \
  cargo test -q -p tehas-interface-pages --test it --locked \
  islands::the_property_files_run_at_their_larger_numbers

# The node tests of the assets and their tests (A6 moves them in; A10's
# wizard tests join with its ticket).
node_tests=()
for f in crates/*/assets/*.test.js crates/*/tests/*.test.mjs; do
  [ -e "$f" ] && node_tests+=("$f")
done
if [ "${#node_tests[@]}" -gt 0 ]; then
  step "node tests (${#node_tests[@]} files)" node --test "${node_tests[@]}"
else
  skip "node tests" "no test files yet; A6 brings them"
fi

xtask_step "the generated assets (cargo xtask web check)" cargo xtask web check
xtask_step "the vendored tehas files (cargo xtask tehas check)" cargo xtask tehas check
# The sync against the industry tag recorded in sync.toml (A9): the tag
# is read there, the checkout is the sibling clone, or INDUSTRY_CHECKOUT
# where CI keeps one.
if [ -f sync.toml ]; then
  xtask_step "the sync (cargo xtask sync check)" \
    cargo xtask sync check "${INDUSTRY_CHECKOUT:-../tehas-industry}"
else
  skip "the sync" "sync.toml is not here yet; A9 brings it"
fi
if [ -f scripts/architecture.py ]; then
  step "architecture (scripts/architecture.py)" python3 -I scripts/architecture.py
else
  skip "architecture" "scripts/architecture.py is not here yet; A8 brings it"
fi
if [ -f prototype/oracle/package.json ]; then
  step "the prototype oracle (prototype/oracle)" oracle
else
  skip "the prototype oracle" "prototype/ is not here yet; A7 brings it"
fi

exit "$failed"
