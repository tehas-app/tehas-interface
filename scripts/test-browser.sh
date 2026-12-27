#!/usr/bin/env bash
# The browser the pages' tests run in: fetches it once and prints its path.
#
#   INDUSTRY_TEST_BROWSER=$(scripts/test-browser.sh) scripts/verify.sh
#
# It is a whole Chrome for Testing for Linux on x86-64, from Google's public
# store, at one version and one sha256. A whole one and no headless shell, which
# holds no page for Back and restores no tab: what a browser does by itself can
# only be tested in one that does it. Both workflows take it from here, so a
# release is tested in the browser its pull requests were.
#
# A new version: one from Chrome for Testing's known-good list, and the sha256 of
# its chrome-linux64.zip.
#
# Kept between runs, by its version. Needs curl, sha256sum and python3, and the
# system libraries that the archive's deb.deps lists. Says what it does on the
# standard error; on the standard output there is the path alone.
#
# Exit: 0 the browser is there and starts, anything else it is not.
set -euo pipefail

version=157.0.8103.50
sha256=d17167bc092eb495a3b768c7467f27e35f625aa03834233a1663af67dcb668c9

root=$HOME/.cache/tehas-interface-chrome
dir=$root/$version
bin=$dir/chrome-linux64/chrome

runs() { # browser
  [[ "$("$1" --version 2>/dev/null)" == *" $version"* ]]
}

if ! runs "$bin"; then
  # Unpacked in a folder of its own, run, and only then moved into place, so a
  # run that is cut off leaves no half a browser and two at once do no harm.
  mkdir -p "$root"
  find "$root" -maxdepth 1 -name '.new.*' -mmin +120 -exec rm -rf {} +
  new=$(mktemp -d "$root/.new.XXXXXX")
  trap 'rm -rf -- "$new"' EXIT
  curl -fsSL --proto '=https' --tlsv1.2 --retry 3 --retry-all-errors \
    -o "$new/chrome.zip" \
    "https://storage.googleapis.com/chrome-for-testing-public/$version/linux64/chrome-linux64.zip"
  echo "$sha256  $new/chrome.zip" | sha256sum -c - >&2
  # Python's own unpacking leaves out which files may be run.
  python3 -I - "$new/chrome.zip" "$new" <<'PY'
import os, sys, zipfile

with zipfile.ZipFile(sys.argv[1]) as archive:
    for entry in archive.infolist():
        path = archive.extract(entry, sys.argv[2])
        if entry.external_attr >> 16 & 0o111 and not entry.is_dir():
            os.chmod(path, 0o755)
PY
  rm -f "$new/chrome.zip"
  # Aloud: a library that is missing is named here.
  "$new/chrome-linux64/chrome" --version >&2
  runs "$new/chrome-linux64/chrome" || { echo "it is not version $version" >&2; exit 1; }
  # Another run may have put a good one there meanwhile.
  if ! runs "$bin"; then
    rm -rf "$dir"
    mv -T "$new" "$dir"
  fi
fi
printf '%s\n' "$bin"
