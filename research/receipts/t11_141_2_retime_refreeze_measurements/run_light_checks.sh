#!/bin/bash
set -u
cd /mnt/1tb_kingston/Tekmerion
OUT="research/receipts/t11_141_2_retime_refreeze_measurements"
LOG="$OUT/light_checks.log"
: > "$LOG"
run() {
  echo "===== $(date +%T) =====" >> "$LOG"
  echo "\$ $*" >> "$LOG"
  "$@" >> "$LOG" 2>&1
  rc=$?
  echo "RC=$rc" >> "$LOG"
  echo "$(echo "$*" | cut -c1-95) -> RC=$rc"
}
run target/debug/freeze_sealed_engine --verify
run target/debug/frozen_artifact verify --manifest research/sealed/frozen.json
run target/debug/fixture_refresh --root . --check
run target/debug/todo_lint --root .
run target/debug/todo_index --root . --check
run target/debug/clean_provenance_status --root . --check
run target/debug/math_dependency_metrics --root . --check
run target/debug/self_containment_status --root . --check
run target/debug/research_dashboard --root . --check
run target/debug/semantic_coverage_metrics --root . --check
run target/debug/coverage_frontier_metamorphic --root . --check
run target/debug/port_acceptance --root . --check
run target/debug/port_parity --root . --check
run target/debug/port_inventory --root . --check
run target/debug/experiment_xcii708_report --check
run target/debug/experiment_xcii713_report --check
run target/debug/t11_128 doctrine-laws --root . --check
run target/debug/schema_conformance --root .
run target/debug/memory_ledger validate --ledger research/axis-a/mathematical-memory-ledger.json
run target/debug/memory_ledger check --ledger research/axis-a/mathematical-memory-ledger.json --measurement research/receipts/t11_123_1-measurements/dev_real_p384.json --measurement research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_full.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json
run target/debug/template_provenance --root . --check
echo CHECKS_DONE >> "$LOG"
echo CHECKS_DONE
