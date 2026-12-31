#!/usr/bin/env bash
# T11.149.3 selftest driver: sequential, one HOL Light process at a time,
# outer cap 1G (or 2G for the goal-directed block test), free -g recorded
# before each run.  Outputs are stored verbatim under the measurements dir.
set -u
set -o pipefail

ROOT="/mnt/1tb_kingston/Tekmerion"
OUT="$ROOT/research/receipts/t11_149_3_measurements"
cd "$ROOT" || exit 1

run1g() {
  local label="$1"; shift
  free -g > "$OUT/free_before_selftest_${label}.txt"
  timeout 600 env TEKMERION_SELFTEST_CAP=1G tools/python_free_launch.sh -- \
    tools/cap.sh --timeout 500 1G -- env "$@" \
    > "$OUT/selftest_${label}.out" 2>&1
  echo "selftest ${label} rc=$?"
}

run1g t11_149_3 T11_149_3_QLOG_SAVE="$OUT/selftest_t11_149_3_querylog_sample.jsonl" \
  bash tests/t11_149_3_structured_query_selftest.sh
run1g t11_149_2 bash tests/t11_149_2_goal_directed_branch_selftest.sh
run1g t11_147_4 bash tests/t11_147_4_progress_retention_selftest.sh
run1g t11_147_2 bash tests/t11_147_2_witness_filtering_selftest.sh
run1g t11_149_1 bash tests/t11_149_3_cap1_t11_149_1.sh
run1g t11_148_2 bash tests/t11_149_3_cap1_t11_148_2.sh
run1g t11_148_1 bash tests/t11_149_3_cap1_t11_148_1.sh
run1g t11_147_1 bash tests/t11_149_3_cap1_t11_147_1.sh
run1g bridge_fwd_cert bash tests/t11_149_3_cap1_bridge_fwd_cert.sh
run1g bridge_cmul_quot bash tests/t11_149_3_cap1_bridge_cmul_quot.sh

free -g > "$OUT/free_before_selftest_t11_142_1.txt"
timeout 600 tools/python_free_launch.sh -- \
  tools/cap.sh --timeout 500 2G -- bash tests/t11_142_1_goal_directed_selftest.sh \
  > "$OUT/selftest_t11_142_1_goal_directed.out" 2>&1
echo "selftest t11_142_1 rc=$?"
