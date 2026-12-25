#!/usr/bin/env bash
# Selftest for the execution-level Python prevention shim (T11.139.9).
# Invokes the shim files directly; no Python interpreter is started.
set -u
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SHIM="$ROOT/tools/no-python-shim"
fail=0

check_refused() {
  name="$1"
  out="$(PATH="$SHIM:$PATH" "$name" --version 2>&1)"
  rc=$?
  if [ "$rc" -eq 126 ] && printf '%s' "$out" | grep -q 'no-python-shim: refusing'; then
    printf 'OK refused %s rc=%s\n' "$name" "$rc"
  else
    printf 'FAIL %s rc=%s out=%s\n' "$name" "$rc" "$out"
    fail=$((fail + 1))
  fi
}

check_refused python
check_refused python3
check_refused python3.14

# Direct-path invocation is also refused (not only PATH lookup).
out="$(PATH="$SHIM:$PATH" "$SHIM/python3" --version 2>&1)"
rc=$?
if [ "$rc" -eq 126 ]; then
  printf 'OK direct shim refused rc=%s\n' "$rc"
else
  printf 'FAIL direct shim rc=%s out=%s\n' "$rc" "$out"
  fail=$((fail + 1))
fi

# Legitimate tools must remain usable with the shim first on PATH.
if command -v git-xet >/dev/null 2>&1; then
  if PATH="$SHIM:$PATH" git-xet --version >/dev/null 2>&1; then
    printf 'OK git-xet unaffected\n'
  else
    printf 'FAIL git-xet affected by shim\n'
    fail=$((fail + 1))
  fi
else
  printf 'SKIP git-xet not installed\n'
fi

if command -v hf >/dev/null 2>&1; then
  hf_target="$(readlink -f "$(command -v hf)")"
  first_line="$(head -n 1 "$hf_target" 2>/dev/null)"
  case "$first_line" in
    '#!'/*) printf 'OK hf shebang is absolute: %s\n' "$first_line" ;;
    *) printf 'FAIL hf shebang resolves through PATH: %s\n' "$first_line"; fail=$((fail + 1)) ;;
  esac
  if PATH="$SHIM:$PATH" hf --help >/dev/null 2>&1; then
    printf 'OK hf unaffected (help exits 0)\n'
  else
    printf 'WARN hf --help nonzero under shim (check network/credentials)\n'
  fi
else
  printf 'SKIP hf not installed\n'
fi

if [ "$fail" -ne 0 ]; then
  printf 'no-python-shim selftest: FAIL (%s)\n' "$fail"
  exit 1
fi
printf 'no-python-shim selftest: OK\n'
