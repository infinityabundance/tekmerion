#!/usr/bin/env bash
# T11.149.3 measurement driver: one sequential debug-disabled timing capture or
# one debug-instrumented capture (with structured query records) or the
# premise-relevance probe capture.  Every heavy command is bounded through
# tools/python_free_launch.sh + tools/cap.sh and records `free -g` first.
#
# Usage: run_capture_one.sh <label> <p256|p521> <config> <timing|instr|premrel>
set -u
set -o pipefail

ROOT="/mnt/1tb_kingston/Tekmerion"
OUT="$ROOT/research/receipts/t11_149_3_measurements"
BENCH="$ROOT/.bench"

label="$1"
target="$2"
config="$3"
mode="$4"

case "$target" in
  p256)
    task="arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT"
    arch="arm"
    object="$BENCH/s2n-bignum/arm/p256/bignum_cmul_p256.o"
    query="$BENCH/t11_144_1/queries/arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT.txt"
    ;;
  p521)
    task="arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT"
    arch="arm"
    object="$BENCH/s2n-bignum/arm/p521/bignum_cmul_p521.o"
    query="$BENCH/t11_144_1/queries/arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT.txt"
    ;;
  *) echo "unknown target $target" >&2; exit 2;;
esac

cfg_args=()
case "$config" in
  env_elim_on) ;;
  leg_elim_on) cfg_args+=(TEKMERION_CMR_ORDER=legacy);;
  env_elim_off) cfg_args+=(TEKMERION_CMR_EQ_ELIM=off);;
  leg_elim_off)
    cfg_args+=(TEKMERION_CMR_ORDER=legacy TEKMERION_CMR_EQ_ELIM=off);;
  env_elim_on_cm_off) cfg_args+=(TEKMERION_CMR_COUNTERMODEL=off);;
  *) echo "unknown config $config" >&2; exit 2;;
esac

workdir="$BENCH/t11_149_3_${label}"
qlog="$workdir/qlog.jsonl"
premrel="$workdir/prem_rel.jsonl"

case "$mode" in
  timing)
    cfg_args+=()
    inner_timeout=600
    outer_timeout=800
    ;;
  instr)
    cfg_args+=(TEKMERION_CMR_DEBUG=1 TEKMERION_CMUL_STATS=1
               TEKMERION_CMR_ELIM_STATS=1 TEKMERION_CMR_QUERYLOG="$qlog")
    inner_timeout=750
    outer_timeout=950
    ;;
  premrel)
    cfg_args+=(TEKMERION_CMR_PREM_REL="$premrel")
    inner_timeout=750
    outer_timeout=950
    ;;
  *) echo "unknown mode $mode" >&2; exit 2;;
esac

free -g > "$OUT/free_before_${label}.txt"
rm -rf "$workdir"
mkdir -p "$workdir"

tools_path="$ROOT/tools"
cd "$ROOT" || exit 1
env "${cfg_args[@]}" \
  "$tools_path/python_free_launch.sh" -- \
  "$tools_path/cap.sh" --timeout "$outer_timeout" 2G -- \
  bash -c 'TIMEFORMAT="CAPTURE_TIMING real_s=%R user_s=%U sys_s=%S"; time tools/capture_emitted.sh "$@"' _ \
    --task "$task" --arch "$arch" --object "$object" --query "$query" \
    --mode answer \
    --emit-bin "$ROOT/target/release/emit" \
    --outcome-bin "$ROOT/target/release/capture_outcome" \
    --cap 2G --timeout "$inner_timeout" --workdir "$workdir" \
  > "$OUT/${label}_capture.out" 2>&1

rc=$?
echo "label=$label target=$target config=$config mode=$mode capture_rc=$rc"

key="$OUT/${label}_console_key.txt"
if [ -f "$workdir/emitted.console" ]; then
  {
    echo "label=$label target=$target config=$config mode=$mode"
    grep -E 'CMR_DBG (QUOT_SUCCESS|QUOT_ATTRIB|QUOT_SUMMARY|GOAL_BRANCH|BRANCH_CLOSE|QUOT_QUIET_DONE|WITNESS_RESULT|PROGRESS_SUMMARY|CLOSE_PATH)|CMR_GD_SUMMARY|CMR_EQ_ELIM_SUMMARY' \
      "$workdir/emitted.console" || true
    echo "OBLIGATION_FAIL_COUNT=$(grep -c 'CMR_DBG OBLIGATION_FAIL' "$workdir/emitted.console" || true)"
  } > "$key"
fi

if [ "$mode" = "instr" ] && [ -f "$qlog" ]; then
  {
    echo "label=$label target=$target config=$config mode=$mode"
    echo "records=$(wc -l < "$qlog")"
    echo "outcome:"
    sed -n 's/.*"outcome":"\([^"]*\)".*/\1/p' "$qlog" | sort | uniq -c
    echo "base_outcome:"
    sed -n 's/.*"base_outcome":"\([^"]*\)".*/\1/p' "$qlog" | sort | uniq -c
    echo "elim_status:"
    grep -o '"elimination":{[^}]*}' "$qlog" | \
      sed -n 's/.*"status":"\([^"]*\)".*/\1/p' | sort | uniq -c
    echo "lp_calls_sum=$(grep -o '"lp_calls":[0-9]*' "$qlog" | sed 's/.*://' | awk '{s+=$1} END{print s+0}')"
    echo "lp_pivots_sum=$(grep -o '"lp_pivots":[0-9]*' "$qlog" | sed 's/.*://' | awk '{s+=$1} END{print s+0}')"
    echo "elim_rank_sum=$(grep -o '"rank":[0-9]*' "$qlog" | sed 's/.*://' | awk '{s+=$1} END{print s+0}')"
    echo "cm_checked_sum=$(grep -o '"countermodel":{[^}]*}' "$qlog" | sed -n 's/.*"checked":\([0-9]*\).*/\1/p' | awk '{s+=$1} END{print s+0}')"
    echo "cm_valid_sum=$(grep -o '"countermodel":{[^}]*}' "$qlog" | sed -n 's/.*"valid":\([0-9]*\).*/\1/p' | awk '{s+=$1} END{print s+0}')"
    echo "distinct_context_sha256=$(grep -o '"context_sha256":"[0-9a-f]*"' "$qlog" | sort -u | wc -l)"
    echo "qlog_bytes=$(wc -c < "$qlog")"
  } > "$OUT/${label}_qlog_summary.txt"
fi

if [ "$mode" = "premrel" ] && [ -f "$premrel" ]; then
  cp "$premrel" "$OUT/${label}_prem_rel.jsonl"
  {
    echo "label=$label target=$target config=$config mode=$mode"
    echo "records=$(wc -l < "$premrel")"
    echo "records_by_full_outcome:"
    sed -n 's/.*"full_premise":{[^}]*"outcome":"\([^"]*\)".*/\1/p' "$premrel" | sort | uniq -c
    echo "records_by_eqbounds_outcome:"
    sed -n 's/.*"eqbounds":{[^}]*"outcome":"\([^"]*\)".*/\1/p' "$premrel" | sort | uniq -c
    echo "records_by_selected_outcome:"
    sed -n 's/.*"selected":{[^}]*"outcome":"\([^"]*\)".*/\1/p' "$premrel" | sort | uniq -c
  } > "$OUT/${label}_prem_rel_summary.txt"
fi
exit 0
