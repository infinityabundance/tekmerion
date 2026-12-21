#!/usr/bin/env bash
# build_sealed_clean_image.sh -- deterministic sealed-clean HOL/kernel image
# (T11.116.3).
#
# Builds, from the explicit allowlist in
# research/sealed/sealed-clean/allowlist.json only:
#
#   OUT/<arch>/image/            frozen image directory (manifest.json,
#                                allowlist.json, lib/<approved modules>,
#                                src/sealed_clean_{probe,server}.ml)
#   OUT/<arch>/build/            generated meta module, objects, compile logs
#   OUT/<arch>/bin/sealed_clean_server.exe
#
# The manifest and freeze digest are produced before the server is compiled and
# before any obligation is evaluated.  Every OCaml compile/link runs through
# tools/cap.sh (one heavy process at a time; default cap 16G).  No Mont_help,
# Dev_moduli, development session or human proof file is read.
#
# Usage:
#   tools/build_sealed_clean_image.sh --arch arm --out .bench/sealed-clean [--cap 16G] [--timeout 300]
#   tools/build_sealed_clean_image.sh --arch x86 --out .bench/sealed-clean
#   tools/build_sealed_clean_image.sh --arch all --out .bench/sealed-clean

set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
H="${HOL_LIGHT_DIR:-$ROOT/.bench/hol-light-stamp3}"
G="${APPROVED_LIB_DIR:-$ROOT/.bench/xcii34/gen}"
B="$H/_opam/bin"
CAP="${SEALED_CLEAN_CAP:-16G}"
TIMEOUT="${SEALED_CLEAN_COMPILE_TIMEOUT:-300}"
ARCH="arm"
OUT="$ROOT/.bench/sealed-clean"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --arch) ARCH="$2"; shift 2;;
    --out) OUT="$2"; shift 2;;
    --cap) CAP="$2"; shift 2;;
    --timeout) TIMEOUT="$2"; shift 2;;
    -h|--help) sed -n '2,22p' "$0"; exit 0;;
    *) echo "build_sealed_clean_image: unknown argument $1" >&2; exit 2;;
  esac
done

case "$ARCH" in
  arm|x86) ARCHES=("$ARCH");;
  all) ARCHES=(arm x86);;
  *) echo "build_sealed_clean_image: bad arch $ARCH" >&2; exit 2;;
esac
OUT="$(realpath -m "$OUT")"

[ -x "$ROOT/tools/cap.sh" ] || { echo "build_sealed_clean_image: missing tools/cap.sh" >&2; exit 2; }
[ -f "$ROOT/tools/sealed_clean_fork_server.ml" ] || { echo "build_sealed_clean_image: missing server source" >&2; exit 2; }
DL="$H/_opam/lib/ocaml/dynlink/dynlink.cmxa"
[ -f "$DL" ] || { echo "build_sealed_clean_image: missing $DL" >&2; exit 2; }

export PATH="$B:/usr/bin:/bin"
export CAML_LD_LIBRARY_PATH="$H/_opam/lib/stublibs"
export LD_LIBRARY_PATH="$H/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu"
export OCAMLPATH="$H/_opam/lib"
export HOLLIGHT_DIR="$H"

for a in "${ARCHES[@]}"; do
  WORK="$OUT/$a"
  if [ -e "$WORK" ]; then
    echo "build_sealed_clean_image: output already exists: $WORK (remove it first)" >&2
    exit 2
  fi
  mkdir -p "$OUT"
  LOG="$OUT/.${a}.image_build.log"
  "$ROOT/tools/run_native.sh" "$ROOT" sealed_clean_image build \
    --arch "$a" --out "$WORK" --meta-out "$WORK/build/sealed_clean_meta.ml" \
    --hol-light-dir "$H" --approved-lib-dir "$G" > "$LOG"
  mkdir -p "$WORK/build" "$WORK/bin"
  mv "$LOG" "$WORK/build/image_build.log"
  cat "$WORK/build/image_build.log"

  LIB="$WORK/image/lib"
  cp "$WORK/image/src/sealed_clean_probe.ml" "$WORK/build/sealed_clean_probe.ml"
  cp "$WORK/image/src/sealed_clean_server.ml" "$WORK/build/sealed_clean_server.ml"
  cp "$WORK/image/src/sealed_clean_rlimit.c" "$WORK/build/sealed_clean_rlimit.c"
  (
    cd "$WORK/build"
    "$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
      "$B/ocamlopt.byte" -I "$H" -I "$LIB" -I +unix \
      -c sealed_clean_probe.ml -w -a
    "$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
      "$B/ocamlopt.byte" -I "$H" -c sealed_clean_rlimit.c
    "$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
      "$B/ocamlopt.byte" -I "$H" -I "$LIB" -I "$WORK/build" \
      -c sealed_clean_meta.ml -w -a
    "$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
      "$B/ocamlopt.byte" -I "$H" -I "$LIB" -I "$WORK/build" -I +unix \
      -c sealed_clean_server.ml -w -a
    "$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
      "$B/ocamlfind" ocamlopt -package zarith,unix -linkpkg \
      "$DL" "$H/hol_lib.cmxa" -I "$H" -I "$LIB" -I "$WORK/build" \
      "$LIB/x25_prelude_${a}.cmx" "$LIB/x25_defs.cmx" \
      "$LIB/x25_bignum_defs.cmx" \
      sealed_clean_probe.cmx sealed_clean_meta.cmx sealed_clean_server.cmx \
      sealed_clean_rlimit.o \
      -o "$WORK/bin/sealed_clean_server.exe"
  ) > "$WORK/build/compile.log" 2>&1 || {
    echo "build_sealed_clean_image: compile/link failed for $a" >&2
    tail -40 "$WORK/build/compile.log" >&2
    exit 1
  }

  "$ROOT/tools/run_native.sh" "$ROOT" sealed_clean_image audit \
    --image "$WORK/image" --meta "$WORK/build/sealed_clean_meta.ml" \
    > "$WORK/build/audit.log"
  cat "$WORK/build/audit.log"

  {
    echo "format=tekmerion-sealed-clean-build/v1"
    echo "arch=$a"
    echo "image=$WORK/image"
    echo "server=$WORK/bin/sealed_clean_server.exe"
    echo "server_sha256=$(sha256sum "$WORK/bin/sealed_clean_server.exe" | cut -d' ' -f1)"
    echo "server_bytes=$(stat -c%s "$WORK/bin/sealed_clean_server.exe")"
    echo "manifest_sha256=$(sha256sum "$WORK/image/manifest.json" | cut -d' ' -f1)"
    echo "meta_sha256=$(sha256sum "$WORK/build/sealed_clean_meta.ml" | cut -d' ' -f1)"
    grep -o 'freeze_digest=[0-9a-f]*' "$WORK/build/audit.log" | tail -1 || true
  } > "$WORK/build/build.txt"
  cat "$WORK/build/build.txt"
  echo "build_sealed_clean_image: OK $WORK"
done
