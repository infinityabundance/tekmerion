#!/usr/bin/env bash
# check_claims.sh -- fail unless a cited test count matches the tree.
#
# A receipt or commit message that says "xciiNNN 4 passed" is a claim about the
# number of `#[test]` functions in `tests/xciiNNN_*.rs`.  This gate makes the
# claim mechanical:
#
#     tools/check_claims.sh tests/xcii216_construction.rs 5
#
# Exit status:
#   0  the cited count equals the `grep -c '#[test]'` count
#   1  mismatch (the citation is wrong; the output names both numbers)
#   2  usage or I/O error (missing file, non-integer count, grep failure)
#
# It never edits the file it checks and never guesses a count.

set -u

if [ "$#" -ne 2 ]; then
  echo "usage: tools/check_claims.sh <test-file> <cited-count>" >&2
  exit 2
fi

file="$1"
cited="$2"

case "$cited" in
  '' | *[!0-9]*)
    echo "check_claims: cited count is not a non-negative integer: '$cited'" >&2
    exit 2
    ;;
esac

if [ ! -f "$file" ]; then
  echo "check_claims: test file not found: $file" >&2
  exit 2
fi

# `grep -c` exits 1 when there are no matches but still prints `0`; that is a
# valid count, not an error.  Only rc > 1 is a real failure.
actual="$(grep -c '#\[test\]' "$file")"
grep_rc=$?
if [ "$grep_rc" -gt 1 ]; then
  echo "check_claims: grep failed on $file (rc=$grep_rc)" >&2
  exit 2
fi

if [ "$actual" -ne "$cited" ]; then
  echo "check_claims: MISMATCH $file: cited $cited, actual $actual" >&2
  exit 1
fi

echo "check_claims: OK $file: cited $cited, actual $actual"
