#!/usr/bin/env bash
# Written for knotra (RFC-088 Amendment A1 §3): scripts/store-upload-prep.sh is new to this repository and
# has no omriss equivalent to test against - same style as scripts/test-store-check.sh (cases, then every
# mutation of the script, each of which must be caught).
#
# RFC-088 Amendment A3: GITHUB_ACTIONS and GITHUB_ENV are unset once here, at the top, before any case
# runs - a real Actions runner always exports GITHUB_ACTIONS=true, which one case below relies on being
# unset, and which otherwise leaks into every other case's own invocation. Every invocation of the script
# under test also runs with its current directory under $tmp, never this script's own repo root: the
# script under test builds a Windows-style path with backslashes and, with no cygpath on the machine
# running this test (true for both a developer's machine and the "Release scripts" CI job, which runs on
# a Linux runner), that path is a literal relative directory name to `mkdir -p` - it must land, and be
# cleaned up, under $tmp, never in the checkout itself.
#
#   scripts/test-store-upload-prep.sh               the cases
#   scripts/test-store-upload-prep.sh --mutations   and then every mutation
set -uo pipefail
unset GITHUB_ACTIONS GITHUB_ENV
cd "$(dirname "$0")/.."
REPO_ROOT=$(pwd)
SUP=$REPO_ROOT/scripts/store-upload-prep.sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fails=0
ok()   { echo "ok    $1"; }
fail() { echo "FAIL  $1"; fails=$((fails + 1)); }

echo "-- store-upload-prep.sh: finds the one .msix, makes a Windows-style upload root (Amendment A1 F2)"
bash -n "$SUP" && ok "store-upload-prep.sh parses" || fail "store-upload-prep.sh does not parse"

up_bad=0; up_say=1
# up LABEL want(pass|fail) WORDS MSIX_DIR RUNNER_TEMP [GITHUB_ACTIONS_ENV=1]
up() {
  local label=$1 want=$2 words=$3 dir=$4 temp=$5 with_env=${6:-0}
  local genv=() rc
  if [ "$with_env" = 1 ]; then
    : > "$tmp/github_env"
    genv=(GITHUB_ACTIONS=true GITHUB_ENV="$tmp/github_env")
  fi
  if (cd "$tmp" && env "${genv[@]}" timeout 10 bash "${SUP_UNDER:-$SUP}" "$dir" "$temp") > "$tmp/out" 2>&1; then got=pass; else got=fail; fi
  local good=1
  [ "$got" = "$want" ] || good=0
  [ -z "$words" ] || grep -qF -- "$words" "$tmp/out" || good=0
  if [ $good = 1 ]; then [ $up_say = 1 ] && ok "$label"; else up_bad=$((up_bad + 1)); [ $up_say = 1 ] && { fail "$label (wanted $want${words:+ saying '$words'}, got $got)"; cat "$tmp/out"; }; fi
}

up_cases() {
  mkdir -p "$tmp/one" && : > "$tmp/one/knotra-0.39.0.msix"
  up "exactly one .msix: found, STORE_UPLOAD_ROOT is Windows-style" pass "STORE_UPLOAD_ROOT=C:\\runner-temp\\store-upload-root" "$tmp/one" 'C:\runner-temp'

  mkdir -p "$tmp/none"
  up "no .msix in the folder: refused" fail "no .msix in" "$tmp/none" 'C:\runner-temp'

  mkdir -p "$tmp/two" && : > "$tmp/two/a.msix" && : > "$tmp/two/b.msix"
  up "two .msix files: refused, the count is named" fail "found 2" "$tmp/two" 'C:\runner-temp'

  rm -rf "$tmp/env"; mkdir -p "$tmp/env" && : > "$tmp/env/knotra-0.39.0.msix"
  : > "$tmp/github_env"
  (cd "$tmp" && GITHUB_ACTIONS=true GITHUB_ENV="$tmp/github_env" bash "${SUP_UNDER:-$SUP}" "$tmp/env" 'C:\runner-temp') > "$tmp/out" 2>&1
  local rc=$?
  local good=1
  [ $rc -eq 0 ] || good=0
  grep -qF "MSIX_PATH=$tmp/env/knotra-0.39.0.msix" "$tmp/github_env" || good=0
  grep -qF "STORE_UPLOAD_ROOT=C:\\runner-temp\\store-upload-root" "$tmp/github_env" || good=0
  if [ $good = 1 ]; then [ $up_say = 1 ] && ok "in Actions: both values also land in \$GITHUB_ENV"; else up_bad=$((up_bad + 1)); [ $up_say = 1 ] && fail "in Actions: both values also land in \$GITHUB_ENV"; fi

  rm -f "$tmp/github_env"
  (cd "$tmp" && GITHUB_ENV="$tmp/github_env" bash "${SUP_UNDER:-$SUP}" "$tmp/env" 'C:\runner-temp') > /dev/null 2>&1
  if [ -e "$tmp/github_env" ]; then up_bad=$((up_bad + 1)); [ $up_say = 1 ] && fail "GITHUB_ENV set but not GITHUB_ACTIONS: nothing written to it"; else [ $up_say = 1 ] && ok "GITHUB_ENV set but not GITHUB_ACTIONS: writes nothing but stdout"; fi

  if (cd "$tmp" && bash "${SUP_UNDER:-$SUP}") > "$tmp/out" 2>&1; then got=pass; else got=fail; fi
  local good=1
  [ "$got" = fail ] || good=0
  grep -qF "usage: store-upload-prep.sh" "$tmp/out" || good=0
  if [ $good = 1 ]; then [ $up_say = 1 ] && ok "no arguments: usage"; else up_bad=$((up_bad + 1)); [ $up_say = 1 ] && fail "no arguments: usage"; fi
}
up_cases
[ "$up_bad" = 0 ] || fail "store-upload-prep.sh: $up_bad cases failed (above)"
up_say=0
mutate_up() { # LABEL PYTHON-EXPRESSION-ON-t
  python3 -I - "$2" > "$tmp/sup-mutant.sh" <<'MUT'
import sys
t = open("scripts/store-upload-prep.sh", encoding="utf-8").read()
before = t
exec(sys.argv[1])
if t == before:
    sys.stderr.write("the mutation changed nothing\n"); sys.exit(3)
sys.stdout.write(t)
MUT
  local rc=$?
  if [ $rc -ne 0 ]; then up_say=1; fail "$1 (the mutation could not be made)"; up_say=0; return; fi
  up_bad=0; SUP_UNDER="$tmp/sup-mutant.sh" up_cases >/dev/null 2>&1; unset SUP_UNDER
  if [ "$up_bad" -gt 0 ]; then up_say=1; ok "$1: caught ($up_bad cases failed)"; up_say=0; else up_say=1; fail "$1: NOT caught"; up_say=0; fi
}

if [ "${1:-}" = --mutations ]; then
mutate_up "the exactly-one check is dropped" "t=t.replace('[ \"\${#files[@]}\" -eq 1 ] || die \"expected exactly one .msix in \$msix_dir, found \${#files[@]}\"','true')"
mutate_up "a missing .msix is not refused" "t=t.replace('[ -e \"\${files[0]}\" ] || die \"no .msix in \$msix_dir\"','true')"
mutate_up "the upload root becomes a Git Bash path again" "t=t.replace('upload_root=\"\${runner_temp%\\\\\\\\}\\\\\\\\store-upload-root\"','upload_root=\"\$(pwd)/store-upload-root\"')"
mutate_up "GITHUB_ENV is written even outside Actions" "t=t.replace('[ \"\${GITHUB_ACTIONS:-}\" = true ] && [ -n \"\${GITHUB_ENV:-}\" ]','[ -n \"\${GITHUB_ENV:-}\" ]')"
fi
up_say=1
[ "$fails" -eq 0 ] && { echo "all store-upload-prep tests passed"; exit 0; } || { echo "$fails FAILED"; exit 1; }
