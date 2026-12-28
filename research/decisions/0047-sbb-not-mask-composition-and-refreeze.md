# 0047 — Generic SBB/NOT mask composition and native refreeze (T11.139.39)

- **Status:** Accepted for the T11.139.39 implementation (working tree; orchestrator
  review required before commit)
- **Date:** 2026-12-28
- **Author:** T11.139.39 implementation agent
- **Related:**
  - `TODO.md` T11.139.39 (P1 exact SBB/NOT mask composition)
  - `tools/bridge_cmul.ml` (`CMQ_VAL_WORD_NEG_BITVAL`,
    `CMQ_VAL_WORD_NOT_NEG_BITVAL`, exact split/ushr lemmas, generic unary
    recognition in `cmr_q_linearise_word_ops`)
  - `tests/bridge_cmul_quot_selftest.sh`,
    `tests/bridge_cmul_quot_selftest_driver.ml` (59 kernel checks, 0 failures)
  - `src/tools/arith_derive/state_transition.rs` and `tests/state_transition.rs`
    (`ComplementMask` / `MaskComplement` compositional relation)
  - `research/receipts/t11_139_sbb_not_mask.md` and
    `research/receipts/t11_139_sbb_not_mask_measurements/`
  - Decision 0044 (freeze v2), 0045 (quotient-error certificates and refreeze),
    0046 (target-identity-only refreeze after admission to 286)

## Defect

The `x86.bignum_cmul_p384_alt` decoded CMUL system has an `sbb r,r; not r`
conditional-correction mask. Its residual quotient atoms contained
`&(val(word_not(word_neg(word(bitval b)))))` and
`&(val(word_neg(word_neg(word(bitval b)))))` as opaque atoms because the CMUL
bridge linearised `word_and`, `word_subword (word_join ...)` and shifts but not
the unary `word_neg`/`word_not` compositions of a bitval word. Nine residual
quotient atoms (36 rows) remained. The decoded state-transition calculus also
had no typed relation for `sbb r,r; not r`.

## Decision

1. **Generic exact kernel lemmas at abstract width `N`.** `tools/bridge_cmul.ml`
   gains zero-hypothesis lemmas, all in the existing `CMR_QUOT_STANDALONE`
   block:
   - `CMQ_VAL_WORD_NEG_BITVAL`:
     `&(val(word_neg(word(bitval b)))) = &(2^n - 1) * &(bitval b)`;
   - `CMQ_VAL_WORD_NOT_NEG_BITVAL`:
     `&(val(word_not(word_neg(word(bitval b))))) = &(2^n - 1) * (&1 - &(bitval b))`;
   - `CMQ_VAL_WORD_NOT_BITVAL`, `CMQ_VAL_WORD_NEG_NEG_BITVAL` and the
     complement-mask-as-`word_sub word_UINT_MAX` identities;
   - exact low-subword and high-ushr values of the materialised mask and its
     complement for a split point `k <= dimindex(:N)`.
   No task, register, modulus or atom literal is inspected; no axiom, oracle or
   `CHEAT_TAC` is introduced.

2. **Production bridge recognition.** `cmr_q_linearise_word_ops` recognises
   shape-only unary `word_neg`/`word_not` bitval compositions (and double
   negation), adds their exact integer rows, and registers the split rows so
   `word_subword`/`word_ushr` atoms connect to the base row. This is wired
   into the existing CMUL close path, not a parallel solver.

3. **Compositional lifting.** `src/tools/arith_derive/state_transition.rs`
   gains `DecodedOperation::ComplementMask`,
   `TransitionRelation::ComplementMask` and `SymbolicTerm::MaskComplement` for
   an immediate `sbb r,r; not r`, with fail-closed refusals for unknown values,
   malformed operands, a mismatched register, and a live carry after the pair.
   The private `sbb; not` fixture and positive/negative tests exercise the
   order and show no guessing.

4. **Kernel validation and transfer.** The kernel selftest grows from 25 to 59
   checks with 0 failures and preserves all earlier checks; the certificate
   selftest remains 68 checks with 0 failures. On the updated bridge:
   - `x86.bignum_cmul_p384_alt` residual drops from **9 atoms / 36 rows** to
     **4 atoms / 42 rows** (the remaining atoms are the carry bitvals
     `carry_s63`, `carry_s51`, `carry_s45`, `carry_s30`; not closed);
   - `x86.bignum_cmul_p521_alt` is unchanged at 9 atoms / 39 rows (control);
   - `x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt` both remain
     `===CLOSED===`.
   No coverage, admission, target or protected-boundary change is claimed.

5. **Native refreeze.** Because freeze v2 binds `tools/bridge_cmul.ml`, the
   production source change necessarily invalidates the freeze. The native
   `target/debug/freeze_sealed_engine --out research/sealed/frozen.json` was
   run and verified:
   - frozen digest `1a38675426b564b6402170c0076e5907f5530026c50d450011a96ae87e3615f6`
     → `09eed65668b2eb2ee5a6d8098e97ce3adf5faadcb025878234f94813632f9899`;
   - closure `ff05e56c97cde5b89028b963a3fcb1373edcd14c64decfb8679a0e4f9d8c6bc8`
     → `3a9874b1af8ca69a130f62e1adff2a53b40ad107d54549bcc63c88f3333dbbc2`;
   - `tools/bridge_cmul.ml` `28d63a88…` (147,322 bytes) →
     `355788bd…` (158,466 bytes);
   - release `emit` `d703b3b4…` and `emit_x86` `2a6a5706…` unchanged.
   The digest-only ripple was propagated natively: seven construction-record
   evidence pins, `hand-choices.csv`, the two `t11_131_7h` frozen-digest
   fixtures, the rehearsal JSON `frozen_sha256` fields, and the
   evidence-dimensions/xcii708 fixtures through `fixture_refresh` with written
   reasons. The sealed T11.139.40 outcome evidence remains historically pinned
   to freeze `4d3458d8…` and is untouched.
