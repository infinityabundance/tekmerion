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
#   * a JSON barrier log records the bound set, the deny set and the command. The
#     log is a precondition of execution, not a side effect: if it cannot be
#     written and re-parsed before the command starts, nothing runs.
#
# This is enforcement at the process level, not a claim about the host: a root
# process outside the namespace can still read anything. It is the strongest
# barrier available without root, and it is measurable (the log).
#
# Preconditions (enforced before the command is launched):
#   * --log is always required. The wrapper creates the log directory, writes the
#     JSON barrier record and re-parses it; any failure aborts with status 4 and
#     the command is not run.
#   * --registered makes the bwrap digest pin mandatory: TEKMERION_BWRAP_SHA256
#     must be set and must equal the sha256 of the resolved bwrap binary, or the
#     wrapper exits 3 without running. Without --registered the pin stays
#     optional (a set but mismatched pin still exits 3).
#
# The allow / allow-rw / deny sets come from one authoritative source:
#   * ad hoc, with --allow / --allow-rw / --deny; or
#   * a JSON manifest passed with --manifest, validated fail-closed by
#     tools/validate_barrier_manifest.py (schema, absolute paths, two-way
#     overlap, non-empty allow set). Mixing --manifest with --allow/
#     --allow-rw/--deny is refused (exit 2) so there is only one source.
#   A manifest run records the resolved manifest path and its SHA-256 in the log.
#
# --minimal-system binds only /usr /bin /lib /lib64 and drops /etc. The default
# still binds /etc. Commands that read /etc/passwd or /etc/resolv.conf may fail
# under --minimal-system. The exact system binds are recorded in the log.
#
# --print-args prints the exact bwrap argv (shell-quoted, one line) and exits 0
# without running anything, for inspection and for the selfcheck.
#
# Usage:
#   tools/sealed_readbarrier.sh \
#       --allow <dir-or-file> [--allow ...] \
#       [--allow-rw <workdir>] \
#       --deny <file> [--deny ...] \
#       --log <path> \
#       [--registered] [--minimal-system] [--print-args] \
#       [--cwd <dir>] \
#       -- <command> [args...]
#
#   tools/sealed_readbarrier.sh \
#       --manifest <manifest.json> \
#       --log <path> \
#       [--registered] [--minimal-system] [--print-args] \
#       [--cwd <dir>] \
#       -- <command> [args...]
#
# Exit: the command's status; 2 on bad arguments, a deny/allow overlap, or an
#       invalid manifest; 3 when bubblewrap is unavailable or a required/pinned
#       digest is wrong; 4 when the barrier log cannot be created, parsed or
#       updated.
set -eu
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
registered=0
minimal_system=0
print_args=0
adhoc=0
manifest=""
manifest_abs=""
manifest_sha=""
cwd="/tmp"
while [ "$#" -gt 0 ]; do
  case "$1" in
    --allow) allows+=("$2"); adhoc=1; shift 2;;
    --allow-rw) rw_allows+=("$2"); adhoc=1; shift 2;;
    --deny) denies+=("$2"); adhoc=1; shift 2;;
    --manifest) manifest="$2"; shift 2;;
    --log) log="$2"; shift 2;;
    --registered) registered=1; shift 1;;
    --minimal-system) minimal_system=1; shift 1;;
    --print-args) print_args=1; shift 1;;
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
if [ "$registered" -eq 1 ]; then
  # A registered run pins the digest: the pin is required, not optional.
  if [ -z "${TEKMERION_BWRAP_SHA256:-}" ]; then
    echo "sealed_readbarrier: --registered requires TEKMERION_BWRAP_SHA256 (bwrap digest is ${BWRAP_SHA})" >&2
    exit 3
  fi
  if [ "${TEKMERION_BWRAP_SHA256}" != "$BWRAP_SHA" ]; then
    echo "sealed_readbarrier: bwrap digest ${BWRAP_SHA} does not match the required ${TEKMERION_BWRAP_SHA256}" >&2
    exit 3
  fi
elif [ -n "${TEKMERION_BWRAP_SHA256:-}" ] && [ "${TEKMERION_BWRAP_SHA256}" != "$BWRAP_SHA" ]; then
  echo "sealed_readbarrier: bwrap digest ${BWRAP_SHA} does not match the pinned ${TEKMERION_BWRAP_SHA256}" >&2
  exit 3
fi

realpath_m() { realpath -m "$1"; }

# A manifest is the single authoritative source. Refuse to mix it with an
# ad-hoc allow/allow-rw/deny set, then validate it fail-closed and decode the
# canonicalised sets. The validator records the SHA-256 of the exact bytes it
# parsed, so the digest in the log cannot diverge from the validated set.
if [ -n "$manifest" ]; then
  if [ "$adhoc" -eq 1 ]; then
    echo "sealed_readbarrier: --manifest cannot be combined with --allow/--allow-rw/--deny (one authoritative source)" >&2
    exit 2
  fi
  manifest_abs="$(realpath_m "$manifest")"
  manifest_tmp="$(mktemp "${TMPDIR:-/tmp}/barrier-manifest.XXXXXX")" || {
    echo "sealed_readbarrier: cannot create a temporary file for manifest decoding" >&2
    exit 4
  }
  if ! python3 "$ROOT/tools/validate_barrier_manifest.py" --nul "$manifest_abs" > "$manifest_tmp"; then
    rm -f "$manifest_tmp"
    exit 2
  fi
  while IFS= read -r -d '' tag; do
    case "$tag" in
      S) IFS= read -r -d '' manifest_sha || break;;
      A) IFS= read -r -d '' p || break; allows+=("$p");;
      R) IFS= read -r -d '' p || break; rw_allows+=("$p");;
      D) IFS= read -r -d '' p || break; denies+=("$p");;
    esac
  done < "$manifest_tmp"
  rm -f "$manifest_tmp"
fi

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
    case "$rd" in
      "$ra"|"$ra"/*)
        echo "sealed_readbarrier: deny path $rd is inside allow path $ra" >&2
        exit 2;;
    esac
  done
done

args=(--unshare-all --die-with-parent --cap-drop ALL --proc /proc --dev /dev --tmpfs /tmp)
# The system libraries the command needs. These are explicit, not a bind of
# `/`: the caller adds the HOL tree, the prelude, the object, the query and the
# lemma scripts. `/home` is deliberately NOT bound: the repository and the
# upstream proofs live under it on some hosts.
#
# --minimal-system drops /etc as well, keeping only the library/tool roots. The
# tradeoff: a command that reads /etc/passwd (user lookup) or /etc/resolv.conf
# (DNS) may fail. The exact binds are recorded in the log as system_binds.
system_binds=()
if [ "$minimal_system" -eq 1 ]; then
  system_bases=(/usr /bin /lib /lib64)
else
  system_bases=(/usr /bin /lib /lib64 /etc)
fi
for base in "${system_bases[@]}"; do
  if [ -e "$base" ]; then
    args+=(--ro-bind "$base" "$base")
    system_binds+=("$base")
  fi
done
for a in "${allows[@]:-}"; do
  [ -n "$a" ] || continue
  ra="$(realpath_m "$a")"
  [ -e "$ra" ] || { echo "sealed_readbarrier: allow path missing: $ra" >&2; exit 2; }
  # Skip a path already bound as a system root (a manifest may name one).
  already=0
  for sb in "${system_binds[@]:-}"; do [ "$ra" = "$sb" ] && already=1; done
  [ "$already" -eq 1 ] && continue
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

if [ "$print_args" -eq 1 ]; then
  printf '%q ' "${args[@]}"
  printf '\n'
  exit 0
fi

logdir="$(dirname "$log")"
if ! mkdir -p "$logdir"; then
  echo "sealed_readbarrier: cannot create barrier log directory $logdir (command not run)" >&2
  exit 4
fi
RB_ALLOW="$(for a in "${allows[@]:-}"; do [ -n "$a" ] && realpath_m "$a"; done | sort -u)"
RB_ALLOW_RW="$(for a in "${rw_allows[@]:-}"; do [ -n "$a" ] && realpath_m "$a"; done | sort -u)"
RB_DENY="$(for d in "${denies[@]:-}"; do [ -n "$d" ] && realpath_m "$d"; done | sort -u)"
RB_SYSTEM_BINDS="$(for b in "${system_binds[@]:-}"; do [ -n "$b" ] && printf '%s\n' "$b"; done | sort -u)"
export RB_ALLOW RB_ALLOW_RW RB_DENY RB_SYSTEM_BINDS RB_MANIFEST="$manifest_abs" \
  RB_MANIFEST_SHA="$manifest_sha" RB_BWRAP="$BWRAP_BIN" RB_BWRAP_SHA="$BWRAP_SHA"
if ! python3 - "$log" "$cwd" "$*" <<'PY'
import json, os, sys, time

def lines(name):
    return [x for x in os.environ.get(name, "").split("\n") if x]

def maybe(name):
    value = os.environ.get(name, "")
    return value if value else None

log, cwd, command = sys.argv[1], sys.argv[2], sys.argv[3]
now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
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
        "system_binds": lines("RB_SYSTEM_BINDS"),
        "manifest": maybe("RB_MANIFEST"),
        "manifest_sha256": maybe("RB_MANIFEST_SHA"),
        "launched_utc": now,
        "utc": now,
    },
    open(log, "w"),
    indent=1,
    sort_keys=True,
)
open(log, "a").write("\n")
PY
then
  echo "sealed_readbarrier: could not write barrier log $log (command not run)" >&2
  exit 4
fi
# The log must parse before the command is allowed to run.
if ! python3 - "$log" <<'PY'
import json, sys
json.load(open(sys.argv[1]))
PY
then
  echo "sealed_readbarrier: barrier log $log is not valid JSON (command not run)" >&2
  exit 4
fi

# Capture the command's real exit status without letting `set -e` abort before
# the post-run log update can record it.
if "$BWRAP" "${args[@]}"; then
  rc=0
else
  rc=$?
fi
if ! python3 - "$log" "$rc" <<'PY'
import json, sys
path, rc = sys.argv[1], int(sys.argv[2])
doc = json.load(open(path))
doc["exit_status"] = rc
open(path, "w").write(json.dumps(doc, indent=1, sort_keys=True) + "\n")
PY
then
  echo "sealed_readbarrier: could not record exit_status $rc in barrier log $log" >&2
  if [ "$rc" -ne 0 ]; then exit "$rc"; fi
  exit 4
fi
exit "$rc"
