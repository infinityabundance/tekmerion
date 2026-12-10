#!/bin/sh
# XCII.460 — rebuild the tracked variant-B source and run the semantic harness.
#
# Uses the exact s2n-bignum build rule:
#     $(CC) -E -I<include> $< | as -o $@ -
# and compares the variant against the sealed original object with
# research/experiments/xcii460/madd_harness.c.
#
# No network access. If the source tree (.bench/s2n-bignum) or the frozen
# inputs are absent, this script refuses; it never fetches anything.
# The rebuilt object is written under the git-ignored .bench/xcii460/repro/
# and is not committed.
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
root=$(CDPATH= cd -- "$here/../../.." && pwd)

include="$root/.bench/s2n-bignum/include"
orig="$root/.bench/s2n-bignum/x86/generic/bignum_madd.o"
cap="$root/tools/cap.sh"
work="$root/.bench/xcii460/repro"
variant_src="$here/bignum_madd_variantB.S"
harness_src="$here/madd_harness.c"

expected_variant=0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332
expected_orig=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80

need_file() {
  [ -f "$1" ] || { echo "build.sh: missing $1 (refusing; nothing is fetched)" >&2; exit 2; }
}
need_tool() {
  [ -x "$1" ] || { echo "build.sh: missing executable $1" >&2; exit 2; }
}

need_file "$include/_internal_s2n_bignum_x86.h"
need_file "$orig"
need_file "$variant_src"
need_file "$harness_src"
need_tool "$cap"
need_tool /usr/bin/gcc
need_tool /usr/bin/as
need_tool /usr/bin/objcopy
need_tool /usr/bin/sha256sum

mkdir -p "$work"

echo "== variant build (s2n-bignum rule) =="
echo "\$ tools/cap.sh 8G -- sh -c '/usr/bin/gcc -E -I$include $variant_src | /usr/bin/as -o $work/bignum_madd_variantB.o -'"
"$cap" 8G -- sh -c "/usr/bin/gcc -E -I\"$include\" \"$variant_src\" | /usr/bin/as -o \"$work/bignum_madd_variantB.o\" -"

got_variant=$(sha256sum "$work/bignum_madd_variantB.o" | awk '{print $1}')
echo "variant object sha256: $got_variant"
if [ "$got_variant" != "$expected_variant" ]; then
  echo "build.sh: variant object digest mismatch (expected $expected_variant)" >&2
  exit 1
fi

got_orig=$(sha256sum "$orig" | awk '{print $1}')
echo "original object sha256: $got_orig"
if [ "$got_orig" != "$expected_orig" ]; then
  echo "build.sh: original object digest mismatch (expected $expected_orig)" >&2
  exit 1
fi

echo "== harness build =="
"$cap" 8G -- /usr/bin/objcopy --redefine-sym bignum_madd=bignum_madd_variant \
  "$work/bignum_madd_variantB.o" "$work/bignum_madd_variantB_renamed.o"
"$cap" 8G -- /usr/bin/gcc -O2 -Wall -Wextra -o "$work/madd_harness" \
  "$harness_src" "$orig" "$work/bignum_madd_variantB_renamed.o"

echo "== harness run =="
"$cap" 8G -- "$work/madd_harness"
