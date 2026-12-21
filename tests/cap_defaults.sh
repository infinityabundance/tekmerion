#!/usr/bin/env bash
# tests/cap_defaults.sh -- checks for the T11.116.1 16G heavy-cap default.
#
# Verifies that the primary heavy-run tools default to 16G (decision 0010),
# that the deliberate lower task-sized classes remain (capture 3G, lemma 6G),
# and that the edited shell/Python tools parse. No heavy process is launched.

set -u

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT" || exit 1

pass=0
fail=0
ok() { printf 'PASS: %s\n' "$1"; pass=$((pass + 1)); }
no() { printf 'FAIL: %s\n' "$1"; fail=$((fail + 1)); }

check_file() {
  path="$1"
  needle="$2"
  label="$3"
  if grep -Fq -- "$needle" "$path"; then
    ok "$label"
  else
    no "$label (missing '$needle' in $path)"
  fi
}

# --- syntax ----------------------------------------------------------------
for f in \
  tools/cap.sh tools/cap_cargo.sh tools/sealed_capture.sh \
  tools/capture_emitted.sh tools/residual_capture.sh \
  tools/check_kernel_library.sh tools/mem_guard.sh \
  tools/cap_cargo_direct.sh tools/package_gate.sh \
  tools/export_proof_dag.sh tools/export_proof_objects.sh \
  tools/run_bigdigit_correspondence.sh \
  tools/run_go_addmulvvw_concrete_gate.sh \
  tools/xcii319_try_muladd.sh tools/xcii323_strict_dryrun.sh; do
  if bash -n "$f" 2>/dev/null; then
    ok "syntax: $f"
  else
    no "syntax: $f"
  fi
done
if sh -n tools/mem_guard.sh 2>/dev/null; then
  ok "syntax: tools/mem_guard.sh (sh -n)"
else
  no "syntax: tools/mem_guard.sh (sh -n)"
fi

# The four prototypes are native Rust binaries now (T11.131.8a); check the
# Rust sources exist instead of parsing Python source with a Python runtime.
for f in src/bin/sealed_bench.rs src/bin/re_adjudicate.rs \
  src/bin/bound_observation.rs src/bin/go_addmulvvw_freeze_gate.rs; do
  if [ -f "$f" ]; then
    ok "native source: $f"
  else
    no "native source missing: $f"
  fi
done

# --- 16G defaults ----------------------------------------------------------
check_file AGENTS.md 'default cap for a single HOL Light proof is **16G**' \
  "AGENTS.md states the 16G default"
check_file AGENTS.md 'tools/cap.sh 16G -- make -j1' "AGENTS.md example uses 16G"

for f in tools/sealed_capture.sh tools/capture_emitted.sh tools/residual_capture.sh; do
  check_file "$f" 'CAP="${TEKMERION_CAPTURE_CAP:-16G}"' "$f capture cap default is 16G"
  if grep -Fq 'TEKMERION_CAPTURE_CAP:-12G' "$f"; then
    no "$f still defaults to 12G"
  fi
done
check_file tools/check_kernel_library.sh 'CAP="${TEKMERION_KERNEL_CAP:-16G}"' \
  "tools/check_kernel_library.sh kernel cap default is 16G"
check_file tools/check_kernel_library.sh '[--cap 16G]' \
  "tools/check_kernel_library.sh usage shows 16G"

check_file tools/re_adjudicate.py 'parser.add_argument("--cap", default="16G")' \
  "tools/re_adjudicate.py default cap is 16G"
check_file tools/bound_observation_from_capture.py 'parser.add_argument("--cap", default="16G")' \
  "tools/bound_observation_from_capture.py default cap is 16G"
check_file tools/sealed_bench.py '(e.g. 16G)' \
  "tools/sealed_bench.py documents 16G"

check_file tools/mem_guard.sh 'capture -> 3G    lemma -> 6G    build -> 16G    test -> 16G' \
  "tools/mem_guard.sh class map has 16G build/test"
check_file tools/mem_guard.sh 'build|test) class_cap=16 ;;' \
  "tools/mem_guard.sh build/test class is 16G"
check_file tools/cap_cargo_direct.sh 'mem="${TEKMERION_CARGO_CAP:-16G}"' \
  "tools/cap_cargo_direct.sh default cap is 16G"
check_file tools/package_gate.sh 'cap_gb=16' \
  "tools/package_gate.sh build cap ceiling is 16G"

check_file tools/cap.sh 'tools/cap.sh 16G -- make -j1' \
  "tools/cap.sh example uses 16G"
check_file tools/cap_cargo.sh 'tools/cap_cargo.sh --timeout 900 16G -- cargo test' \
  "tools/cap_cargo.sh example uses 16G"

if [ -x tools/cap.sh ]; then
  tools/cap.sh -- true >/dev/null 2>&1
  rc=$?
  if [ "$rc" -eq 2 ]; then
    ok "tools/cap.sh still requires an explicit MEM argument (exit 2)"
  else
    no "tools/cap.sh without MEM returned rc=$rc (expected 2)"
  fi
fi

# --- deliberate lower classes remain --------------------------------------
check_file tools/mem_guard.sh 'capture) class_cap=3 ;;' \
  "tools/mem_guard.sh capture class remains 3G"
check_file tools/mem_guard.sh 'lemma) class_cap=6 ;;' \
  "tools/mem_guard.sh lemma class remains 6G"

printf '\ncap_defaults tests: %s passed, %s failed\n' "$pass" "$fail"
if [ "$fail" -ne 0 ]; then
  exit 1
fi
echo "ALL PASS"
exit 0
