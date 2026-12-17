# cargo_guard.sh -- sourceable POSIX shell helper defining an interactive
# `cargo` function that delegates to tools/cap_cargo_direct.sh (T11.113.1).
#
# Usage from ~/.bashrc, ~/.zshrc or ~/.profile (interactive shells only):
#
#   . /mnt/1tb_kingston/Tekmerion/tools/cargo_guard.sh
#
# The function is not exported, so non-interactive scripts, rust-analyzer and
# tools/cap_cargo.sh itself keep resolving the real cargo binary from PATH.
# The target path is absolute and hard-coded on purpose: the guard does not
# depend on the current working directory.

if [ -x /mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh ]; then
  cargo() {
    /mnt/1tb_kingston/Tekmerion/tools/cap_cargo_direct.sh "$@"
  }
fi
