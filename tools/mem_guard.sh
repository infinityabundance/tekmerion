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
#   capture -> 3G    lemma -> 6G    build -> 12G    test -> 12G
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

usage() {
  echo "usage: tools/mem_guard.sh <class> [--cap <N>G]" >&2
  echo "       tools/mem_guard.sh --cap <N>G" >&2
  echo "  class is one of: capture (3G), lemma (6G), build (12G), test (12G)" >&2
  echo "  MEMGUARD_FREE     command to run instead of 'free'" >&2
  echo "  MEMGUARD_PRESSURE path to read instead of /proc/pressure/memory" >&2
  exit 2
}

class=""
cap=""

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

# Parse an explicit cap, e.g. 3G / 12g / 12 / 12GB. Only whole gigabytes.
class_cap=""
if [ -n "$cap" ]; then
  num=$(printf '%s' "$cap" | sed 's/[GgBb]*$//')
  case "$num" in
    ''|*[!0-9]*)
      echo "mem_guard.sh: bad --cap value '$cap' (expected e.g. 12G)" >&2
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
    build|test) class_cap=12 ;;
    *) usage ;;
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
