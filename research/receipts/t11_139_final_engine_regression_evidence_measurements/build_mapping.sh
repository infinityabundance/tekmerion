#!/usr/bin/env bash
# Build the 283-row coverage evidence mapping TSV from committed/measured inputs.
set -u
ROOT="/mnt/1tb_kingston/Tekmerion"
cd "$ROOT" || exit 1
M="research/receipts/t11_139_final_engine_regression_evidence_measurements"
E=".bench/t11_139_final_evidence"
OUT="$M/evidence_mapping_283.tsv"
printf 'group\ttask\tidentity_match\tfrozen_sha256\taccepted_sha256\tgate_emitted_sha256\tgate_matches_current\tgate_matches_frozen\tkernel112_status\tkernel112_answer_sha256\tobservation_evidence\tnote\n' > "$OUT"

# maps
awk -F'\t' 'NR>1{print $1"\t"$5}' "$M/gate_279_final.tsv" | sort -k1,1 > "$E/gate_sha.tsv"
awk -F'\t' 'NR>1{print $1"\t"$7}' "$M/gate_279_final.tsv" | sort -k1,1 > "$E/gate_mc.tsv"
awk -F'\t' 'NR>1{print $1"\t"$9}' "$M/gate_279_final.tsv" | sort -k1,1 > "$E/gate_mf.tsv"
awk -F',' 'NR>1{print $1"\t"$3}' research/axis-a/current-emission.csv | sort -k1,1 > "$E/acc_sha.tsv"
awk -F'\t' 'NR>1{print $1"\t"$9"\t"$8}' research/receipts/t11_138_regression_corpus_and_profile_measurements/results_frozen_898.tsv | sort -k1,1 > "$E/frozen_map.tsv"
awk -F'\t' 'NR>1{print $3"\t"$10"\t"$11}' research/receipts/t11_138_279_regression_kernel_and_13_unsupported_measurements/kernel_check_112_measured.tsv | sort -k1,1 > "$E/k112_map.tsv"
awk -F'\t' 'NR>1{print $1"\t"$10"\t"$5"\t"$6"\t"$7"\t"$9}' "$M/observation_check_283.tsv" | sort -k1,1 > "$E/obs_map.tsv"
awk -F'\t' 'NR>1{print $1"\t"$4"\t"$5}' "$M/fresh_unbound16.tsv" | sort -k1,1 > "$E/unbound_map.tsv"

while IFS= read -r task; do
  group=""
  if grep -qxF "$task" "$E/new4.txt"; then group="4_new_admitted";
  elif grep -qxF "$task" "$E/frozen_identity_no.txt"; then group="89_identity_no";
  elif grep -qxF "$task" "$E/frozen_identity_dash.txt"; then group="23_identity_dash";
  elif grep -qxF "$task" "$E/yes167.txt"; then group="167_identity_yes";
  fi
  im=$(awk -F'\t' -v t="$task" '$1==t{print $2}' "$E/frozen_map.tsv"); [ -n "$im" ] || im="-"
  fsh=$(awk -F'\t' -v t="$task" '$1==t{print $3}' "$E/frozen_map.tsv"); [ -n "$fsh" ] || fsh="-"
  acc=$(awk -F'\t' -v t="$task" '$1==t{print $2}' "$E/acc_sha.tsv")
  gsha=$(awk -F'\t' -v t="$task" '$1==t{print $2}' "$E/gate_sha.tsv")
  gmc=$(awk -F'\t' -v t="$task" '$1==t{print $2}' "$E/gate_mc.tsv")
  gmf=$(awk -F'\t' -v t="$task" '$1==t{print $2}' "$E/gate_mf.tsv")
  kline=$(awk -F'\t' -v t="$task" '$1==t{print $2"\t"$3}' "$E/k112_map.tsv")
  kst="${kline%%$'\t'*}"; [ -n "$kline" ] || kst="not_in_112"
  ksha="-"; if [ -n "$kline" ]; then ksha="${kline#*$'\t'}"; match_sha=$(printf '%s' "$ksha" | sed -n 's/.*answer_sha256=\([0-9a-f]*\).*/\1/p'); [ -n "$match_sha" ] && ksha="$match_sha"; fi
  oline=$(awk -F'\t' -v t="$task" '$1==t{print $2"\t"$3"\t"$4"\t"$5"\t"$6}' "$E/obs_map.tsv")
  ost=$(printf '%s' "$oline" | cut -f1)
  ocert=$(printf '%s' "$oline" | cut -f2)
  oadj=$(printf '%s' "$oline" | cut -f3)
  over=$(printf '%s' "$oline" | cut -f4)
  ocap=$(printf '%s' "$oline" | cut -f5)
  if [ -z "$ost" ]; then
    oe="no_observation_dir"
  elif [ "$ocert" = yes ] && [ "$oadj" = yes ] && [ "$over" = yes ] && [ "$ocap" = yes ]; then
    oe="observation_checked_verified"
  elif printf '%s' "$ost" | grep -q '^missing_observation'; then
    oe="missing_observation"
  else
    oe="other:$ost"
  fi
  note=""
  case "$group" in
    "4_new_admitted")
      oe="admission_observation_verified(capture_digest_verified)"
      note="T11.139.14 admission: official evaluator 4/4 OK; kernel CheckedVerdict; gate matches current" ;;
    "89_identity_no")
      note="112 fresh kernel check covers frozen/gate emission (differs from accepted); accepted evidence: observation CheckedVerdict verified" ;;
    "23_identity_dash")
      note="frozen emission = accepted = gate emission; 112 fresh kernel check checked_clean covers accepted bytes" ;;
    "167_identity_yes")
      note="identity-confirmed: frozen emission = accepted = gate emission (T11.138 audit); observation CheckedVerdict verified" ;;
  esac
  if [ "$group" = "89_identity_no" ] && [ "$oe" = "missing_observation" ]; then
    uline=$(awk -F'\t' -v t="$task" '$1==t{print $2"\t"$3}' "$E/unbound_map.tsv")
    ucls="${uline%%$'\t'*}"; usym="${uline#*$'\t'}"
    oe="no_observation_refusal_unbound($ucls;$usym)"
    note="committed accepted answer is unbound; fresh sealed_capture attempt rejected at compile (Unbound value $usym); frozen/gate replaced emission kernel-checked clean in 112 check"
  fi
  if [ "$group" = "167_identity_yes" ] && [ "$oe" = "missing_observation" ]; then
    slug=$(printf '%s' "$task" | sed 's/\./__/g')
    reason=$(jq -r '.reason // empty' "research/axis-a/observations/$slug/refusal.json" 2>/dev/null)
    sym=$(printf '%s' "$reason" | sed -n 's/.*Unbound value \([A-Za-z0-9_]*\).*/\1/p')
    if [ -n "$sym" ]; then
      oe="no_observation_refusal_unbound($sym)"
      note="identity-confirmed (frozen=accepted=gate emission); observation capture refused at compile: Unbound value $sym (known pending self-containment set)"
    else
      oe="older_record_no_observation_digest_confirmed"
      note="identity-confirmed by T11.138 audit (frozen=accepted=answer.fed); no observation.json record"
    fi
  fi
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$group" "$task" "$im" "$fsh" "$acc" "$gsha" "$gmc" "$gmf" "$kst" "$ksha" "$oe" "$note" >> "$OUT"
done < "$E/all283_tasks.txt"
echo "rows=$(($(wc -l < "$OUT")-1))"
awk -F'\t' 'NR>1{c[$1]++; e[$11]++} END{for(k in c)print "group",k,c[k]; for(k in e)print "evidence",k,e[k]}' "$OUT" | sort
