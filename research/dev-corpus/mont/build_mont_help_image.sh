#!/usr/bin/env bash
# build_mont_help_image.sh -- build a reproducible preloaded Mont_help module
# (T11.112.6).
#
# The committed proof sources remain the origin.  This script:
#   1. rebuilds the *real* committed Dev_moduli + Mont_help modules from
#      committed sources with build_mont_help.sh (no load test yet);
#   2. compiles/links a generator against the real Mont_help and runs it once
#      under tools/cap.sh, producing the raw theorem image and a canonical
#      semantic table (every theorem's conclusion/hypotheses SHA-256 and axiom
#      mask);
#   3. generates the preloaded Mont_help module (verbatim non-theorem prefix
#      + image digest guard + Marshal load of the 118 theorem values), writes
#      the unmistakable TEKMERION_PRELOADED_IMAGE_MARKER file in the preloaded
#      library, compiles it, and verifies:
#        - the semantic table produced from the loaded image matches the real
#          kernel table byte-for-byte;
#        - the committed load test links/loads and prints
#          MONT_HELP_LOAD_TEST_OK.
#
# Output layout under OUT_DIR (default .bench/xcii706/preloaded, git-ignored):
#   real_lib/          committed Dev_moduli + real Mont_help compiled modules
#                      (kernel-replayed, no preloaded marker)
#   preloaded_lib/     Dev_moduli + preloaded Mont_help (same module interface)
#                      plus TEKMERION_PRELOADED_IMAGE_MARKER (development only)
#   images/mont_help.image   raw marshaled theorem image
#   build/             generated sources, semantic tables, logs
#   summary.txt        deterministic digests/sizes + source hashes
#
# Every OCaml compile/link/load and the generator run passes through
# tools/cap.sh; one heavy process at a time.  No input is read from .bench/**
# or any human proof.
#
# Usage:
#   research/dev-corpus/mont/build_mont_help_image.sh [OUT_DIR]
#   research/dev-corpus/mont/build_mont_help_image.sh [OUT_DIR] \
#       --use-image research/dev-corpus/mont/mont_help.image
#
# --use-image skips the slow real-kernel generator and builds the preloaded
# library from the committed deterministic image, checking its SHA-256 and
# the committed semantic table digest (mont_help_image.digest).
#
# Trust fence (T11.114.3): only the preloaded_lib carries the marker and is
# refused by tools/sealed_capture.sh default captures.  The real_lib (and the
# build_mont_help.sh kernel-replay build) carries no marker and is accepted.
# Development-corpus captures may opt in with
# --allow-preloaded-image-dev-corpus for a research/dev-corpus/ target.
# Environment: HOL_LIGHT_DIR, APPROVED_LIB_DIR, MONT_CAP (default 6G),
#              MONT_COMPILE_TIMEOUT (900), MONT_GENERATE_TIMEOUT (1500),
#              MONT_RUN_TIMEOUT (300).

set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"

H="${HOL_LIGHT_DIR:-$ROOT/.bench/hol-light-stamp3}"
APPROVED="${APPROVED_LIB_DIR:-$ROOT/.bench/xcii34/gen}"
OUT=""
USE_IMAGE=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --use-image)
      [ "$#" -ge 2 ] || { echo "build_mont_help_image: --use-image needs a path" >&2; exit 2; }
      USE_IMAGE="$2"; shift 2;;
    --use-image=*) USE_IMAGE="${1#--use-image=}"; shift;;
    -h|--help) sed -n '2,45p' "$0"; exit 0;;
    -*) echo "build_mont_help_image: unknown option $1" >&2; exit 2;;
    *)
      if [ -z "$OUT" ]; then OUT="$1"; shift; else
        echo "build_mont_help_image: unexpected argument $1" >&2; exit 2
      fi;;
  esac
done
[ -n "$OUT" ] || OUT="$ROOT/.bench/xcii706/preloaded"

CAP="${MONT_CAP:-6G}"
COMPILE_TIMEOUT="${MONT_COMPILE_TIMEOUT:-900}"
GENERATE_TIMEOUT="${MONT_GENERATE_TIMEOUT:-1500}"
RUN_TIMEOUT="${MONT_RUN_TIMEOUT:-300}"

B="$H/_opam/bin"
GEN_BIN="${TEKMERION_GEN_BIN:-$ROOT/target/debug/dev_corpus_mont_gen_mont_help_image}"
if [ ! -x "$GEN_BIN" ] && [ -x "$ROOT/target/release/dev_corpus_mont_gen_mont_help_image" ]; then
  GEN_BIN="$ROOT/target/release/dev_corpus_mont_gen_mont_help_image"
fi
if [ ! -x "$GEN_BIN" ]; then
  echo "build_mont_help_image: missing native generator (build with: cargo build --offline --bin dev_corpus_mont_gen_mont_help_image)" >&2
  exit 2
fi
if [ ! -x "$ROOT/tools/cap.sh" ]; then
  echo "build_mont_help_image: missing executable $ROOT/tools/cap.sh" >&2
  exit 2
fi
for src in \
  "$ROOT/research/dev-corpus/shared/mont_telescopes.ml" \
  "$ROOT/research/dev-corpus/mont/mont_help_extra.ml" \
  "$ROOT/research/dev-corpus/mont/mont_help_widths.ml" \
  "$ROOT/research/dev-corpus/mont/dev_moduli.ml" \
  "$ROOT/src/bin/dev_corpus_mont_gen_mont_help_image.rs" \
  "$ROOT/src/tools/dev_corpus_generators.rs"; do
  if [ ! -f "$src" ]; then
    echo "build_mont_help_image: missing committed input $src" >&2
    exit 2
  fi
done

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
REAL_LIB="$OUT/real_lib"
PRELOADED_LIB="$OUT/preloaded_lib"
BUILD="$OUT/build"
IMAGES="$OUT/images"
mkdir -p "$REAL_LIB" "$PRELOADED_LIB" "$BUILD" "$IMAGES"

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

IMAGE_PATH_FOR_LOADER=""
IMAGE_SHA=""
IMAGE_BYTES=""
SEM_SHA=""

if [ -n "$USE_IMAGE" ]; then
  [ -f "$USE_IMAGE" ] || { echo "build_mont_help_image: image not found: $USE_IMAGE" >&2; exit 2; }
  IMAGE_PATH_FOR_LOADER="$(realpath -m "$USE_IMAGE")"
  IMAGE_SHA="$(sha256sum "$IMAGE_PATH_FOR_LOADER" | cut -d' ' -f1)"
  IMAGE_BYTES="$(stat -c%s "$IMAGE_PATH_FOR_LOADER")"
fi

run_capped_logged() {
  # run_capped_logged <label> <timeout> <outlog> <cmd...>
  local label="$1" timeout="$2" outlog="$3"
  shift 3
  local rc=0
  "$ROOT/tools/cap.sh" --timeout "$timeout" "$CAP" -- "$@" \
    > "$outlog" 2> "$outlog.err" || rc=$?
  cat "$outlog.err" >&2
  if [ "$rc" -ne 0 ]; then
    echo "build_mont_help_image: $label failed rc=$rc" >&2
    tail -20 "$outlog" >&2 || true
    return "$rc"
  fi
  return 0
}

if [ -z "$USE_IMAGE" ]; then
  # 1. Real committed modules (compile only; no kernel load here).
  echo "build_mont_help_image: building real committed modules in $REAL_LIB"
  rm -f "$REAL_LIB/TEKMERION_PRELOADED_IMAGE_MARKER"
  MONT_CAP="$CAP" MONT_COMPILE_TIMEOUT="$COMPILE_TIMEOUT" \
    "$ROOT/research/dev-corpus/mont/build_mont_help.sh" "$REAL_LIB" \
    > "$BUILD/real_lib_build.log" 2>&1
  tail -5 "$BUILD/real_lib_build.log"
  if [ -e "$REAL_LIB/TEKMERION_PRELOADED_IMAGE_MARKER" ] \
     || grep -q 'TEKMERION_PRELOADED_IMAGE_MARKER_V1\|Marshal.from_string' "$REAL_LIB/mont_help.ml"; then
    echo "build_mont_help_image: real_lib unexpectedly carries a preloaded marker" >&2
    exit 1
  fi

  # 2. Generator source, compile, link, and one real kernel load.
  "$GEN_BIN" gen --out "$BUILD/mont_help_image_gen.ml"
  (
    cd "$BUILD"
    "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
      "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$REAL_LIB" -I "$BUILD" -I +unix \
      -c mont_help_image_gen.ml -w -a
  )
  (
    cd "$BUILD"
    "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
      "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
      "$H/hol_lib.cmxa" -I "$H" -I "$REAL_LIB" -I "$BUILD" \
      "$REAL_LIB/x25_prelude_arm.cmx" "$REAL_LIB/x25_defs.cmx" \
      "$REAL_LIB/dev_moduli.cmx" "$REAL_LIB/mont_help.cmx" \
      "$BUILD/mont_help_image_gen.cmx" -o "$BUILD/mont_help_image_gen.exe"
  )

  echo "build_mont_help_image: running real Mont_help generator (slow, once)"
  run_capped_logged generate "$GENERATE_TIMEOUT" "$BUILD/generate.log" \
    "$BUILD/mont_help_image_gen.exe" "$IMAGES/mont_help.image" "$BUILD/semantics.real.txt"
  tail -3 "$BUILD/generate.log"
  grep -E '^(MONT_HELP_IMAGE_WRITTEN)$' "$BUILD/generate.log" || {
    echo "build_mont_help_image: generator did not print completion marker" >&2
    exit 1
  }

  IMAGE_PATH_FOR_LOADER="$IMAGES/mont_help.image"
  IMAGE_SHA="$(sha256sum "$IMAGE_PATH_FOR_LOADER" | cut -d' ' -f1)"
  IMAGE_BYTES="$(stat -c%s "$IMAGE_PATH_FOR_LOADER")"
  SEM_SHA="$(sha256sum "$BUILD/semantics.real.txt" | cut -d' ' -f1)"
  echo "build_mont_help_image: image bytes=$IMAGE_BYTES sha256=$IMAGE_SHA"
  echo "build_mont_help_image: real semantics sha256=$SEM_SHA"
else
  echo "build_mont_help_image: using existing image $IMAGE_PATH_FOR_LOADER"
  cp "$IMAGE_PATH_FOR_LOADER" "$IMAGES/mont_help.image"
  cp "$ROOT/research/dev-corpus/mont/mont_help_image.semantics.txt" "$BUILD/semantics.real.txt"
  SEM_SHA="$(sha256sum "$BUILD/semantics.real.txt" | cut -d' ' -f1)"
  echo "build_mont_help_image: image bytes=$IMAGE_BYTES sha256=$IMAGE_SHA"
  echo "build_mont_help_image: expected semantics sha256=$SEM_SHA"
fi

# The committed digest (when present) pins the image and semantic table.
DIGEST_FILE="$ROOT/research/dev-corpus/mont/mont_help_image.digest"
if [ -f "$DIGEST_FILE" ]; then
  want_image="$(sed -n 's/^image_sha256=//p' "$DIGEST_FILE" | head -1)"
  want_sem="$(sed -n 's/^semantics_sha256=//p' "$DIGEST_FILE" | head -1)"
  if [ -n "$want_image" ] && [ "$want_image" != "$IMAGE_SHA" ]; then
    echo "build_mont_help_image: image digest mismatch: got=$IMAGE_SHA expected=$want_image" >&2
    exit 1
  fi
  if [ -n "$want_sem" ] && [ "$want_sem" != "$SEM_SHA" ]; then
    echo "build_mont_help_image: semantics digest mismatch: got=$SEM_SHA expected=$want_sem" >&2
    exit 1
  fi
  echo "build_mont_help_image: committed digest pin verified"
fi

# 3. Preloaded module source and library.
"$GEN_BIN" loader --out "$PRELOADED_LIB/mont_help.ml" \
  --image "$IMAGE_PATH_FOR_LOADER" --sha256 "$IMAGE_SHA"
THM_COUNT="$(grep -c '^thm=' "$BUILD/semantics.real.txt")"
cat > "$PRELOADED_LIB/TEKMERION_PRELOADED_IMAGE_MARKER" <<EOF
format=tekmerion-preloaded-image-marker/v1
marker=TEKMERION_PRELOADED_IMAGE_MARKER_V1
module=mont_help
kernel_replay=no
image_sha256=$IMAGE_SHA
theorem_count=$THM_COUNT
EOF
if ! grep -q 'TEKMERION_PRELOADED_IMAGE_MARKER_V1' "$PRELOADED_LIB/mont_help.ml"; then
  echo "build_mont_help_image: generated preloaded loader lacks the image marker" >&2
  exit 1
fi
for base in x25_prelude_arm x25_defs; do
  for ext in cmi cmx ml o; do
    ln -sf "$APPROVED/$base.$ext" "$PRELOADED_LIB/$base.$ext"
  done
done
cp "$ROOT/research/dev-corpus/mont/dev_moduli.ml" "$PRELOADED_LIB/dev_moduli.ml"
(
  cd "$PRELOADED_LIB"
  "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
    "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$PRELOADED_LIB" -I +unix \
    -c dev_moduli.ml -w -a
  "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
    "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$PRELOADED_LIB" -I +unix \
    -c mont_help.ml -w -a
)
ls -l "$PRELOADED_LIB/dev_moduli.cmx" "$PRELOADED_LIB/mont_help.cmx"
sha256sum "$PRELOADED_LIB/dev_moduli.ml" "$PRELOADED_LIB/mont_help.ml"

# 4. Semantic equivalence: same table from real vs preloaded.
"$GEN_BIN" check --out "$BUILD/mont_help_image_check.ml"
(
  cd "$BUILD"
  "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
    "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$PRELOADED_LIB" -I "$BUILD" -I +unix \
    -c mont_help_image_check.ml -w -a
)
(
  cd "$BUILD"
  "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
    "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
    "$H/hol_lib.cmxa" -I "$H" -I "$PRELOADED_LIB" -I "$BUILD" \
    "$PRELOADED_LIB/x25_prelude_arm.cmx" "$PRELOADED_LIB/x25_defs.cmx" \
    "$PRELOADED_LIB/dev_moduli.cmx" "$PRELOADED_LIB/mont_help.cmx" \
    "$BUILD/mont_help_image_check.cmx" -o "$BUILD/mont_help_image_check.exe"
)
run_capped_logged check "$RUN_TIMEOUT" "$BUILD/check.log" \
  "$BUILD/mont_help_image_check.exe" "$BUILD/semantics.preloaded.txt"
cat "$BUILD/check.log"
cmp "$BUILD/semantics.real.txt" "$BUILD/semantics.preloaded.txt"
echo "build_mont_help_image: SEMANTICS_IDENTICAL"

# 5. Committed load test against the preloaded module.
cp "$ROOT/research/dev-corpus/mont/mont_help_load_test.ml" "$PRELOADED_LIB/mont_help_load_test.ml"
(
  cd "$PRELOADED_LIB"
  "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
    "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$PRELOADED_LIB" -I +unix \
    -c mont_help_load_test.ml -w -a
  "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
    "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
    "$H/hol_lib.cmxa" -I "$H" -I "$PRELOADED_LIB" \
    "$PRELOADED_LIB/x25_prelude_arm.cmx" "$PRELOADED_LIB/x25_defs.cmx" \
    "$PRELOADED_LIB/dev_moduli.cmx" "$PRELOADED_LIB/mont_help.cmx" \
    "$PRELOADED_LIB/mont_help_load_test.cmx" -o "$PRELOADED_LIB/mont_help_load_test.exe"
)
run_capped_logged load-test "$RUN_TIMEOUT" "$BUILD/load_test.log" \
  "$PRELOADED_LIB/mont_help_load_test.exe"
cat "$BUILD/load_test.log"
grep -q '^MONT_HELP_LOAD_TEST_OK$' "$BUILD/load_test.log" || {
  echo "build_mont_help_image: load test did not print MONT_HELP_LOAD_TEST_OK" >&2
  exit 1
}

# 6. Deterministic summary of this build.
{
  echo "format=tekmerion-mont-help-image/v1"
  if [ -n "$USE_IMAGE" ]; then echo "mode=use-image"; else echo "mode=generated-from-sources"; fi
  echo "theorems=$(grep -c '^thm=' "$BUILD/semantics.real.txt")"
  echo "image_bytes=$IMAGE_BYTES"
  echo "image_sha256=$IMAGE_SHA"
  echo "semantics_sha256=$SEM_SHA"
  echo "preloaded_loader_sha256=$(sha256sum "$PRELOADED_LIB/mont_help.ml" | cut -d' ' -f1)"
  echo "preloaded_image_marker=TEKMERION_PRELOADED_IMAGE_MARKER_V1"
  echo "preloaded_marker_file=TEKMERION_PRELOADED_IMAGE_MARKER"
  for src in \
    research/dev-corpus/shared/mont_telescopes.ml \
    research/dev-corpus/mont/mont_help_extra.ml \
    research/dev-corpus/mont/mont_help_widths.ml \
    research/dev-corpus/mont/dev_moduli.ml \
    src/bin/dev_corpus_mont_gen_mont_help_image.rs \
    src/tools/dev_corpus_generators.rs \
    tools/w1_hol_capture.ml; do
    echo "input=$src sha256=$(sha256sum "$ROOT/$src" | cut -d' ' -f1)"
  done
} > "$OUT/summary.txt"
cat "$OUT/summary.txt"
echo "build_mont_help_image: OK $OUT"
