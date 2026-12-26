#!/usr/bin/env bash
# Written for knotra (RFC-088): omriss (nabbisen/omriss, commit 0549785b94b8346a6bd2c7b19dd4a929d45a00e1) has no
# test for scripts/store-check.sh; this one is knotra's own, in the same style as
# scripts/test-store-release-notes.sh (RFC-088 R2: a fake msstore, each value missing, sign-in refused, wrong
# app, a pending draft, a banner before the answer, each rule caught by a mutation).
#
#   scripts/test-store-check.sh               the cases
#   scripts/test-store-check.sh --mutations   and then every mutation of the script, each of which must be caught
set -uo pipefail
cd "$(dirname "$0")/.."
PY=${PYTHON:-$(command -v python3 || command -v python || true)}
[ -n "$PY" ] || { echo "FAIL  there is no python"; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fails=0
ok()   { echo "ok    $1"; }
fail() { echo "FAIL  $1"; fails=$((fails + 1)); }

echo "-- store-check.sh: credentials and app, a fake msstore, every case (RFC-088 D3)"
SC=scripts/store-check.sh
bash -n $SC && ok "store-check.sh parses" || fail "store-check.sh does not parse"

printf '#!/bin/sh\nexec "$PYTHON" "$(dirname "$0")/fake-sc-msstore.py" "$@"\n' > "$tmp/fake-sc-msstore"
cat > "$tmp/fake-sc-msstore.py" <<'FAKE'
import os, sys
env = os.environ.get
open(os.path.join(env("FAKE_DIR"), "log"), "a", encoding="utf-8").write(" ".join(sys.argv[1:]) + "\n")
out = env("FAKE_OUT", '{"Id": "9ABC"}').replace("\\n", "\n").replace("\\r", "\r")
err = env("FAKE_ERR", "").replace("\\n", "\n")
sys.stdout.write(out)
if err:
    sys.stderr.write(err)
sys.exit(int(env("FAKE_RC", "0")))
FAKE
chmod +x "$tmp/fake-sc-msstore"

# cred LABEL want(pass|fail) WORDS ENV_SETTINGS...   (every one of the five present unless named absent)
cred() {
  local label=$1 want=$2 words=$3; shift 3
  local -A vals=([AZURE_AD_TENANT_ID]=t [SELLER_ID]=s [AZURE_AD_APPLICATION_CLIENT_ID]=c \
                 [AZURE_AD_APPLICATION_SECRET]=x [STORE_PRODUCT_ID]=p)
  for kv in "$@"; do
    case $kv in
      *=) vals[${kv%=}]="" ;;
      *=*) vals[${kv%%=*}]=${kv#*=} ;;
    esac
  done
  if env AZURE_AD_TENANT_ID="${vals[AZURE_AD_TENANT_ID]}" SELLER_ID="${vals[SELLER_ID]}" \
         AZURE_AD_APPLICATION_CLIENT_ID="${vals[AZURE_AD_APPLICATION_CLIENT_ID]}" \
         AZURE_AD_APPLICATION_SECRET="${vals[AZURE_AD_APPLICATION_SECRET]}" \
         STORE_PRODUCT_ID="${vals[STORE_PRODUCT_ID]}" \
         timeout 10 bash "${SC_UNDER:-$SC}" credentials > "$tmp/out" 2>&1; then got=pass; else got=fail; fi
  local good=1
  [ "$got" = "$want" ] || good=0
  [ -z "$words" ] || grep -qF -- "$words" "$tmp/out" || good=0
  if [ $good = 1 ]; then [ $sc_say = 1 ] && ok "$label"; else sc_bad=$((sc_bad + 1)); [ $sc_say = 1 ] && { fail "$label (wanted $want${words:+ saying '$words'}, got $got)"; cat "$tmp/out"; }; fi
}

# sc LABEL want(pass|fail) WORDS ENV...   (app, against the fake msstore; a fresh log each time)
sc() {
  local label=$1 want=$2 words=$3; shift 3
  : > "$tmp/log" 2>/dev/null || true
  if env FAKE_DIR="$tmp" MSSTORE="$tmp/fake-sc-msstore" PYTHON="$PY" STORE_PRODUCT_ID=9ABC "$@" \
       timeout 10 bash "${SC_UNDER:-$SC}" app > "$tmp/out" 2>&1; then got=pass; else got=fail; fi
  local good=1
  [ "$got" = "$want" ] || good=0
  [ -z "$words" ] || grep -qF -- "$words" "$tmp/out" || good=0
  if [ $good = 1 ]; then [ $sc_say = 1 ] && ok "$label"; else sc_bad=$((sc_bad + 1)); [ $sc_say = 1 ] && { fail "$label (wanted $want${words:+ saying '$words'}, got $got)"; cat "$tmp/out"; }; fi
}

sc_bad=0; sc_say=1
sc_cases() {
  # credentials
  cred "all five present: passes, and says so" pass "All five Store credentials are present." --
  cred "AZURE_AD_TENANT_ID missing: refused, and named" fail "AZURE_AD_TENANT_ID" AZURE_AD_TENANT_ID=
  cred "SELLER_ID missing: refused, and named" fail "SELLER_ID" SELLER_ID=
  cred "AZURE_AD_APPLICATION_CLIENT_ID missing: refused, and named" fail "AZURE_AD_APPLICATION_CLIENT_ID" AZURE_AD_APPLICATION_CLIENT_ID=
  cred "AZURE_AD_APPLICATION_SECRET missing: refused, and named" fail "AZURE_AD_APPLICATION_SECRET" AZURE_AD_APPLICATION_SECRET=
  cred "STORE_PRODUCT_ID missing: refused, and named" fail "STORE_PRODUCT_ID" STORE_PRODUCT_ID=
  cred "two missing: refused, and both named" fail "AZURE_AD_TENANT_ID SELLER_ID" AZURE_AD_TENANT_ID= SELLER_ID=
  cred "leaving the Store out of a release suggests STORE_PUBLISH" fail "STORE_PUBLISH" AZURE_AD_TENANT_ID=

  # app: before the CLI is even run
  sc "no STORE_PRODUCT_ID: refused, before the CLI runs" fail "STORE_PRODUCT_ID is not set" STORE_PRODUCT_ID=
  sc_ok() { [ $sc_say = 1 ] && ok "$1" || true; } # placeholder kept for symmetry; real checks use sc()

  # app: the CLI refused
  sc "msstore apps get refused (exit 1): refused, and shows what it said" fail "apps get was refused (1)" FAKE_RC=1 FAKE_ERR="Sign-in failed: invalid client secret"
  sc_ok_log() { grep -qF "$1" "$tmp/out"; }
  sc "and the message it printed is shown, inside a group" fail "Sign-in failed: invalid client secret" FAKE_RC=1 FAKE_ERR="Sign-in failed: invalid client secret"
  sc "msstore apps get refused (exit 255): refused" fail "apps get was refused (255)" FAKE_RC=255

  # app: what the CLI printed is not an application
  sc "the CLI prints nothing (no JSON): refused, not an application" fail "not with an application" FAKE_OUT=""
  sc "the CLI prints words with no bracket: refused" fail "not with an application" FAKE_OUT="Could not find the Application."
  sc "the CLI prints a JSON list, not an object: refused" fail "not with an application" FAKE_OUT='[{"Id":"1"}]'
  sc "the CLI prints an object with no Id at all: refused" fail "not with an application" FAKE_OUT='{"Title":"x"}'
  sc "a banner before the JSON, and CRLF line endings: the Id is still found" pass "no submission is pending" FAKE_OUT='Loading [x]\r\n{"Id": "9ABC"}\r\n'

  # app: case-insensitive keys
  sc "the Id key is spelled ID: still found" pass "no submission is pending" FAKE_OUT='{"ID": "9ABC"}'
  sc "the Id key is spelled id: still found" pass "no submission is pending" FAKE_OUT='{"id": "9ABC"}'

  # app: PendingApplicationSubmission, every shape that means "none"
  sc "no PendingApplicationSubmission key at all: nothing is pending" pass "no submission is pending" FAKE_OUT='{"Id": "9ABC"}'
  sc "PendingApplicationSubmission is null: nothing is pending" pass "no submission is pending" FAKE_OUT='{"Id": "9ABC", "PendingApplicationSubmission": null}'
  sc "PendingApplicationSubmission is an empty string: nothing is pending" pass "no submission is pending" FAKE_OUT='{"Id": "9ABC", "PendingApplicationSubmission": ""}'
  sc "PendingApplicationSubmission is an empty object: nothing is pending" pass "no submission is pending" FAKE_OUT='{"Id": "9ABC", "PendingApplicationSubmission": {}}'
  sc "PendingApplicationSubmission is an empty list: nothing is pending" pass "no submission is pending" FAKE_OUT='{"Id": "9ABC", "PendingApplicationSubmission": []}'
  sc "the key is spelled in another case: still read as pending" fail "already pending" FAKE_OUT='{"Id": "9ABC", "PENDINGAPPLICATIONSUBMISSION": {"Id": "77"}}'

  # app: a submission is pending
  sc "PendingApplicationSubmission is a non-empty object: refused, a submission is pending" fail "a submission is already pending" FAKE_OUT='{"Id": "9ABC", "PendingApplicationSubmission": {"Id": "77"}}'
  sc "and it says to finish or delete it before rerunning" fail "run this tag's run again" FAKE_OUT='{"Id": "9ABC", "PendingApplicationSubmission": {"Id": "77"}}'

  # usage
  if "${SC_UNDER:-$SC}" >/tmp/.sc-usage-null 2>&1; then :; fi
  sc_usage() {
    local label=$1 args=$2
    local good=1
    if bash "${SC_UNDER:-$SC}" $args > "$tmp/out" 2>&1; then got=pass; else got=fail; fi
    [ "$got" = fail ] || good=0
    grep -qF "usage: store-check.sh" "$tmp/out" || good=0
    if [ $good = 1 ]; then [ $sc_say = 1 ] && ok "$label"; else sc_bad=$((sc_bad + 1)); [ $sc_say = 1 ] && fail "$label"; fi
  }
  sc_usage "no arguments: usage" ""
  sc_usage "an unknown subcommand: usage" "publish"
}
sc_cases
[ "$sc_bad" = 0 ] || fail "store-check.sh: $sc_bad cases failed (above)"
sc_say=0
mutate_sc() { # LABEL PYTHON-EXPRESSION-ON-t
  "$PY" -I - "$2" > "$tmp/sc-mutant.sh" <<'MUT'
import sys
t = open("scripts/store-check.sh", encoding="utf-8").read()
before = t
exec(sys.argv[1])
if t == before:
    sys.stderr.write("the mutation changed nothing\n"); sys.exit(3)
sys.stdout.write(t)
MUT
  local rc=$?
  if [ $rc -ne 0 ]; then sc_say=1; fail "$1 (the mutation could not be made)"; sc_say=0; return; fi
  sc_bad=0; SC_UNDER="$tmp/sc-mutant.sh" sc_cases >/dev/null 2>&1; unset SC_UNDER
  if [ "$sc_bad" -gt 0 ]; then sc_say=1; ok "$1: caught ($sc_bad cases failed)"; sc_say=0; else sc_say=1; fail "$1: NOT caught"; sc_say=0; fi
}

if [ "${1:-}" = --mutations ]; then
mutate_sc "a missing credential is not named" "t=t.replace('die \"not set on the \\'microsoft-store\\' environment: \${missing[*]}. Set them, or set STORE_PUBLISH to something other than \\'true\\' to leave the Store out of this release\"','true')"
mutate_sc "a present credential is treated as missing" "t=t.replace('[ -n \"\${!name:-}\" ] || missing+=(\"\$name\")','missing+=(\"\$name\")')"
mutate_sc "STORE_PRODUCT_ID is not required before the CLI runs" "t=t.replace('[ -n \"\${STORE_PRODUCT_ID:-}\" ] || die \"STORE_PRODUCT_ID is not set\"','true')"
mutate_sc "a refused apps get goes on anyway" "t=t.replace('if [ \$rc -ne 0 ]; then','if false; then')"
mutate_sc "what msstore said on a refusal is not shown" "t=t.replace('sed \\'s/\\\\r\$//\\' \"\$err\" >&2','true')"
mutate_sc "a line before the JSON is not skipped (the regex anchor is dropped)" "t=t.replace('re.search(r\"^[ \\\\t]*([\\\\[{])\", text, re.M)','re.search(r\"([\\\\[{])\", text)')"
mutate_sc "the dict check is inverted (a real application would be refused)" "t=t.replace('if not isinstance(app, dict):','if isinstance(app, dict):')"
mutate_sc "an application with no id is accepted" "t=t.replace('if \"id\" not in keys:\n    sys.exit(3)','pass')"
mutate_sc "keys are read with their case (id becomes case-sensitive)" "t=t.replace('keys = {str(k).lower(): v for k, v in app.items()}','keys = dict(app.items())')"
mutate_sc "a pending submission is not noticed" "t=t.replace('if keys.get(\"pendingapplicationsubmission\") not in (None, \"\", {}, []):\n    sys.exit(4)','pass')"
mutate_sc "an empty dict counts as a pending submission" "t=t.replace('not in (None, \"\", {}, [])','not in (None, \"\", [])')"
mutate_sc "a pending submission does not stop the script" "t=t.replace('    4) die \"a submission is already pending in Partner Center:','    4) echo \"a submission is already pending in Partner Center:')"
mutate_sc "anything msstore prints is accepted as the application (read_app is skipped)" "t=t.replace('printf \\'%s\\\\n\\' \"\$out\" | read_app','true')"
fi
sc_say=1
[ "$fails" -eq 0 ] && { echo "all store-check tests passed"; exit 0; } || { echo "$fails FAILED"; exit 1; }
