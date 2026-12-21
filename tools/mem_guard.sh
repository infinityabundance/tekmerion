#!/bin/sh
# mem_guard.sh -- pre-flight memory availability check before an expensive run.
#
# `tools/cap.sh` caps ONE process with RLIMIT_AS and kills the process group on
# timeout, but it has no memory-availability pre-check: an operator can launch a
# capped command while the host is already under pressure. This script is that
# check. It is deliberately POSIX `sh` with no new dependencies.
#
# Binding rule (AGENTS.md §7a, revised):
#
#   Before any expensive command, read `free -g` and `/proc/pressure/memory`,
#   record both, and choose the cap as `min(32G, available/3)` sized to the
#   task. If available memory is under 3x the requested cap, STOP and report
#   instead of running. A cap so low that legitimate work fails is as wrong as
#   no cap.
#
# Task classes map to a cap:
#   capture -> 3G    lemma -> 6G    build -> 16G    test -> 16G
# or pass an explicit `--cap <N>G`.
#
# Output:
#   * one machine-readable line on stdout, always (allow or refuse):
#       mem_guard: available_gb=<n> full_avg10=<x> class=<c> class_cap_gb=<n>
#                  recommended_gb=<n> chosen_gb=<n> verdict=<allow|refuse> reason=<text>
#   * warnings and refusals on stderr.
#
# Exit codes: 0 allow, 3 refuse (available < 3 * class_cap), 2 usage/config.
#
# Testability overrides (used by tests/mem_guard.sh):
#   MEMGUARD_FREE      command to run instead of `free` (invoked as `-g`)
#   MEMGUARD_PRESSURE  path read instead of /proc/pressure/memory

set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

usage() {
  echo "usage: tools/mem_guard.sh <class> [--cap <N>G]" >&2
  echo "       tools/mem_guard.sh --cap <N>G" >&2
  echo "       tools/mem_guard.sh --policy reserve --cgroup-only [--reserve <N>G] ..." >&2
  echo "  class is one of: capture (3G), lemma (6G), build (16G), test (16G)" >&2
  echo "  --policy reserve  opt into the validated reserve model (decision 0027)" >&2
  echo "  --reserve <MEM>   explicit host safety reserve (default 8G)" >&2
  echo "  --exclusive-host --exclusive-intent <text> fail-closed exclusive mode" >&2
  echo "  --margin <MEM>    explicit exclusive-host margin (default = reserve)" >&2
  echo "  --baseline-pid <pid> declare an interactive baseline PID (exclusive)" >&2
  echo "  --cgroup-only     declare cap_rss.sh cgroup-only containment (required)" >&2
  echo "  MEMGUARD_FREE     command to run instead of 'free' (legacy mode)" >&2
  echo "  MEMGUARD_PRESSURE path to read instead of /proc/pressure/memory" >&2
  echo "  MEMGUARD_MEMINFO  path to read instead of /proc/meminfo (reserve mode)" >&2
  echo "  MEMGUARD_SWAPS    path to read instead of /proc/swaps (exclusive mode)" >&2
  exit 2
}

class=""
cap=""
policy="${MEMGUARD_POLICY:-${CAP_GUARD_POLICY:-legacy}}"
policy_explicit=0
if [ -n "${MEMGUARD_POLICY:-}" ] || [ -n "${CAP_GUARD_POLICY:-}" ]; then
  policy_explicit=1
fi
reserve_spec="${MEMGUARD_RESERVE:-${CAP_GUARD_RESERVE:-}}"
margin_spec="${MEMGUARD_MARGIN:-${CAP_GUARD_MARGIN:-}}"
exclusive_host=0
if [ "${MEMGUARD_EXCLUSIVE_HOST:-${CAP_GUARD_EXCLUSIVE_HOST:-0}}" = "1" ]; then
  exclusive_host=1
fi
exclusive_intent="${MEMGUARD_EXCLUSIVE_INTENT:-${CAP_GUARD_EXCLUSIVE_INTENT:-}}"
baseline_pids_csv="${MEMGUARD_BASELINE_PIDS:-}"
containment_cgroup_only=0
if [ "${MEMGUARD_CGROUP_ONLY:-${CAP_GUARD_CGROUP_ONLY:-0}}" = "1" ]; then
  containment_cgroup_only=1
fi

while [ "$#" -gt 0 ]; do
  case "$1" in
    --cap)
      [ "$#" -ge 2 ] || usage
      cap="$2"
      shift 2
      ;;
    --cap=*)
      cap="${1#--cap=}"
      shift
      ;;
    --policy)
      [ "$#" -ge 2 ] || usage
      policy="$2"
      policy_explicit=1
      shift 2
      ;;
    --policy=*)
      policy="${1#--policy=}"
      policy_explicit=1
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
      case "$2" in ''|*[!0-9]*) echo "mem_guard.sh: bad --baseline-pid '$2'" >&2; exit 2 ;; esac
      if [ -n "$baseline_pids_csv" ]; then baseline_pids_csv="$baseline_pids_csv,$2"; else baseline_pids_csv="$2"; fi
      shift 2
      ;;
    --baseline-pid=*)
      bp="${1#--baseline-pid=}"
      case "$bp" in ''|*[!0-9]*) echo "mem_guard.sh: bad --baseline-pid '$bp'" >&2; exit 2 ;; esac
      if [ -n "$baseline_pids_csv" ]; then baseline_pids_csv="$baseline_pids_csv,$bp"; else baseline_pids_csv="$bp"; fi
      shift
      ;;
    --cgroup-only)
      containment_cgroup_only=1
      shift
      ;;
    -h|--help)
      usage
      ;;
    capture|lemma|build|test)
      [ -z "$class" ] || usage
      class="$1"
      shift
      ;;
    *)
      echo "mem_guard.sh: unknown argument '$1'" >&2
      usage
      ;;
  esac
done

if [ -z "$class" ] && [ -z "$cap" ]; then
  usage
fi

# Parse an explicit cap, e.g. 16G / 3g / 16 / 16GB. Only whole gigabytes.
class_cap=""
if [ -n "$cap" ]; then
  num=$(printf '%s' "$cap" | sed 's/[GgBb]*$//')
  case "$num" in
    ''|*[!0-9]*)
      echo "mem_guard.sh: bad --cap value '$cap' (expected e.g. 16G)" >&2
      exit 2
      ;;
  esac
  if [ "$num" -le 0 ]; then
    echo "mem_guard.sh: --cap must be positive" >&2
    exit 2
  fi
  class_cap="$num"
fi

class_label="${class:-custom}"

if [ -z "$class_cap" ]; then
  case "$class" in
    capture) class_cap=3 ;;
    lemma) class_cap=6 ;;
    build|test) class_cap=16 ;;
    *) usage ;;
  esac
fi

case "$policy" in
  ''|legacy|reserve) ;;
  *)
    echo "mem_guard.sh: bad --policy '$policy' (expected legacy or reserve)" >&2
    exit 2
    ;;
esac
if [ "$exclusive_host" -eq 1 ]; then
  if [ "$policy" = "legacy" ] && [ "$policy_explicit" -eq 1 ]; then
    echo "mem_guard.sh: --exclusive-host requires --policy reserve (or omit --policy)" >&2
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
  [ -n "$baseline_pids_csv" ] || [ "$containment_cgroup_only" -eq 1 ];
}; then
  echo "mem_guard.sh: --reserve/--margin/--exclusive-host/--exclusive-intent/--baseline-pid/--cgroup-only require policy=reserve" >&2
  exit 2
fi

parse_policy_mem_kb() {
  spec="$1"
  label="$2"
  pnum=$(printf '%s' "$spec" | sed 's/[BbKkMmGg]*$//')
  punit=$(printf '%s' "$spec" | sed 's/^[0-9]*//' | tr 'A-Z' 'a-z' | sed 's/b$//')
  case "$pnum" in
    ''|*[!0-9]*)
      echo "mem_guard.sh: bad $label memory limit '$spec'" >&2
      exit 2
      ;;
  esac
  case "$punit" in
    ''|k) printf '%s' "$pnum" ;;
    m) printf '%s' "$((pnum * 1024))" ;;
    g) printf '%s' "$((pnum * 1024 * 1024))" ;;
    *)
      echo "mem_guard.sh: bad memory unit in $label '$spec'" >&2
      exit 2
      ;;
  esac
}

reserve_kb=""
if [ -n "$reserve_spec" ]; then
  reserve_kb=$(parse_policy_mem_kb "$reserve_spec" --reserve) || exit 2
  [ "$reserve_kb" -gt 0 ] || { echo "mem_guard.sh: --reserve must be positive" >&2; exit 2; }
fi
margin_kb=""
if [ -n "$margin_spec" ]; then
  margin_kb=$(parse_policy_mem_kb "$margin_spec" --margin) || exit 2
  [ "$margin_kb" -gt 0 ] || { echo "mem_guard.sh: --margin must be positive" >&2; exit 2; }
fi

if [ "$policy" = "reserve" ]; then
  policy_helper="$ROOT/target/release/mem_policy"
  [ -x "$policy_helper" ] || policy_helper="$ROOT/target/debug/mem_policy"
  if [ ! -x "$policy_helper" ]; then
    echo "mem_guard.sh: REFUSE: validated memory policy requires the native mem_policy binary (cargo build --offline --bin mem_policy)" >&2
    exit 3
  fi
  if [ -n "${MEMGUARD_PRESSURE:-}" ]; then export MEM_POLICY_PRESSURE="$MEMGUARD_PRESSURE"; fi
  if [ -n "${MEMGUARD_MEMINFO:-}" ]; then export MEM_POLICY_MEMINFO="$MEMGUARD_MEMINFO"; fi
  if [ -n "${MEMGUARD_SWAPS:-}" ]; then export MEM_POLICY_SWAPS="$MEMGUARD_SWAPS"; fi
  if [ -n "${MEMGUARD_LOCK_FILE:-}" ]; then export MEM_POLICY_LOCK_FILE="$MEMGUARD_LOCK_FILE"; fi
  if [ -n "${MEMGUARD_LOCK_DIR:-}" ]; then export MEM_POLICY_LOCK_DIR="$MEMGUARD_LOCK_DIR"; fi
  if [ -n "$baseline_pids_csv" ]; then export MEM_POLICY_BASELINE_PIDS="$baseline_pids_csv"; fi
  set -- "$policy_helper" check --policy reserve --cap-kb "$((class_cap * 1024 * 1024))"
  if [ "$containment_cgroup_only" -eq 1 ]; then
    set -- "$@" --cgroup-only
  fi
  if [ -n "$reserve_kb" ]; then
    set -- "$@" --reserve-kb "$reserve_kb"
  fi
  if [ -n "$margin_kb" ]; then
    set -- "$@" --margin-kb "$margin_kb"
  fi
  if [ "$exclusive_host" -eq 1 ]; then
    set -- "$@" --exclusive-host
    if [ -n "$exclusive_intent" ]; then
      set -- "$@" --exclusive-intent "$exclusive_intent"
    fi
  fi
  "$@"
  policy_rc=$?
  case "$policy_rc" in
    0) exit 0 ;;
    2) exit 2 ;;
    *) exit 3 ;;
  esac
fi

free_cmd="${MEMGUARD_FREE:-free}"
pressure_path="${MEMGUARD_PRESSURE:-/proc/pressure/memory}"

# ---- available memory (GiB) ------------------------------------------------
# Primary: `free -g`, column `available` (last field of the Mem: row).
# Fallback: /proc/meminfo MemAvailable. Both are floored to whole GiB.
available_gb=""
if command -v "$free_cmd" >/dev/null 2>&1; then
  free_out=$("$free_cmd" -g 2>/dev/null || true)
  if printf '%s\n' "$free_out" | sed -n '1p' | grep -q 'available'; then
    available_gb=$(printf '%s\n' "$free_out" |
      awk '$1=="Mem:" { print $NF; exit }')
  fi
fi
if [ -z "$available_gb" ] && [ -r /proc/meminfo ]; then
  avail_kb=$(awk '/^MemAvailable:/ { print $2; exit }' /proc/meminfo 2>/dev/null || true)
  case "$avail_kb" in
    ''|*[!0-9]*) : ;;
    *) available_gb=$(( avail_kb / 1024 / 1024 )) ;;
  esac
fi
case "$available_gb" in
  ''|*[!0-9]*)
    echo "mem_guard.sh: cannot determine available memory" \
         "(no usable 'free -g' and no /proc/meminfo MemAvailable)" >&2
    exit 2
    ;;
esac

# ---- memory pressure (PSI full avg10) --------------------------------------
full_avg10="0.00"
if [ -r "$pressure_path" ]; then
  p=$(awk '
    /^full / {
      for (i = 1; i <= NF; i++) {
        if ($i ~ /^avg10=/) { sub(/^avg10=/, "", $i); print $i; exit }
      }
    }
  ' "$pressure_path" 2>/dev/null || true)
  case "$p" in
    ''|*[!0-9.]*) : ;;
    *) full_avg10="$p" ;;
  esac
fi

# ---- the decision ----------------------------------------------------------
# recommended = min(32, floor(available / 3)); chosen = min(recommended, cap).
recommended=$(( available_gb / 3 ))
if [ "$recommended" -gt 32 ]; then
  recommended=32
fi
chosen="$recommended"
if [ "$class_cap" -lt "$chosen" ]; then
  chosen="$class_cap"
fi
need=$(( class_cap * 3 ))

if [ "$available_gb" -lt "$need" ]; then
  printf 'mem_guard: REFUSE: available=%sG < 3 * class_cap=%sG (class=%s, cap=%sG); stop and report instead of running\n' \
    "$available_gb" "$need" "$class_label" "$class_cap" >&2
  printf 'mem_guard: available_gb=%s full_avg10=%s class=%s class_cap_gb=%s recommended_gb=%s chosen_gb=%s verdict=refuse reason=available_lt_3x_cap_stop_and_report_instead_of_running\n' \
    "$available_gb" "$full_avg10" "$class_label" "$class_cap" "$recommended" "$chosen"
  exit 3
fi

# Pressure above 10% full avg10 means the host is stalling even when memory
# looks free; the run is allowed, but the operator must see the warning.
reason="ok"
if awk -v p="$full_avg10" 'BEGIN { exit !(p + 0 > 10) }'; then
  reason="pressure_high"
  printf 'mem_guard: WARNING: memory pressure full avg10=%s%% > 10%% despite available=%sG; the host is stalling even though memory looks free\n' \
    "$full_avg10" "$available_gb" >&2
fi

printf 'mem_guard: available_gb=%s full_avg10=%s class=%s class_cap_gb=%s recommended_gb=%s chosen_gb=%s verdict=allow reason=%s\n' \
  "$available_gb" "$full_avg10" "$class_label" "$class_cap" "$recommended" "$chosen" "$reason"
exit 0
