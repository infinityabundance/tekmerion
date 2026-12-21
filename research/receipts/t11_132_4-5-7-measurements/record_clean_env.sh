#!/bin/sh
# T11.132.5 clean-environment capture: run representative native production
# paths with an empty PATH (no python3 executable). Evidence only; no repo
# mutation outside the measurements directory and a temporary state dir.
set -u
root=$(cd "$(dirname "$0")/../../.." && pwd)
out="$root/research/receipts/t11_132_4-5-7-measurements/clean_env"
bin=/tmp/tekmerion-t11-132-5-empty-bin
home=/tmp/tekmerion-t11-132-5-home
rm -rf "$out" "$bin" "$home"
mkdir -p "$out" "$bin" "$home"
{
  echo "PATH=$bin"
  echo "python3_present=$(test -e "$bin/python3" && echo yes || echo no)"
  ls -la "$bin"
} > "$out/path_contents.txt" 2>&1

env -i PATH="$bin" HOME="$home" /bin/sh -c 'command -v python3 || echo NO_PYTHON3_AVAILABLE' > "$out/no_python_on_path.txt" 2>&1
echo $? > "$out/no_python_on_path.rc"

run_case() {
  name=$1
  shift
  env -i PATH="$bin" HOME="$home" TMPDIR="$home" LANG=C LC_ALL=C TZ=UTC \
    "$@" > "$out/$name.out" 2> "$out/$name.err"
  echo $? > "$out/$name.rc"
}

run_case version "$root/target/debug/tekmerion" --version
run_case verify "$root/target/debug/tekmerion" verify "$root/tests/fixtures/native/add_comm_8.cert" --offline --format json --repo "$root" --state-dir "$home/state"
run_case doctor "$root/target/debug/tekmerion" doctor --format json --repo "$root" --state-dir "$home/state"
run_case capabilities "$root/target/debug/tekmerion" capabilities --format json
run_case schema "$root/target/debug/tekmerion" schema --list --json
run_case oracle_parity_freeze "$root/target/debug/oracle_parity" --verify-freeze --root "$root"
run_case python_runtime_gate "$root/target/debug/python_runtime_gate" --root "$root" --list-exceptions
run_case port_acceptance_check "$root/target/debug/port_acceptance" --root "$root" --check

{
  for name in version verify doctor capabilities schema oracle_parity_freeze python_runtime_gate port_acceptance_check; do
    rc=$(cat "$out/$name.rc")
    bytes_out=$(wc -c < "$out/$name.out" | tr -d ' ')
    bytes_err=$(wc -c < "$out/$name.err" | tr -d ' ')
    echo "$name rc=$rc stdout_bytes=$bytes_out stderr_bytes=$bytes_err"
  done
} > "$out/summary.txt"
cat "$out/summary.txt"
