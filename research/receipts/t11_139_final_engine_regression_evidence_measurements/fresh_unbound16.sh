#!/usr/bin/env bash
# Fresh sealed-capture attempt on the 16 committed accepted answers in the 89-row
# set that carry no observation.json (the documented unbound byte-order rows).
# Read-only on tracked files; writes scratch workdirs and one output log.
set -u
ROOT="/mnt/1tb_kingston/Tekmerion"
cd "$ROOT" || exit 1
CAP="2G"
LOG="research/receipts/t11_139_final_engine_regression_evidence_measurements/fresh_unbound16.out"
TSV="research/receipts/t11_139_final_engine_regression_evidence_measurements/fresh_unbound16.tsv"
LIST=".bench/t11_139_final_evidence/unbound16.txt"
: > "$LOG"
printf 'task\tanswer_sha\trc\tclass\tunbound_symbol\tevidence_file\n' > "$TSV"
echo "=== free -g before ===" >> "$LOG"
free -g >> "$LOG" 2>&1
while IFS= read -r task; do
  [ -n "$task" ] || continue
  slug=$(printf '%s' "$task" | sed 's/\./__/g')
  arch="${task%%.*}"
  d="research/axis-a/observations/$slug"
  ans="$d/answer.fed"
  sha=$(sha256sum "$ans" | cut -d' ' -f1)
  wd="$ROOT/.bench/t11_139_final_evidence/unbound/$slug"
  out="$ROOT/.bench/t11_139_final_evidence/unbound/$slug.out"
  mkdir -p "$(dirname "$out")"
  echo "=== $task ===" >> "$LOG"
  echo "tools/cap.sh --timeout 180 $CAP -- tools/sealed_capture.sh --task $task --arch $arch --statement $PWD/$d/statement.txt --library-dir .bench/xcii34/gen --answer $PWD/$ans --cap $CAP --timeout 60 --workdir $wd" >> "$LOG"
  tools/cap.sh --timeout 180 "$CAP" -- tools/sealed_capture.sh --task "$task" --arch "$arch" --statement "$PWD/$d/statement.txt" --library-dir .bench/xcii34/gen --answer "$PWD/$ans" --cap "$CAP" --timeout 60 --workdir "$wd" >> "$LOG" 2>&1
  rc=$?
  echo "rc=$rc" >> "$LOG"
  outsym=$(grep -m1 'Unbound value' "$LOG" | tail -1 | sed 's/.*Unbound value //')
  # extract from this row's appended segment
  seg_start=$(grep -n "^=== $task ===" "$LOG" | tail -1 | cut -d: -f1)
  sym=$(tail -n +"$seg_start" "$LOG" | grep -m1 'Unbound value' | sed 's/.*Unbound value //')
  if [ "$rc" -ne 0 ] && [ -n "$sym" ]; then
    cls="compile_refused_unbound"
  elif [ "$rc" -eq 0 ]; then
    cls="unexpected_success"
  else
    cls="other_failure"
  fi
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$task" "$sha" "$rc" "$cls" "${sym:--}" "fresh_unbound16.out" >> "$TSV"
done < "$LIST"
cat "$TSV"
