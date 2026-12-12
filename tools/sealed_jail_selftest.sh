#!/usr/bin/env bash
# sealed_jail_selftest.sh -- negative control for tools/sealed_jail.sh.
#
# T11.89.10, extended by T11.91.3.  Two sections:
#
# A. Proof-tree denial (unchanged).  Runs, *inside the same jail the harness
#    uses*, an open attempt on the target's human proof under
#    ``.bench/s2n-bignum/<arch>/proofs/`` and on a path under ``proofs/``, and
#    asserts every attempt is denied (the open returns non-zero with
#    ENOENT/EACCES).  It never reads or prints proof content: the probe only
#    opens the path with an input redirection and discards it.
#
# B. Sealed guard (T11.91.3).  Builds a freeze attestation outside the jail with
#    ``guard --attest`` and then, inside the jail:
#      (a) a listed object reaches the construction stage (the guard allows it;
#          the target then refuses structurally, which is not a guard refusal);
#      (b) a task that is not in ``sealed_ids`` is refused;
#      (c) an attestation whose manifest digest is tampered is refused;
#      (d) an attestation whose emitter digest is tampered is refused.
#
# It also prints whether each forbidden path is present/readable on the *host*
# (via stat, not by reading it), so the denial is demonstrably the jail's doing
# and not simply an absent file.
#
# Exit 0 when every check holds; 1 when one fails; 2 on setup.

set -u

script_dir="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$script_dir/.." && pwd)"
manifest="$repo/research/sealed/harness-manifest.json"
jail="$script_dir/sealed_jail.sh"
guard_bin="${GUARD_BIN:-$repo/target/release/guard}"
[ -x "$guard_bin" ] || guard_bin="$repo/target/debug/guard"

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

work="$(mktemp -d "${TMPDIR:-/tmp}/sealed-jail-selftest.XXXXXX")" || exit 2
trap 'rm -rf "$work"' EXIT

# ---------------------------------------------------------------------------
# A. Proof-tree denial inside the jail.
# ---------------------------------------------------------------------------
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
output="$("$jail" --run --object "$obj" --query "$qry" --workdir "$work" -- \
  /bin/sh -c "$probe_src" sh "$ml_files" "$jail_proof" "$proof_arm" "$proof_x86" "$proofs_tree" 2>&1)"
rc=$?
printf '%s\n' "$output"

if [ "$rc" -eq 0 ]; then
  echo "SELFTEST_RESULT denied=all object=readable rc=0"
else
  echo "SELFTEST_RESULT FAILED rc=$rc (a forbidden path was reachable or the object was not)"
  exit 1
fi

# ---------------------------------------------------------------------------
# B. Sealed guard inside the jail.
# ---------------------------------------------------------------------------
guard_manifest="$repo/research/sealed/population2/guard-manifest-xcii534.json"
pop_manifest="$repo/research/sealed/population2/harness-manifest.json"
pop_for_attest="$repo/research/sealed/population2/harness-manifest-jail2.json"
[ -f "$pop_for_attest" ] || pop_for_attest="$pop_manifest"

for p in "$guard_manifest" "$pop_manifest"; do
  if [ ! -f "$p" ]; then
    echo "SEALED_GUARD_SELFTEST setup: missing $p" >&2
    exit 2
  fi
done
if [ ! -x "$guard_bin" ]; then
  echo "SEALED_GUARD_SELFTEST setup: no guard binary (build target/release/guard)" >&2
  exit 2
fi
for e in "$repo/target/release/emit" "$repo/target/release/emit_x86"; do
  if [ ! -x "$e" ]; then
    echo "SEALED_GUARD_SELFTEST setup: missing emitter $e" >&2
    exit 2
  fi
done

# The population-2 guard manifest names its own freeze tag; use it verbatim.
mapfile -t guard_info < <(python3 - "$repo" "$pop_manifest" "$guard_manifest" <<'PY'
import json, os, sys

repo, pop, guard = sys.argv[1], sys.argv[2], sys.argv[3]
g = json.load(open(guard))
p = json.load(open(pop))
base = os.path.dirname(os.path.abspath(pop))

def real(x):
    return os.path.realpath(os.path.join(base, x))

arm = next(t for t in p["tasks"] if t["arch"] == "arm")
print(g["freeze_tag"])
print(arm["task"])
print(arm["arch"])
print(real(arm["object_path"]))
print(real(arm["statement_path"]))
PY
)
if [ "${#guard_info[@]}" -ne 5 ]; then
  echo "SEALED_GUARD_SELFTEST setup: cannot derive the guard target" >&2
  exit 2
fi
freeze_tag="${guard_info[0]}"
stask="${guard_info[1]}"
sarch="${guard_info[2]}"
sobj="${guard_info[3]}"
sqry="${guard_info[4]}"

att="$work/freeze-attestation.json"
att_manifest="$work/freeze-attestation-manifest.json"
att_emitter="$work/freeze-attestation-emitter.json"
sout="$work/answer.txt"
swd="$work/sealed-wd"
mkdir -p "$swd"

if ! "$guard_bin" --attest \
    --sealed-manifest "$guard_manifest" \
    --freeze-tag "$freeze_tag" \
    --population-manifest "$pop_for_attest" \
    --attestation-out "$att" \
    --emitter "arm=$repo/target/release/emit" \
    --emitter "x86=$repo/target/release/emit_x86"; then
  echo "SEALED_GUARD_SELFTEST setup: guard --attest refused" >&2
  exit 2
fi

run_sealed() {
  # $1 attestation, $2 task, $3 output file; the object/query are the arm target
  TEKMERION_JAIL_SEALED_MANIFEST="$guard_manifest" \
  TEKMERION_JAIL_FREEZE_ATTESTATION="$1" \
    "$jail" "$2" "$sarch" "$sobj" "$sqry" "$3" "$swd" 2>&1
}

sealed_fail=0

# (a) A listed task/object passes the guard and reaches construction.
out="$work/sealed-positive.txt"
run_sealed "$att" "$stask" "$sout" >"$out" 2>&1
prc=$?
if [ "$prc" -eq 1 ] \
   && grep -q "admitted by the operation registry" "$out" \
   && ! grep -q "not in the sealed manifest\|does not match the freeze attestation\|cannot run git" "$out"; then
  echo "SEALED_GUARD ok listed-object accepted stage=construction rc=$prc"
else
  echo "SEALED_GUARD FAIL listed-object rc=$prc"
  sealed_fail=1
fi
printf '%s\n' "$(tail -n 2 "$out")"

# (b) A task that is not in sealed_ids is refused.
out="$work/sealed-unlisted.txt"
unlisted="arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT"
run_sealed "$att" "$unlisted" "$sout" >"$out" 2>&1
prc=$?
if [ "$prc" -eq 1 ] && grep -q "not in the sealed manifest" "$out"; then
  echo "SEALED_GUARD ok unlisted-task refused rc=$prc"
else
  echo "SEALED_GUARD FAIL unlisted-task rc=$prc"
  sealed_fail=1
fi
printf '%s\n' "$(tail -n 2 "$out")"

# (c) A tampered manifest digest is refused.
python3 - "$att" "$att_manifest" <<'PY'
import json, sys
src, dst = sys.argv[1], sys.argv[2]
d = json.load(open(src))
d["manifest_sha256"] = "0" * 64
json.dump(d, open(dst, "w"), indent=2)
PY
out="$work/sealed-manifest-tamper.txt"
run_sealed "$att_manifest" "$stask" "$sout" >"$out" 2>&1
prc=$?
if [ "$prc" -eq 1 ] && grep -q "sealed manifest digest" "$out" && grep -q "does not match" "$out"; then
  echo "SEALED_GUARD ok tampered-manifest refused rc=$prc"
else
  echo "SEALED_GUARD FAIL tampered-manifest rc=$prc"
  sealed_fail=1
fi
printf '%s\n' "$(tail -n 2 "$out")"

# (d) A tampered emitter digest is refused.
python3 - "$att" "$att_emitter" <<'PY'
import json, sys
src, dst = sys.argv[1], sys.argv[2]
d = json.load(open(src))
d["emitters"]["arm"]["sha256"] = "0" * 64
json.dump(d, open(dst, "w"), indent=2)
PY
out="$work/sealed-emitter-tamper.txt"
run_sealed "$att_emitter" "$stask" "$sout" >"$out" 2>&1
prc=$?
if [ "$prc" -eq 1 ] && grep -q "emitter digest" "$out" && grep -q "does not match" "$out"; then
  echo "SEALED_GUARD ok tampered-emitter refused rc=$prc"
else
  echo "SEALED_GUARD FAIL tampered-emitter rc=$prc"
  sealed_fail=1
fi
printf '%s\n' "$(tail -n 2 "$out")"

if [ "$sealed_fail" -ne 0 ]; then
  echo "SELFTEST_RESULT FAILED sealed-guard"
  exit 1
fi
echo "SELFTEST_RESULT denied=all object=readable sealed_guard=list+unlisted+manifest+emitter rc=0"
exit 0
