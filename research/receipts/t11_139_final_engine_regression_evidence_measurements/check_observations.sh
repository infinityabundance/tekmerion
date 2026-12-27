#!/usr/bin/env bash
# Check recorded kernel evidence for the given task list (read-only).
# Usage: check_observations.sh <task-list> <current-emission.csv> <out.tsv>
set -u
LIST="$1"; CEM="$2"; OUT="$3"
ROOT="/mnt/1tb_kingston/Tekmerion"
cd "$ROOT" || exit 1
printf 'task\tanswer_fed_sha\taccept_sha\tobs_json_sha\tcert_ok\tadj_ok\tverdict_ok\ttranscript_ok\tcapture_ok\tstatus\n' > "$OUT"
n=0; ok=0
while IFS= read -r task; do
  [ -n "$task" ] || continue
  n=$((n+1))
  slug=$(printf '%s' "$task" | sed 's/\./__/g')
  dir="research/axis-a/observations/$slug"
  acc=$(awk -F',' -v t="$task" 'NR>1 && $1==t{print $3}' "$CEM")
  status="ok"
  if [ ! -f "$dir/observation.json" ]; then
    status="missing_observation"
  fi
  if [ ! -f "$dir/answer.fed" ]; then
    status="${status};missing_answer_fed"
  fi
  afsha="-"; obs_sha="-"
  [ -f "$dir/answer.fed" ] && afsha=$(sha256sum "$dir/answer.fed" | cut -d' ' -f1)
  [ -f "$dir/observation.json" ] && obs_sha=$(sha256sum "$dir/observation.json" | cut -d' ' -f1)
  cert_ok=no; adj_ok=no; verdict_ok=no; transcript_ok=no; capture_ok=no
  if [ -f "$dir/observation.json" ]; then
    obs_answer=$(jq -r '.observation.answer_sha256 // empty' "$dir/observation.json")
    cert_sha=$(jq -r '.certificate.sha256 // empty' "$dir/observation.json")
    emit_sha=$(jq -r '.certificate.emitted.sha256 // empty' "$dir/observation.json")
    adj_answer=$(jq -r '.adjudication.answer_sha256 // empty' "$dir/observation.json")
    kexit=$(jq -r '.adjudication.kernel_exit // empty' "$dir/observation.json")
    aexit=$(jq -r '.adjudication.adjudicator_exit // empty' "$dir/observation.json")
    vstat=$(jq -r '.verdict.status // empty' "$dir/observation.json")
    cv=$(jq -r '.adjudication.checked_verdict // empty' "$dir/observation.json")
    [ "$obs_answer" = "$acc" ] && [ "$cert_sha" = "$acc" ] && [ "$emit_sha" = "$acc" ] && cert_ok=yes
    [ "$adj_answer" = "$acc" ] && [ "$kexit" = "0" ] && [ "$aexit" = "0" ] && [ "$vstat" = "checked" ] && adj_ok=yes
    printf '%s' "$cv" | grep -q -F "answer_sha256=$acc" && printf '%s' "$cv" | grep -q -F "hyp=0" && printf '%s' "$cv" | grep -q -F "frees=0" && printf '%s' "$cv" | grep -q -F "mask=[1, 2, 3]" && verdict_ok=yes
    tsha=$(jq -r '.transcript.sha256 // empty' "$dir/observation.json")
    if [ -f "$dir/verdict.transcript.gz" ]; then
      actual_t=$(zcat "$dir/verdict.transcript.gz" 2>/dev/null | sha256sum | cut -d' ' -f1)
      [ "$tsha" = "$actual_t" ] && transcript_ok=yes
    fi
    asha=$(jq -r '.adjudication.sha256 // empty' "$dir/observation.json")
    if [ -f "$dir/capture.log.gz" ]; then
      actual_c=$(zcat "$dir/capture.log.gz" 2>/dev/null | sha256sum | cut -d' ' -f1)
      [ "$asha" = "$actual_c" ] && capture_ok=yes
    fi
  fi
  [ "$afsha" = "$acc" ] || status="${status};answer_fed_digest_mismatch"
  [ "$cert_ok" = yes ] || status="${status};certificate_mismatch"
  [ "$adj_ok" = yes ] || status="${status};adjudication_mismatch"
  [ "$verdict_ok" = yes ] || status="${status};checked_verdict_mismatch"
  [ "$transcript_ok" = yes ] || status="${status};transcript_mismatch"
  [ "$capture_ok" = yes ] || status="${status};capture_mismatch"
  [ "$status" = ok ] && ok=$((ok+1))
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$task" "$afsha" "$acc" "$obs_sha" "$cert_ok" "$adj_ok" "$verdict_ok" "$transcript_ok" "$capture_ok" "$status" >> "$OUT"
done < "$LIST"
echo "checked=$n ok=$ok mismatches=$((n-ok))"
