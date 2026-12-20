#!/usr/bin/env bash
# sealed_jail.sh -- run the sealed construction engine inside a bubblewrap jail
# that exposes only the task's object, the extracted query, the emitter binary
# and its runtime libraries.  The repository tree is not present in the jail,
# so the target's human proof and the benchmark proof/``.ml`` corpus are
# unreachable from the engine.
#
# T11.89.10.  The companion ``tools/sealed_bench.py --jail`` enforces this
# wrapper; it is not advisory.  The negative control is
# ``tools/sealed_jail_selftest.sh``.
#
# Two calling modes
# -----------------
#   # emitter mode (what the harness runs):
#   sealed_jail.sh [--plan-only] <task> <arch> <object> <statement> <out> <workdir>
#
#   `--plan-only` (T11.118.4) passes the emitter's non-writing plan mode through
#   the same stub, builder and route-selection path.  It exercises the exact
#   frozen spend command line without writing an answer or touching reserve
#   state; use it as the routing gate before any spend is applied.
#
#   # probe mode (the negative control, and any debugging):
#   sealed_jail.sh --run [--object OBJ] [--query QRY] [--workdir WD] -- <cmd...>
#
# Jail contents (allow set)
# -------------------------
#   * read-only /usr /lib /lib64 /bin /etc  -- dynamic-linker/runtime only;
#   * /proc and /dev (minimal), a fresh tmpfs /tmp;
#   * a freshly built read-only *stub* at /repo carrying only:
#       - a minimal ``Cargo.toml`` and ``tools/`` dir, because ``repo_root()``
#         walks up from cwd until it finds ``tools/`` (dir) + ``Cargo.toml``;
#       - the non-proof answer-assembly sources (``tools/bridge*.ml``,
#         ``tools/csat_lib.ml``, ``.bench/hol-light/Cadical/*.ml``);
#       - the task's object, copied once under
#         ``/repo/.bench/s2n-bignum/<relative path>``.  The engine's
#         ``policy.check_object`` requires the object to sit under its
#         ``<repo>/.bench/s2n-bignum`` root, so the object is presented at the
#         jail-internal path rather than its host path.  Only that one file is
#         staged; no sibling or ``proofs/`` entry is ever copied;
#       - the extracted query, copied to ``/repo/.bench/sealed-query/``;
#       - in sealed mode only, the tracked protected evaluation reserve manifest
#         ``research/axis-a/sealed-reserve.json`` at the same repo-relative path
#         (the guard requires it fail-closed in ``sealed-eval`` mode).
#     The emitter runs with cwd=/repo, so ``repo_root()`` resolves to the stub.
#   * the caller's work directory, bound writable at its own absolute path.
#
# Sealed mode (T11.91.3)
# ----------------------
# When both ``TEKMERION_JAIL_SEALED_MANIFEST`` and
# ``TEKMERION_JAIL_FREEZE_ATTESTATION`` name files, the wrapper stages them at
# ``/repo/sealed/guard-manifest.json`` and
# ``/repo/sealed/freeze-attestation.json`` (the whole /repo stub is read-only)
# and appends
#
#   --sealed-eval --sealed-manifest /repo/sealed/guard-manifest.json \
#   --freeze-attestation /repo/sealed/freeze-attestation.json
#
# to the emitter's argument vector. The emitter then checks the manifest digest
# and its own binary digest against the attestation and skips the git/tag checks
# that cannot run inside the jail. Setting exactly one variable is a usage error
# (fail closed). With neither set the invocation is byte-identical to the
# historical develop-mode call.
#
# Deny set (never bound): the repository root, ``.bench/s2n-bignum/*/proofs``,
# any ``proofs/`` tree, ``research/`` and ``.bench/ml_files``.  ``--unshare-all``
# also removes the network.
#
# The theorem name is derived from the task id (its final dotted component);
# for every sealed target this is byte-identical to the ``theorem_name`` that
# ``.bench/problems.json`` carries, so the jail never exposes that file either.
#
# Exit status: the emitter's (or the probe command's) status; 2 on a jail setup
# or usage error.

set -u

script_dir="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$script_dir/.." && pwd)"
s2n_host="$repo/.bench/s2n-bignum"
BWRAP="${BWRAP:-bwrap}"

die() {
  echo "sealed_jail: $*" >&2
  exit 2
}

usage() {
  echo "usage: tools/sealed_jail.sh [--plan-only] <task> <arch> <object> <statement> <out> <workdir>" >&2
  echo "       tools/sealed_jail.sh --run [--object OBJ] [--query QRY] [--workdir WD] -- <cmd...>" >&2
  exit 2
}

[ -x "$(command -v "$BWRAP" 2>/dev/null || true)" ] || die "bubblewrap ($BWRAP) is not available"

# ---------------------------------------------------------------------------
# The read-only stub at /repo: non-proof runtime data + this task's inputs.
# ---------------------------------------------------------------------------
stub=""
cleanup() {
  if [ -n "$stub" ] && [ -d "$stub" ]; then
    rm -rf "$stub"
  fi
}
trap cleanup EXIT

build_stub() {
  stub="$(mktemp -d "${TMPDIR:-/tmp}/sealed-jail-stub.XXXXXX")" || die "mktemp failed"
  mkdir -p "$stub/tools" "$stub/.bench/hol-light/Cadical" || die "cannot build stub"

  # repo_root() only checks that these two entries exist.
  printf '[package]\nname = "tekmerion-sealed-stub"\nversion = "0.0.0"\n' \
    > "$stub/Cargo.toml" || die "cannot write stub Cargo.toml"

  # Non-proof sources the emitter inlines in `--mode answer` (ANSWER_SOURCES
  # and route_support_sources).  Copy only these; the proof tree is never seen.
  local rel
  for rel in \
    tools/bridge.ml \
    tools/csat_lib.ml \
    tools/bridge_signed.ml \
    tools/bridge_seeded.ml \
    tools/bridge_fwd_mont.ml \
    tools/bridge_cmul.ml \
    tools/bridge_triple_ref.ml \
    tools/bridge_half_compat.ml \
    tools/bridge_half.ml \
    tools/bridge_half_ref.ml \
    .bench/hol-light/Cadical/dimacs.ml \
    .bench/hol-light/Cadical/cnf.ml \
    .bench/hol-light/Cadical/ldrup.ml
  do
    if [ -f "$repo/$rel" ]; then
      mkdir -p "$stub/$(dirname "$rel")"
      cp -f "$repo/$rel" "$stub/$rel" || die "cannot stage $rel into stub"
    fi
  done
}

real() {
  realpath -e -- "$1" 2>/dev/null
}

# Stage the object under the stub's s2n root and set STAGED_OBJECT to the
# jail-internal path.  Only the single object file is copied.
STAGED_OBJECT=""
stage_object() {
  local oreal rel
  oreal="$(real "$1")" || die "object not found: $1"
  case "$oreal" in
    *.ml|*.ML) die "refusing proof source as object: $1" ;;
  esac
  case "/$oreal" in
    *"/proofs/"*|*"/ml_files/"*|*"/toplevel-thms/"*)
      die "refusing forbidden proof path as object: $1" ;;
  esac
  case "$oreal" in
    "$s2n_host"/*) rel="${oreal#"$s2n_host"/}" ;;
    *) rel="sealed/$(basename "$oreal")" ;;
  esac
  mkdir -p "$stub/.bench/s2n-bignum/$(dirname "$rel")" || die "cannot stage object dir"
  cp -f "$oreal" "$stub/.bench/s2n-bignum/$rel" || die "cannot stage object"
  STAGED_OBJECT="/repo/.bench/s2n-bignum/$rel"
}

STAGED_QUERY=""
stage_query() {
  local qreal base
  qreal="$(real "$1")" || die "query not found: $1"
  case "$qreal" in
    *.ml|*.ML) die "refusing proof source as query: $1" ;;
  esac
  case "/$qreal" in
    *"/proofs/"*|*"/ml_files/"*|*"/toplevel-thms/"*)
      die "refusing forbidden proof path as query: $1" ;;
  esac
  base="$(basename "$qreal")"
  mkdir -p "$stub/.bench/sealed-query" || die "cannot stage query dir"
  cp -f "$qreal" "$stub/.bench/sealed-query/$base" || die "cannot stage query"
  STAGED_QUERY="/repo/.bench/sealed-query/$base"
}

# Stage the sealed guard manifest and its freeze attestation. Both are
# read-only inside the jail (the /repo mount is ro-bind).
STAGED_SEALED_MANIFEST="/repo/sealed/guard-manifest.json"
STAGED_FREEZE_ATTESTATION="/repo/sealed/freeze-attestation.json"
stage_sealed() {
  local manifest attestation
  manifest="$(real "$1")" || die "sealed manifest not found: $1"
  attestation="$(real "$2")" || die "freeze attestation not found: $2"
  mkdir -p "$stub/sealed" || die "cannot stage sealed dir"
  cp -f "$manifest" "$stub/sealed/guard-manifest.json" \
    || die "cannot stage the sealed manifest"
  cp -f "$attestation" "$stub/sealed/freeze-attestation.json" \
    || die "cannot stage the freeze attestation"
}

# Stage the active reserve manifest at the path guard::default_reserve_path
# resolves relative to /repo. It is mandatory in sealed-eval mode (fail closed).
STAGED_RESERVE="/repo/research/axis-a/sealed-reserve.json"
stage_reserve() {
  local reserve
  reserve="$(real "$repo/research/axis-a/sealed-reserve.json")" \
    || die "reserve manifest not found: research/axis-a/sealed-reserve.json"
  mkdir -p "$stub/research/axis-a" || die "cannot stage reserve dir"
  cp -f "$reserve" "$stub/research/axis-a/sealed-reserve.json" \
    || die "cannot stage the reserve manifest"
}

# ---------------------------------------------------------------------------
# Runtime binds shared by both modes.
# ---------------------------------------------------------------------------
runtime_binds=()
add_ro_host() {
  if [ -e "$1" ]; then
    runtime_binds+=(--ro-bind "$1" "$1")
  fi
}
add_ro_host /usr
add_ro_host /lib
add_ro_host /lib64
add_ro_host /bin
add_ro_host /etc

common_mounts=()
build_common_mounts() {
  common_mounts=(
    --unshare-all
    --die-with-parent
    --new-session
    "${runtime_binds[@]}"
    --proc /proc
    --dev /dev
    --tmpfs /tmp
    --ro-bind "$stub" /repo
    --chdir /repo
    --setenv PATH /usr/bin:/bin
  )
  # disasm.rs resolves its capability-probe fixtures through the compile-time
  # CARGO_MANIFEST_DIR (this repository root), not repo_root(): bind exactly the
  # two tiny ELF fixtures at those absolute paths.  Nothing else under
  # tests/fixtures is exposed.
  local f
  for f in tests/fixtures/aarch64_add.o tests/fixtures/x86_add.o; do
    if [ -f "$repo/$f" ]; then
      common_mounts+=(--ro-bind "$repo/$f" "$repo/$f")
    fi
  done
}

# Run bubblewrap.  When TEKMERION_SEALED_JAIL_PRINT=1, print the exact argument
# vector instead of executing it (used to quote the command in the receipt).
run_bwrap() {
  if [ "${TEKMERION_SEALED_JAIL_PRINT:-0}" = "1" ]; then
    printf '%q ' "$BWRAP" "$@"
    printf '\n'
    return 0
  fi
  "$BWRAP" "$@"
}

# ---------------------------------------------------------------------------
# Probe mode: same jail, caller-supplied command.
# ---------------------------------------------------------------------------
run_mode() {
  local object="" query="" workdir=""
  local -a cmd=()
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --object) shift; [ "$#" -gt 0 ] || usage; object="$1"; shift ;;
      --query) shift; [ "$#" -gt 0 ] || usage; query="$1"; shift ;;
      --workdir) shift; [ "$#" -gt 0 ] || usage; workdir="$1"; shift ;;
      --) shift; cmd=("$@"); break ;;
      *) die "unexpected argument in --run mode: $1" ;;
    esac
  done
  [ "${#cmd[@]}" -gt 0 ] || die "no command after --"

  build_stub
  local -a extra=()
  if [ -n "$object" ]; then
    stage_object "$object"
    extra+=(--setenv SEALED_JAIL_OBJECT "$STAGED_OBJECT")
  fi
  if [ -n "$query" ]; then
    stage_query "$query"
    extra+=(--setenv SEALED_JAIL_QUERY "$STAGED_QUERY")
  fi
  if [ -n "$workdir" ]; then
    local w; w="$(real "$workdir")" || die "workdir not found: $workdir"
    extra+=(--bind "$w" "$w")
  fi
  build_common_mounts
  run_bwrap "${common_mounts[@]}" "${extra[@]}" -- "${cmd[@]}"
}

# ---------------------------------------------------------------------------
# Emitter mode: the harness contract.
# ---------------------------------------------------------------------------
emit_mode() {
  local plan_only=0
  if [ "${1:-}" = "--plan-only" ]; then
    plan_only=1
    shift
  fi
  [ "$#" -eq 6 ] || usage
  local task="$1" arch="$2" object="$3" statement="$4" out="$5" workdir="$6"

  local emit
  case "$arch" in
    arm) emit="$repo/target/release/emit" ;;
    x86) emit="$repo/target/release/emit_x86" ;;
    *) die "unsupported arch '$arch' (expected arm or x86)" ;;
  esac
  [ -x "$emit" ] || die "emitter is missing or not executable: $emit"

  local workdir_real
  workdir_real="$(real "$workdir")" || die "workdir not found: $workdir"

  local out_dir out_base out_dir_real out_real
  out_dir="$(dirname -- "$out")"
  out_base="$(basename -- "$out")"
  out_dir_real="$(real "$out_dir")" || die "output directory not found: $out_dir"
  out_real="$out_dir_real/$out_base"

  # The theorem is the task id's final dotted component; it equals the
  # problems.json `theorem_name` for every sealed target, so problems.json is
  # not exposed.
  local theorem="${task##*.}"
  [ -n "$theorem" ] || die "cannot derive a theorem name from task '$task'"

  build_stub
  stage_object "$object"
  stage_query "$statement"

  local sealed_manifest="${TEKMERION_JAIL_SEALED_MANIFEST:-}"
  local sealed_attestation="${TEKMERION_JAIL_FREEZE_ATTESTATION:-}"
  local -a sealed_args=()
  if [ -n "$sealed_manifest" ] || [ -n "$sealed_attestation" ]; then
    if [ -z "$sealed_manifest" ] || [ -z "$sealed_attestation" ]; then
      die "TEKMERION_JAIL_SEALED_MANIFEST and TEKMERION_JAIL_FREEZE_ATTESTATION must both be set"
    fi
    stage_sealed "$sealed_manifest" "$sealed_attestation"
    stage_reserve
    sealed_args=(
      --sealed-eval
      --sealed-manifest "$STAGED_SEALED_MANIFEST"
      --freeze-attestation "$STAGED_FREEZE_ATTESTATION"
    )
  fi

  local -a plan_args=()
  if [ "$plan_only" -eq 1 ]; then
    plan_args=(--plan-only)
  fi

  build_common_mounts
  local -a wbinds=(--bind "$workdir_real" "$workdir_real")
  if [ "$out_dir_real" != "$workdir_real" ]; then
    wbinds+=(--bind "$out_dir_real" "$out_dir_real")
  fi
  run_bwrap "${common_mounts[@]}" \
    --ro-bind "$emit" /opt/emit \
    "${wbinds[@]}" \
    -- /opt/emit \
      --task "$task" \
      --query "$STAGED_QUERY" \
      --object "$STAGED_OBJECT" \
      --theorem "$theorem" \
      --mode answer \
      --out "$out_real" \
      ${plan_args[@]+"${plan_args[@]}"} \
      ${sealed_args[@]+"${sealed_args[@]}"}
}

if [ "${1:-}" = "--run" ]; then
  shift
  run_mode "$@"
else
  emit_mode "$@"
fi
