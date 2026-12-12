#!/bin/bash
# XCII.554 (T11.95.2) -- the standard capture path's sealed-manifest binding.
#
# The standard `tools/sealed_capture.sh` path used to refuse any sealed target
# without a row in `research/axis-a/expected-statements.csv`.  T11.95.2 admits a
# target that is frozen in the population manifest: the conclusion digest is
# derived in the capture process (the `--derive-expected` computation, printed
# as `===EXPECTED===` by the same unit that applies the tactic) and the object
# digest is bound from the manifest.  A supplied statement that is not the sealed
# query is refused, and a target in neither the CSV nor the manifest keeps the
# old refusal.
#
# This test uses a fixture manifest and fixture files.  It never compiles and
# never runs the kernel: `--plan-only` stops after the binding is resolved, and
# the refusal is decided before any compile.
#
# Usage: tests/sealed_capture_binding_test.sh
# Exit 0 iff every check passes.

set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

BINDING="$ROOT/tools/sealed_capture_binding.sh"
CAPTURE="$ROOT/tools/sealed_capture.sh"

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

failures=0
check() {
  local label="$1" ok="$2"
  if [ "$ok" -eq 1 ]; then
    echo "PASS $label"
  else
    echo "FAIL $label"
    failures=$((failures + 1))
  fi
}

# ---- fixture inputs --------------------------------------------------------
task="arm.fixture.FIXTURE_CORRECT"
other="arm.other.OTHER_CORRECT"
query="$tmp/query.txt"
printf '`!z x a pc. fixture statement\n' > "$query"
query_sha="$(sha256sum "$query" | cut -d' ' -f1)"
obj="$tmp/fixture.o"
printf '\177ELF fixture\n' > "$obj"
obj_sha="$(sha256sum "$obj" | cut -d' ' -f1)"
other_query="$tmp/other.txt"
printf 'not the sealed query\n' > "$other_query"

manifest="$tmp/manifest.json"
cat > "$manifest" <<JSON
{
  "protocol": "tekmerion-sealed",
  "tasks": [
    {
      "task": "$task",
      "arch": "arm",
      "object_path": "fixture.o",
      "object_sha256": "$obj_sha",
      "statement_path": "query.txt",
      "statement_sha256": "$query_sha",
      "status": "valid"
    }
  ]
}
JSON

# ---- 1. lookup derives and binds a sealed target ---------------------------
out="$("$BINDING" lookup --task "$task" --manifest "$manifest" --query "$query" 2>&1)"
rc=$?
check "lookup: present target exits 0" "$([ "$rc" -eq 0 ] && echo 1 || echo 0)"
for want in \
  "expected_source=manifest" \
  "derive_expected=1" \
  "object_sha256=$obj_sha" \
  "statement_sha256=$query_sha" \
  "query_verified=yes"; do
  case "$out" in
    *"$want"*) check "lookup: reports $want" 1;;
    *) check "lookup: reports $want (got: $out)" 0;;
  esac
done

# ---- 2. lookup without --query does not claim verification -----------------
out="$("$BINDING" lookup --task "$task" --manifest "$manifest" 2>&1)"
rc=$?
case "$out" in
  *query_verified*) check "lookup: no --query, no query_verified claim" 0;;
  *) [ "$rc" -eq 0 ] && check "lookup: no --query still binds" 1 || check "lookup: no --query still binds (rc=$rc)" 0;;
esac

# ---- 3. absent target: no digest derivable -> refusal 4 --------------------
out="$("$BINDING" lookup --task "$other" --manifest "$manifest" --query "$query" 2>&1)"
rc=$?
[ "$rc" -eq 4 ] && check "lookup: absent target refuses with 4" 1 || check "lookup: absent target refuses with 4 (rc=$rc)" 0
case "$out" in
  *"no sealed manifest entry"*) check "lookup: absent target names the missing entry" 1;;
  *) check "lookup: absent target names the missing entry (got: $out)" 0;;
esac

# ---- 4. wrong query: not the sealed statement -> refusal 4 ----------------
out="$("$BINDING" lookup --task "$task" --manifest "$manifest" --query "$other_query" 2>&1)"
rc=$?
[ "$rc" -eq 4 ] && check "lookup: wrong query refuses with 4" 1 || check "lookup: wrong query refuses with 4 (rc=$rc)" 0
case "$out" in
  *"does not match the sealed query"*) check "lookup: wrong query is named" 1;;
  *) check "lookup: wrong query is named (got: $out)" 0;;
esac

# ---- 5. extract: the digest is read from the tactic-applying transcript ----
good="$tmp/transcript.good"
printf 'noise\n===EXPECTED=== %s\n===VERDICT=== status=checked\n' "$query_sha" > "$good"
out="$("$BINDING" extract --transcript "$good" 2>&1)"
rc=$?
[ "$rc" -eq 0 ] && [ "$out" = "$query_sha" ] \
  && check "extract: one digest is returned" 1 \
  || check "extract: one digest is returned (rc=$rc out=$out)" 0

empty="$tmp/transcript.empty"
printf 'no marker here\n' > "$empty"
"$BINDING" extract --transcript "$empty" >/dev/null 2>&1
rc=$?
[ "$rc" -eq 4 ] && check "extract: no marker refuses with 4" 1 || check "extract: no marker refuses with 4 (rc=$rc)" 0

dup="$tmp/transcript.dup"
printf '===EXPECTED=== %s\n===EXPECTED=== %s\n' "$query_sha" "$obj_sha" > "$dup"
"$BINDING" extract --transcript "$dup" >/dev/null 2>&1
rc=$?
[ "$rc" -eq 4 ] && check "extract: two distinct digests refuse with 4" 1 || check "extract: two distinct digests refuse with 4 (rc=$rc)" 0

# ---- 6. the standard path resolves the same binding (plan only) -----------
lib="$tmp/lib"
mkdir -p "$lib"
: > "$lib/x25_prelude_arm.cmx"
: > "$lib/x25_defs.cmx"
answer="$tmp/answer"
printf 'REWRITE_TAC[]\n' > "$answer"

out="$("$CAPTURE" --task "$task" --arch arm --statement "$query" \
  --library-dir "$lib" --object "$obj" --answer "$answer" \
  --sealed-manifest "$manifest" --plan-only 2>&1)"
rc=$?
[ "$rc" -eq 0 ] && check "standard path: manifest target plans" 1 || check "standard path: manifest target plans (rc=$rc out=$out)" 0
for want in \
  "expected_source=sealed-manifest" \
  "expected_statement_sha256=derive-in-capture" \
  "manifest_statement_sha256=$query_sha" \
  "expected_object_sha256=$obj_sha"; do
  case "$out" in
    *"$want"*) check "standard path: plan reports $want" 1;;
    *) check "standard path: plan reports $want (got: $out)" 0;;
  esac
done

# ---- 7. the standard path refuses when no digest is derivable -------------
out="$("$CAPTURE" --task "$other" --arch arm --statement "$query" \
  --library-dir "$lib" --object "$obj" --answer "$answer" \
  --sealed-manifest "$manifest" --plan-only 2>&1)"
rc=$?
[ "$rc" -eq 4 ] && check "standard path: unknown target refuses with 4" 1 || check "standard path: unknown target refuses with 4 (rc=$rc)" 0
case "$out" in
  *"no independently prepared expected statement digest"*"no derivable sealed manifest entry"*)
    check "standard path: refusal names both sources" 1;;
  *) check "standard path: refusal names both sources (got: $out)" 0;;
esac

# ---- 8. the verdict path needs no side-channel capture --------------------
grep -q 'derive_inline' "$CAPTURE" \
  && check "driver: derives in the tactic-applying unit" 1 \
  || check "driver: derives in the tactic-applying unit" 0
grep -q 'report_structured' "$CAPTURE" \
  && check "driver: keeps the structured verdict producer" 1 \
  || check "driver: keeps the structured verdict producer" 0
grep -q '"$BINDING" extract --transcript "$transcript"' "$CAPTURE" \
  && check "driver: extracts the derived digest from its own transcript" 1 \
  || check "driver: extracts the derived digest from its own transcript" 0

echo "sealed_capture_binding_test: failures=$failures"
[ "$failures" -eq 0 ]
