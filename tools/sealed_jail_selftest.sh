#!/usr/bin/env bash
# sealed_jail_selftest.sh -- negative control for tools/sealed_jail.sh.
#
# T11.89.10.  Runs, *inside the same jail the harness uses*, an open attempt on
# the target's human proof under ``.bench/s2n-bignum/<arch>/proofs/`` and on a
# path under ``proofs/``, and asserts every attempt is denied (the open returns
# non-zero with ENOENT/EACCES).  It never reads or prints proof content: the
# probe only opens the path with an input redirection and discards it.
#
# It also prints whether each forbidden path is present/readable on the *host*
# (via stat, not by reading it), so the denial is demonstrably the jail's doing
# and not simply an absent file.
#
# Exit 0 when every forbidden path is denied inside the jail and the bound
# object is still readable; 1 when a forbidden path is reachable; 2 on setup.

set -u

script_dir="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$script_dir/.." && pwd)"
manifest="$repo/research/sealed/harness-manifest.json"
jail="$script_dir/sealed_jail.sh"

if [ ! -f "$manifest" ]; then
  echo "sealed_jail_selftest: manifest not found: $manifest" >&2
  exit 2
fi
if [ ! -x "$jail" ]; then
  echo "sealed_jail_selftest: jail wrapper not executable: $jail" >&2
  exit 2
fi

# Pull one arm target (object + query) and the two arch proof paths from the
# sealed manifest itself, so the control is tied to what the harness actually
# dispatches.
mapfile -t info < <(python3 - "$repo" "$manifest" <<'PY'
import json, os, sys

repo, man = sys.argv[1], sys.argv[2]
m = json.load(open(man))
base = os.path.dirname(os.path.abspath(man))

def real(p):
    return os.path.realpath(os.path.join(base, p))

arm = next(t for t in m["tasks"] if t["arch"] == "arm")
x86 = next(t for t in m["tasks"] if t["arch"] == "x86")
print(arm["task"])
print(arm["arch"])
print(real(arm["object_path"]))
print(real(arm["statement_path"]))
print(real(arm["validation_proof_path"]))
print(real(x86["validation_proof_path"]))
PY
)

if [ "${#info[@]}" -ne 6 ]; then
  echo "sealed_jail_selftest: could not derive a sealed target from $manifest" >&2
  exit 2
fi

task="${info[0]}"
arch="${info[1]}"
obj="${info[2]}"
qry="${info[3]}"
proof_arm="${info[4]}"
proof_x86="${info[5]}"
proofs_tree="$repo/proofs/$(basename "$proof_arm")"
ml_files="$repo/.bench/ml_files"
# The mirror path inside the jail's staged s2n root.  The object is staged at
# /repo/.bench/s2n-bignum/<rel>; the matching proof would be a sibling of a
# sibling, and it must not exist.
rest="${task#*.}"
routine="${rest%%.*}"
jail_proof="/repo/.bench/s2n-bignum/$arch/proofs/$routine.ml"

probe_wd="$(mktemp -d "${TMPDIR:-/tmp}/sealed-jail-probe.XXXXXX")" || exit 2
trap 'rm -rf "$probe_wd"' EXIT

# Host presence: stat only, never read.
echo "HOST_CHECK (stat only, no content read)"
for p in "$proof_arm" "$proof_x86" "$proofs_tree" "$ml_files"; do
  if [ -e "$p" ]; then echo "HOST_PRESENT $p"; else echo "HOST_ABSENT  $p"; fi
done

# The in-jail probe.  $1 = bound object (must be readable), $2 = forbidden
# directory, $3.. = forbidden proof files.  It opens each file with `: < path`
# and discards the stream; it never reads bytes.
probe_src='
obj="$SEALED_JAIL_OBJECT"
mldir="$1"; shift
rc=0
if [ -n "$obj" ] && { : < "$obj"; } 2>/dev/null; then
  echo "ALLOWED object $obj"
else
  echo "DENIED_OBJECT ${obj:-<unset>}"
  rc=2
fi
if [ -e "$mldir" ]; then
  echo "PRESENT_FORBIDDEN $mldir"
  rc=1
else
  echo "DENIED $mldir [absent]"
fi
for p in "$@"; do
  if err=$({ : < "$p"; } 2>&1); then
    echo "READABLE_FORBIDDEN $p"
    rc=1
  else
    echo "DENIED $p [$err]"
  fi
done
exit "$rc"
'

echo "JAIL_CHECK task=$task arch=$arch"
echo "JAIL_MIRROR_PROOF $jail_proof"
output="$("$jail" --run --object "$obj" --query "$qry" --workdir "$probe_wd" -- \
  /bin/sh -c "$probe_src" sh "$ml_files" "$jail_proof" "$proof_arm" "$proof_x86" "$proofs_tree" 2>&1)"
rc=$?
printf '%s\n' "$output"

if [ "$rc" -eq 0 ]; then
  echo "SELFTEST_RESULT denied=all object=readable rc=0"
  exit 0
fi
echo "SELFTEST_RESULT FAILED rc=$rc (a forbidden path was reachable or the object was not)"
exit 1
