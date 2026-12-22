#!/usr/bin/env bash
# cap_rss.sh -- run a command under a cgroup v2 memory.max (RSS) cap.
#
# Tekmerion rule (AGENTS.md §7a, decision 0010, decision 0024, decision 0025):
# a heavy run must not take down the host.  tools/cap.sh caps each process's
# virtual address space (RLIMIT_AS); the OCaml runtime reserves more virtual
# address space than the RSS it touches, so a 2G RLIMIT_AS killed the attempt-2
# kernel while its peak RSS was 1,831,916 kB (< 2,097,152 kB).  This wrapper
# adds the aggregate RSS cap with cgroup v2 `memory.max` in a transient user
# scope:
#
#   systemd-run --user --scope -p MemoryMax=<bytes> -p MemorySwapMax=0 -- ...
#
# Usage:
#   tools/cap_rss.sh [--timeout <secs>] [--as-cap <MEM>] [--cap <MEM>]
#                    [--decision <path>] [--rss-log <path>]
#                    [--policy reserve] [--reserve <MEM>] [--margin <MEM>]
#                    [--exclusive-host --exclusive-intent <text>]
#                    [--baseline-pid <pid>]...
#                    [<RSS_MEM>] -- <command> [args...]
#
#   The legacy 3x availability preflight remains the default. Passing
#   `--policy reserve` (or CAP_GUARD_POLICY=reserve) selects the validated
#   reserve model, and `--exclusive-host` selects fail-closed exclusive-host
#   checking (decision 0027; see the native `mem_policy` tool,
#   `src/bin/mem_policy.rs`). In both opt-in modes
#   the cgroup v2 memory.max/memory.swap.max=0 verification below remains the
#   enforcement boundary; no system-wide memory claim is made.
#
#   RSS_MEM     cgroup memory.max limit, e.g. 6G, 128M.  Default 6G when
#               omitted.  `--cap <MEM>` is an equivalent spelling.  Caps up to
#               16G are allowed by default (decision 0010).  Caps above 16G and
#               up to the hard 28G ceiling are allowed only with
#               `--decision <path>` naming a decision record with a line
#               `authorized-max-gb: <N>` (16 < N <= hard ceiling) that
#               authorizes the requested cap (decision 0025, per-run
#               attempt-2 final run). The default hard ceiling is 28G. It is
#               raised only when the decision record itself contains an
#               explicit `authorized-hard-max-gb: <H>` line (28 < H <= 512;
#               decision 0026 authorizes H=200 for the resource-corrected
#               continuation). Caps above the applicable hard ceiling, invalid
#               limits and missing/malformed decision records are always
#               refused (exit 2).
#   --as-cap    Legacy option accepted for backwards compatibility. It is
#               still validated against the 16G/28G authorization rule, but it
#               no longer applies an RLIMIT_AS limit: when cap_rss.sh is in
#               charge, the cgroup v2 `memory.max` is the sole memory limit
#               (T11.121.2 / decision 0026).
#   --decision  Authorization decision record for a cap above 16G.
#   --rss-log   If set, sample the verified scope cgroup's `memory.current`
#               once per second via the native `rss_sampler` binary to this
#               JSONL path
#               while the command runs.  Sampling is inside the scope and does
#               not alter the measured command; the sampler is stopped before
#               `memory.peak`/`memory.events` are read.  Fail-closed if the
#               cgroup or log path is unavailable.
#   --timeout   forwarded to the outer tools/cap.sh when invoked standalone.
#               When already inside a capped session, the outer cap.sh timeout
#               governs the whole tree.
#
# Integration with tools/cap.sh:
#   When invoked outside an existing capped session, this script re-execs
#   itself through `tools/cap.sh --no-rlimit <RSS_MEM> -- ...`, which supplies
#   the single-heavy-session lock, the 3x memory-availability preflight
#   against <RSS_MEM>, and the wall-clock timeout/group kill.  `--no-rlimit`
#   means NO `ulimit -v` / RLIMIT_AS is applied: when cap_rss.sh is in charge
#   the cgroup v2 `memory.max` (with `memory.swap.max=0`) is the sole memory
#   limit.  Inside the verified scope this script exports the documented
#   inherited contract
#     TEKMERION_CAP_CGROUP_ONLY=1
#     TEKMERION_CAP_CGROUP_REPO=<repo root>
#     TEKMERION_CAP_CGROUP_OWNER_PID=<inner shell pid (an ancestor)>
#   so nested `tools/cap.sh` calls inside the captured command (for example
#   the sealed capture driver's build steps and cold kernel) also skip
#   RLIMIT_AS and report `rlimit_as=disabled`.  Normal `tools/cap.sh` calls
#   without `--no-rlimit` and without that valid inherited contract keep
#   RLIMIT_AS exactly as before.  Prefer invoking cap_rss.sh directly
#   (`tools/cap_rss.sh ... -- ...`).  If cap_rss.sh is nested under a normal
#   `tools/cap.sh` that already applied RLIMIT_AS, that inherited address-space
#   limit cannot be removed; cap_rss.sh warns and still enforces the cgroup
#   cap, and the caller should use standalone cap_rss.sh (or cap.sh
#   --no-rlimit) so the cgroup is the sole memory limit.
#
# Fail-closed guarantees:
#   * Refuses limits above 16G without an authorization decision, above the
#     28G hard maximum, invalid limits, or a missing/malformed decision record
#     (exit 2) and runs nothing.
#   * Refuses when systemd-run/cgroup v2 is unavailable (exit 3) or when the
#     scope's memory.max / memory.swap.max are not the requested values; it
#     never silently falls back to RLIMIT_AS alone.
#   * Refuses before the command if an RSS log was requested but cgroup
#     memory.current is unreadable or the sampler cannot start/verify.
#   * Passes the command's arguments and exit status through unchanged.
#
# Reporting:
#   On stderr, in addition to the outer cap.sh summary line:
#     cap_rss.sh: cgroup=<path> rss_cap_bytes=<n> rss_cap=<spec> rc=<rc>
#       memory.max=<v> memory.swap.max=<v> memory.peak_bytes=<n>
#       memory.peak_kb=<n> memory.events.max=<n> memory.events.oom=<n>
#       memory.events.oom_kill=<n> memory.events.oom_group_kill=<n>
#       rss_log=<path|none> rss_samples=<n> rss_sampler_rc=<n|na>
#       decision=<path|none>
#   `memory.peak` is the cgroup's high-water mark (exact for the whole tree
#   while the scope is alive); `memory.events.oom_kill` counts OOM kills.
#
# Testability seam:
#   CAP_RSS_SYSTEMD_RUN overrides the systemd-run executable (default
#   `systemd-run`).  Setting it to a failing command must make the wrapper
#   refuse without running the wrapped command.

set -u

usage() {
  echo "usage: tools/cap_rss.sh [--timeout <secs>] [--as-cap <MEM>] [--cap <MEM>] [--decision <path>] [--rss-log <path>] [--policy reserve] [--reserve <MEM>] [--margin <MEM>] [--exclusive-host --exclusive-intent <text>] [--baseline-pid <pid>] [<RSS_MEM>] -- <command> [args...]" >&2
  echo "  RSS_MEM is e.g. 6G, 128M (K/M/G suffix; default 6G; maximum 16G normally, up to 28G only with --decision)" >&2
  exit 2
}

timeout_secs=""
as_cap="16G"
cap_spec=""
decision_path=""
rss_log=""
policy="${CAP_GUARD_POLICY:-}"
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
    --timeout)
      [ "$#" -ge 2 ] || usage
      timeout_secs="$2"
      shift 2
      ;;
    --timeout=*)
      timeout_secs="${1#--timeout=}"
      shift
      ;;
    --as-cap)
      [ "$#" -ge 2 ] || usage
      as_cap="$2"
      shift 2
      ;;
    --as-cap=*)
      as_cap="${1#--as-cap=}"
      shift
      ;;
    --cap)
      [ "$#" -ge 2 ] || usage
      cap_spec="$2"
      shift 2
      ;;
    --cap=*)
      cap_spec="${1#--cap=}"
      shift
      ;;
    --decision)
      [ "$#" -ge 2 ] || usage
      decision_path="$2"
      shift 2
      ;;
    --decision=*)
      decision_path="${1#--decision=}"
      shift
      ;;
    --rss-log)
      [ "$#" -ge 2 ] || usage
      rss_log="$2"
      shift 2
      ;;
    --rss-log=*)
      rss_log="${1#--rss-log=}"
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
    -h|--help)
      usage
      ;;
    --)
      shift
      break
      ;;
    -*)
      echo "cap_rss.sh: unknown option '$1'" >&2
      usage
      ;;
    *)
      if [ -z "$cap_spec" ]; then
        cap_spec="$1"
        shift
      else
        echo "cap_rss.sh: unexpected argument '$1'" >&2
        usage
      fi
      ;;
  esac
done

[ -n "$cap_spec" ] || cap_spec="6G"
[ "$#" -ge 1 ] || usage

case "$policy" in
  ''|legacy|reserve) ;;
  *)
    echo "cap_rss.sh: bad --policy '$policy' (expected legacy or reserve)" >&2
    exit 2
    ;;
esac
if [ "$exclusive_host" -eq 1 ]; then
  if [ "$policy" = "legacy" ] && [ "$policy_set" -eq 1 ]; then
    echo "cap_rss.sh: --exclusive-host requires --policy reserve (or omit --policy)" >&2
    exit 2
  fi
  policy="reserve"
fi
if [ -z "$policy" ]; then
  policy="legacy"
fi
if [ "$policy" = "legacy" ] && {
  [ -n "$reserve_spec" ] || [ -n "$margin_spec" ] ||
  [ "$exclusive_host" -eq 1 ] || [ -n "$exclusive_intent" ] ||
  [ "${#baseline_pids[@]}" -gt 0 ];
}; then
  echo "cap_rss.sh: --reserve/--margin/--exclusive-host/--exclusive-intent/--baseline-pid require policy=reserve" >&2
  exit 2
fi

case "$timeout_secs" in
  '') ;;
  *[!0-9]*)
    echo "cap_rss.sh: bad timeout '$timeout_secs' (integer seconds)" >&2
    exit 2
    ;;
  *)
    [ "$timeout_secs" -gt 0 ] || {
      echo "cap_rss.sh: timeout must be positive" >&2
      exit 2
    }
    ;;
esac

if [ -n "$rss_log" ]; then
  case "$rss_log" in
    /*) ;;
    *) rss_log="$PWD/$rss_log" ;;
  esac
fi

# parse_mem <spec> <label> -> sets parsed_kb and parsed_bytes
parse_mem() {
  spec="$1"
  label="$2"
  num=$(printf '%s' "$spec" | sed 's/[BbKkMmGg]*$//')
  unit=$(printf '%s' "$spec" | sed 's/^[0-9]*//' | tr 'A-Z' 'a-z' | sed 's/b$//')
  case "$num" in ''|*[!0-9]*)
    echo "cap_rss.sh: bad $label memory limit '$spec'" >&2
    exit 2
    ;;
  esac
  case "$unit" in
    ''|k) parsed_kb=$((num)) ;;
    m) parsed_kb=$((num * 1024)) ;;
    g) parsed_kb=$((num * 1024 * 1024)) ;;
    *)
      echo "cap_rss.sh: bad memory unit in $label '$spec'" >&2
      exit 2
      ;;
  esac
  [ "$parsed_kb" -gt 0 ] || {
    echo "cap_rss.sh: $label limit must be positive" >&2
    exit 2
  }
  parsed_bytes=$((parsed_kb * 1024))
}

# A cap above the normal 16G maximum (decision 0010) needs an explicit
# authorization decision record with `authorized-max-gb: <N>` (decision 0025).
# The default hard ceiling is 28G. A decision record may raise it only with an
# explicit `authorized-hard-max-gb: <H>` line (28 < H <= 512), e.g. decision
# 0026 for the resource-corrected continuation (H=200); anything malformed or
# above the absolute ceiling is refused fail-closed.
normal_max_gb=16
hard_max_gb=28
absolute_hard_max_gb=512
decision_max_gb=0
if [ -n "$decision_path" ]; then
  if [ ! -f "$decision_path" ] || [ ! -r "$decision_path" ]; then
    echo "cap_rss.sh: REFUSE: decision record '$decision_path' is missing or unreadable; refusing to run" >&2
    exit 2
  fi
  decision_max_gb=$(awk -F: '/^authorized-max-gb:/ { gsub(/[[:space:]]/, "", $2); print $2; exit }' "$decision_path" 2>/dev/null || true)
  case "$decision_max_gb" in
    ''|*[!0-9]*)
      echo "cap_rss.sh: REFUSE: decision record '$decision_path' has no valid 'authorized-max-gb: <N>' line; refusing to run" >&2
      exit 2
      ;;
  esac
  decision_hard_gb=$(awk -F: '/^authorized-hard-max-gb:/ { gsub(/[[:space:]]/, "", $2); print $2; exit }' "$decision_path" 2>/dev/null || true)
  if [ -n "$decision_hard_gb" ]; then
    case "$decision_hard_gb" in
      ''|*[!0-9]*)
        echo "cap_rss.sh: REFUSE: decision record '$decision_path' has a malformed 'authorized-hard-max-gb' line; refusing to run" >&2
        exit 2
        ;;
    esac
    if [ "$decision_hard_gb" -le "$hard_max_gb" ]; then
      echo "cap_rss.sh: REFUSE: decision record '$decision_path' authorized-hard-max-gb=${decision_hard_gb}G must exceed the default ${hard_max_gb}G ceiling; refusing to run" >&2
      exit 2
    fi
    if [ "$decision_hard_gb" -gt "$absolute_hard_max_gb" ]; then
      echo "cap_rss.sh: REFUSE: decision record '$decision_path' authorizes a hard maximum ${decision_hard_gb}G above the absolute ${absolute_hard_max_gb}G maximum; refusing to run" >&2
      exit 2
    fi
    hard_max_gb="$decision_hard_gb"
  fi
  if [ "$decision_max_gb" -gt "$hard_max_gb" ]; then
    echo "cap_rss.sh: REFUSE: decision record '$decision_path' authorizes ${decision_max_gb}G above the hard ${hard_max_gb}G maximum; refusing to run" >&2
    exit 2
  fi
fi

check_limit() {
  label="$1"
  spec="$2"
  bytes="$3"
  if [ "$bytes" -gt $((hard_max_gb * 1024 * 1024 * 1024)) ]; then
    echo "cap_rss.sh: REFUSE: $label $spec exceeds the hard ${hard_max_gb}G maximum (decision 0025; raised only by an explicit authorized-hard-max-gb line in the decision record); refusing to run" >&2
    exit 2
  fi
  if [ "$bytes" -gt $((normal_max_gb * 1024 * 1024 * 1024)) ]; then
    if [ -z "$decision_path" ]; then
      echo "cap_rss.sh: REFUSE: $label $spec exceeds the 16G maximum without an authorization decision; pass --decision <record> (hard maximum ${hard_max_gb}G, decision 0025; raised only by authorized-hard-max-gb); refusing to run" >&2
      exit 2
    fi
    if [ "$bytes" -gt $((decision_max_gb * 1024 * 1024 * 1024)) ]; then
      echo "cap_rss.sh: REFUSE: $label $spec exceeds the ${decision_max_gb}G maximum authorized by decision '$decision_path'; refusing to run" >&2
      exit 2
    fi
  fi
}

parse_mem "$as_cap" "--as-cap"
as_cap_kb="$parsed_kb"
as_cap_bytes="$parsed_bytes"
parse_mem "$cap_spec" "RSS cap"
cap_bytes="$parsed_bytes"
check_limit "--as-cap" "$as_cap" "$as_cap_bytes"
check_limit "RSS cap" "$cap_spec" "$cap_bytes"

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
script_path="$repo_root/tools/$(basename "${BASH_SOURCE[0]}")"
sampler_bin="$repo_root/target/release/rss_sampler"
[ -x "$sampler_bin" ] || sampler_bin="$repo_root/target/debug/rss_sampler"

parse_policy_mem_kb() {
  spec="$1"
  label="$2"
  pnum=$(printf '%s' "$spec" | sed 's/[BbKkMmGg]*$//')
  punit=$(printf '%s' "$spec" | sed 's/^[0-9]*//' | tr 'A-Z' 'a-z' | sed 's/b$//')
  case "$pnum" in
    ''|*[!0-9]*)
      echo "cap_rss.sh: bad $label memory limit '$spec'" >&2
      exit 2
      ;;
  esac
  case "$punit" in
    ''|k) printf '%s' "$pnum" ;;
    m) printf '%s' "$((pnum * 1024))" ;;
    g) printf '%s' "$((pnum * 1024 * 1024))" ;;
    *)
      echo "cap_rss.sh: bad memory unit in $label '$spec'" >&2
      exit 2
      ;;
  esac
}

reserve_kb=""
if [ -n "$reserve_spec" ]; then
  reserve_kb="$(parse_policy_mem_kb "$reserve_spec" --reserve)" || exit 2
  [ "$reserve_kb" -gt 0 ] || { echo "cap_rss.sh: --reserve must be positive" >&2; exit 2; }
fi
margin_kb=""
if [ -n "$margin_spec" ]; then
  margin_kb="$(parse_policy_mem_kb "$margin_spec" --margin)" || exit 2
  [ "$margin_kb" -gt 0 ] || { echo "cap_rss.sh: --margin must be positive" >&2; exit 2; }
fi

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

under_cap=0
owner_pid="${TEKMERION_CAP_LOCK_OWNER_PID:-}"
case "$owner_pid" in
  ''|*[!0-9]*) ;;
  *)
    if [ "${TEKMERION_CAP_LOCK_REPO:-}" = "$repo_root" ] &&
       kill -0 "$owner_pid" 2>/dev/null &&
       is_ancestor "$owner_pid"; then
      under_cap=1
    fi
    ;;
esac

# Standalone: integrate with cap.sh --no-rlimit (heavy lock, 3x preflight,
# timeout/group kill; no RLIMIT_AS — the cgroup memory.max is the only limit).
if [ "$under_cap" -eq 0 ]; then
  [ -x "$repo_root/tools/cap.sh" ] || {
    echo "cap_rss.sh: REFUSE: tools/cap.sh not executable; cannot integrate lock/preflight/timeout" >&2
    exit 3
  }
  # Cgroup-only mode: the preflight cap is the RSS cap, and no RLIMIT_AS is
  # applied by the outer cap.sh (--no-rlimit). The cgroup memory.max is the
  # sole memory limit.
  cap_args=("$repo_root/tools/cap.sh" "--no-rlimit")
  if [ "$policy" = "reserve" ]; then
    cap_args+=(--policy reserve)
    if [ -n "$reserve_spec" ]; then cap_args+=(--reserve "$reserve_spec"); fi
    if [ -n "$margin_spec" ]; then cap_args+=(--margin "$margin_spec"); fi
    if [ "$exclusive_host" -eq 1 ]; then
      cap_args+=(--exclusive-host)
      if [ -n "$exclusive_intent" ]; then cap_args+=(--exclusive-intent "$exclusive_intent"); fi
    fi
    for pid in "${baseline_pids[@]}"; do cap_args+=(--baseline-pid "$pid"); done
  fi
  if [ -n "$timeout_secs" ]; then
    cap_args+=(--timeout "$timeout_secs")
  fi
  cap_args+=("$cap_spec" -- "$script_path")
  if [ -n "$decision_path" ]; then
    cap_args+=(--decision "$decision_path")
  fi
  if [ -n "$rss_log" ]; then
    cap_args+=(--rss-log "$rss_log")
  fi
  cap_args+=("$cap_spec" -- "$@")
  export TEKMERION_CAP_RSS_PENDING=1
  exec "${cap_args[@]}"
fi

if [ "$policy" = "reserve" ] && [ "$under_cap" -eq 1 ]; then
  policy_helper="$repo_root/target/release/mem_policy"
  [ -x "$policy_helper" ] || policy_helper="$repo_root/target/debug/mem_policy"
  if [ ! -x "$policy_helper" ]; then
    echo "cap_rss.sh: REFUSE: validated memory policy requires the native mem_policy binary (cargo build --offline --bin mem_policy); refusing to launch" >&2
    exit 3
  fi
  policy_args=("$policy_helper" check --policy reserve --cap-kb "$((cap_bytes / 1024))" --cgroup-only --exclude-pid "$$" --lock-file "$repo_root/.bench/.heavy.lock" --lock-dir "$repo_root/.bench/.heavy.lock.d")
  if [ -n "$reserve_kb" ]; then policy_args+=(--reserve-kb "$reserve_kb"); fi
  if [ -n "$margin_kb" ]; then policy_args+=(--margin-kb "$margin_kb"); fi
  if [ "$exclusive_host" -eq 1 ]; then
    policy_args+=(--exclusive-host)
    if [ -n "$exclusive_intent" ]; then policy_args+=(--exclusive-intent "$exclusive_intent"); fi
  fi
  for pid in "${baseline_pids[@]}"; do policy_args+=(--baseline-pid "$pid"); done
  "${policy_args[@]}" >&2
  policy_rc=$?
  if [ "$policy_rc" -ne 0 ]; then
    case "$policy_rc" in
      2) exit 2 ;;
      *) exit 3 ;;
    esac
  fi
fi

# Inside a capped session: enforce the cgroup v2 RSS cap in a user scope.
systemd_run="${CAP_RSS_SYSTEMD_RUN:-systemd-run}"
if ! command -v "$systemd_run" >/dev/null 2>&1; then
  echo "cap_rss.sh: REFUSE: systemd-run ('$systemd_run') not found; cannot enforce a cgroup v2 RSS cap" >&2
  exit 3
fi
if [ ! -d /sys/fs/cgroup ]; then
  echo "cap_rss.sh: REFUSE: /sys/fs/cgroup is missing; cgroup v2 enforcement unavailable" >&2
  exit 3
fi

sentinel="$(mktemp "${TMPDIR:-/tmp}/cap_rss.XXXXXX")" || {
  echo "cap_rss.sh: REFUSE: cannot create a verification sentinel" >&2
  exit 3
}
cleanup_sentinel() {
  rm -f "$sentinel" "$sentinel.cgdir" "$sentinel.stats" \
        "$sentinel.rss-ready" "$sentinel.rss-stop" "$sentinel.rss-done" \
        "$sentinel.rss-refuse" 2>/dev/null || true
}
trap cleanup_sentinel EXIT

IFS= read -r -d '' inner_script <<'INNER' || true
set -u
sentinel=$1
cap_bytes=$2
cap_spec=$3
decision_path=$4
rss_log=$5
sampler_bin=$6
repo_root=$7
shift 7
cg=$(awk -F: '$1 == "0" { print $3; exit }' /proc/self/cgroup 2>/dev/null)
case "$cg" in
  /*) ;;
  *)
    echo "cap_rss.sh: REFUSE: no cgroup v2 path in /proc/self/cgroup; refusing to run" >&2
    exit 3
    ;;
esac
cgdir="/sys/fs/cgroup$cg"
if [ ! -d "$cgdir" ]; then
  echo "cap_rss.sh: REFUSE: scope cgroup $cgdir is missing; refusing to run" >&2
  exit 3
fi
max=$(cat "$cgdir/memory.max" 2>/dev/null || true)
if [ "$max" != "$cap_bytes" ]; then
  echo "cap_rss.sh: REFUSE: cgroup memory.max is '${max:-missing}', requested $cap_bytes; cgroup enforcement not applied" >&2
  exit 3
fi
swapmax=$(cat "$cgdir/memory.swap.max" 2>/dev/null || true)
if [ "$swapmax" != "0" ]; then
  echo "cap_rss.sh: REFUSE: cgroup memory.swap.max is '${swapmax:-missing}', requested 0; swap escape not enforced" >&2
  exit 3
fi
if [ -n "$rss_log" ]; then
  current_probe=$(cat "$cgdir/memory.current" 2>/dev/null || true)
  case "$current_probe" in
    ''|*[!0-9]*)
      echo "cap_rss.sh: REFUSE: cgroup memory.current is unreadable at $cgdir; cannot sample RSS" >&2
      exit 3
      ;;
  esac
  printf '%s' "$cgdir" > "$sentinel.cgdir" || {
    echo "cap_rss.sh: REFUSE: cannot record verified cgroup path" >&2
    exit 3
  }
fi
printf 'verified\n' > "$sentinel" || {
  echo "cap_rss.sh: REFUSE: cannot write the verification sentinel" >&2
  exit 3
}

inherited_vm_limit="$(ulimit -v 2>/dev/null || echo unknown)"
if [ "$inherited_vm_limit" != "unlimited" ]; then
  echo "cap_rss.sh: WARNING: inherited RLIMIT_AS=$inherited_vm_limit is active; cgroup memory.max is not the sole memory limit (invoke cap_rss.sh standalone or via tools/cap.sh --no-rlimit)" >&2
fi

ready_file="$sentinel.rss-ready"
stop_file="$sentinel.rss-stop"
done_file="$sentinel.rss-done"
if [ -n "$rss_log" ]; then
  tries=0
  while [ ! -e "$ready_file" ]; do
    if [ -e "$sentinel.rss-refuse" ]; then
      echo "cap_rss.sh: REFUSE: RSS sampler failed to start; command not run" >&2
      exit 3
    fi
    sleep 0.05
    tries=$((tries + 1))
    if [ "$tries" -ge 100 ]; then
      echo "cap_rss.sh: REFUSE: RSS sampler did not become ready; command not run" >&2
      exit 3
    fi
  done
fi

# Cgroup-only contract for nested tools/cap.sh calls inside the captured
# command: no ulimit -v / RLIMIT_AS is applied; the verified cgroup memory.max
# is the sole memory limit. The owner PID is this inner shell (an ancestor of
# every descendant), so cap.sh accepts the contract only within this scope.
export TEKMERION_CAP_CGROUP_ONLY=1
export TEKMERION_CAP_CGROUP_REPO="$repo_root"
export TEKMERION_CAP_CGROUP_OWNER_PID="$BASHPID"
unset TEKMERION_CAP_RSS_PENDING

"$@"
rc=$?

rss_done_present=0
if [ -n "$rss_log" ]; then
  : > "$stop_file" 2>/dev/null || true
  tries=0
  while [ ! -e "$done_file" ]; do
    sleep 0.05
    tries=$((tries + 1))
    if [ "$tries" -ge 100 ]; then break; fi
  done
  if [ -f "$done_file" ]; then rss_done_present=1; fi
fi

peak=$(cat "$cgdir/memory.peak" 2>/dev/null || true)
events=$(cat "$cgdir/memory.events" 2>/dev/null || true)
peak=${peak:-missing}
getev() {
  printf '%s\n' "$events" | awk -v k="$1" '$1 == k { print $2; exit }'
}
ev_max=$(getev max)
ev_oom=$(getev oom)
ev_oom_kill=$(getev oom_kill)
ev_oom_group=$(getev oom_group_kill)
[ -n "$ev_max" ] || ev_max=missing
[ -n "$ev_oom" ] || ev_oom=missing
[ -n "$ev_oom_kill" ] || ev_oom_kill=missing
[ -n "$ev_oom_group" ] || ev_oom_group=missing
{
  printf 'cg=%s\n' "$cg"
  printf 'max=%s\n' "$max"
  printf 'swapmax=%s\n' "$swapmax"
  printf 'peak=%s\n' "$peak"
  printf 'ev_max=%s\n' "$ev_max"
  printf 'ev_oom=%s\n' "$ev_oom"
  printf 'ev_oom_kill=%s\n' "$ev_oom_kill"
  printf 'ev_oom_group=%s\n' "$ev_oom_group"
  printf 'rlimit_as=%s\n' "$inherited_vm_limit"
  printf 'rss_done=%s\n' "$rss_done_present"
} > "$sentinel.stats" || {
  echo "cap_rss.sh: ERROR: cannot write scope stats" >&2
  exit 3
}
exit "$rc"
INNER

# Preflight sampler prerequisites in the outer wrapper (outside the measured
# cgroup) so an unusable RSS log refuses before the command can run.
ready_file="$sentinel.rss-ready"
stop_file="$sentinel.rss-stop"
done_file="$sentinel.rss-done"
if [ -n "$rss_log" ]; then
  if [ ! -x "$sampler_bin" ]; then
    echo "cap_rss.sh: REFUSE: native rss_sampler binary not found: $sampler_bin (cargo build --offline --bin rss_sampler)" >&2
    exit 3
  fi
  if ! : > "$rss_log" 2>/dev/null; then
    echo "cap_rss.sh: REFUSE: cannot open RSS log '$rss_log' for writing" >&2
    exit 3
  fi
  rm -f "$ready_file" "$stop_file" "$done_file" "$sentinel.rss-refuse" 2>/dev/null || true
fi

if [ -e /dev/fd/0 ]; then
  "$systemd_run" --user --scope --quiet \
    -p "MemoryMax=$cap_bytes" \
    -p "MemorySwapMax=0" \
    -p "OOMPolicy=continue" \
    -- bash -c "$inner_script" cap_rss_inner "$sentinel" "$cap_bytes" "$cap_spec" \
         "$decision_path" "$rss_log" "$sampler_bin" "$repo_root" "$@" 0<&0 &
else
  "$systemd_run" --user --scope --quiet \
    -p "MemoryMax=$cap_bytes" \
    -p "MemorySwapMax=0" \
    -p "OOMPolicy=continue" \
    -- bash -c "$inner_script" cap_rss_inner "$sentinel" "$cap_bytes" "$cap_spec" \
         "$decision_path" "$rss_log" "$sampler_bin" "$repo_root" "$@" </dev/null &
fi
scope_pid=$!

tries=0
while [ ! -s "$sentinel" ] && kill -0 "$scope_pid" 2>/dev/null; do
  sleep 0.05
  tries=$((tries + 1))
  if [ "$tries" -ge 400 ]; then break; fi
done
if [ ! -s "$sentinel" ]; then
  wait "$scope_pid"
  rc=$?
  echo "cap_rss.sh: REFUSE: cgroup v2 scope did not start or verify (systemd-run rc=$rc); command not run" >&2
  exit 3
fi

sampler_pid=""
sampler_rc="na"
if [ -n "$rss_log" ]; then
  cgdir="$(cat "$sentinel.cgdir" 2>/dev/null || true)"
  case "$cgdir" in
    /sys/fs/cgroup/*) ;;
    *)
      : > "$sentinel.rss-refuse" 2>/dev/null || true
      echo "cap_rss.sh: REFUSE: verified cgroup path is missing or invalid; cannot sample RSS" >&2
      wait "$scope_pid" 2>/dev/null || true
      exit 3
      ;;
  esac
  "$sampler_bin" sample --cgroup-dir "$cgdir" --output "$rss_log" \
    --interval 1.0 --ready-file "$ready_file" --stop-file "$stop_file" \
    --done-file "$done_file" </dev/null >/dev/null 2>&1 &
  sampler_pid=$!
  sampler_failed=0
  tries=0
  while [ ! -e "$ready_file" ]; do
    if ! kill -0 "$sampler_pid" 2>/dev/null; then
      wait "$sampler_pid"
      sampler_rc=$?
      echo "cap_rss.sh: REFUSE: RSS sampler failed to start (rc=$sampler_rc); command not run" >&2
      sampler_failed=1
      break
    fi
    sleep 0.05
    tries=$((tries + 1))
    if [ "$tries" -ge 100 ]; then
      kill "$sampler_pid" 2>/dev/null || true
      wait "$sampler_pid" 2>/dev/null || true
      echo "cap_rss.sh: REFUSE: RSS sampler did not become ready; command not run" >&2
      sampler_failed=1
      break
    fi
  done
  if [ "$sampler_failed" -eq 1 ]; then
    : > "$sentinel.rss-refuse" 2>/dev/null || true
    kill "$sampler_pid" 2>/dev/null || true
    wait "$sampler_pid" 2>/dev/null || true
    rm -f "$rss_log" "$ready_file" "$stop_file" "$done_file" 2>/dev/null || true
    wait "$scope_pid" 2>/dev/null || true
    exit 3
  fi
fi

wait "$scope_pid"
rc=$?

if [ -n "$sampler_pid" ]; then
  : > "$stop_file" 2>/dev/null || true
  wait "$sampler_pid"
  sampler_rc=$?
fi
rss_samples=0
if [ -n "$rss_log" ] && [ -f "$rss_log" ]; then
  rss_samples=$(wc -l < "$rss_log" 2>/dev/null || echo 0)
  rss_samples=$(printf '%s' "$rss_samples" | tr -d '[:space:]')
  [ -n "$rss_samples" ] || rss_samples=0
fi

cg=""; max=""; swapmax=""; peak="missing"
ev_max="missing"; ev_oom="missing"; ev_oom_kill="missing"; ev_oom_group="missing"
inherited_vm_limit="unknown"; rss_done_present=0
if [ -f "$sentinel.stats" ]; then
  while IFS='=' read -r k v; do
    case "$k" in
      cg) cg="$v" ;;
      max) max="$v" ;;
      swapmax) swapmax="$v" ;;
      peak) peak="$v" ;;
      ev_max) ev_max="$v" ;;
      ev_oom) ev_oom="$v" ;;
      ev_oom_kill) ev_oom_kill="$v" ;;
      ev_oom_group) ev_oom_group="$v" ;;
      rlimit_as) inherited_vm_limit="$v" ;;
      rss_done) rss_done_present="$v" ;;
    esac
  done < "$sentinel.stats"
else
  echo "cap_rss.sh: ERROR: scope finished without stats (rc=$rc); cgroup peak/events unavailable" >&2
fi
peak_kb=unknown
case "$peak" in
  ''|*[!0-9]*) ;;
  *) peak_kb=$((peak / 1024)) ;;
esac
log_field=${rss_log:-none}
decision_field=${decision_path:-none}
echo "cap_rss.sh: cgroup=$cg rss_cap_bytes=$cap_bytes rss_cap=$cap_spec rc=$rc memory.max=$max memory.swap.max=$swapmax memory.peak_bytes=$peak memory.peak_kb=$peak_kb memory.events.max=$ev_max memory.events.oom=$ev_oom memory.events.oom_kill=$ev_oom_kill memory.events.oom_group_kill=$ev_oom_group rss_log=$log_field rss_samples=$rss_samples rss_sampler_rc=$sampler_rc decision=$decision_field rlimit_as=$inherited_vm_limit" >&2
if [ "$rss_done_present" != "1" ] && [ -n "$rss_log" ]; then
  echo "cap_rss.sh: ERROR: RSS sampler did not report completion (rc=$sampler_rc)" >&2
fi
exit "$rc"
