#!/usr/bin/env bash
set -u
ROOT="/mnt/1tb_kingston/Tekmerion"
cd "$ROOT" || exit 1
W=".bench/t11_139_cert_sub_gate"
ANS="$W/gate_answers"
rm -rf "$ANS"; mkdir -p "$ANS"
FROZEN="research/receipts/t11_138_regression_corpus_and_profile_measurements/results_frozen_898.tsv"
awk -F'\t' 'NR>1 && $3=="official_accepted"{print $1"\t"$8}' "$FROZEN" > "$W/frozen_map.tsv"
awk -F',' 'NR>1{print $1"\t"$3"\t"$6}' research/axis-a/current-emission.csv > "$W/gate_rows.tsv"
OUTDIR="research/receipts/t11_139_certificate_substitution_measurements/finalize"
out="$OUTDIR/gate_286.tsv"
printf 'task\tarch\trc\tbytes\tsha256\texpected_sha256\tmatches_current\tfrozen_sha256\tmatches_frozen\tfirst_message\n' > "$out"
total=0; rc0=0; emitted=0; mc=0; mf=0; diffs=0; failed=0
while IFS=$'\t' read -r task exp cmd; do
  total=$((total+1))
  arch="${task%%.*}"
  ans="$ANS/$total.answer"
  newcmd="$(printf '%s' "$cmd" | sed -E "s#--out [^ ]+#--out $ans#")"
  if ! printf '%s\n' "$newcmd" | grep -q -- "--out $ans"; then
    echo "BADCMD $task" >&2; failed=$((failed+1)); continue
  fi
  msg="$(bash -c "$newcmd" 2>&1)"; rc=$?
  bytes=0; sha="-"
  if [ -f "$ans" ]; then bytes=$(wc -c < "$ans"); sha=$(sha256sum "$ans" | cut -d' ' -f1); fi
  [ "$rc" -eq 0 ] && rc0=$((rc0+1))
  [ "$bytes" -gt 0 ] && emitted=$((emitted+1))
  mcur=no; [ "$sha" = "$exp" ] && { mcur=yes; mc=$((mc+1)); }
  fz=$(awk -F'\t' -v t="$task" '$1==t{print $2}' "$W/frozen_map.tsv" | head -1)
  if [ -n "$fz" ]; then
    mfz=no; [ "$sha" = "$fz" ] && { mfz=yes; mf=$((mf+1)); }
  else
    fz="-"; mfz="n/a"
  fi
  if [ "$mcur" != yes ] || [ "$mfz" = no ]; then diffs=$((diffs+1)); fi
  if [ "$rc" -ne 0 ] || [ "$bytes" -eq 0 ]; then failed=$((failed+1)); fi
  first="$(printf '%s' "$msg" | tr '\t\n' '  ' | cut -c1-240)"
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$task" "$arch" "$rc" "$bytes" "$sha" "$exp" "$mcur" "$fz" "$mfz" "$first" >> "$out"
done < "$W/gate_rows.tsv"
echo "TOTAL=$total RC0=$rc0 EMITTED=$emitted MATCHES_CURRENT=$mc MATCHES_FROZEN=$mf DIFFS=$diffs FAILED=$failed"
echo "FROZEN_ACCEPTED_ROWS=$(wc -l < "$W/frozen_map.tsv")"
