#!/usr/bin/env bash
# cap.sh -- run a command under a hard address-space cap.
#
# Tekmerion rule (AGENTS.md §7a): anything that can allocate more than a few GB
# (HOL Light proof builds, native compilation, full sweeps) MUST run through
# this wrapper. Three OOM crashes came from running proof builds uncapped; the
# cap makes such a failure local to the child instead of the whole machine.
#
# Usage: tools/cap.sh [--no-rlimit] [--timeout <secs>] <MEM> -- <command> [args...]
#        tools/cap.sh --no-rlimit --policy reserve [--reserve <MEM>]
#                     [--margin <MEM>] [--exclusive-host --exclusive-intent <text>]
#                     [--baseline-pid <pid>]... <MEM> -- <command> [args...]
#   e.g. tools/cap.sh 16G -- make -j1 HOLDIR=... curve25519/bignum_add_p25519.correct
#        tools/cap.sh --timeout 600 16G -- make -j1 HOLDIR=... <target>.correct
#
# MEM remains explicit and required (it is the preflight cap and, in normal
# mode, the RLIMIT_AS value). The standard heavy-run default is 16G
# (decision 0010); callers pass it explicitly so every run records its cap.
#
# OPT-IN VALIDATED RESERVE POLICY (decision 0027)
#   The default preflight remains the legacy 3x rule below. Passing
#   `--policy reserve` (or CAP_GUARD_POLICY=reserve) opts into the validated
#   reserve model: MemAvailable >= cap + explicit host reserve (default 8G,
#   `--reserve <MEM>`), aggregate cgroup v2 containment (requires the
#   cgroup-only contract from tools/cap_rss.sh, verified memory controller and
#   readable memory.current), and a PSI full/some gate. It never claims that a
#   cgroup caps system-wide memory. `--exclusive-host` additionally requires
#   explicit `--exclusive-intent <text>`, the single heavy-session lock held,
#   swap off, no competing process at/above the heavy threshold (1 GiB PSS or
#   RSS fallback; declare an interactive baseline with `--baseline-pid`), and
#   MemAvailable >= cap + explicit margin (default = reserve). Unknown state is
#   refused. See the native `mem_policy` tool (`src/bin/mem_policy.rs`) and
#   decision 0027.
#
# CAP_GUARD_OVERRIDE=1 is a documented TEST-ONLY override of the legacy 3x
# preflight only; it is refused in the validated/exclusive modes.
#
# --no-rlimit (explicit cgroup-only mode, decision 0026):
#   The single-heavy-session lock, the 3x availability preflight (against
#   <MEM>), the group timeout/kill and reporting are unchanged, but no
#   `ulimit -v` / RLIMIT_AS is applied to the child. This mode is used by
#   `tools/cap_rss.sh`'s standalone re-exec path so that the outer cgroup v2
#   `memory.max` is the ONLY memory limit when cap_rss.sh is in charge. It is
#   also honoured via a documented inherited environment contract that
#   cap_rss.sh exports inside its verified cgroup scope:
#     TEKMERION_CAP_CGROUP_ONLY=1
#     TEKMERION_CAP_CGROUP_REPO=<repository root>
#     TEKMERION_CAP_CGROUP_OWNER_PID=<cap_rss inner shell pid, an ancestor>
#   cap.sh treats the invocation as cgroup-only only when the marker is `1`,
#   the repository matches, and the owner PID is alive and an ancestor of this
#   cap.sh process. This makes nested `cap.sh` calls inside the captured
#   command (for example the sealed capture driver's builds and cold kernel)
#   honour the cgroup-only contract without silently disabling RLIMIT_AS for
#   normal cap.sh invocations. Normal cap.sh calls (no --no-rlimit and no valid
#   inherited contract) keep RLIMIT_AS exactly as before.
#
# WHAT IS GUARANTEED
#   * Per process (normal mode). Every process in the tree inherits
#     RLIMIT_AS = <MEM> via `ulimit -v`, so no single process can exceed the
#     limit. The mechanism was verified to bite on this host. In cgroup-only
#     mode this guarantee is intentionally replaced by the outer cgroup v2
#     `memory.max` enforced by tools/cap_rss.sh (no RLIMIT_AS is set).
#   * One group, one kill. The command runs in its own session/process group
#     (`setsid`). With --timeout the whole group receives TERM and then KILL on
#     expiry, not just the leaf. Without --timeout the group is still isolated,
#     but nothing kills it for you.
#
# WHAT IS NOT GUARANTEED
#   * Aggregate memory of the tree. RLIMIT_AS is per-process: a tree of N
#     processes can still consume about N * <MEM>. There is no aggregate cap
#     here. cgroups would provide one, but on this host `systemd-run -p
#     MemoryMax=` is accepted and not applied (verified: the scope reports
#     MemoryMax=infinity and a 2 GB allocation succeeds under a 256 M setting),
#     so the cgroup route is unavailable. The group kill is the strongest
#     available "stop the whole tree" mechanism, and it is time-based, not
#     memory-based. A descendant that deliberately starts its own session
#     (`setsid`) leaves the group, so neither the group kill nor the group RSS
#     sample includes it; common build tools do not do this.
#
# REPORTING
#   A single summary line is printed on stderr:
#     cap.sh: group=<pgid> rc=<rc> sampled_group_peak_rss_kb=<n> max_process_vmhwm_kb=<n> elapsed_s=<s>
#   The prefix through `max_process_vmhwm_kb=<n>` is unchanged, so existing
#   parsers (for example the native `re_adjudicate` binary) still match it.
#   `elapsed_s` is
#   the wall time of this invocation from wrapper start to child completion,
#   formatted to three decimal places.
#   `sampled_group_peak_rss_kb` is the maximum, over samples (0.5 s), of the sum
#   of RSS for processes in the command's process subtree (the group leader
#   recorded as <pgid>, every process whose PGID is <pgid>, and every
#   descendant by parent/child chain, including descendants that start a new
#   session such as a nested `tools/cap.sh`). Earlier versions matched only
#   PGID and therefore missed nested `setsid` workloads (e.g. reporting ~71 MB
#   while the cgroup peak was ~21 GiB). It can still miss a short peak or a
#   descendant orphaned to init after its parent exits. The per-process
#   `VmHWM` high-water mark is exact for processes observed alive.
#   `/usr/bin/time -v` is ABSENT on this host; where it exists it reports the
#   direct child's `ru_maxrss`, not the tree's, so it is never treated as tree
#   accounting.
#
#   If the caller sets TEKMERION_CAP_LEDGER=<file>, one JSONL record is appended
#   for this invocation (parent directories are created):
#     {"elapsed_s":<s>,"epoch_s":<s>,"group":<pgid|null>,"max_process_vmhwm_kb":<n>,"rc":<rc>,"sampled_group_peak_rss_kb":<n>}
#   The path is caller-supplied and no command text or environment is recorded.
#   the native `session_budget` binary reads such a ledger and emits the session
#   count and
#   elapsed total for a receipt.
#
# SINGLE HEAVY-SESSION LOCK
#   At most one capped heavy session may run at a time for this repository.
#   `flock -n` on `.bench/.heavy.lock` (or, when `flock` is absent or
#   CAP_GUARD_FORCE_MKDIR_LOCK=1, an atomic `mkdir .bench/.heavy.lock.d` with a
#   PID file and stale-PID cleanup) guards the session. A concurrent second
#   invocation refuses before launching anything with exit status 75 and a
#   clear `heavy-session lock busy` message. A nested `cap.sh` invoked by the
#   already-running capped tree reuses the outer session lock (identified by
#   TEKMERION_CAP_LOCK_OWNER_PID/TEKMERION_CAP_LOCK_REPO and ancestor check),
#   so existing wrapper chains such as `cap.sh -- sealed_capture.sh` (which
#   calls `cap.sh` internally) keep working without opening a second session.
#   The lock file descriptor is closed in the child so descendants cannot keep
#   the lock after this wrapper exits.
#
# PREFLIGHT MEMORY AVAILABILITY
#   Before launching, available memory is read from `free -g` (or /proc/meminfo
#   MemAvailable as fallback). If available < 3 x requested cap (AGENTS.md §7a;
#   the same safety factor as tools/mem_guard.sh), the wrapper refuses with
#   exit status 3 and runs nothing. The decision is printed on stderr as
#   `cap.sh: preflight memory available_gb=... requested_cap_kb=...
#   required_available_kb=... safety_factor=3 verdict=<allow|refuse|override_allow>
#   override=<0|1>`. Tests may substitute `CAP_GUARD_FREE=<cmd>` (invoked with
#   `-g`, like tools/mem_guard.sh's MEMGUARD_FREE). `CAP_GUARD_OVERRIDE=1` is a
#   documented TEST-ONLY override of the memory preflight; it never bypasses
#   the heavy-session lock.
#
# Enforcement is RLIMIT_AS via `ulimit -v`. Fail-closed: bad arguments or a
# missing mechanism exit non-zero and run nothing. A raised cap is a decision,
# recorded in the brief that asks for it -- never a convenience.

set -u

start_ns=$(date +%s%N 2>/dev/null || true)
case "${start_ns:-}" in
  ''|*[!0-9]*) start_ns="" ;;
  *) ;;
esac

usage() {
  echo "usage: tools/cap.sh [--no-rlimit] [--timeout <secs>] <MEM> -- <command> [args...]" >&2
  echo "  MEM is e.g. 512M, 8G, 16G (suffix K/M/G, optional trailing B)" >&2
  echo "  --timeout <secs> kills the command's whole process group on expiry" >&2
  echo "  --no-rlimit skips ulimit -v/RLIMIT_AS (cgroup-only mode for tools/cap_rss.sh)" >&2
  echo "  --policy reserve opts into the validated reserve model (decision 0027)" >&2
  echo "  --reserve <MEM> explicit host safety reserve (default 8G; reserve policy)" >&2
  echo "  --exclusive-host requires lock, swap off, no competitor, intent, margin" >&2
  echo "  --exclusive-intent <text> explicit exclusive-host intent (required)" >&2
  echo "  --margin <MEM> explicit exclusive-host margin (default = reserve)" >&2
  echo "  --baseline-pid <pid> declare an interactive baseline PID (exclusive mode)" >&2
  exit 2
}

timeout_secs=""
no_rlimit_flag=0
policy="${CAP_GUARD_POLICY:-legacy}"
policy_set=0
if [ -n "${CAP_GUARD_POLICY:-}" ]; then
  policy_set=1
fi
reserve_spec="${CAP_GUARD_RESERVE:-}"
margin_spec="${CAP_GUARD_MARGIN:-}"
exclusive_host=0
if [ "${CAP_GUARD_EXCLUSIVE_HOST:-0}" = "1" ]; then
  exclusive_host=1
fi
exclusive_intent="${CAP_GUARD_EXCLUSIVE_INTENT:-}"
baseline_pids=()
while [ "$#" -gt 0 ]; do
  case "$1" in
    --no-rlimit)
      no_rlimit_flag=1
      shift
      ;;
    --timeout)
      [ "$#" -ge 2 ] || usage
      timeout_secs="$2"
      shift 2
      ;;
    --timeout=*)
      timeout_secs="${1#--timeout=}"
      shift
      ;;
    --policy)
      [ "$#" -ge 2 ] || usage
      policy="$2"
      policy_set=1
      shift 2
      ;;
    --policy=*)
      policy="${1#--policy=}"
      policy_set=1
      shift
      ;;
    --reserve)
      [ "$#" -ge 2 ] || usage
      reserve_spec="$2"
      shift 2
      ;;
    --reserve=*)
      reserve_spec="${1#--reserve=}"
      shift
      ;;
    --margin)
      [ "$#" -ge 2 ] || usage
      margin_spec="$2"
      shift 2
      ;;
    --margin=*)
      margin_spec="${1#--margin=}"
      shift
      ;;
    --exclusive-host)
      exclusive_host=1
      shift
      ;;
    --exclusive-intent)
      [ "$#" -ge 2 ] || usage
      exclusive_intent="$2"
      shift 2
      ;;
    --exclusive-intent=*)
      exclusive_intent="${1#--exclusive-intent=}"
      shift
      ;;
    --baseline-pid)
      [ "$#" -ge 2 ] || usage
      baseline_pids+=("$2")
      shift 2
      ;;
    --baseline-pid=*)
      baseline_pids+=("${1#--baseline-pid=}")
      shift
      ;;
    --)
      shift
      break
      ;;
    -*)
      echo "cap.sh: unknown option '$1'" >&2
      usage
      ;;
    *)
      break
      ;;
  esac
done

case "$policy" in
  legacy|reserve) ;;
  *)
    echo "cap.sh: bad --policy '$policy' (expected legacy or reserve)" >&2
    exit 2
    ;;
esac
if [ "$exclusive_host" -eq 1 ]; then
  if [ "$policy" = "legacy" ] && [ "$policy_set" -eq 1 ]; then
    echo "cap.sh: --exclusive-host requires --policy reserve (or omit --policy)" >&2
    exit 2
  fi
  policy="reserve"
fi
if [ "$policy" = "legacy" ] && {
  [ -n "$reserve_spec" ] || [ -n "$margin_spec" ] ||
  [ "$exclusive_host" -eq 1 ] || [ -n "$exclusive_intent" ] ||
  [ "${#baseline_pids[@]}" -gt 0 ];
}; then
  echo "cap.sh: --reserve/--margin/--exclusive-host/--exclusive-intent/--baseline-pid require policy=reserve" >&2
  exit 2
fi

[ "$#" -ge 3 ] || usage
mem="$1"
shift
[ "$1" = "--" ] || usage
shift

case "$timeout_secs" in
  '') ;;
  *[!0-9]*)
    echo "cap.sh: bad timeout '$timeout_secs' (integer seconds)" >&2
    exit 2
    ;;
  *)
    [ "$timeout_secs" -gt 0 ] || {
      echo "cap.sh: timeout must be positive" >&2
      exit 2
    }
    ;;
esac

num=$(printf '%s' "$mem" | sed 's/[BbKkMmGg]*$//')
unit=$(printf '%s' "$mem" | sed 's/^[0-9]*//' | tr 'A-Z' 'a-z' | sed 's/b$//')
case "$num" in ''|*[!0-9]*) echo "cap.sh: bad memory limit '$mem'" >&2; exit 2 ;; esac
case "$unit" in
  ''|k) kb=$((num)) ;;
  m) kb=$((num * 1024)) ;;
  g) kb=$((num * 1024 * 1024)) ;;
  *) echo "cap.sh: bad memory unit in '$mem'" >&2; exit 2 ;;
esac
[ "$kb" -gt 0 ] || { echo "cap.sh: limit must be positive" >&2; exit 2; }

parse_policy_mem_kb() {
  spec="$1"
  label="$2"
  pnum=$(printf '%s' "$spec" | sed 's/[BbKkMmGg]*$//')
  punit=$(printf '%s' "$spec" | sed 's/^[0-9]*//' | tr 'A-Z' 'a-z' | sed 's/b$//')
  case "$pnum" in
    ''|*[!0-9]*)
      echo "cap.sh: bad $label memory limit '$spec'" >&2
      exit 2
      ;;
  esac
  case "$punit" in
    ''|k) printf '%s' "$pnum" ;;
    m) printf '%s' "$((pnum * 1024))" ;;
    g) printf '%s' "$((pnum * 1024 * 1024))" ;;
    *)
      echo "cap.sh: bad memory unit in $label '$spec'" >&2
      exit 2
      ;;
  esac
}

reserve_kb=""
if [ -n "$reserve_spec" ]; then
  reserve_kb="$(parse_policy_mem_kb "$reserve_spec" --reserve)" || exit 2
  [ "$reserve_kb" -gt 0 ] || { echo "cap.sh: --reserve must be positive" >&2; exit 2; }
fi
margin_kb=""
if [ -n "$margin_spec" ]; then
  margin_kb="$(parse_policy_mem_kb "$margin_spec" --margin)" || exit 2
  [ "$margin_kb" -gt 0 ] || { echo "cap.sh: --margin must be positive" >&2; exit 2; }
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
heavy_lock_file="$repo_root/.bench/.heavy.lock"
heavy_lock_dir="$repo_root/.bench/.heavy.lock.d"
lock_held=""
lock_mode=""
tmpdir=""

release_lock() {
  if [ -z "$lock_held" ]; then
    return 0
  fi
  case "$lock_mode" in
    flock)
      flock -u 9 2>/dev/null || true
      exec 9>&- || true
      ;;
    mkdir)
      if [ -d "$heavy_lock_dir" ]; then
        lock_owner="$(cat "$heavy_lock_dir/pid" 2>/dev/null || true)"
        if [ "$lock_owner" = "$$" ]; then
          rm -rf "$heavy_lock_dir" 2>/dev/null || true
        fi
      fi
      ;;
  esac
  lock_held=""
  lock_mode=""
}

cleanup() {
  if [ -n "$tmpdir" ]; then
    rm -rf "$tmpdir"
  fi
  release_lock
}
trap cleanup EXIT

is_ancestor() {
  local target="$1" cur="$$" i=0 parent=""
  while [ "$i" -lt 200 ]; do
    parent="$(ps -o ppid= -p "$cur" 2>/dev/null | tr -d '[:space:]')"
    case "$parent" in ''|*[!0-9]*) return 1 ;; esac
    [ "$parent" -le 1 ] && return 1
    [ "$parent" -eq "$target" ] && return 0
    cur="$parent"
    i=$((i + 1))
  done
  return 1
}

# ---- cgroup-only mode (tools/cap_rss.sh in charge) -------------------------
# Explicit --no-rlimit, or a valid inherited contract from the verified
# cap_rss.sh cgroup scope. A normal cap.sh invocation sets neither and keeps
# RLIMIT_AS exactly as before.
no_rlimit=0
cgroup_containment=0
if [ "$no_rlimit_flag" -eq 1 ]; then
  no_rlimit=1
  if [ "${TEKMERION_CAP_RSS_PENDING:-0}" = "1" ]; then
    cgroup_containment=1
  fi
fi
if [ "$no_rlimit" -eq 0 ]; then
  cg_only_owner="${TEKMERION_CAP_CGROUP_OWNER_PID:-}"
  case "$cg_only_owner" in
    ''|*[!0-9]*) ;;
    *)
      if [ "${TEKMERION_CAP_CGROUP_ONLY:-0}" = "1" ] &&
         [ "${TEKMERION_CAP_CGROUP_REPO:-}" = "$repo_root" ] &&
         kill -0 "$cg_only_owner" 2>/dev/null &&
         is_ancestor "$cg_only_owner"; then
        no_rlimit=1
        cgroup_containment=1
      fi
      ;;
  esac
fi

# ---- single heavy-session lock --------------------------------------------
mkdir -p "$repo_root/.bench" 2>/dev/null || {
  echo "cap.sh: cannot create lock directory $repo_root/.bench; refusing to run without a heavy-session lock" >&2
  exit 3
}

lock_nested=0
owner_pid="${TEKMERION_CAP_LOCK_OWNER_PID:-}"
case "$owner_pid" in
  ''|*[!0-9]*) ;;
  *)
    if [ "${TEKMERION_CAP_LOCK_REPO:-}" = "$repo_root" ] &&
       kill -0 "$owner_pid" 2>/dev/null &&
       is_ancestor "$owner_pid"; then
      lock_nested=1
      lock_mode="nested"
    fi
    ;;
esac

if [ "$lock_nested" -eq 0 ]; then
  if [ "${CAP_GUARD_FORCE_MKDIR_LOCK:-0}" = "1" ] || ! command -v flock >/dev/null 2>&1; then
    lock_try=0
    while [ "$lock_try" -lt 5 ]; do
      if mkdir "$heavy_lock_dir" 2>/dev/null; then
        printf '%s\n' "$$" > "$heavy_lock_dir/pid" 2>/dev/null || true
        lock_held=1
        lock_mode="mkdir"
        break
      fi
      holder="$(cat "$heavy_lock_dir/pid" 2>/dev/null || true)"
      case "$holder" in
        ''|*[!0-9]*)
          sleep 0.1
          lock_try=$((lock_try + 1))
          ;;
        *)
          if kill -0 "$holder" 2>/dev/null; then
            echo "cap.sh: heavy-session lock busy: $heavy_lock_dir is held by pid $holder; refusing to launch (one heavy session at a time)" >&2
            exit 75
          fi
          rm -rf "$heavy_lock_dir" 2>/dev/null || true
          lock_try=$((lock_try + 1))
          ;;
      esac
    done
    if [ "$lock_held" != "1" ]; then
      holder="$(cat "$heavy_lock_dir/pid" 2>/dev/null || true)"
      echo "cap.sh: heavy-session lock busy: $heavy_lock_dir is held (pid ${holder:-unknown}); refusing to launch (one heavy session at a time)" >&2
      exit 75
    fi
  else
    exec 9>>"$heavy_lock_file" || {
      echo "cap.sh: cannot open heavy-session lock $heavy_lock_file; refusing to run" >&2
      exit 3
    }
    if ! flock -n 9; then
      exec 9>&- || true
      echo "cap.sh: heavy-session lock busy: $heavy_lock_file is held by another capped run; refusing to launch (one heavy session at a time)" >&2
      exit 75
    fi
    lock_held=1
    lock_mode="flock"
  fi
fi

# ---- preflight memory availability ----------------------------------------
if [ "$policy" = "reserve" ]; then
  if [ "${CAP_GUARD_OVERRIDE:-0}" = "1" ]; then
    echo "cap.sh: REFUSE: CAP_GUARD_OVERRIDE=1 is not honored in validated/exclusive memory policy; refusing to launch" >&2
    exit 3
  fi
  if [ "$cgroup_containment" -ne 1 ]; then
    echo "cap.sh: REFUSE: policy=reserve requires cgroup-only containment from tools/cap_rss.sh (aggregate cgroup v2 memory.max); refusing to launch" >&2
    exit 3
  fi
  policy_helper="$repo_root/target/release/mem_policy"
  [ -x "$policy_helper" ] || policy_helper="$repo_root/target/debug/mem_policy"
  if [ ! -x "$policy_helper" ]; then
    echo "cap.sh: REFUSE: validated memory policy requires the native mem_policy binary (cargo build --offline --bin mem_policy); refusing to launch" >&2
    exit 3
  fi
  policy_args=("$policy_helper" check --policy reserve --cap-kb "$kb" --cgroup-only --exclude-pid "$$" --lock-file "$heavy_lock_file" --lock-dir "$heavy_lock_dir")
  if [ -n "$reserve_kb" ]; then
    policy_args+=(--reserve-kb "$reserve_kb")
  fi
  if [ -n "$margin_kb" ]; then
    policy_args+=(--margin-kb "$margin_kb")
  fi
  if [ "$exclusive_host" -eq 1 ]; then
    policy_args+=(--exclusive-host)
    if [ -n "$exclusive_intent" ]; then
      policy_args+=(--exclusive-intent "$exclusive_intent")
    fi
  fi
  for pid in "${baseline_pids[@]}"; do
    policy_args+=(--baseline-pid "$pid")
  done
  "${policy_args[@]}" >&2
  policy_rc=$?
  if [ "$policy_rc" -ne 0 ]; then
    case "$policy_rc" in
      2) exit 2 ;;
      *) exit 3 ;;
    esac
  fi
else
guard_free_cmd="${CAP_GUARD_FREE:-free}"
available_kb=""
available_gb=""
if command -v "$guard_free_cmd" >/dev/null 2>&1; then
  guard_free_out="$("$guard_free_cmd" -g 2>/dev/null || true)"
  if printf '%s\n' "$guard_free_out" | sed -n '1p' | grep -q 'available'; then
    guard_avail_gb="$(printf '%s\n' "$guard_free_out" | awk '$1=="Mem:" { print $NF; exit }')"
    case "$guard_avail_gb" in
      ''|*[!0-9]*) : ;;
      *) available_gb="$guard_avail_gb"; available_kb=$((available_gb * 1024 * 1024)) ;;
    esac
  fi
fi
if [ -z "$available_kb" ] && [ -r /proc/meminfo ]; then
  guard_avail_kb="$(awk '/^MemAvailable:/ { print $2; exit }' /proc/meminfo 2>/dev/null || true)"
  case "$guard_avail_kb" in
    ''|*[!0-9]*) : ;;
    *) available_kb="$guard_avail_kb"; available_gb=$((available_kb / 1024 / 1024)) ;;
  esac
fi

guard_safety_factor=3
guard_need_kb=$((kb * guard_safety_factor))
guard_override=0
if [ "${CAP_GUARD_OVERRIDE:-0}" = "1" ]; then
  guard_override=1
fi

if [ -z "$available_kb" ]; then
  if [ "$guard_override" -eq 1 ]; then
    echo "cap.sh: WARNING: CAP_GUARD_OVERRIDE=1 skips the memory-availability preflight (test-only)" >&2
    echo "cap.sh: preflight memory available_gb=unknown requested_cap_kb=$kb required_available_kb=$guard_need_kb safety_factor=$guard_safety_factor verdict=override_allow override=1" >&2
  else
    echo "cap.sh: REFUSE: cannot determine available memory (no usable free -g and no /proc/meminfo MemAvailable); refusing to launch" >&2
    echo "cap.sh: preflight memory available_gb=unknown requested_cap_kb=$kb required_available_kb=$guard_need_kb safety_factor=$guard_safety_factor verdict=refuse override=0" >&2
    exit 3
  fi
elif [ "$available_kb" -lt "$guard_need_kb" ]; then
  if [ "$guard_override" -eq 1 ]; then
    echo "cap.sh: WARNING: CAP_GUARD_OVERRIDE=1 skips the memory-availability preflight (available=${available_gb}G < required=$guard_need_kb kB; test-only)" >&2
    echo "cap.sh: preflight memory available_gb=$available_gb requested_cap_kb=$kb required_available_kb=$guard_need_kb safety_factor=$guard_safety_factor verdict=override_allow override=1" >&2
  else
    echo "cap.sh: REFUSE: available=${available_gb}G (${available_kb} kB) < ${guard_safety_factor}x requested cap (${kb} kB; need ${guard_need_kb} kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)" >&2
    echo "cap.sh: preflight memory available_gb=$available_gb requested_cap_kb=$kb required_available_kb=$guard_need_kb safety_factor=$guard_safety_factor verdict=refuse override=0" >&2
    exit 3
  fi
else
  echo "cap.sh: preflight memory available_gb=$available_gb requested_cap_kb=$kb required_available_kb=$guard_need_kb safety_factor=$guard_safety_factor verdict=allow override=$guard_override" >&2
fi
fi

# Sanity: prove the mechanism works in this shell before trusting it. In
# cgroup-only mode RLIMIT_AS is intentionally not applied (the outer cgroup v2
# memory.max is the sole memory limit).
if [ "$no_rlimit" -eq 1 ]; then
  echo "cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied (memory is enforced by the outer cgroup v2 memory.max)" >&2
else
  if ! ( ulimit -v "$kb" 2>/dev/null ); then
    echo "cap.sh: cannot set RLIMIT_AS to ${kb}K; refusing to run uncapped" >&2
    exit 3
  fi
fi

command -v setsid >/dev/null 2>&1 || {
  echo "cap.sh: setsid not found; refusing to run without group isolation" >&2
  exit 3
}

tmpdir="$(mktemp -d "${TMPDIR:-/tmp}/cap.XXXXXX")" || {
  echo "cap.sh: cannot create a temporary directory" >&2
  exit 3
}
pgfile="$tmpdir/pgid"
flagfile="$tmpdir/timedout"
peakfile="$tmpdir/peak"
hwmfile="$tmpdir/hwm"
: > "$peakfile"
: > "$hwmfile"

pgid=""
on_signal() {
  if [ -n "$pgid" ]; then
    kill -TERM -- "-$pgid" 2>/dev/null || true
  fi
  exit 130
}
trap on_signal INT TERM

# New session => new process group. `setsid -w` waits for the command even if
# setsid itself had to fork. The inner shell records its own PGID before it
# execs the command; every descendant inherits both the group and RLIMIT_AS.
# Keep the caller's stdin when it is open (an async command would otherwise get
# /dev/null); fall back to /dev/null rather than failing on a closed fd 0.
# Close the lock fd 9 in the child so descendants cannot keep the lock alive.
if [ "$lock_held" = "1" ]; then
  export TEKMERION_CAP_LOCK_OWNER_PID="$$" TEKMERION_CAP_LOCK_REPO="$repo_root"
fi
if [ -e /dev/fd/0 ]; then
  setsid -w bash -c '
    pgfile=$1; kb=$2; no_rlimit=$3; shift 3
    exec 9>&- || true
    echo "$BASHPID" > "$pgfile"
    if [ "$no_rlimit" = "1" ]; then
      :
    else
      ulimit -v "$kb" || { echo "cap.sh: ulimit failed" >&2; exit 3; }
    fi
    exec "$@"
  ' _ "$pgfile" "$kb" "$no_rlimit" "$@" 0<&0 &
else
  setsid -w bash -c '
    pgfile=$1; kb=$2; no_rlimit=$3; shift 3
    exec 9>&- || true
    echo "$BASHPID" > "$pgfile"
    if [ "$no_rlimit" = "1" ]; then
      :
    else
      ulimit -v "$kb" || { echo "cap.sh: ulimit failed" >&2; exit 3; }
    fi
    exec "$@"
  ' _ "$pgfile" "$kb" "$no_rlimit" "$@" </dev/null &
fi
child=$!

tries=0
while [ ! -s "$pgfile" ] && [ "$tries" -lt 100 ]; do
  kill -0 "$child" 2>/dev/null || break
  sleep 0.02
  tries=$((tries + 1))
done
if [ -s "$pgfile" ]; then
  pgid="$(cat "$pgfile")"
fi

# Sample the group's RSS and each member's VmHWM. Sampling cannot prove the
# absence of a shorter peak; the labels say "sampled" for that reason.
sampler=""
if [ -n "$pgid" ]; then
  (
    # Do not inherit the caller's stdout/stderr: a background subshell that
    # outlives the command would hold the caller's pipe open and delay EOF
    # until it exits. That inflated every wall-clock measured through a pipe.
    exec >/dev/null 2>&1
    exec 9>&- || true
    peak=0
    hwm=0
    while kill -0 "$pgid" 2>/dev/null; do
      sample=$(ps -eo pid=,ppid=,pgid=,rss= 2>/dev/null |
        awk -v g="$pgid" '
          { pid[NR]=$1; par[$1]=$2; ppg[$1]=$3; rss[$1]=$4; n=NR }
          END {
            sum=0; pids="";
            for (i=1; i<=n; i++) {
              p=pid[i]; q=p; steps=0; intree=(p==g);
              while (!intree && q>1 && steps<256) {
                q=par[q]+0;
                if (q==0) break;
                if (q==g) intree=1;
                steps++
              }
              if (intree || ppg[p]==g) {
                sum += rss[p] + 0;
                pids = pids " " p
              }
            }
            print sum;
            print pids
          }')
      rss=$(printf '%s\n' "$sample" | sed -n '1p')
      pids=$(printf '%s\n' "$sample" | sed -n '2p')
      [ -n "$rss" ] || rss=0
      if [ "$rss" -gt "$peak" ]; then peak="$rss"; fi
      for p in $pids; do
        h=$(awk '/^VmHWM:/ {print $2}' "/proc/$p/status" 2>/dev/null)
        if [ -n "$h" ] && [ "$h" -gt "$hwm" ]; then hwm="$h"; fi
      done
      printf '%s\n' "$peak" > "$peakfile"
      printf '%s\n' "$hwm" > "$hwmfile"
      sleep 0.5
    done
  ) &
  sampler=$!
fi

# Timeout: signal the whole group, then escalate. The flag records that the
# expiry happened, so the final status is 124 even if the child exited on TERM.
wd=""
if [ -n "$timeout_secs" ] && [ -n "$pgid" ]; then
  (
    # Same reason as the sampler: the watchdog's `sleep` must not keep the
    # caller's pipe open after the command has finished.
    exec >/dev/null 2>&1
    exec 9>&- || true
    sleep "$timeout_secs"
    : > "$flagfile"
    kill -TERM -- "-$pgid" 2>/dev/null || true
    sleep 1
    kill -KILL -- "-$pgid" 2>/dev/null || true
  ) &
  wd=$!
fi

rc=0
wait "$child" || rc=$?

if [ -n "$wd" ]; then
  if [ -f "$flagfile" ]; then
    wait "$wd" 2>/dev/null || true
  else
    kill "$wd" 2>/dev/null || true
    wait "$wd" 2>/dev/null || true
  fi
fi
if [ -n "$sampler" ]; then
  kill "$sampler" 2>/dev/null || true
  wait "$sampler" 2>/dev/null || true
fi

if [ -f "$flagfile" ]; then
  echo "cap.sh: TIMEOUT after ${timeout_secs}s; process group ${pgid} signalled (TERM then KILL)" >&2
  rc=124
fi

peak=0
hwm=0
[ -s "$peakfile" ] && peak="$(cat "$peakfile")"
[ -s "$hwmfile" ] && hwm="$(cat "$hwmfile")"

end_ns=$(date +%s%N 2>/dev/null || true)
if [ -n "$start_ns" ]; then
  case "${end_ns:-}" in
    ''|*[!0-9]*) elapsed_s="0.000" ;;
    *)
      elapsed_ns=$((end_ns - start_ns))
      [ "$elapsed_ns" -ge 0 ] || elapsed_ns=0
      elapsed_s="$((elapsed_ns / 1000000000)).$(printf '%03d' $(((elapsed_ns % 1000000000) / 1000000)))"
      ;;
  esac
else
  elapsed_s="0.000"
fi
if [ "$no_rlimit" -eq 1 ]; then
  echo "cap.sh: group=${pgid:-none} rc=${rc} sampled_group_peak_rss_kb=${peak:-0} max_process_vmhwm_kb=${hwm:-0} elapsed_s=${elapsed_s} rlimit_as=disabled" >&2
else
  echo "cap.sh: group=${pgid:-none} rc=${rc} sampled_group_peak_rss_kb=${peak:-0} max_process_vmhwm_kb=${hwm:-0} elapsed_s=${elapsed_s}" >&2
fi

if [ -n "${TEKMERION_CAP_LEDGER:-}" ]; then
  ledger="$TEKMERION_CAP_LEDGER"
  ledger_dir="$(dirname "$ledger")"
  if mkdir -p "$ledger_dir" 2>/dev/null; then
    epoch_s="$(date +%s)"
    group_field="${pgid:-null}"
    printf '{"elapsed_s":%s,"epoch_s":%s,"group":%s,"max_process_vmhwm_kb":%s,"rc":%s,"sampled_group_peak_rss_kb":%s}\n' \
      "$elapsed_s" "$epoch_s" "$group_field" "${hwm:-0}" "$rc" "${peak:-0}" \
      >> "$ledger" 2>/dev/null || echo "cap.sh: cannot append to ledger $ledger" >&2
  else
    echo "cap.sh: cannot create ledger directory $ledger_dir" >&2
  fi
fi

exit "$rc"
