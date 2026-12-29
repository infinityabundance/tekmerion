#!/bin/bash
set -u
cd /mnt/1tb_kingston/Tekmerion
OUT="research/receipts/t11_141_2_retime_refreeze_measurements"
LOG="$OUT/targeted_tests_summary.log"
: > "$LOG"
for t in tools_freeze xcii228_sealed_freeze t11_136_7_fixture_refresh t11_131_6f_template_provenance_sealed_reports t11_131_6e_mutation_redteam_reserve t11_139_25_freeze_completeness t11_131_7h_experiments_batch3 t11_131_2b_evidence_dimensions t11_118_18_entrypoint_reachability evidence_lifecycle t11_131_5_governance_tools t11_131_6b_mutation_sealed_tools t11_131_8g_python_test_batch; do
  echo "===== $t $(date +%T) =====" | tee -a "$LOG"
  free -g > "$OUT/free_before_${t}.txt"
  tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j1 --test "$t" > "$OUT/test_${t}.out" 2>&1
  rc=$?
  echo "$rc" > "$OUT/test_${t}.rc"
  echo "RC=$rc" | tee -a "$LOG"
  grep -E "^test result:|^error\[|^error:" "$OUT/test_${t}.out" | tail -5 | tee -a "$LOG"
  grep -E "^cap.sh: group=" "$OUT/test_${t}.out" | tail -1 | tee -a "$LOG"
done
echo TESTS_DONE | tee -a "$LOG"
