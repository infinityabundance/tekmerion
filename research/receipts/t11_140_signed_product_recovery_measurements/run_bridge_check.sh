#!/bin/bash
# T11.140.3 measurement helper: inline, compile and run tools/bridge_signed_check.ml
# against the pinned HOL Light switch, under the caller's cap_rss.sh 4G cap.
set -u
ROOT=/mnt/1tb_kingston/Tekmerion
HOL="$ROOT/.bench/hol-light-stamp2"
WORK="$ROOT/.bench/t11_140_signed_bridge"
# Readable benchmark-tree copy of arm/proofs/base.ml (identical sha256 to the
# pinned tree's base.ml; the locked .bench/s2n-bignum proofs tree is not read).
LOAD_ROOT="$ROOT/.bench/s2n-bignum-bench/s2n-bignum"
mkdir -p "$WORK"
cd "$ROOT" || exit 99
cp "$ROOT/tools/bridge_signed_check.ml" "$WORK/driver.ml" || exit 96
rm -f "$WORK/inlined.ml" "$WORK/inlined.cmx" "$WORK/check.exe"
OPAM=$(command -v opam 2>/dev/null || true)
if [ -z "$OPAM" ]; then OPAM="$HOME/.local/bin/opam"; fi
env HOLLIGHT_DIR="$HOL" HOLLIGHT_LOAD_PATH="$LOAD_ROOT" \
  "$OPAM" exec --switch "$HOL" -- ocaml "$HOL/inline_load.ml" \
  "$WORK/driver.ml" "$WORK/inlined.ml" > "$WORK/inline.log" 2>&1 || {
    echo "INLINE_FAIL"; tail -20 "$WORK/inline.log"; exit 95; }
echo "INLINED lines=$(wc -l < "$WORK/inlined.ml")"
PP=$("$HOL/hol.sh" -pp)
cd "$WORK" || exit 99
OCAMLRUNPARAM=l=2000000000 "$OPAM" exec --switch "$HOL" -- \
  ocamlopt.byte -g -pp "$PP" -I "$HOL" -I +unix -c \
  "$HOL/hol_lib.cmxa" inlined.ml -o inlined.cmx -w -a \
  > "$WORK/compile.log" 2>&1 || {
    echo "COMPILE_FAIL"; tail -30 "$WORK/compile.log"; exit 94; }
"$OPAM" exec --switch "$HOL" -- \
  ocamlfind ocamlopt -g -package zarith,unix -linkpkg \
  "$HOL/hol_lib.cmxa" -I "$HOL" inlined.cmx -o check.exe \
  >> "$WORK/compile.log" 2>&1 || {
    echo "LINK_FAIL"; tail -30 "$WORK/compile.log"; exit 93; }
echo "COMPILED check.exe"
OCAMLRUNPARAM=b "$WORK/check.exe" > "$WORK/run.out" 2> "$WORK/run.err"
rc=$?
echo "RUN rc=$rc"
echo "--- stdout ---"
cat "$WORK/run.out"
echo "--- stderr (tail) ---"
tail -40 "$WORK/run.err"
exit "$rc"
