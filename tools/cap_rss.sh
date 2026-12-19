#!/usr/bin/env bash
# cap_rss.sh -- run a command under a cgroup v2 memory.max (RSS) cap.
#
# Tekmerion rule (AGENTS.md §7a, decision 0010, decision 0024): a heavy run
# must not take down the host.  tools/cap.sh caps each process's virtual
# address space (RLIMIT_AS); the OCaml runtime reserves more virtual address
# space than the RSS it touches, so a 2G RLIMIT_AS killed the attempt-2 kernel
# while its peak RSS was 1,831,916 kB (< 2,097,152 kB).  This wrapper adds the
# aggregate RSS cap with cgroup v2 `memory.max` in a transient user scope:
#
#   systemd-run --user --scope -p MemoryMax=<bytes> -p MemorySwapMax=0 -- ...
#
# Usage:
#   tools/cap_rss.sh [--timeout <secs>] [--as-cap <MEM>] [--cap <MEM>] [<RSS_MEM>] -- <command> [args...]
#
#   RSS_MEM     cgroup memory.max limit, e.g. 6G, 128M.  Default 6G when omitted.
#               `--cap <MEM>` is an equivalent spelling.  Caps above 16G are
#               refused (decision 0010 maximum).
#   --as-cap    RLIMIT_AS cap passed to the outer tools/cap.sh (default 16G) when
#               this wrapper is invoked standalone.  Never above 16G.
#   --timeout   forwarded to the outer tools/cap.sh when invoked standalone.
#               When already inside a capped session, the outer cap.sh timeout
#               governs the whole tree.
#
# Integration with tools/cap.sh:
#   When invoked outside an existing capped session, this script re-execs
#   itself through tools/cap.sh, which supplies the single-heavy-session lock,
#   the memory-availability preflight, the wall-clock timeout/group kill, and
#   RLIMIT_AS defense in depth.  When invoked under an existing tools/cap.sh
#   (as `tools/cap.sh --timeout ... 16G -- tools/cap_rss.sh 6G -- ...`), the
#   outer lock/preflight/RLIMIT_AS apply and no second lock is taken.
#
# Fail-closed guarantees:
#   * Refuses limits above 16G or invalid limits (exit 2) and runs nothing.
#   * Refuses when systemd-run/cgroup v2 is unavailable (exit 3) or when the
#     scope's memory.max / memory.swap.max are not the requested values; it
#     never silently falls back to RLIMIT_AS alone.
#   * Passes the command's arguments and exit status through unchanged.
#
# Reporting:
#   On stderr, in addition to the outer cap.sh summary line:
#     cap_rss.sh: cgroup=<path> rss_cap_bytes=<n> rss_cap=<spec> rc=<rc>
#       memory.max=<v> memory.swap.max=<v> memory.peak_bytes=<n>
#       memory.peak_kb=<n> memory.events.max=<n> memory.events.oom=<n>
#       memory.events.oom_kill=<n> memory.events.oom_group_kill=<n>
#   `memory.peak` is the cgroup's high-water mark (exact for the whole tree
#   while the scope is alive); `memory.events.oom_kill` counts OOM kills.
#
# Testability seam:
#   CAP_RSS_SYSTEMD_RUN overrides the systemd-run executable (default
#   `systemd-run`).  Setting it to a failing command must make the wrapper
#   refuse without running the wrapped command.

set -u

usage() {
  echo "usage: tools/cap_rss.sh [--timeout <secs>] [--as-cap <MEM>] [--cap <MEM>] [<RSS_MEM>] -- <command> [args...]" >&2
  echo "  RSS_MEM is e.g. 6G, 128M (K/M/G suffix; default 6G; maximum 16G)" >&2
  exit 2
}

timeout_secs=""
as_cap="16G"
cap_spec=""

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
  max_bytes=$((16 * 1024 * 1024 * 1024))
  if [ "$parsed_bytes" -gt "$max_bytes" ]; then
    echo "cap_rss.sh: REFUSE: $label $spec exceeds the 16G maximum; refusing to run" >&2
    exit 2
  fi
}

parse_mem "$as_cap" "--as-cap"
as_cap_kb="$parsed_kb"
parse_mem "$cap_spec" "RSS cap"
cap_bytes="$parsed_bytes"

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
script_path="$repo_root/tools/$(basename "${BASH_SOURCE[0]}")"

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

# Standalone: integrate with cap.sh (heavy lock, preflight, timeout, RLIMIT_AS).
if [ "$under_cap" -eq 0 ]; then
  [ -x "$repo_root/tools/cap.sh" ] || {
    echo "cap_rss.sh: REFUSE: tools/cap.sh not executable; cannot integrate lock/preflight/RLIMIT_AS" >&2
    exit 3
  }
  cap_args=("$repo_root/tools/cap.sh")
  if [ -n "$timeout_secs" ]; then
    cap_args+=(--timeout "$timeout_secs")
  fi
  cap_args+=("$as_cap" -- "$script_path" "$cap_spec" -- "$@")
  exec "${cap_args[@]}"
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
cleanup_sentinel() { rm -f "$sentinel" 2>/dev/null || true; }
trap cleanup_sentinel EXIT

IFS= read -r -d '' inner_script <<'INNER' || true
set -u
sentinel=$1
cap_bytes=$2
cap_spec=$3
shift 3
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
printf 'verified\n' > "$sentinel" || {
  echo "cap_rss.sh: REFUSE: cannot write the verification sentinel" >&2
  exit 3
}

"$@"
rc=$?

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
peak_kb=unknown
case "$peak" in
  ''|*[!0-9]*) ;;
  *) peak_kb=$((peak / 1024)) ;;
esac
echo "cap_rss.sh: cgroup=$cg rss_cap_bytes=$cap_bytes rss_cap=$cap_spec rc=$rc memory.max=$max memory.swap.max=$swapmax memory.peak_bytes=$peak memory.peak_kb=$peak_kb memory.events.max=$ev_max memory.events.oom=$ev_oom memory.events.oom_kill=$ev_oom_kill memory.events.oom_group_kill=$ev_oom_group" >&2
exit "$rc"
INNER

"$systemd_run" --user --scope --quiet \
  -p "MemoryMax=$cap_bytes" \
  -p "MemorySwapMax=0" \
  -p "OOMPolicy=continue" \
  -- bash -c "$inner_script" cap_rss_inner "$sentinel" "$cap_bytes" "$cap_spec" "$@"
rc=$?
if [ ! -s "$sentinel" ]; then
  echo "cap_rss.sh: REFUSE: cgroup v2 scope did not start or verify (systemd-run rc=$rc); command not run" >&2
  exit 3
fi
exit "$rc"
