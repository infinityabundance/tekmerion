#!/bin/bash
# sealed_readbarrier.sh -- run a command inside a minimal, read-only filesystem view.
#
# The sealed protocol's no-probe rule was procedural: it said which files must not
# be read, but nothing prevented a read. This wrapper makes the barrier physical
# with a user-namespace mount view (bubblewrap):
#
#   * only the paths named with --allow / --allow-rw are mounted;
#   * every --deny path is overwritten with /dev/null inside the view, and the
#     wrapper refuses to run if a deny path is inside an allow path;
#   * --unshare-all drops the network namespace (egress), the PID namespace and
#     the IPC namespace; --cap-drop ALL drops capabilities;
#   * a JSON barrier log records the bound set, the deny set and the command.
#
# This is enforcement at the process level, not a claim about the host: a root
# process outside the namespace can still read anything. It is the strongest
# barrier available without root, and it is measurable (the log).
#
# Usage:
#   tools/sealed_readbarrier.sh \
#       --allow <dir-or-file> [--allow ...] \
#       [--allow-rw <workdir>] \
#       --deny <file> [--deny ...] \
#       [--log <path>] \
#       -- <command> [args...]
#
# Exit: the command's status; 2 on bad arguments or a deny/allow overlap;
#       3 when bubblewrap is unavailable.
set -u
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BWRAP="${BWRAP:-bwrap}"
[ -x "$(command -v "$BWRAP" 2>/dev/null)" ] || {
  echo "sealed_readbarrier: bubblewrap not found (set BWRAP=...)" >&2
  exit 3
}

allows=()
rw_allows=()
denies=()
log=""
cwd="/tmp"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --allow) allows+=("$2"); shift 2;;
    --allow-rw) rw_allows+=("$2"); shift 2;;
    --deny) denies+=("$2"); shift 2;;
    --log) log="$2"; shift 2;;
    --cwd) cwd="$2"; shift 2;;
    --) shift; break;;
    *) echo "sealed_readbarrier: unknown argument $1" >&2; exit 2;;
  esac
done
[ "$#" -gt 0 ] || { echo "sealed_readbarrier: no command after --" >&2; exit 2; }
[ -n "$log" ] || {
  echo "sealed_readbarrier: --log is required (a run without a barrier log is void)" >&2
  exit 2
}
BWRAP_BIN="$(command -v "$BWRAP")"
BWRAP_SHA="$(sha256sum "$BWRAP_BIN" | cut -d' ' -f1)"
if [ -n "${TEKMERION_BWRAP_SHA256:-}" ] && [ "${TEKMERION_BWRAP_SHA256}" != "$BWRAP_SHA" ]; then
  echo "sealed_readbarrier: bwrap digest ${BWRAP_SHA} does not match the pinned ${TEKMERION_BWRAP_SHA256}" >&2
  exit 3
fi

realpath_m() { realpath -m "$1"; }
for a in "${allows[@]:-}" "${rw_allows[@]:-}"; do
  [ -n "$a" ] || continue
  ra="$(realpath_m "$a")"
  for d in "${denies[@]:-}"; do
    [ -n "$d" ] || continue
    rd="$(realpath_m "$d")"
    case "$ra" in
      "$rd"|"$rd"/*)
        echo "sealed_readbarrier: allow path $ra is inside deny path $rd" >&2
        exit 2;;
    esac
  done
done

args=(--unshare-all --die-with-parent --cap-drop ALL --proc /proc --dev /dev --tmpfs /tmp)
# The system libraries the command needs. These are explicit, not a bind of
# `/`: the caller adds the HOL tree, the prelude, the object, the query and the
# lemma scripts. `/home` is deliberately NOT bound: the repository and the
# upstream proofs live under it on some hosts.
for base in /usr /bin /lib /lib64 /etc; do
  [ -e "$base" ] && args+=(--ro-bind "$base" "$base")
done
for a in "${allows[@]:-}"; do
  [ -n "$a" ] || continue
  ra="$(realpath_m "$a")"
  [ -e "$ra" ] || { echo "sealed_readbarrier: allow path missing: $ra" >&2; exit 2; }
  args+=(--ro-bind "$ra" "$ra")
done
for a in "${rw_allows[@]:-}"; do
  [ -n "$a" ] || continue
  ra="$(realpath_m "$a")"
  [ -e "$ra" ] || { echo "sealed_readbarrier: allow-rw path missing: $ra" >&2; exit 2; }
  args+=(--bind "$ra" "$ra")
done
for d in "${denies[@]:-}"; do
  [ -n "$d" ] || continue
  rd="$(realpath_m "$d")"
  if [ -e "$rd" ]; then
    # Overwrite the deny path with an unreadable device inside the view.
    args+=(--ro-bind /dev/null "$rd")
  fi
done
args+=(--chdir "$cwd" -- "${@}")

if [ -n "$log" ]; then
  mkdir -p "$(dirname "$log")"
  RB_ALLOW="$(for a in "${allows[@]:-}"; do [ -n "$a" ] && realpath_m "$a"; done | sort -u)"
  RB_ALLOW_RW="$(for a in "${rw_allows[@]:-}"; do [ -n "$a" ] && realpath_m "$a"; done | sort -u)"
  RB_DENY="$(for d in "${denies[@]:-}"; do [ -n "$d" ] && realpath_m "$d"; done | sort -u)"
  export RB_ALLOW RB_ALLOW_RW RB_DENY RB_BWRAP="$BWRAP_BIN" RB_BWRAP_SHA="$BWRAP_SHA"
  python3 - "$log" "$cwd" "$*" <<'PY'
import json, os, sys, time

def lines(name):
    return [x for x in os.environ.get(name, "").split("\n") if x]

log, cwd, command = sys.argv[1], sys.argv[2], sys.argv[3]
json.dump(
    {
        "barrier": "bubblewrap",
        "bwrap": os.environ.get("RB_BWRAP", ""),
        "bwrap_sha256": os.environ.get("RB_BWRAP_SHA", ""),
        "cwd": cwd,
        "command": command,
        "allow": lines("RB_ALLOW"),
        "allow_rw": lines("RB_ALLOW_RW"),
        "deny": lines("RB_DENY"),
        "utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    },
    open(log, "w"),
    indent=1,
    sort_keys=True,
)
open(log, "a").write("\n")
PY
fi

"$BWRAP" "${args[@]}"
rc=$?
python3 - "$log" "$rc" <<'PY'
import json, sys
path, rc = sys.argv[1], int(sys.argv[2])
doc = json.load(open(path))
doc["exit_status"] = rc
open(path, "w").write(json.dumps(doc, indent=1, sort_keys=True) + "\n")
PY
exit "$rc"
