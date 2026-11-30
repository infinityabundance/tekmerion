#!/usr/bin/env bash
# R3: build a development checkout in which held-out proof text is structurally
# absent, so an ordinary repository search cannot reach it.  The path guard
# (src/tools/guard.rs) refuses to *open* a held-out proof; this tool removes the
# files from the working tree, which makes traversal impossible rather than
# merely discouraged.
#
# usage: tools/isolate_heldout.sh SRC DST
#   SRC  a s2n-bignum checkout (read-only use; not modified)
#   DST  destination; must not already exist
#
# Held-out markers match guard.rs defaults: 25519, secp256k1, p256k1, sm2.
# Only proof sources (`*/proofs/*.ml`) are removed.  Object files, semantics and
# libraries stay, because a development checkout must still build training
# proofs.
set -u
set -o pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: tools/isolate_heldout.sh SRC DST" >&2
  exit 2
fi

SRC="$1"
DST="$2"
markers='25519|secp256k1|p256k1|sm2'

[ -d "$SRC" ] || { echo "isolate_heldout: source is not a directory: $SRC" >&2; exit 2; }
[ -e "$DST" ] && { echo "isolate_heldout: destination exists: $DST" >&2; exit 2; }

cp -a "$SRC" "$DST" || { echo "isolate_heldout: copy failed" >&2; exit 2; }

before=$(find "$DST" -type f -path '*/proofs/*.ml' | wc -l)
find "$DST" -type f -path '*/proofs/*.ml' -print0 |
  while IFS= read -r -d '' f; do
    if printf '%s' "$(basename "$f")" | grep -Eqi "$markers"; then
      rm -f -- "$f"
    fi
  done
after=$(find "$DST" -type f -path '*/proofs/*.ml' | wc -l)

remaining=$(find "$DST" -type f -path '*/proofs/*.ml' |
  grep -Eci "$markers" || true)
remaining=${remaining:-0}

printf 'ISOLATE src=%s dst=%s proof_files_before=%s proof_files_after=%s held_out_remaining=%s\n' \
  "$SRC" "$DST" "$before" "$after" "$remaining"

if [ "$remaining" -ne 0 ]; then
  echo "isolate_heldout: held-out proof text remains" >&2
  exit 1
fi
