#!/usr/bin/env bash
# tests/cap_preflight.sh -- behaviour checks for cap.sh's memory preflight.
#
# Uses a fake `free` via CAP_GUARD_FREE so each case is deterministic and
# independent of the host's memory. Checks:
#   1. sufficient memory -> allowed, command runs, verdict=allow
#   2. low memory -> refused (exit 3), command does not run, verdict=refuse
#   3. exact 3x boundary -> allowed
#   4. just below 3x boundary -> refused
#   5. low memory + CAP_GUARD_OVERRIDE=1 -> allowed with override_allow
#   6. sufficient memory + CAP_GUARD_OVERRIDE=1 -> allowed with override=1
#
# TEKMERION_CAP_LEDGER is passed through to cap.sh when set by the caller.

set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

tmp="$(mktemp -d)" || exit 1
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

fake_free="$tmp/free"
cat > "$fake_free" <<'FAKE'
#!/bin/sh
printf '              total        used        free      shared  buff/cache   available\n'
printf 'Mem:             125          17          92           0          16         %s\n' "${CAP_FAKE_AVAIL:-0}"
printf 'Swap:            125          23         102\n'
FAKE
chmod +x "$fake_free"

marker="$tmp/ran"
pass=0
fail=0
ok() { printf 'PASS: %s\n' "$1"; pass=$((pass + 1)); }
no() { printf 'FAIL: %s\n' "$1"; fail=$((fail + 1)); }

# run_case <available_gb> <override> <cap> [cap.sh options...]
run_case() {
  avail="$1"
  override="$2"
  cap="$3"
  shift 3
  rm -f "$marker"
  env_args=(
    "CAP_GUARD_FREE=$fake_free"
    "CAP_FAKE_AVAIL=$avail"
    "CAP_GUARD_OVERRIDE=$override"
  )
  if [ -n "${TEKMERION_CAP_LEDGER:-}" ]; then
    env_args+=("TEKMERION_CAP_LEDGER=$TEKMERION_CAP_LEDGER")
  fi
  env "${env_args[@]}" tools/cap.sh "$@" "$cap" -- touch "$marker" \
    >"$tmp/out" 2>"$tmp/err"
  rc=$?
  out="$(cat "$tmp/out")"
  err="$(cat "$tmp/err")"
}

# 1. Plenty of memory: cap 12G needs 36G, available 108G -> allow.
run_case 108 0 12G
if [ "$rc" -eq 0 ] && [ -e "$marker" ] &&
   printf '%s\n' "$err" | grep -q 'preflight memory.*verdict=allow override=0' &&
   printf '%s\n' "$err" | grep -q 'cap.sh: group='; then
  ok "case 1: available=108G cap=12G -> allow and command ran"
else
  no "case 1: rc=$rc marker=$([ -e "$marker" ] && echo yes || echo no) err=[$err]"
fi

# 2. Low memory: cap 12G needs 36G, available 20G -> refuse, no launch.
run_case 20 0 12G
if [ "$rc" -eq 3 ] && [ ! -e "$marker" ] &&
   printf '%s\n' "$err" | grep -q 'REFUSE: available=20G' &&
   printf '%s\n' "$err" | grep -q 'preflight memory.*verdict=refuse override=0'; then
  ok "case 2: available=20G cap=12G -> refuse (exit 3), command not run"
else
  no "case 2: rc=$rc marker=$([ -e "$marker" ] && echo yes || echo no) err=[$err]"
fi

# 3/4. The 3x boundary is exact.
run_case 36 0 12G
if [ "$rc" -eq 0 ] && [ -e "$marker" ] &&
   printf '%s\n' "$err" | grep -q 'preflight memory.*verdict=allow override=0'; then
  ok "case 3: available=36G == 3x cap=12G -> allow"
else
  no "case 3: rc=$rc marker=$([ -e "$marker" ] && echo yes || echo no) err=[$err]"
fi

run_case 35 0 12G
if [ "$rc" -eq 3 ] && [ ! -e "$marker" ] &&
   printf '%s\n' "$err" | grep -q 'preflight memory.*verdict=refuse override=0'; then
  ok "case 4: available=35G < 3x cap=12G -> refuse"
else
  no "case 4: rc=$rc marker=$([ -e "$marker" ] && echo yes || echo no) err=[$err]"
fi

# 5. Test-only override allows a low-memory run but records override_allow.
run_case 20 1 12G
if [ "$rc" -eq 0 ] && [ -e "$marker" ] &&
   printf '%s\n' "$err" | grep -q 'preflight memory.*verdict=override_allow override=1' &&
   printf '%s\n' "$err" | grep -q 'WARNING: CAP_GUARD_OVERRIDE=1'; then
  ok "case 5: available=20G cap=12G CAP_GUARD_OVERRIDE=1 -> override_allow"
else
  no "case 5: rc=$rc marker=$([ -e "$marker" ] && echo yes || echo no) err=[$err]"
fi

# 6. Override on sufficient memory still reports override=1 and allow.
run_case 108 1 12G
if [ "$rc" -eq 0 ] && [ -e "$marker" ] &&
   printf '%s\n' "$err" | grep -q 'preflight memory.*verdict=allow override=1'; then
  ok "case 6: available=108G cap=12G CAP_GUARD_OVERRIDE=1 -> allow override=1"
else
  no "case 6: rc=$rc marker=$([ -e "$marker" ] && echo yes || echo no) err=[$err]"
fi

printf '\ncap_preflight tests: %s passed, %s failed\n' "$pass" "$fail"
if [ "$fail" -ne 0 ]; then
  exit 1
fi
echo "ALL PASS"
exit 0
