#!/usr/bin/env bash
# cap_cargo_direct.sh -- drop-in `cargo` wrapper that routes through cap_cargo.sh.
#
# Tekmerion rule (AGENTS.md §7a, T11.113.1): a raw `cargo test` must be hard to
# run by accident.  Interactive shells install a `cargo` function (see
# tools/cargo_guard.sh) that invokes this script.  It accepts ordinary cargo
# arguments and translates them into:
#
#   tools/cap_cargo.sh --timeout <timeout> <MEM> -- cargo "$@"
#
# Defaults (never weakened here; explicit env overrides are allowed):
#   TEKMERION_CARGO_TIMEOUT=1200   whole-tree timeout in seconds
#   TEKMERION_CARGO_CAP=16G        RLIMIT_AS per process in tools/cap.sh
#
# The wrapper calls tools/cap_cargo.sh by path, never `cargo` from PATH, so the
# shell function/alias cannot recurse into itself.  Any inherited shell function
# named cargo is removed before delegation; aliases are not inherited by the
# non-interactive bash scripts in this chain.
#
# TEKMERION_CAP_CARGO_HELPER is a test hook (and explicit override) that points
# at an executable helper with the same interface as tools/cap_cargo.sh.  It is
# never required for normal operation.

set -u

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cap_cargo="${TEKMERION_CAP_CARGO_HELPER:-$here/cap_cargo.sh}"
timeout_secs="${TEKMERION_CARGO_TIMEOUT:-1200}"
mem="${TEKMERION_CARGO_CAP:-16G}"

case "$timeout_secs" in
  ''|*[!0-9]*)
    echo "cap_cargo_direct.sh: bad TEKMERION_CARGO_TIMEOUT '$timeout_secs' (integer seconds)" >&2
    exit 2
    ;;
esac
if [ "$timeout_secs" -le 0 ]; then
  echo "cap_cargo_direct.sh: TEKMERION_CARGO_TIMEOUT must be positive" >&2
  exit 2
fi

case "$mem" in
  ''|*[!0-9BbKkMmGg]*)
    echo "cap_cargo_direct.sh: bad TEKMERION_CARGO_CAP '$mem' (expected e.g. 16G, 512M)" >&2
    exit 2
    ;;
esac

if [ ! -x "$cap_cargo" ]; then
  echo "cap_cargo_direct.sh: missing executable $cap_cargo" >&2
  exit 2
fi

# Defensive: a bash exported function named cargo must not shadow the command
# that cap_cargo.sh hands to cap.sh.
unset -f cargo 2>/dev/null || true
unset 'BASH_FUNC_cargo%%' 2>/dev/null || true

exec "$cap_cargo" --timeout "$timeout_secs" "$mem" -- cargo "$@"
