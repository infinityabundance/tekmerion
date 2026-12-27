#!/usr/bin/env bash
# Map the 96 repaired self-test failures to the five assurance categories.
set -u
ROOT="/mnt/1tb_kingston/Tekmerion"
cd "$ROOT" || exit 1
SRC="research/receipts/t11_139_test_failure_repair_measurements/failure_classification.tsv"
OUT="research/receipts/t11_139_sealed_readiness_classification_measurements/classification_96_to_5.tsv"
awk -F'\t' '
BEGIN{
  freez["6"]=freez["7"]=freez["8"]=freez["9"]=freez["14"]=freez["24"]=freez["26"]=freez["36"]=freez["37"]=freez["38"]=freez["39"]=freez["45"]=1
  evid["2"]=evid["13"]=evid["34"]=evid["35"]=evid["96"]=1
  for(i=15;i<=19;i++) evid[i]=1
  for(i=25;i<=32;i++) if(i!=26) evid[i]=1
  for(i=65;i<=86;i++) evid[i]=1
  for(i=90;i<=93;i++) evid[i]=1
  name[1]="1 mathematical validity/construction"
  name[2]="2 freeze identity/reproducibility"
  name[3]="3 evaluation/classification/admission"
  name[4]="4 resource enforcement/execution isolation"
  name[5]="5 unrelated history/fixtures/portability/docs"
}
{
  if (NR==5 || NR==49) id=1
  else if (NR==12) id=4
  else if (NR in freez) id=2
  else if (NR in evid) id=3
  else id=5
  printf "%d\t%s\t%s\t%s\t%d\t%s\n", NR, $1, $2, $3, id, name[id]
  c[id]++
}
END{
  for(id=1;id<=5;id++) print "COUNT\t"id"\t"c[id] > "/dev/stderr"
}' "$SRC" > "$OUT"
awk -F'\t' '{c[$5]++} END{for(k in c) print "assurance_category_"k" rows="c[k]}' "$OUT" | sort
echo "rows=$(wc -l < "$OUT")"
