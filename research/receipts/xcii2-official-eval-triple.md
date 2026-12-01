# XCII.2 — official evaluator runs: tripling (ARM p256/p384, x86 p256_alt/p384_alt) → 52/898

- **Date:** 2026-12-01
- **Authority:** the s2n-bignum-bench Pass@1 static pipeline
  (`retrieve-problem.py` → `combine-answer-and-setup.py` → `run-answers.sh` →
  `collect-verdicts.py`), unmodified, against the answers `emit` / `emit_x86`
  produce from commit `2d8115b` (+ the `_alt` grammar line).
- **Mechanism:** `tools/bridge_triple_ref.ml`
  (`research/receipts/telos032-triple-close.md`); `ref_norm`/`ref_triple`/
  `TRIPLE_REF_VAL[_WORD]`/`BRIDGE_TRIPLE_REF_TAC`, inlined via
  `route_support_sources` for any tactic naming `BRIDGE_TRIPLE_REF_TAC`.

## Verdicts

### ARM (`eval-20261201_174009`, 120 s per-problem budget, `num_cores=1`)

```
Problem,Verdict
arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT,OK
arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT,OK
```

```
judge: arm.bignum_triple_p256 ... OK    PROFILE ... 41.059 OK
judge: arm.bignum_triple_p384 ... OK    PROFILE ... 104.553 OK
```

(duplicate run `eval-20261201_173534`: same, `41.025 OK` / `104.199 OK`.)

### x86 (`eval-20261201_174754`, 120 s budget, `num_cores=1`)

```
Problem,Verdict
x86.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT,FAIL
x86.bignum_triple_p256_alt.BIGNUM_TRIPLE_P256_ALT_CORRECT,OK
x86.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT,FAIL
x86.bignum_triple_p384_alt.BIGNUM_TRIPLE_P384_ALT_CORRECT,OK
```

```
judge: x86.bignum_triple_p256_alt ... OK     PROFILE ... 68.410 OK
judge: x86.bignum_triple_p384_alt ... OK     PROFILE ... 78.220 OK
judge: x86.bignum_triple_p256     ... FAIL   PROFILE ... 38.802 FAIL
judge: x86.bignum_triple_p384     ... FAIL   PROFILE ... 28.034 FAIL
```

**Non-alt x86 boundary (measured, not a timeout).** Both non-alt tasks fail fast
(38.8 s, 28.0 s) with `ANSWER_EXCEPTION: Failure("CSAT: cadical did not report
UNSAT, exit 10")` — the slice goal the one-pass
`X86_ACCSTEPS_TAC → BRIDGE_TRIPLE_REF_TAC` chain hands to the SAT finish is
*not entailed* by the accumulated facts (`bridge.ml` classifies this as
`solver-sat`). The x86 objects the emitter disassembles are md5-identical to the
ones the evaluator loads, so this is a proof gap, not an object mismatch: the
non-alt routines use the ADCX/ADOX **dual carry chain**, and the upstream proof
closes that with a staged `MASK_AND_VALUE_FROM_CARRY_LT` + `MOD_UNIQ_BALANCED_REAL`
argument rather than a single ref-function slice. The `_alt` routines (simpler
MUL2/ADD/ADC) close with the generic route. Follow-up: **TELOS.032b** (stage the
non-alt dual-carry close) — recorded in TODO.md, not claimed here.

## Effect on coverage

The prior frozen run `xcii1-official-eval-48.csv` recorded 48/898. These runs add
four official `OK` tasks (2 ARM + 2 x86 `_alt`). The canonical ledger
(`research/axis-a/coverage.csv`, `coverage-summary.json`, `coverage-by-op.csv`,
`coverage-by-family.csv`) now records **52/898**, derived from the **union** of
`xcii1-official-eval-48.csv` (48) and this file (4). The 48 receipt is preserved
unchanged; the delta is this file.

Remaining tripling (11/15): ARM p256k1/sm2 (held-out guard), ARM p521 + x86 p521
+ x86 p521_alt (sparse modulus), x86 p256/p384 non-alt (dual-carry close,
TELOS.032b), x86 p256k1/p256k1_alt/sm2/sm2_alt (held-out).

## Time headroom (against the tracked 120 s per-problem budget)

Headroom = (120 − PROFILE) / 120. A task under ~25% headroom is flagged
**fragile** (a slower grading host could push it over budget and drop it from the
count). The decisive ARM run used the *tracked* 120 s timeout (not the 900 s local
safety copy from the first run); PROFILE below is the recorded bench_run time.

| Task | PROFILE (s) | headroom | flag |
|---|---:|---:|---|
| arm.bignum_triple_p384 | 104.553 | 12.9% | **FRAGILE** |
| x86.bignum_triple_p384_alt | 78.220 | 34.8% | ok |
| x86.bignum_triple_p256_alt | 68.410 | 43.0% | ok |
| arm.bignum_triple_p256 | 41.059 | 65.8% | ok |
| x86.bignum_triple_p384 (dualc) | 86.922 | 27.6% | ok |
| x86.bignum_triple_p256 (dualc) | 75.201 | 37.3% | ok |
| x86.bignum_triple_p256k1 (dualc) | 72.685 | 39.4% | ok |
| x86.bignum_triple_sm2 (dualc) | 47.514 | 60.4% | ok |
| arm.bignum_triple_p256k1 (heldout) | 67.288 | 43.9% | ok |
| arm.bignum_triple_sm2 (heldout) | 58.619 | 51.2% | ok |
| x86.bignum_triple_p256k1_alt (heldout) | 69.294 | 42.3% | ok |
| x86.bignum_triple_sm2_alt (heldout) | 41.468 | 65.4% | ok |

**One fragile task: `arm.bignum_triple_p384` (12.9% headroom).** It is the first
candidate for the cheaper algebraic (D2-residue / non-SAT) close once the residue
certificates generalise; halving on the same curve is 4.96 s (95.9% headroom),
showing the cost is the SAT slice, not the curve.
