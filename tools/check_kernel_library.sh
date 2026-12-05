#!/bin/bash
# check_kernel_library.sh -- reproduce the committed kernel library and fail on
# any statement drift (T11.29.5).
#
# From a clean checkout this script:
#   1. runs tools/telescope_check.ml and tools/mul_forms_check.ml against the
#      stamped HOL Light image (.bench/hol-light-stamp3), through tools/cap.sh;
#   2. extracts every theorem's `hyps`, axiom `mask` and canonical statement
#      `sha256` from the report the proof session prints;
#   3. compares them with research/axis-a/kernel-lemmas.json, failing on any
#      missing theorem, changed digest, changed hypothesis count or changed mask;
#   4. re-derives the inlined `madd` library from the same scripts and checks
#      theorem-for-theorem agreement: every selected block is the canonical
#      script block, every core lemma has a matched kernel report, and every
#      prelude lemma has the recorded hyps/mask (T11.30.5).  The prelude
#      lemmas are word/memory theorems the plain stamp cannot prove; their
#      digests are recorded by the genuine-prelude capture
#      (research/receipts/xcii160-madd-stitch.md).
#
# The only untracked prerequisite is the stamped kernel image under `.bench/`
# (git-ignored, reused as-is; no HOL rebuild).  Everything else -- the two proof
# scripts and the expected-digest JSON -- is read from the checkout itself, so an
# `git archive` extraction plus a `.bench` symlink reproduces the result.
#
# The image is shared with the sealed captures, so runs are serial (one proof
# process at a time) and every process is memory-capped through tools/cap.sh.
#
# Usage:
#   tools/check_kernel_library.sh [--cap 12G] [--timeout 1800] [--log-dir DIR]
#
# Exit status: 0 when every theorem matches, 1 on drift or a failed proof run,
# 2 on a missing prerequisite.
set -u

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
H="$ROOT/.bench/hol-light-stamp3"
HOL="$H/hol.sh"
JSON="$ROOT/research/axis-a/kernel-lemmas.json"
CAP="${TEKMERION_KERNEL_CAP:-12G}"
TIMEOUT="${TEKMERION_KERNEL_TIMEOUT:-1800}"
LOG_DIR="${TEKMERION_KERNEL_LOG_DIR:-$ROOT/.bench/kernel-library-check}"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --cap) CAP="$2"; shift 2;;
    --timeout) TIMEOUT="$2"; shift 2;;
    --log-dir) LOG_DIR="$2"; shift 2;;
    -h|--help) sed -n '2,40p' "$0"; exit 0;;
    *) echo "check_kernel_library: unknown argument $1" >&2; exit 2;;
  esac
done

[ -x "$HOL" ] || { echo "check_kernel_library: stamped image missing: $HOL" >&2; exit 2; }
[ -f "$JSON" ] || { echo "check_kernel_library: expected digests missing: $JSON" >&2; exit 2; }
[ -x "$ROOT/tools/cap.sh" ] || { echo "check_kernel_library: tools/cap.sh missing" >&2; exit 2; }
mkdir -p "$LOG_DIR"

# Run one proof script against the stamped image and keep its full transcript.
run_script() {
  local script="$1" tag="$2" log="$LOG_DIR/$2.log"
  local src="$ROOT/tools/$script"
  [ -f "$src" ] || { echo "check_kernel_library: $src missing" >&2; return 2; }
  echo "=== $script ==="
  "$ROOT/tools/cap.sh" --timeout "$TIMEOUT" "$CAP" -- \
    bash -c "cat '$src' | '$HOL'" > "$log" 2>&1
  local rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "check_kernel_library: $script failed (rc=$rc); tail of $log:" >&2
    tail -20 "$log" >&2
    return 1
  fi
  echo "  transcript: $log"
  return 0
}

# Compare one transcript against a JSON section.  `section` is the top-level key
# that owns the `lemmas` array ("lemmas" for the telescope script, or
# "mul_library" for the multiply-forms script).
compare_section() {
  python3 - "$JSON" "$1" "$2" "$3" <<'PY'
import json, re, sys

path, log, section, ok_marker = sys.argv[1:5]
data = json.load(open(path, encoding="utf-8"))
node = data
if section:
    for key in section.split("."):
        node = node[key]
expected = {lemma["id"]: lemma for lemma in node["lemmas"]}

# The proof session prints, per theorem:
#   <id> hyps=<n> mask=[<ids>] sha256=<hex> statement=<...>
# The OCaml toplevel prefixes the line with "#" and padding.
line_re = re.compile(
    r"^\s*#?\s*([A-Z][A-Z0-9_]*) hyps=(\d+) mask=\[([0-9,]*)\] sha256=([0-9a-f]{64})\b"
)
actual = {}
for raw in open(log, encoding="utf-8", errors="replace"):
    m = line_re.match(raw)
    if not m:
        continue
    ident, hyps, mask, sha = m.groups()
    mask = [int(x) for x in mask.split(",") if x != ""]
    actual[ident] = {"hyps": int(hyps), "mask": mask, "sha": sha}

transcript = open(log, encoding="utf-8", errors="replace").read()
if ok_marker not in transcript:
    print(f"DRIFT: {ok_marker} absent from {log}")
    sys.exit(1)

drift = False
for ident in sorted(expected):
    want = expected[ident]
    got = actual.get(ident)
    if got is None:
        print(f"DRIFT {ident}: theorem did not run / print a report line")
        drift = True
        continue
    problems = []
    if got["sha"] != want["statement_sha256"].lower():
        problems.append(f"sha256 {got['sha']} != {want['statement_sha256'].lower()}")
    if got["hyps"] != want["hyps"]:
        problems.append(f"hyps {got['hyps']} != {want['hyps']}")
    if got["mask"] != list(want["axiom_mask"]):
        problems.append(f"mask {got['mask']} != {list(want['axiom_mask'])}")
    if problems:
        print(f"DRIFT {ident}: " + "; ".join(problems))
        drift = True
    else:
        print(f"OK    {ident}: hyps={got['hyps']} mask={got['mask']} sha256={got['sha']}")

for extra in sorted(set(actual) - set(expected)):
    print(f"DRIFT {extra}: printed by the session but absent from {path}")
    drift = True

print(f"  {len(expected)} expected, {len(actual)} printed")
sys.exit(1 if drift else 0)
PY
}

# Re-derive the inlined `madd` library from the canonical scripts and check the
# theorem-for-theorem agreement the emitter relies on.  The selection algorithm
# mirrors src/tools/arith_derive/madd_library.rs; MADD_ROOTS is read from that
# source so the check follows the Rust constant rather than a second copy.
check_generation() {
  python3 - "$ROOT" <<'PY'
import hashlib
import json
import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
rust = (root / "src/tools/arith_derive/madd_library.rs").read_text(encoding="utf-8")
match = re.search(r"MADD_ROOTS:\s*&\[&str\]\s*=\s*&\[(.*?)\];", rust, re.S)
if match is None:
    sys.exit("generation: cannot read MADD_ROOTS")
roots = re.findall(r'"([A-Z][A-Z0-9_]*)"', match.group(1))
if not roots:
    sys.exit("generation: MADD_ROOTS is empty")

def blocks(text):
    lines = text.splitlines()
    out = []
    i = 0
    while i < len(lines):
        head = re.match(r"let ([A-Z][A-Z0-9_]*) = prove", lines[i])
        if head is None:
            i += 1
            continue
        j = i
        while j < len(lines) and not lines[j].rstrip().endswith(";;"):
            j += 1
        j = min(j, len(lines) - 1)
        out.append((head.group(1), "\n".join(lines[i:j + 1])))
        i = j + 1
    return out

scripts = ["tools/mul_forms_check.ml", "tools/madd_prelude_check.ml"]
canonical = {}
order = []
for rel in scripts:
    for ident, text in blocks((root / rel).read_text(encoding="utf-8")):
        if ident in canonical:
            sys.exit(f"generation: {ident} is defined twice")
        canonical[ident] = text
        order.append(ident)

def is_ident(c):
    return c.isalnum() or c == "_"

def mentions(text, ident):
    start = 0
    while True:
        at = text.find(ident, start)
        if at < 0:
            return False
        end = at + len(ident)
        if (at == 0 or not is_ident(text[at - 1])) and (
            end == len(text) or not is_ident(text[end])
        ):
            return True
        start = end

selected = set()
pending = list(roots)
while pending:
    ident = pending.pop()
    if ident in selected:
        continue
    if ident not in canonical:
        sys.exit(f"generation: required lemma {ident} is absent from the scripts")
    selected.add(ident)
    for candidate in order:
        if candidate != ident and mentions(canonical[ident], candidate):
            pending.append(candidate)

generated = "\n\n".join(canonical[i] for i in order if i in selected) + "\n"
data = json.loads((root / "research/axis-a/kernel-lemmas.json").read_text(encoding="utf-8"))
core = {lemma["id"]: lemma for lemma in data["mul_library"]["lemmas"]}
prelude = {
    lemma["id"]: lemma
    for lemma in data["mul_library"].get("prelude_library", {}).get("lemmas", [])
}
unknown = selected - set(core) - set(prelude)
if unknown:
    sys.exit(f"generation: selected lemmas have no recorded facts: {sorted(unknown)}")
for ident in sorted(set(core) & selected):
    if core[ident]["hyps"] != 0 or list(core[ident]["axiom_mask"]) != [1, 2, 3]:
        sys.exit(f"generation: core {ident} is not hyps=0 mask=1,2,3")
for ident in sorted(set(prelude) & selected):
    if prelude[ident]["hyps"] != 0 or list(prelude[ident]["axiom_mask"]) != [1, 2, 3]:
        sys.exit(f"generation: prelude {ident} is not hyps=0 mask=1,2,3")
sha = hashlib.sha256(generated.encode("utf-8")).hexdigest()
print(f"  roots={len(roots)} selected={len(selected)} "
      f"core={len(set(core) & selected)} prelude={len(set(prelude) & selected)} "
      f"bytes={len(generated)} sha256={sha}")
print("  selected: " + ", ".join(i for i in order if i in selected))
PY
}

status=0
run_script telescope_check.ml telescope || status=1
if [ "$status" -eq 0 ]; then
  compare_section "$LOG_DIR/telescope.log" "" "===TELESCOPE_OK===" || status=1
fi
run_script mul_forms_check.ml mul_forms || status=1
if [ "$status" -eq 0 ]; then
  compare_section "$LOG_DIR/mul_forms.log" "mul_library" "===MUL_FORMS_OK===" || status=1
fi

if [ "$status" -eq 0 ]; then
  echo "=== generation agreement ==="
  check_generation || status=1
fi

if [ "$status" -eq 0 ]; then
  echo "===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)"
else
  echo "===KERNEL_LIBRARY_DRIFT==="
fi
exit "$status"
