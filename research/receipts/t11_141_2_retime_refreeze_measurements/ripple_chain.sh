#!/bin/bash
set -u
cd /mnt/1tb_kingston/Tekmerion
LOG="research/receipts/t11_141_2_retime_refreeze_measurements/ripple_chain.log"
: > "$LOG"
run() {
  echo "===== $(date +%T) =====" >> "$LOG"
  echo "\$ $*" >> "$LOG"
  "$@" >> "$LOG" 2>&1
  rc=$?
  echo "RC=$rc" >> "$LOG"
  echo "$(echo "$*" | cut -c1-90) -> RC=$rc"
  if [ "$rc" -ne 0 ]; then
    echo "CHAIN_FAIL: $*" >> "$LOG"
    exit 1
  fi
}
run target/debug/fixture_refresh --root . --check
run target/debug/port_inventory --root . --write
run target/debug/port_acceptance --root . --write
run target/debug/port_parity --root . --write
run target/debug/todo_index --root .
run target/debug/clean_provenance_status --root . --write
run target/debug/math_dependency_metrics --root . --write
run target/debug/pending_repair_ledger --root . --write
run target/debug/self_containment_repair --root . --write
run target/debug/research_dashboard --root .
run target/debug/doctrine_progress --root .
run target/debug/coverage_frontier --root .
run target/debug/coverage_frontier_metamorphic --root . --write
run target/debug/rate_confidence_report --write
run target/debug/answer_self_containment --root . --write
run target/debug/marginal_cost --root .
run target/debug/lifecycle_perf_receipt --root .
run target/debug/coverage_frontier --root .
run target/debug/coverage_frontier_metamorphic --root . --write
run target/debug/math_dependency_metrics --root . --write
run target/debug/performance_ambitions_report --root .
run target/debug/experiment_xcii708_report
run target/debug/experiment_xcii713_report
run target/debug/coverage_frontier --root .
run target/debug/coverage_frontier_metamorphic --root . --write
run target/debug/math_dependency_metrics --root . --write
echo CHAIN_DONE >> "$LOG"
echo CHAIN_DONE
