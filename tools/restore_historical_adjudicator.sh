#!/bin/sh
# Restore the exact historical adjudicator used by the XCII.440 sealed capture.
#
# The uncompressed binary is 136,705,944 bytes and exceeds GitHub's 100 MB file
# limit, so the repository stores an xz archive. This script materialises the
# exact bytes and refuses if the SHA-256 does not match the capture manifest.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
src="$root/research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz"
dst="$root/research/evidence/x86.bignum_madd/historical/adjudicate-54a47815"
want=54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a

if [ ! -f "$src" ]; then
    echo "restore_historical_adjudicator: missing archive: $src" >&2
    exit 2
fi
if ! command -v xz >/dev/null 2>&1; then
    echo "restore_historical_adjudicator: xz is required" >&2
    exit 2
fi

tmp="$dst.tmp.$$"
trap 'rm -f "$tmp"' EXIT HUP INT TERM
xz -dc "$src" > "$tmp"
got=$(sha256sum "$tmp" | awk '{print $1}')
if [ "$got" != "$want" ]; then
    echo "restore_historical_adjudicator: sha256 mismatch: got=$got want=$want" >&2
    exit 1
fi
chmod 0755 "$tmp"
mv "$tmp" "$dst"
trap - EXIT HUP INT TERM
echo "restored $dst"
echo "sha256 $got"
