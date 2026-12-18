#!/usr/bin/env bash
# build_mont_help.sh -- rebuild the kernel-checked Montgomery helper library
# (`Dev_moduli` + `Mont_help`) from committed sources only.
#
# Source inputs (all tracked in git):
#   research/dev-corpus/shared/mont_telescopes.ml   generic telescopes + basics
#   research/dev-corpus/mont/mont_help_extra.ml     n=4 helpers (incl. MONT_CELL_REAL_NUM_GEN)
#   research/dev-corpus/mont/mont_help_widths.ml    generated n=5..9 helpers
#   research/dev-corpus/mont/dev_moduli.ml          modulus constants + product lemmas
#
# `Mont_help` remains a single module (the generic source is bundled at its
# head, exactly as the old scratch proto.ml was), so existing captures keep
# working with `--extra-module dev_moduli --extra-module mont_help`.
#
# The stamped HOL Light kernel and approved prelude/defs are environment
# paths, overridable as HOL_LIGHT_DIR and APPROVED_LIB_DIR; the defaults point
# at the repository's scratch kernel/library used by every capture tool.
#
# Usage:
#   research/dev-corpus/mont/build_mont_help.sh [OUT_DIR] [--load-test]
#
# Default OUT_DIR is .bench/xcii657/gen_lib (git-ignored).  Every compile,
# link and load-test run passes through tools/cap.sh; one HOL process at a time.

set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"

H="${HOL_LIGHT_DIR:-$ROOT/.bench/hol-light-stamp3}"
APPROVED="${APPROVED_LIB_DIR:-$ROOT/.bench/xcii34/gen}"
GEN="${1:-$ROOT/.bench/xcii657/gen_lib}"
LOAD_TEST=0
if [ "${2:-}" = "--load-test" ]; then
  LOAD_TEST=1
fi

CAP="${MONT_CAP:-3G}"
COMPILE_TIMEOUT="${MONT_COMPILE_TIMEOUT:-900}"
RUN_TIMEOUT="${MONT_RUN_TIMEOUT:-1200}"

B="$H/_opam/bin"
if [ ! -x "$ROOT/tools/cap.sh" ]; then
  echo "build_mont_help: missing executable $ROOT/tools/cap.sh" >&2
  exit 2
fi
for base in x25_prelude_arm x25_defs; do
  for ext in cmi cmx ml o; do
    if [ ! -f "$APPROVED/$base.$ext" ]; then
      echo "build_mont_help: missing approved library file $APPROVED/$base.$ext" >&2
      exit 2
    fi
  done
done
for src in \
  "$ROOT/research/dev-corpus/shared/mont_telescopes.ml" \
  "$ROOT/research/dev-corpus/mont/mont_help_extra.ml" \
  "$ROOT/research/dev-corpus/mont/mont_help_widths.ml" \
  "$ROOT/research/dev-corpus/mont/dev_moduli.ml"; do
  if [ ! -f "$src" ]; then
    echo "build_mont_help: missing committed source $src" >&2
    exit 2
  fi
done

mkdir -p "$GEN"
GEN="$(cd "$GEN" && pwd)"
rm -f "$GEN/TEKMERION_PRELOADED_IMAGE_MARKER"
for base in x25_prelude_arm x25_defs; do
  for ext in cmi cmx ml o; do
    ln -sf "$APPROVED/$base.$ext" "$GEN/$base.$ext"
  done
done
cp "$ROOT/research/dev-corpus/mont/dev_moduli.ml" "$GEN/dev_moduli.ml"
cat \
  "$ROOT/research/dev-corpus/shared/mont_telescopes.ml" \
  "$ROOT/research/dev-corpus/mont/mont_help_extra.ml" \
  "$ROOT/research/dev-corpus/mont/mont_help_widths.ml" \
  > "$GEN/mont_help.ml"
if grep -q 'TEKMERION_PRELOADED_IMAGE_MARKER_V1\|Marshal.from_string' "$GEN/mont_help.ml"; then
  echo "build_mont_help: kernel-replay source unexpectedly carries a preloaded marker" >&2
  exit 1
fi

PP="camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I \"$H\" pa_j.cmo"
export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

cd "$GEN"
"$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
  "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$GEN" -I +unix \
  -c dev_moduli.ml -w -a
"$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
  "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$GEN" -I +unix \
  -c mont_help.ml -w -a
ls -l dev_moduli.cmx mont_help.cmx
sha256sum dev_moduli.ml mont_help.ml

if [ "$LOAD_TEST" -eq 1 ]; then
  cp "$ROOT/research/dev-corpus/mont/mont_help_load_test.ml" "$GEN/mont_help_load_test.ml"
  "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
    "$B/ocamlopt.byte" -pp "$PP" -I "$H" -I "$GEN" -I +unix \
    -c mont_help_load_test.ml -w -a
  "$ROOT/tools/cap.sh" --timeout "$COMPILE_TIMEOUT" "$CAP" -- \
    "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
    "$H/hol_lib.cmxa" -I "$H" -I "$GEN" \
    "$GEN/x25_prelude_arm.cmx" "$GEN/x25_defs.cmx" \
    "$GEN/dev_moduli.cmx" "$GEN/mont_help.cmx" \
    "$GEN/mont_help_load_test.cmx" -o mont_help_load_test.exe
  "$ROOT/tools/cap.sh" --timeout "$RUN_TIMEOUT" "$CAP" -- \
    ./mont_help_load_test.exe
fi
