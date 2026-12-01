#!/bin/sh
# RV.53: milestone-1 CI freeze.
#
# The single entry point that rebuilds the Lean chain from source, checks axiom
# hygiene and proof hygiene, runs the Rust checker tests, and requires the real
# `Ale04.checkStr` to accept both committed fixtures. Every failure makes the
# script exit non-zero; nothing is skipped.
#
# Usage: tests/freeze_milestone1.sh
#   LEAN=/path/to/lean   override the toolchain binary
#
# No olean is committed: the chain is built into a temporary directory, and any
# stray olean in the source tree is removed on exit.

set -eu

ROOT=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

TNPS="$ROOT/verification/tnps"
CHAIN="Sha256 G1 Tnps G2 G2More Ale02 ProdEnc ProdBridge Ale04 Replay"

TMP=$(mktemp -d)
OLEANS="$TMP/oleans"
mkdir -p "$OLEANS"
cleanup() {
  rm -rf "$TMP"
  rm -f "$TNPS"/*.olean "$TNPS"/*.ilean
}
trap cleanup 0 1 2 3 15

fail=0
pass() { echo "PASS $*"; }
bad() { echo "FAIL $*"; fail=1; }

# --- Lean toolchain --------------------------------------------------------
LEAN_BIN=${LEAN:-}
if [ -z "$LEAN_BIN" ]; then
  if [ -x "$HOME/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean" ]; then
    LEAN_BIN="$HOME/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean"
  elif command -v lean >/dev/null 2>&1; then
    LEAN_BIN=lean
  fi
fi
if [ -z "$LEAN_BIN" ]; then
  echo "FAIL no Lean toolchain found (set LEAN)"
  exit 1
fi
echo "lean: $("$LEAN_BIN" --version | head -1)"

# --- 1. build the chain in topological order -------------------------------
build_log="$TMP/lean-build.log"
: > "$build_log"
for module in $CHAIN; do
  if ( cd "$TNPS" && LEAN_PATH="$OLEANS" "$LEAN_BIN" -o "$OLEANS/$module.olean" "$module.lean" ) >> "$build_log" 2>&1; then
    pass "lean-build $module"
  else
    bad "lean-build $module (see log)"
    tail -40 "$build_log"
    exit 1
  fi
done

# --- 2. axiom hygiene: nothing outside propext / Classical.choice / Quot.sound
axiom_lines="$TMP/axioms.txt"
grep -E "depends on axioms:" "$build_log" > "$axiom_lines" || true
if [ ! -s "$axiom_lines" ]; then
  bad "axiom hygiene: no '#print axioms' output found"
else
  bad_axioms=$(sed -n 's/.*depends on axioms: //p' "$axiom_lines" |
    grep -Ev '^\[((propext|Classical\.choice|Quot\.sound)(, (propext|Classical\.choice|Quot\.sound))*)?\]$' || true)
  if [ -n "$bad_axioms" ]; then
    bad "axiom hygiene: unexpected axioms"
    echo "$bad_axioms"
  else
    pass "axiom hygiene ($(wc -l < "$axiom_lines") '#print axioms' lines within {propext, Classical.choice, Quot.sound})"
  fi
fi

# --- 3. proof hygiene: no sorry / admit / native_decide / axiom declaration --
# Comments are stripped first so prose that names the banned tokens is not a
# false positive, while a real use in a proof is.
hygiene=0
for module in $CHAIN; do
  stripped="$TMP/$module.stripped"
  awk '
    BEGIN { depth = 0 }
    {
      line = $0; out = ""; i = 1
      while (i <= length(line)) {
        two = substr(line, i, 2)
        if (depth > 0) {
          if (two == "/-") { depth++; i += 2; continue }
          if (two == "-/") { depth--; i += 2; continue }
          i++; continue
        }
        if (two == "/-") { depth = 1; i += 2; continue }
        if (two == "--") { break }
        out = out substr(line, i, 1); i++
      }
      print out
    }
  ' "$TNPS/$module.lean" > "$stripped"
  if grep -nE '(^|[^A-Za-z0-9_])(sorry|admit|native_decide)([^A-Za-z0-9_]|$)|(^|[^A-Za-z0-9_])axiom[[:space:]]' "$stripped" > "$TMP/$module.hits"; then
    bad "proof hygiene $module"
    sed "s|^|$module:|" "$TMP/$module.hits"
    hygiene=1
  fi
done
if [ "$hygiene" -eq 0 ]; then
  pass "proof hygiene (no sorry/admit/native_decide/axiom in proofs)"
fi

# --- 4. Rust checker tests --------------------------------------------------
if cargo test --offline --test checker_layers --test refcheck --test native; then
  pass "cargo tests (checker_layers, refcheck, native)"
else
  bad "cargo tests (checker_layers, refcheck, native)"
fi

# --- 5. the Lean `#eval` driver: the layers Lean can express ----------------
driver="$TMP/layers.lean"
cat > "$driver" <<LEAN
import Ale04

-- Layer 4 (conformance): the annotation-mismatch sequence fails conformForB.
example : G2.conformForB 0 Ale04.annMismatchRecords = false :=
  Ale04.annMismatch_conformForB_false 0

-- Layer 5 (statement binding): a theorem id naming no step yields none.
def missingTheoremCert : G2More.RCert := ⟨2, [Ale04.execStep], []⟩
example : G2More.WellFormedCert missingTheoremCert = false := by decide
example : Ale04.checkStr (G2More.renderCert missingTheoremCert) = none := by
  have hp := G2More.parseCert_render_not_wellFormed missingTheoremCert (by decide)
  unfold Ale04.checkStr
  rw [hp]
  rfl

-- Layer 6 (parser integrity): a truncated certificate is refused.
def truncatedCert : G2.Str :=
  ['t','e','k','m','e','r','i','o','n','-','n','a','t','i','v','e','-','c','e','r','t',' ','v','1','\n','t','h','e','o','r','e','m',' ','1','\n']
example : Ale04.checkStr truncatedCert = none := by decide

-- Acceptance through the real checker on both committed fixtures.
def reportFixture (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  let s : G2.Str := content.toList
  match Ale04.checkStr s with
  | some P => IO.println s!"FIXTURE {path}: checkStr = SOME {repr P}"
  | none => IO.println s!"FIXTURE {path}: checkStr = none"

#eval reportFixture "$ROOT/tests/fixtures/native/add_comm_8.cert"
#eval reportFixture "$ROOT/tests/fixtures/native/sub_add_64.cert"
LEAN

if ( cd "$TNPS" && LEAN_PATH="$OLEANS" "$LEAN_BIN" "$driver" ) > "$TMP/layers.log" 2>&1; then
  pass "lean-layer-driver (conformance, statement binding, parser integrity)"
else
  bad "lean-layer-driver"
  tail -40 "$TMP/layers.log"
fi

# --- 6. checkStr accepts both fixtures --------------------------------------
for name in add_comm_8 sub_add_64; do
  if grep -q "FIXTURE .*$name\.cert: checkStr = SOME" "$TMP/layers.log"; then
    pass "checkStr fixture $name"
  else
    bad "checkStr fixture $name"
  fi
done
# The Ale04 load itself also prints the fixture report; require it there too.
for name in add_comm_8 sub_add_64; do
  if grep -q "$name\.cert: checkStr = SOME" "$build_log"; then
    pass "checkStr fixture $name (in Ale04 #eval)"
  else
    bad "checkStr fixture $name (in Ale04 #eval)"
  fi
done

if [ "$fail" -ne 0 ]; then
  echo "RESULT FAIL"
  exit 1
fi
echo "RESULT PASS"
exit 0
