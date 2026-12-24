#!/usr/bin/env bash
# T11.138.2: capture the new revision's production propagation trace on the 11
# committed t11_118_20 plan-only fixtures with identical inputs.
# Usage: run_prop_trace.sh <revision-root> <outfile>
set -u
if [ "$#" -ne 2 ]; then
  echo "usage: run_prop_trace.sh <revision-root> <outfile>" >&2
  exit 2
fi
root="$1"
out="$2"
repo="/mnt/1tb_kingston/Tekmerion"
man="$repo/tests/fixtures/t11_118_20/manifest.json"
emit="$root/target/debug/emit"
emit_x86="$root/target/debug/emit_x86"
: > "$out"
printf 'id\tarch\tintent\ttrace\n' >> "$out"
while IFS=$'\t' read -r id arch dir query object task theorem intent expected; do
  fix="$repo/tests/fixtures/t11_118_20/$dir"
  bin="$emit"
  if [ "$arch" = "x86" ]; then bin="$emit_x86"; fi
  text=$(env TEKMERION_PROP_TRACE=1 timeout 60 "$bin" --task "$task" \
    --query "$fix/$query" --object "$fix/$object" --theorem "$theorem" \
    --dev-object-root "$fix" --plan-only 2>&1)
  trace=$(printf '%s\n' "$text" | grep 'PROPAGATION_TRACE' | head -n 1)
  if [ -z "$trace" ]; then trace="(none)"; fi
  printf '%s\t%s\t%s\t%s\n' "$id" "$arch" "$intent" "$trace" >> "$out"
done < <(jq -r '.fixtures[] | [.id,.arch,.dir,.query,.object,.task,.theorem,.intent,(.expected_refusal//"")] | @tsv' "$man")
