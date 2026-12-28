# 0048 — General SHLD/join-subword splits, high-ones masks and native refreeze (T11.139.20)

- **Status:** Accepted (orchestrator finalised) for the T11.139.20 implementation
- **Date:** 2026-12-28
- **Author:** T11.139.20 implementation agent; orchestrator finalisation
- **Related:**
  - `TODO.md` T11.139.20 (P1 general SHLD and SBB-mask semantic relationships)
  - `tools/bridge_cmul.ml` (`CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN`,
    `CMQ_VAL_SUBWORD_JOIN_SPLIT`, `CMQ_WORD_HIGH_MASK`,
    `CMQ_VAL_WORD_HIGH_MASK`, `CMQ_VAL_WORD_OR_HIGH_MASK[_SYM]`,
    `CMQ_VAL_WORD_OR_HIGH_MASK_NOT[_SYM]`, shape-only recognition in
    `cmr_q_linearise_word_ops`)
  - `src/tools/arith_derive/{state_transition,lift,flags,mod,sequential}.rs`
    and `src/tools/derive.rs` (`DoubleShiftDirection`/`DoubleShiftEffect`,
    `decode_double_shift_step`, `TransitionRelation::DoubleShift`,
    `SymbolicTerm::DoubleShift`)
  - `tests/bridge_cmul_quot_selftest.sh`,
    `tests/bridge_cmul_quot_selftest_driver.ml` (96 kernel checks, 0 failures)
  - `tests/state_transition.rs`, `tests/t11_139_shld_sbb_fixtures.rs`,
    `research/dev-corpus/private-x86-t11_139_shld/`
  - `research/receipts/t11_139_shld_sbb_mask.md` and
    `research/receipts/t11_139_shld_sbb_mask_measurements/`
  - Decision 0044 (freeze v2), 0045 (quotient-error certificates and
    refreeze), 0047 (SBB/NOT mask composition and refreeze)

## Defect

The `x86.bignum_cmul_p521_alt` decoded CMUL system contained opaque
`word_subword (word_join h l) (k,n)` atoms with `k` other than `n/2`, opaque
`word_or x (word(2^n - 2^k))` high-ones mask atoms (both operand orders and the
`word_not(word(2^k - 1))` complement spelling), and the decoded
state-transition calculus had no typed relation for `shld`/`shrd` immediate
double-shift instructions. The half-width split lemma
`CMQ_VAL_SUBWORD_JOIN_SPLIT` only covered `n = 2*k` at equal-width join
operands, and the bridge could not connect a high-ones `word_or` mask to the
data operand split. Nine residual quotient atoms (39 rows) remained.

## Decision

1. **General exact kernel lemmas at abstract width `N`.** `tools/bridge_cmul.ml`
   gains zero-hypothesis lemmas inside the existing `CMR_QUOT_STANDALONE` block:
   - `CMQ_VAL_SUBWORD_JOIN_SPLIT_GEN`: exact value of
     `word_subword (word_join h l : (N tybit0) word) (k,n) : N word` for any
     `0 <= k <= n`, with `CMQ_VAL_SUBWORD_JOIN_SPLIT` retained as the
     `n = 2*k` corollary;
   - `CMQ_WORD_HIGH_MASK`, `CMQ_VAL_WORD_HIGH_MASK`:
     `word(2^n - 2^k) = word_not(word(2^k - 1))` and its exact value;
   - `CMQ_VAL_WORD_OR_HIGH_MASK` (+`_SYM`) and
     `CMQ_VAL_WORD_OR_HIGH_MASK_NOT` (+`_NOT_SYM`): exact `word_or` value in
     both operand orders and in the `word_not` complement spelling.
   No task, register, modulus or atom literal is inspected; no axiom, oracle,
   `CHEAT_TAC` or resource-cap change is introduced.

2. **Production bridge recognition (shape-only).** `cmr_q_linearise_word_ops`
   recognises arbitrary join-subword split shifts (`0 <= k <= n`), high-ones
   `word_or` masks and their `word_not`-complement spelling in both the atom
   pass and the `word_eq_thms` pass, adds the exact integer row linking the
   masked word to `word_subword x (0,k)`, registers splits on the joined and
   data operands, and deduplicates rows by conclusion and splits by
   `(word, k)`. This is the existing close path, not a parallel solver. No
   change to `tools/bridge_fwd_mont.ml`.

3. **Certified `shld`/`shrd` lifting in Rust.**
   `src/tools/arith_derive/state_transition.rs` gains
   `DoubleShiftDirection`, `DoubleShiftEffect`, `decode_double_shift_step`,
   `TransitionRelation::DoubleShift`, `DecodedOperation::DoubleShift` and
   `SymbolicTerm::DoubleShift`, wired through `derive.rs`, `flags.rs`, `lift.rs`
   (`StateEffectKind::DoubleShift`), `sequential.rs` and `mod.rs`. Only Intel
   `shld/shrd dst, src, imm` on matching 16/32/64-bit general registers with an
   immediate count in `1..width` is accepted; register counts, memory operands,
   mismatched widths, out-of-range/zero counts and malformed operands fail
   closed. The T11.139.39 `sbb r,r; not r` relation keeps its fail-closed
   live-carry refusal.

4. **Fixtures, controls and kernel validation.** Private fixtures
   `research/dev-corpus/private-x86-t11_139_shld/shld_sbb_mask.{S,o,dis}` (positive)
   and `shld_reg_count.{S,o,dis}` (incorrect control), tests
   `tests/t11_139_shld_sbb_fixtures.rs` (2/2) and `tests/state_transition.rs`
   (6/6). The kernel quotient selftest grows 59 → 96 checks, 0 failures
   (37 added at widths 16/32/64 including negative controls for wrong-shift
   exponents, out-of-width masks, non-join subwords and non-mask `word_or`);
   the certificate selftest remains 68/0.

5. **Sequential CMUL re-emit under bounded caps.** `x86.bignum_cmul_p521_alt`
   residual reduces **9 atoms / 39 rows → 4 atoms / 43 rows** (remaining
   `carry_s60`, `word_ushr sum_s45 9`, `word_ushr sum_s77 9`, `carry_s77`;
   not closed). `x86.bignum_cmul_p384_alt` control is unchanged 4 atoms /
   42 rows with a byte-identical refusal line. `x86.bignum_cmul_p256` and
   `x86.bignum_cmul_p256_alt` remain `===CLOSED===` under a 4 GiB cap.
   No coverage, admission, target or protected-boundary change is claimed.

6. **Native refreeze and ripple.** Freeze v2 binds `tools/bridge_cmul.ml`, so
   the bridge source change necessarily invalidates the freeze. The native
   `target/debug/freeze_sealed_engine --out research/sealed/frozen.json` was
   run and verified:
   - frozen digest `09eed65668b2eb2ee5a6d8098e97ce3adf5faadcb025878234f94813632f9899`
     → `ae112db0e676617043669b02436441a72103b565c86f48774b812eb8e744b4a6`;
   - construction-source closure `3a9874b1…` → `13b4102152a1857f41dfb47654358892d0eb57e1178bfee41411847c55b6c575`
     (19 sources; only `tools/bridge_cmul.ml` moved);
   - `tools/bridge_cmul.ml` `355788bd…` (158,466 bytes) → `57655a1d…`
     (169,521 bytes);
   - release `emit` `d703b3b4…` and `emit_x86` `2a6a5706…` unchanged.
   The digest and generated-output ripple was propagated natively: seven
   construction records and `hand-choices.csv`, the two `t11_131_7h` frozen
   digest fixtures, the rehearsal JSON `frozen_sha256` fields (audit rc=0), the
   `evidence_dimensions` CSV and `xcii708` report fixtures through
   `fixture_refresh` with written reasons, and the port-acceptance/parity
   matrices after the checked selftest line count moved. The sealed
   T11.139.40 outcome evidence remains historically pinned to freeze
   `4d3458d8…` and is untouched.

## Honest limits

- `x86.bignum_cmul_p521_alt` is **not closed** (4 carry/ushr atoms remain) and
  `x86.bignum_cmul_p384_alt` is unchanged. The next lead is T11.139.38
  (general quotient-error envelope recovery across widths).
- The double-shift relation covers immediate counts only.
- The pre-existing `template_provenance --check` emitter-source census drift
  and the pre-existing top-level HOL exception phrase in the quotient selftest
  driver are unchanged; neither is a new failure and neither was hand-edited.
