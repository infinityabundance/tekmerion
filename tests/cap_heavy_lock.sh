#!/usr/bin/env bash
# tests/cap_heavy_lock.sh -- behaviour checks for cap.sh's single-session lock.
#
# Cases:
#   A. a second concurrent cap.sh refuses (exit 75, clear message) and does not
#      launch its command while the first session holds the lock
#   B. the lock is released after the first command finishes
#   C. a nested cap.sh inside the active capped tree is allowed (existing
#      wrapper chains keep working)
#   D. mkdir fallback (CAP_GUARD_FORCE_MKDIR_LOCK=1): stale PID is cleaned up
#   E. mkdir fallback: active PID refuses a second concurrent invocation, and
#      the lock directory is removed after release
#
# Uses a fake `free` via CAP_GUARD_FREE so memory preflight is deterministic.
# TEKMERION_CAP_LEDGER is passed through to cap.sh when set by the caller.

set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

tmp="$(mktemp -d)" || exit 1
holder_pid=""
test_owns_lockdir=0

cleanup() {
  if [ -n "$holder_pid" ] && kill -0 "$holder_pid" 2>/dev/null; then
    kill "$holder_pid" 2>/dev/null || true
    wait "$holder_pid" 2>/dev/null || true
  fi
  if [ "$test_owns_lockdir" -eq 1 ]; then
    rm -rf "$ROOT/.bench/.heavy.lock.d" 2>/dev/null || true
  fi
  rm -rf "$tmp"
}
trap cleanup EXIT

fake_free="$tmp/free"
cat > "$fake_free" <<'FAKE'
#!/bin/sh
printf '              total        used        free      shared  buff/cache   available\n'
printf 'Mem:             125          17          92           0          16         %s\n' "${CAP_FAKE_AVAIL:-0}"
printf 'Swap:            125          23         102\n'
FAKE
chmod +x "$fake_free"

cap_env=(
  "CAP_GUARD_FREE=$fake_free"
  "CAP_FAKE_AVAIL=108"
)
if [ -n "${TEKMERION_CAP_LEDGER:-}" ]; then
  cap_env+=("TEKMERION_CAP_LEDGER=$TEKMERION_CAP_LEDGER")
fi

lockdir="$ROOT/.bench/.heavy.lock.d"
lockfile="$ROOT/.bench/.heavy.lock"
pass=0
fail=0
ok() { printf 'PASS: %s\n' "$1"; pass=$((pass + 1)); }
no() { printf 'FAIL: %s\n' "$1"; fail=$((fail + 1)); }

wait_for_file() {
  file="$1"
  i=0
  while [ ! -e "$file" ] && [ "$i" -lt 100 ]; do
    sleep 0.05
    i=$((i + 1))
  done
  [ -e "$file" ]
}

# A. Busy refusal while a first capped session is running.
started="$tmp/started"
second_ran="$tmp/second_ran"
env "${cap_env[@]}" tools/cap.sh --timeout 15 1G -- \
  bash -c 'touch "$1"; sleep 2' _ "$started" \
  >"$tmp/first.out" 2>"$tmp/first.err" &
holder_pid=$!
if wait_for_file "$started"; then
  env "${cap_env[@]}" tools/cap.sh 1G -- touch "$second_ran" \
    >"$tmp/second.out" 2>"$tmp/second.err"
  second_rc=$?
  second_err="$(cat "$tmp/second.err")"
  if [ "$second_rc" -ne 0 ] &&
     printf '%s\n' "$second_err" | grep -q 'heavy-session lock busy' &&
     [ ! -e "$second_ran" ]; then
    ok "case A: concurrent cap.sh refused before launch (rc=$second_rc)"
  else
    no "case A: rc=$second_rc second_ran=$([ -e "$second_ran" ] && echo yes || echo no) err=[$second_err]"
  fi
else
  no "case A: holder command never started"
fi
wait "$holder_pid"
first_rc=$?
holder_pid=""
if [ "$first_rc" -eq 0 ] && grep -q 'cap.sh: group=' "$tmp/first.err"; then
  ok "case A: first session completed normally (rc=0)"
else
  no "case A: first session rc=$first_rc err=[$(cat "$tmp/first.err")]"
fi

# B. Lock released after the first command: a new session is allowed.
third_ran="$tmp/third_ran"
env "${cap_env[@]}" tools/cap.sh 1G -- touch "$third_ran" \
  >"$tmp/third.out" 2>"$tmp/third.err"
third_rc=$?
if [ "$third_rc" -eq 0 ] && [ -e "$third_ran" ] &&
   grep -q 'preflight memory.*verdict=allow' "$tmp/third.err"; then
  ok "case B: lock released after command, next cap.sh allowed"
else
  no "case B: rc=$third_rc ran=$([ -e "$third_ran" ] && echo yes || echo no) err=[$(cat "$tmp/third.err")]"
fi

# C. Nested cap.sh inside the active capped tree reuses the outer lock.
nested_marker="$tmp/nested_marker"
cat > "$tmp/nested.sh" <<'NESTED'
#!/usr/bin/env bash
set -u
"$1/tools/cap.sh" 1G -- touch "$2" >"$3" 2>"$4"
NESTED
chmod +x "$tmp/nested.sh"
env "${cap_env[@]}" tools/cap.sh --timeout 15 1G -- \
  bash "$tmp/nested.sh" "$ROOT" "$nested_marker" "$tmp/nested.out" "$tmp/nested.err" \
  >"$tmp/outer.out" 2>"$tmp/outer.err"
nested_rc=$?
if [ "$nested_rc" -eq 0 ] && [ -e "$nested_marker" ] &&
   grep -q 'cap.sh: group=' "$tmp/nested.err" &&
   ! grep -q 'heavy-session lock busy' "$tmp/nested.err"; then
  ok "case C: nested cap.sh allowed under the outer active session"
else
  no "case C: rc=$nested_rc ran=$([ -e "$nested_marker" ] && echo yes || echo no) nested_err=[$(cat "$tmp/nested.err")] outer_err=[$(cat "$tmp/outer.err")]"
fi

# D. mkdir fallback cleans up a stale lock directory left by a dead PID.
if [ -e "$lockdir" ]; then
  no "case D: pre-existing $lockdir before fallback test"
else
  sh -c 'exit 0'
  dead_pid=$!
  wait "$dead_pid" 2>/dev/null || true
  mkdir -p "$lockdir"
  printf '%s\n' "$dead_pid" > "$lockdir/pid"
  test_owns_lockdir=1
  stale_ran="$tmp/stale_ran"
  env "${cap_env[@]}" CAP_GUARD_FORCE_MKDIR_LOCK=1 tools/cap.sh 1G -- touch "$stale_ran" \
    >"$tmp/stale.out" 2>"$tmp/stale.err"
  stale_rc=$?
  if [ "$stale_rc" -eq 0 ] && [ -e "$stale_ran" ] && [ ! -d "$lockdir" ]; then
    ok "case D: mkdir fallback removed stale lock (dead pid $dead_pid) and ran"
    test_owns_lockdir=0
  else
    no "case D: rc=$stale_rc ran=$([ -e "$stale_ran" ] && echo yes || echo no) lockdir=$([ -d "$lockdir" ] && echo present || echo absent) err=[$(cat "$tmp/stale.err")]"
  fi
fi

# E. mkdir fallback refuses while another live PID holds the lock.
if [ -d "$lockdir" ]; then
  no "case E: unexpected $lockdir before mkdir busy test"
else
  started2="$tmp/started2"
  should_not_run="$tmp/should_not_run"
  env "${cap_env[@]}" CAP_GUARD_FORCE_MKDIR_LOCK=1 tools/cap.sh --timeout 15 1G -- \
    bash -c 'touch "$1"; sleep 1' _ "$started2" \
    >"$tmp/mfirst.out" 2>"$tmp/mfirst.err" &
  holder_pid=$!
  test_owns_lockdir=1
  if wait_for_file "$started2"; then
    env "${cap_env[@]}" CAP_GUARD_FORCE_MKDIR_LOCK=1 tools/cap.sh 1G -- \
      touch "$should_not_run" \
      >"$tmp/msecond.out" 2>"$tmp/msecond.err"
    msecond_rc=$?
    msecond_err="$(cat "$tmp/msecond.err")"
    if [ "$msecond_rc" -ne 0 ] &&
       printf '%s\n' "$msecond_err" | grep -q 'heavy-session lock busy' &&
       [ ! -e "$should_not_run" ]; then
      ok "case E: mkdir fallback refused concurrent session (rc=$msecond_rc)"
    else
      no "case E: rc=$msecond_rc ran=$([ -e "$should_not_run" ] && echo yes || echo no) err=[$msecond_err]"
    fi
  else
    no "case E: mkdir holder never started"
  fi
  wait "$holder_pid"
  mfirst_rc=$?
  holder_pid=""
  if [ "$mfirst_rc" -eq 0 ] && [ ! -d "$lockdir" ]; then
    ok "case E: mkdir lock released after holder completed"
    test_owns_lockdir=0
  else
    no "case E: holder rc=$mfirst_rc lockdir=$([ -d "$lockdir" ] && echo present || echo absent) err=[$(cat "$tmp/mfirst.err")]"
  fi
fi

printf '\ncap_heavy_lock tests: %s passed, %s failed\n' "$pass" "$fail"
if [ "$fail" -ne 0 ]; then
  exit 1
fi
echo "ALL PASS"
exit 0
