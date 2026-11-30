#!/usr/bin/env bash
# Selftest for tools/isolate_heldout.sh (R3/P0).
#
# Proves two things:
#   1. a held-out proof and its Git history do not survive the boundary;
#   2. the planted-token control fires: a secret planted in a surviving file
#      makes the tool fail.
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TOOL="$ROOT/tools/isolate_heldout.sh"
[ -x "$TOOL" ] || { echo "FAIL: $TOOL is not executable" >&2; exit 1; }

token="PLANTED_SECRET_7f3c9a"
tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

src="$tmp/src"
mkdir -p "$src/arm/proofs" "$src/x86/proofs" "$src/.git/objects"
printf 'training\n' > "$src/arm/proofs/bignum_add_p256.ml"
printf 'x86 training\n' > "$src/x86/proofs/bignum_neg_p256.ml"
printf '(* %s *)\n' "$token" > "$src/arm/proofs/bignum_add_p256k1.ml"
printf 'history contains %s\n' "$token" > "$src/.git/objects/packed"
printf 'x86 held out %s\n' "$token" > "$src/x86/proofs/bignum_add_sm2.ml"

# 1. Normal run with the planted token.
dst="$tmp/dst"
if ! TEKMERION_ISOLATION_TOKEN="$token" "$TOOL" "$src" "$dst" > "$tmp/run.log" 2>&1; then
  echo "FAIL: isolation run failed" >&2
  cat "$tmp/run.log" >&2
  exit 1
fi
[ ! -e "$dst/.git" ] || { echo "FAIL: .git survived" >&2; exit 1; }
[ -f "$dst/arm/proofs/bignum_add_p256.ml" ] || { echo "FAIL: training ARM proof removed" >&2; exit 1; }
[ -f "$dst/x86/proofs/bignum_neg_p256.ml" ] || { echo "FAIL: training x86 proof removed" >&2; exit 1; }
[ ! -e "$dst/arm/proofs/bignum_add_p256k1.ml" ] || { echo "FAIL: held-out ARM proof survived" >&2; exit 1; }
[ ! -e "$dst/x86/proofs/bignum_add_sm2.ml" ] || { echo "FAIL: held-out x86 proof survived" >&2; exit 1; }
if grep -rIlF -- "$token" "$dst" >/dev/null 2>&1; then
  echo "FAIL: planted token survived in $dst" >&2
  grep -rIlF -- "$token" "$dst" >&2
  exit 1
fi

# 2. Control: plant the token in a file that is not deleted. The tool must fail.
printf 'leak %s\n' "$token" >> "$src/arm/proofs/bignum_add_p256.ml"
dst2="$tmp/dst2"
if TEKMERION_ISOLATION_TOKEN="$token" "$TOOL" "$src" "$dst2" > "$tmp/control.log" 2>&1; then
  echo "FAIL: planted-token control did not fire" >&2
  exit 1
fi
grep -q 'planted token survived' "$tmp/control.log" || {
  echo "FAIL: control failed for the wrong reason" >&2
  cat "$tmp/control.log" >&2
  exit 1
}

echo "OK: isolate_heldout_selftest"
