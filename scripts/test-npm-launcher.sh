#!/usr/bin/env bash
# Prove the npm launcher (bin/aep.mjs) from this checkout:
#   1. `npm pack` ships only the launcher, the manifest, README and LICENSE;
#   2. `npm install -g <tarball>` puts `aep` on PATH without fetching any dependency;
#   3. the installed `aep` downloads, verifies and runs a published release
#      (AEP_LAUNCHER_VERSION, default v5.0.2: move it to the newest release after each release)
#      and keeps stdout clean and passes exit codes through;
#   4. a corrupted archive is refused (non-zero exit, nothing cached, nothing run).
#
# Usage: bash scripts/test-npm-launcher.sh   (needs node/npm, python3, tar, network)
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
export AEP_LAUNCHER_VERSION="${AEP_LAUNCHER_VERSION:-v5.0.2}"
work="$(mktemp -d)"
server_pid=""
cleanup() {
  [[ -n "$server_pid" ]] && kill "$server_pid" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
fail() { printf 'FAIL: %s\n' "$*" >&2; exit 1; }
pass() { printf 'ok: %s\n' "$*"; }

# 1. Package contents.
(cd "$repo" && npm pack --silent --pack-destination "$work" >/dev/null)
tarball="$(ls "$work"/*.tgz)"
files="$(tar -tzf "$tarball" | LC_ALL=C sort | tr '\n' ' ')"
[[ "$files" == "package/LICENSE package/README.md package/bin/aep.mjs package/package.json " ]] \
  || fail "unexpected package contents: $files"
pass "package holds only the launcher: $files"

# 2. Global install from the packed tarball into a private prefix.
prefix="$work/prefix"
npm install --global --prefix "$prefix" --no-audit --no-fund "$tarball" >/dev/null
aep="$prefix/bin/aep"
[[ -x "$aep" ]] || fail "npm did not link $aep"
[[ ! -d "$prefix/lib/node_modules/agentic-engineering-patterns/node_modules" ]] || fail "install pulled dependencies"
pass "npm install -g linked $aep with no dependencies"

# 3. First run downloads and verifies; launcher messages stay on stderr.
export AEP_LAUNCHER_CACHE="$work/cache"
expected="aep ${AEP_LAUNCHER_VERSION#v}"
"$aep" --version >"$work/out" 2>"$work/err" || fail "aep --version exited $?: $(cat "$work/err")"
[[ "$(cat "$work/out")" == "$expected" ]] || fail "stdout was '$(cat "$work/out")', expected '$expected'"
grep -q 'downloading aep' "$work/err" || fail "first run did not report its download on stderr"
pass "first run: $(cat "$work/out") (download reported on stderr only)"

"$aep" --version >"$work/out" 2>"$work/err"
[[ ! -s "$work/err" ]] || fail "cached run wrote to stderr: $(cat "$work/err")"
pass "second run uses the cache"

project="$work/outside"
mkdir -p "$project"
(cd "$project" && "$aep" --json --skill design --ref bdd </dev/null >reference.json)
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); assert d["ok"] and d["data"]["metadata"]["complete"], d' \
  "$project/reference.json"
pass "aep --json --skill design --ref bdd returns the embedded reference"

set +e
"$aep" no-such-command >/dev/null 2>&1
code=$?
set -e
[[ "$code" == 2 ]] || fail "usage error exit code was $code, expected 2"
pass "exit code passes through ($code)"

# 4. A corrupted archive must be refused even with a base-URL override.
triple="$(ls "$AEP_LAUNCHER_CACHE")"
triple="${triple#"$AEP_LAUNCHER_VERSION"-}"
triple="${triple%-*}"
assets="$work/assets"
mkdir -p "$assets"
curl -fsSL -o "$assets/aep-$triple.tar.gz.sha256" \
  "https://github.com/memorysaver/agentic-engineering-patterns/releases/download/$AEP_LAUNCHER_VERSION/aep-$triple.tar.gz.sha256"
printf 'not the release archive\n' | gzip >"$assets/aep-$triple.tar.gz"
port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')"
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$assets" >/dev/null 2>&1 &
server_pid=$!
for _ in $(seq 50); do curl -fsS -o /dev/null "http://127.0.0.1:$port/" 2>/dev/null && break; sleep 0.1; done
set +e
AEP_LAUNCHER_CACHE="$work/cache-bad" AEP_LAUNCHER_BASE_URL="http://127.0.0.1:$port" \
  "$aep" --version >"$work/out" 2>"$work/err"
code=$?
set -e
[[ "$code" != 0 ]] || fail "corrupted archive was accepted"
grep -q 'checksum mismatch' "$work/err" || fail "corrupted archive refused without a checksum message: $(cat "$work/err")"
[[ ! -s "$work/out" ]] || fail "corrupted archive produced output: $(cat "$work/out")"
[[ -z "$(find "$work/cache-bad" -name aep -type f 2>/dev/null)" ]] || fail "corrupted archive was cached"
pass "corrupted archive refused (exit $code, nothing cached)"
