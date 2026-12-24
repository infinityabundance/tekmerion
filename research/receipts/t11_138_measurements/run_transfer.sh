#!/usr/bin/env bash
# T11.138.2: run the 11 committed t11_118_20 plan-only fixtures through a
# given revision's production emit/emit_x86 binaries with identical inputs.
# Usage: run_transfer.sh <label> <revision-worktree-root> <outdir>
set -u
if [ "$#" -ne 3 ]; then
  echo "usage: run_transfer.sh <label> <revision-root> <outdir>" >&2
  exit 2
fi
label="$1"
root="$2"
outdir="$3"
repo="/mnt/1tb_kingston/Tekmerion"
man="$repo/tests/fixtures/t11_118_20/manifest.json"
emit="$root/target/debug/emit"
emit_x86="$root/target/debug/emit_x86"
mkdir -p "$outdir"

printf 'id\tarch\tintent\texit\tplan_only\tverdict_ok\telapsed_ms\tfirst_line\n'
while IFS=$'\t' read -r id arch dir query object task theorem intent expected; do
  fix="$repo/tests/fixtures/t11_118_20/$dir"
  bin="$emit"
  if [ "$arch" = "x86" ]; then
    bin="$emit_x86"
  fi
  start=$(date +%s%N)
  timeout 60 "$bin" --task "$task" --query "$fix/$query" --object "$fix/$object" \
    --theorem "$theorem" --dev-object-root "$fix" --plan-only \
    > "$outdir/$id.out" 2>&1
  rc=$?
  end=$(date +%s%N)
  ms=$(( (end - start) / 1000000 ))
  text="$(cat "$outdir/$id.out")"
  plan=0
  if printf '%s\n' "$text" | grep -q 'PLAN_ONLY '; then plan=1; fi
  refused=0
  if printf '%s\n' "$text" | grep -q 'REFUSED' \
    || printf '%s\n' "$text" | grep -q 'requires full-reduction guard' \
    || printf '%s\n' "$text" | grep -q 'ERROR '; then
    refused=1
  fi
  verdict_ok=0
  if [ "$intent" = "accept" ]; then
    if [ "$rc" -eq 0 ] && [ "$plan" -eq 1 ] && [ "$refused" -eq 0 ]; then
      verdict_ok=1
    fi
  else
    if [ "$rc" -ne 0 ] && [ "$refused" -eq 1 ]; then
      if [ -z "$expected" ] || printf '%s\n' "$text" | grep -q "$expected"; then
        verdict_ok=1
      fi
    fi
  fi
  first="$(printf '%s\n' "$text" | head -n 1 | tr '\t' ' ' | cut -c1-120)"
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
    "$id" "$arch" "$intent" "$rc" "$plan" "$verdict_ok" "$ms" "$first"
done < <(jq -r '.fixtures[] | [.id,.arch,.dir,.query,.object,.task,.theorem,.intent,(.expected_refusal//"")] | @tsv' "$man")
