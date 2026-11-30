#!/usr/bin/env bash
# R3/P0: build a development checkout in which held-out proof text is
# structurally absent, with no recoverable history.
#
# The path guard (src/tools/guard.rs) refuses to *open* a held-out proof; this
# tool removes the files from the working tree. It must also remove anything
# that can reproduce them:
#
#   * `.git` (and `.gitmodules`) are **not copied** — otherwise a deleted proof
#     is still recoverable with `git show`;
#   * every `*/proofs/*.ml` whose basename matches a held-out marker is deleted;
#   * when `TEKMERION_ISOLATION_TOKEN` is set, the whole destination is searched
#     for that token and the tool fails if it survives anywhere. This is the
#     planted-secret control: it turns "I deleted the file" into "the secret is
#     not present in the boundary".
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

# Copy the working tree without any version-control history. `rsync` keeps the
# copy cheap and lets us exclude the recoverable sources explicitly.
rsync -a \
  --exclude=.git --exclude=.gitmodules --exclude=.gitattributes \
  "$SRC"/ "$DST"/ || { echo "isolate_heldout: copy failed" >&2; exit 2; }
rm -rf -- "$DST/.git" "$DST/.gitmodules"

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

if [ -n "${TEKMERION_ISOLATION_TOKEN:-}" ]; then
  if hits=$(grep -rIlF -- "$TEKMERION_ISOLATION_TOKEN" "$DST" 2>/dev/null); then
    echo "isolate_heldout: planted token survived the boundary:" >&2
    printf '%s\n' "$hits" >&2
    exit 1
  fi
  echo "ISOLATE_TOKEN_ABSENT token_length=${#TEKMERION_ISOLATION_TOKEN}"
fi
