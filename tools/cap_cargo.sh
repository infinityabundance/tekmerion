#!/usr/bin/env bash
# cap_cargo.sh -- run cargo through tools/cap.sh with bounded build/test defaults.
#
# Tekmerion rule (AGENTS.md §7a): every potentially heavy command runs through
# tools/cap.sh, one at a time. That leaves two operator choices that can still
# create an unbounded process tree: a multi-job cargo build and a multi-threaded
# test binary. This wrapper fixes both defaults and delegates everything else
# (heavy-session lock, memory preflight, RLIMIT_AS, group timeout, ledger) to
# tools/cap.sh.
#
# Usage:
#   tools/cap_cargo.sh [--timeout <secs>] <MEM> -- cargo <subcommand> [args...]
#
# Examples:
#   tools/cap_cargo.sh --timeout 600 6G -- cargo test --offline --test relational_ct
#   tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline
#   tools/cap_cargo.sh --timeout 900 16G -- cargo build --offline --bins
#
# Default environment (exported unless the caller already set a non-empty value):
#   CARGO_PROFILE_DEV_DEBUG=0    no dev-profile debug info (less memory/disk)
#   CARGO_PROFILE_TEST_DEBUG=0   no test-profile debug info
#   CARGO_BUILD_JOBS=1           one build job / one rustc at a time
#   RUST_TEST_THREADS=1          one test thread per test binary
#
# The wrapper never edits Cargo.toml or any global cargo configuration; the
# defaults are process-local and overridable explicitly in the caller's
# environment when a task genuinely needs something else (record why in the
# receipt). All other arguments are passed verbatim to tools/cap.sh.

set -u

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cap_sh="$here/cap.sh"

usage() {
  echo "usage: tools/cap_cargo.sh [--timeout <secs>] <MEM> -- cargo <subcommand> [args...]" >&2
  echo "  runs cargo through tools/cap.sh with CARGO_PROFILE_DEV_DEBUG=0," >&2
  echo "  CARGO_PROFILE_TEST_DEBUG=0, CARGO_BUILD_JOBS=1, RUST_TEST_THREADS=1" >&2
  echo "  unless those variables are already set non-empty by the caller" >&2
  exit 2
}

if [ "$#" -eq 0 ]; then
  usage
fi
case "$1" in
  -h|--help) usage ;;
esac

seen_sep=0
cargo_cmd=""
for arg in "$@"; do
  if [ "$seen_sep" -eq 0 ]; then
    if [ "$arg" = "--" ]; then
      seen_sep=1
    fi
  elif [ -z "$cargo_cmd" ]; then
    cargo_cmd="$arg"
    break
  fi
done
if [ "$seen_sep" -ne 1 ] || [ -z "$cargo_cmd" ]; then
  usage
fi
case "$cargo_cmd" in
  cargo|*/cargo) ;;
  *)
    echo "cap_cargo.sh: command after -- must be cargo (got '$cargo_cmd')" >&2
    exit 2
    ;;
esac

if [ ! -x "$cap_sh" ]; then
  echo "cap_cargo.sh: missing executable $cap_sh" >&2
  exit 2
fi

: "${CARGO_PROFILE_DEV_DEBUG:=0}"
: "${CARGO_PROFILE_TEST_DEBUG:=0}"
: "${CARGO_BUILD_JOBS:=1}"
: "${RUST_TEST_THREADS:=1}"
export CARGO_PROFILE_DEV_DEBUG CARGO_PROFILE_TEST_DEBUG \
  CARGO_BUILD_JOBS RUST_TEST_THREADS

echo "cap_cargo: CARGO_PROFILE_DEV_DEBUG=$CARGO_PROFILE_DEV_DEBUG CARGO_PROFILE_TEST_DEBUG=$CARGO_PROFILE_TEST_DEBUG CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS RUST_TEST_THREADS=$RUST_TEST_THREADS" >&2

exec "$cap_sh" "$@"
