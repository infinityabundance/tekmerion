#!/usr/bin/env bash
# P2: exercise the minimal step-level proof controller in a real HOL Light
# session.  Loads tools/step_controller.ml and tests/step_controller_driver.ml,
# requires a kernel-checked theorem for two goals, and checks that the
# per-step channel was emitted.
#
# Skips cleanly when the pinned HOL Light image is absent (the .bench/ trees are
# git-ignored and not part of CI).  No proof build, no make, no network.
#
# Usage: tests/step_controller_selftest.sh   (exit 0 iff every case passes)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp2}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: step_controller_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

# The pinned image is an opam switch; dllzarith resolves only under its env.
if [ -d "$HOL/_opam" ]; then
  OPAM_BIN=$(command -v opam 2>/dev/null || true)
  [ -n "$OPAM_BIN" ] || OPAM_BIN="$HOME/.local/bin/opam"
  if [ -x "$OPAM_BIN" ]; then
    eval "$("$OPAM_BIN" env --switch "$HOL" --set-switch)"
  fi
fi

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

cat > "$tmp/input.ml" <<'EOF'
loadt "tools/step_controller.ml";;
loadt "tests/step_controller_driver.ml";;
exit 0;;
EOF

# hol.sh prefixes an editor (ledit by default); `env` forwards to ocaml-hol.
if ! LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/input.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: step_controller_selftest (HOL Light exited non-zero)" >&2
  tail -30 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q '^STEP_CONTROLLER_OK$' "$tmp/out.txt"; then
  echo "FAIL: step_controller_selftest (no STEP_CONTROLLER_OK)" >&2
  tail -30 "$tmp/out.txt" >&2
  exit 1
fi

steps=$(grep -c '^STEP_JSON ' "$tmp/out.txt" || true)
if [ "$steps" -lt 4 ]; then
  echo "FAIL: step_controller_selftest (only $steps step records; want >= 4)" >&2
  exit 1
fi

echo "OK: step_controller_selftest (steps=$steps)"
