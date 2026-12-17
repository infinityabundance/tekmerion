# cargo_guard.sh -- sourceable POSIX shell helper defining an interactive
# `cargo` function that delegates to tools/cap_cargo_direct.sh (T11.113.1).
#
# Usage from ~/.bashrc, ~/.zshrc or ~/.profile (interactive shells only):
#
#   . <repo>/tools/cargo_guard.sh
#
# The function is not exported, so non-interactive scripts, rust-analyzer and
# tools/cap_cargo.sh itself keep resolving the real cargo binary from PATH.
# The helper path is resolved from TEKMERION_REPO when set, otherwise from the
# sourced file's own location (bash BASH_SOURCE / zsh %N), so this tracked
# script carries no machine-specific absolute path.

_tek_cargo_guard_here=""
if [ -n "${TEKMERION_REPO:-}" ]; then
  _tek_cargo_guard_here="${TEKMERION_REPO}/tools"
elif [ -n "${BASH_SOURCE:-}" ]; then
  _tek_cargo_guard_here="$(cd "$(dirname "${BASH_SOURCE}")" 2>/dev/null && pwd)"
elif [ -n "${ZSH_VERSION:-}" ]; then
  _tek_cargo_guard_here="$(cd "$(dirname "${(%):-%N}")" 2>/dev/null && pwd)"
fi

if [ -n "$_tek_cargo_guard_here" ] && [ -x "$_tek_cargo_guard_here/cap_cargo_direct.sh" ]; then
  cargo() {
    "$_tek_cargo_guard_here/cap_cargo_direct.sh" "$@"
  }
fi
