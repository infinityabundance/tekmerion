#!/bin/sh
# Census compiler wrapper for population 2 (XCII.527).
#
# the native sealed_refusal_census tool (formerly tools/sealed_refusal_census.py,
# retired in research/rust-port-deletions.json) runs each task as
#   tools/cap.sh 8G -- <compiler> <task> <arch> <object> <statement> <out> <wd>
# but its compiler contract has no timeout flag.  This wrapper adds the
# per-engine timeout required by the brief, without changing the census tool:
# the outer 8G cap comes from the census, and this inner cap adds --timeout 900.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
exec "$repo/tools/cap.sh" --timeout 900 8G -- \
  "$repo/tools/sealed_compiler.sh" "$@"
