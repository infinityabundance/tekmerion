#!/usr/bin/env bash
# P3: prove and kernel-check one CERTCUT-style intermediate lemma, then use it
# to close the original statement unchanged.  Skips cleanly without the pinned
# HOL Light image (the .bench/ trees are git-ignored and not part of CI).
#
# Usage: tests/certcut_cutpoint_selftest.sh   (exit 0 iff the cutpoint proof closes)
set -u
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH="${TEKMERION_BENCH:-$ROOT/.bench}"
HOL="${TEKMERION_HOL:-$BENCH/hol-light-stamp2}"
cd "$ROOT" || exit 1

if [ ! -x "$HOL/hol.sh" ]; then
  echo "SKIP: certcut_cutpoint_selftest (no $HOL/hol.sh; .bench is not in CI)"
  exit 0
fi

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
loadt "tests/certcut_cutpoint_driver.ml";;
exit 0;;
EOF

if ! LINE_EDITOR=env "$HOL/hol.sh" < "$tmp/input.ml" > "$tmp/out.txt" 2>&1; then
  echo "FAIL: certcut_cutpoint_selftest (HOL Light exited non-zero)" >&2
  tail -30 "$tmp/out.txt" >&2
  exit 1
fi

if ! grep -q '^CERTCUT_CUTPOINT_OK$' "$tmp/out.txt"; then
  echo "FAIL: certcut_cutpoint_selftest (no CERTCUT_CUTPOINT_OK)" >&2
  tail -30 "$tmp/out.txt" >&2
  exit 1
fi

echo "OK: certcut_cutpoint_selftest"
