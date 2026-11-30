#!/bin/sh
# XI.G.5 (measurable part): independent acceptance of the committed native
# certificates.
#
# For each fixture the same extracted bytes are judged twice:
#   1. Tekmerion's native checker (`examples/native_fixtures ... check`);
#   2. CaDiCaL (`-q` must report UNSAT, rc 20) plus lrat-trim (must print
#      `s VERIFIED`) on the extracted CNF+LRAT pair.
#
# A negative control perturbs one antecedent of the empty-clause derivation to a
# syntactically valid but wrong clause id, re-hexes the certificate blob, and
# requires both routes to refuse the perturbed bytes.
#
# This is differential evidence, not a soundness proof. lrat-trim is independent
# software but not verified. The CNF is still the certificate's own claim, not
# re-derived from the HOL statement.
#
# Usage: tests/native_crosscheck.sh
#   CADICAL   (default `cadical`)            solver binary
#   LRAT_TRIM (default repo lrat-trim, then PATH)  LRAT verifier

set -eu

ROOT=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

FIXTURES="add_comm_8 sub_add_64"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' 0 1 2 3 15

# --- tool discovery: a real `command -v` check, then a clean SKIP -----------
CADICAL=${CADICAL:-cadical}
if ! command -v "$CADICAL" >/dev/null 2>&1; then
  echo "SKIP cadical is not available ($CADICAL)"
  exit 0
fi

if [ -n "${LRAT_TRIM:-}" ]; then
  if [ ! -x "$LRAT_TRIM" ] && ! command -v "$LRAT_TRIM" >/dev/null 2>&1; then
    echo "SKIP lrat-trim is not available ($LRAT_TRIM)"
    exit 0
  fi
elif [ -x "$ROOT/.bench/kf01b/lrat-trim-src/lrat-trim" ]; then
  LRAT_TRIM="$ROOT/.bench/kf01b/lrat-trim-src/lrat-trim"
elif command -v lrat-trim >/dev/null 2>&1; then
  LRAT_TRIM=lrat-trim
else
  echo "SKIP lrat-trim is not available (repo path missing and not on PATH)"
  exit 0
fi

# --- build the example once -------------------------------------------------
echo "building examples/native_fixtures"
cargo build --offline --quiet --example native_fixtures
example() {
  cargo run --offline --quiet --example native_fixtures -- "$@"
}

fail=0
pass() { echo "PASS $1"; }
failed() { echo "FAIL $1"; fail=1; }

for name in $FIXTURES; do
  cert="tests/fixtures/native/$name.cert"

  # 1. Extract the CNF and LRAT the certificate names, byte for byte.
  if example extract "$cert" "$tmp/$name.cnf" "$tmp/$name.lrat" >"$tmp/$name.extract.log" 2>&1; then
    pass "extract $name"
  else
    failed "extract $name"
  fi

  # 2a. lrat-trim must verify the extracted pair. It exits 20 on success, so the
  # decisive signal is the exact status line, not the exit code.
  if "$LRAT_TRIM" "$tmp/$name.cnf" "$tmp/$name.lrat" >"$tmp/$name.trim.log" 2>&1; then
    :
  fi
  if grep -q '^s VERIFIED$' "$tmp/$name.trim.log"; then
    pass "lrat-trim $name"
  else
    failed "lrat-trim $name"
  fi

  # 2b. CaDiCaL must report UNSAT (rc 20).
  cad_rc=0
  if "$CADICAL" -q "$tmp/$name.cnf" >"$tmp/$name.cad.log" 2>&1; then
    cad_rc=0
  else
    cad_rc=$?
  fi
  if [ "$cad_rc" -eq 20 ]; then
    pass "cadical-unsat $name"
  else
    failed "cadical-unsat $name (rc=$cad_rc)"
  fi

  # 2c. The native checker must accept the certificate.
  if example check "$cert" >"$tmp/$name.check.log" 2>"$tmp/$name.check.err"; then
    pass "native-check $name"
  else
    failed "native-check $name"
  fi

  # 3. Negative control: perturb the LRAT blob, re-hex it into a certificate,
  # and require both routes to refuse exactly those perturbed bytes.
  if example perturb "$cert" "$tmp/$name.perturbed.cert" >"$tmp/$name.perturb.log" 2>&1; then
    pass "perturb $name"
  else
    failed "perturb $name"
  fi
  if example extract "$tmp/$name.perturbed.cert" \
    "$tmp/$name.perturbed.cnf" "$tmp/$name.perturbed.lrat" \
    >"$tmp/$name.perturbed.extract.log" 2>&1; then
    pass "extract-perturbed $name"
  else
    failed "extract-perturbed $name"
  fi

  if cmp -s "$tmp/$name.cnf" "$tmp/$name.perturbed.cnf"; then
    pass "perturbed-cnf-unchanged $name"
  else
    failed "perturbed-cnf-unchanged $name"
  fi

  if "$LRAT_TRIM" "$tmp/$name.perturbed.cnf" "$tmp/$name.perturbed.lrat" \
    >"$tmp/$name.perturbed.trim.log" 2>&1; then
    :
  fi
  if grep -q '^s VERIFIED$' "$tmp/$name.perturbed.trim.log"; then
    failed "lrat-trim-refuses-perturbed $name"
  else
    pass "lrat-trim-refuses-perturbed $name"
  fi

  if example check "$tmp/$name.perturbed.cert" \
    >"$tmp/$name.perturbed.check.log" 2>"$tmp/$name.perturbed.check.err"; then
    failed "native-refuses-perturbed $name"
  else
    pass "native-refuses-perturbed $name"
  fi
done

if [ "$fail" -ne 0 ]; then
  echo "RESULT FAIL"
  exit 1
fi
echo "RESULT PASS"
exit 0
