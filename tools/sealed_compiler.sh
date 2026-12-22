#!/usr/bin/env bash
# sealed_compiler.sh -- architecture dispatcher for the native `sealed_bench`
# binary (`src/bin/sealed_bench.rs`).
#
# T11.87.9.  The harness calls this once per sealed target:
#
#   tools/sealed_compiler.sh <task> <arch> <object> <statement> <out> <workdir>
#
# and it dispatches on <arch>:
#
#   arm -> target/release/emit
#   x86 -> target/release/emit_x86
#
# invoked as
#
#   <emit> --task <task> --query <statement> --object <object> \
#          --mode answer --out <out>
#
# The dispatcher is deliberately blind to the human proof: it sees only the
# task id, the extracted query (<statement>) and the object.  It never names,
# resolves or passes a specification/proof path.  <workdir> is accepted for the
# harness contract and is not used to locate any input.
#
# Exit status: 2 on bad usage or an unknown architecture; otherwise the
# emitter's own exit status (1 is the emitter's controlled refusal, 0 success).
#
# --self-test checks the dispatch mapping (and emitter presence) without
# running the emitter.

set -u

script_dir="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$script_dir/.." && pwd)"

usage() {
  echo "usage: tools/sealed_compiler.sh <task> <arch> <object> <statement> <out> <workdir>" >&2
  echo "       tools/sealed_compiler.sh --self-test" >&2
  exit 2
}

# Print the emitter path for an arch; non-zero when the arch is not dispatched.
emit_for() {
  case "$1" in
    arm) printf '%s\n' "$repo/target/release/emit" ;;
    x86) printf '%s\n' "$repo/target/release/emit_x86" ;;
    *) return 1 ;;
  esac
}

self_test() {
  local rc=0 arch want got
  for mapping in "arm:target/release/emit" "x86:target/release/emit_x86"; do
    arch="${mapping%%:*}"
    want="$repo/${mapping#*:}"
    if ! got="$(emit_for "$arch")"; then
      echo "self-test FAIL: no dispatch for arch $arch" >&2
      rc=1
      continue
    fi
    if [ "$got" != "$want" ]; then
      echo "self-test FAIL: $arch -> $got (want $want)" >&2
      rc=1
    elif [ ! -x "$got" ]; then
      echo "self-test FAIL: $arch -> $got (not executable)" >&2
      rc=1
    else
      echo "self-test ok: $arch -> ${mapping#*:}"
    fi
  done
  if emit_for "mips" >/dev/null 2>&1; then
    echo "self-test FAIL: unsupported arch mips was dispatched" >&2
    rc=1
  else
    echo "self-test ok: unsupported arch is refused"
  fi
  return "$rc"
}

if [ "$#" -eq 1 ] && [ "$1" = "--self-test" ]; then
  self_test
  exit $?
fi

if [ "$#" -ne 6 ]; then
  usage
fi

task="$1"
arch="$2"
object="$3"
statement="$4"
out="$5"
workdir="$6"

if ! emit="$(emit_for "$arch")"; then
  echo "sealed_compiler: unsupported arch '$arch' (expected arm or x86)" >&2
  exit 2
fi
if [ ! -x "$emit" ]; then
  echo "sealed_compiler: emitter is missing or not executable: $emit" >&2
  exit 2
fi

# The in-repo emitters resolve the benchmark tree from the repository root.
cd "$repo" || {
  echo "sealed_compiler: cannot enter repository root $repo" >&2
  exit 2
}

# Only task/query/object are passed. No proof/specification path is referenced.
#
# Optional sealed-eval guard (XCII.528; T11.91.3).
#
# Two opt-ins share the same emitter flags:
#
#   * TEKMERION_SEALED_GUARD_MANIFEST + TEKMERION_SEALED_FREEZE_TAG: the
#     historical git-required sealed-eval path.
#   * TEKMERION_SEALED_FREEZE_ATTESTATION (with the manifest): the jail path.
#     The outside attestation replaces the git/tag/cleanliness checks; the
#     emitter still checks the manifest digest, its own binary digest and the
#     task membership. A freeze tag is optional and, when present, must agree
#     with the attestation.
#
# Setting only one of the first pair, or an attestation without a manifest, is
# a usage error (fail closed). With none set the invocation below is
# byte-identical to the default develop-mode call: the extra argument vector is
# empty and contributes no words.
guard_manifest="${TEKMERION_SEALED_GUARD_MANIFEST:-}"
guard_freeze_tag="${TEKMERION_SEALED_FREEZE_TAG:-}"
guard_attestation="${TEKMERION_SEALED_FREEZE_ATTESTATION:-}"
guard_args=()
if [ -n "$guard_attestation" ]; then
  if [ -z "$guard_manifest" ]; then
    echo "sealed_compiler: TEKMERION_SEALED_FREEZE_ATTESTATION requires TEKMERION_SEALED_GUARD_MANIFEST" >&2
    exit 2
  fi
  guard_args=(--sealed-eval --sealed-manifest "$guard_manifest" --freeze-attestation "$guard_attestation")
  if [ -n "$guard_freeze_tag" ]; then
    guard_args+=(--freeze-tag "$guard_freeze_tag")
  fi
elif [ -n "$guard_manifest" ] || [ -n "$guard_freeze_tag" ]; then
  if [ -z "$guard_manifest" ] || [ -z "$guard_freeze_tag" ]; then
    echo "sealed_compiler: TEKMERION_SEALED_GUARD_MANIFEST and TEKMERION_SEALED_FREEZE_TAG must both be set" >&2
    exit 2
  fi
  guard_args=(--sealed-eval --sealed-manifest "$guard_manifest" --freeze-tag "$guard_freeze_tag")
fi

exec "$emit" \
  --task "$task" \
  --query "$statement" \
  --object "$object" \
  --mode answer \
  --out "$out" \
  ${guard_args[@]+"${guard_args[@]}"}
