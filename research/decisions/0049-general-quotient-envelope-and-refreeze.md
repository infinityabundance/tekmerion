# 0049 — General quotient-error envelope recovery and refreeze (T11.139.38)

- **Status:** Accepted (orchestrator finalised) for the T11.139.38 implementation
- **Date:** 2026-12-28
- **Author:** T11.139.38 Stage-A/Stage-B agents; orchestrator finalisation
- **Related:**
  - `TODO.md` T11.139.38 (P1, post-evaluation P384/P521 CMUL obstruction and
    general quotient-error envelope recovery)
  - `research/receipts/t11_139_p384_p521_quotient_envelope.md` (Stage A
    diagnosis, dumped residual systems, mod-`p` span results, design)
  - `research/receipts/t11_139_quotient_envelope_implementation.md` (Stage B
    implementation, captures, transfer attempts, refreeze)
  - `tools/bridge_cmul.ml` (kernel lemmas `CMQ_COND_WRAP_BOUND/_EQ/_GE`,
    `CMQ_VAL_WORD_AND_LE`, `CMQ_VAL_WORD_ADD_AND_OR`,
    `CMQ_HIGH_WORD_LT_BASE/_DIVIDEND`, `CMQ_QUOTIENT_RESIDUAL_DECOMP`,
    `CMQ_REM_ADD/SUB/EITHER_ENVELOPE`; `cmr_q_word_and_linearise`,
    `cmr_q_high_word_bound_facts`, `cmr_q_wrap_pass`, general envelope
    classification and structural quotient candidates in the existing CMUL
    close path)
  - `tests/bridge_cmul_quot_selftest.sh`,
    `tests/bridge_cmul_quot_selftest_driver.ml` (170 kernel checks, 0
    failures)
  - `tests/t11_139_quotient_envelope_fixtures.rs`
  - Decision 0045 (quotient-error certificates and refreeze), 0047 (SBB/NOT
    mask composition and refreeze), 0048 (SHLD/high-ones masks and refreeze)

## Defect

The `x86.bignum_cmul_p384_alt` and `x86.bignum_cmul_p521_alt` rows terminated
in bounded refusals with 4 residual quotient atoms each (42 and 43 rows)
instead of closing. Stage A showed that the identical `count=4` masked
different obstructions:

- `p384_alt`: residual constant `c = -2^64` with bad coefficients
  `-2^384`, `2^64`, `p384 + 2^64`, `2^64 * (2^384 - p384)`; the quotient
  relation and envelope are valid, but elimination/certificate composition
  failed to connect the product/guard bounds and correction-mask complement
  (`c51 + c45 = 1`) to the bad carry atoms.
- `p521_alt`: residual constant `c = -(2^55 - 1) * 2^521` with no quotient
  candidate at the refusal point; the folded
  `word_subword(word_join ...)` quotient `H`/`H + 1` and conditional-wrap
  row had no linear defining relation, and a missing generic
  `word_and` value relation blocked the `w = p` correction boundary.

Neither was a missing modulus fact; the shared machinery lacked a general
certified envelope layer and generic word-and linearisation.

## Decision

1. **Abstract zero-hypothesis kernel lemmas.** `tools/bridge_cmul.ml` gains,
   inside the existing `CMR_QUOT_STANDALONE` block, general lemmas with no
   task, register, modulus or atom literals:
   - conditional word-wrap bounds/equalities
     (`CMQ_COND_WRAP_BOUND`, `CMQ_COND_WRAP_EQ`, `CMQ_COND_WRAP_GE`);
   - word-and/word-or value relations
     (`CMQ_VAL_WORD_AND_LE`, `CMQ_VAL_WORD_ADD_AND_OR`);
   - high-word bounds from a product decomposition
     (`CMQ_HIGH_WORD_LT_BASE`, `CMQ_HIGH_WORD_LT_DIVIDEND`);
   - the quotient-residual decomposition
     (`CMQ_QUOTIENT_RESIDUAL_DECOMP`, `B = p + d` case);
   - the four correction-envelope classes
     (`CMQ_REM_ADD_ENVELOPE`, `CMQ_REM_SUB_ENVELOPE`,
     `CMQ_REM_EITHER_ENVELOPE`), covering `0 <= r < p`, `-p <= r < p`,
     `0 <= r < 2p` and `-p <= r < 2p` with the corresponding exact
     quotient/remainder identity.
   Existing `CMQ_*` lemmas are reused where possible. No axiom, oracle,
   `CHEAT_TAC`, or resource/split/guard-limit increase is introduced.

2. **Generic close-path integration.** In the existing CMUL quotient path
   (`cmr_close_branch_tac` / `cmr_q_try_quotient_error`):
   - `cmr_q_word_and_linearise` adds the exact integer identity
     `val x + val y = val(word_and x y) + val(word_or x y)` for every
     non-constant word-and atom, plus leaf monotonicity bounds, before table
     construction; constant masks keep existing rules;
   - staged exact certificate saturation and bounded binary endpoints add
     only kernel-proved facts (product/word bounds, conditional wrap,
     residual-derived binary relations);
   - `cmr_q_wrap_pass` and `cmr_q_high_word_bound_facts` derive the
     conditional-wrap and high-word bounds generically;
   - structural quotient candidates cover top/folded atoms with offsets,
     quotient-accumulator rows, and sliced join atoms with shift matched to
     the width;
   - the derived envelope is classified into the four certified classes and
     the corresponding correction construction is selected, failing closed
     with the derived interval and missing fact when no class is verified.
   `tools/bridge_fwd_mont.ml` is untouched; no parallel solver or duplicate
   arithmetic implementation is added.

3. **Kernel tests and fixtures.** The quotient selftest grows 96 → 170
   checks (all 96 preserved; 74 added: abstract and 16/64-bit instantiations
   of the new lemmas plus negative controls for wrap/and/envelope cases and
   candidate shape recognisers). The certificate selftest stays 68/0 and the
   forward-Montgomery selftest 445/0. New Rust fixture test
   `tests/t11_139_quotient_envelope_fixtures.rs` (4/4) covers envelope-class
   selection and recogniser refusals.

4. **Primary captures on the updated bridge (sequential, bounded caps).**
   All four rows reach `===CLOSED===` under `tools/cap.sh` with unchanged
   acceptance queries and no split/guard/cap increase:
   - `x86.bignum_cmul_p256`: inner 68.946 s, peak 406,916 KiB; outer
     87.314 s, 649,092 KiB;
   - `x86.bignum_cmul_p256_alt`: inner 77.139 s, peak 413,960 KiB; outer
     95.397 s, 649,576 KiB;
   - `x86.bignum_cmul_p384_alt`: inner 65.971 s, peak 417,024 KiB; outer
     83.726 s, 648,388 KiB;
   - `x86.bignum_cmul_p521_alt`: inner 704.907 s, peak 532,584 KiB; outer
     722.674 s, 647,168 KiB (within the 900 s timeout, 4 GiB cap).
   No coverage, admission or ledger change is claimed in this decision; the
   four rows remain development evidence until a separate sanctioned admission
   transaction.

5. **Transfer attempts.** Existing development CMUL objects were attempted
   sequentially for transfer: `bignum_cmul_p384.o` and `bignum_cmul_p521.o`
   are sealed reserve tasks (refused in develop mode), `p256k1*`, `sm2*` and
   `p25519_alt` carry held-out markers (refused before emission), and the
   generic `bignum_cmul` has an unrecognised postcondition equality shape.
   Exact refusal lines are in the measurements
   `transfer_attempts/`. No protected query or sealed target was accessed.

6. **Native refreeze and ripple.** Freeze v2 binds `tools/bridge_cmul.ml`, so
   the source change invalidates the freeze. Native
   `target/debug/freeze_sealed_engine --out research/sealed/frozen.json`
   produced and verified:
   - frozen digest `ae112db0…` → `28e4800c9d38e8e45afe683fd77ea46d7cf8ca8228314e1c33d59726d72b60c6`;
   - construction-source closure `13b41021…` → `535c680d791391b09856361210214c5e6309da00bd510e793093dfa6b5b51bc6`;
   - `tools/bridge_cmul.ml` `57655a1d…` (169,521 B) → `306d637d…`
     (202,367 B);
   - release `emit` `d703b3b4…` and `emit_x86` `2a6a5706…` unchanged.
   The digest/generated ripple was propagated natively (7 construction records
   + `hand-choices.csv`, the two `t11_131_7h` digest fixtures, the
   `t11_118_18` rehearsal `frozen_sha256` fields — with the native audit
   reporting `eligible=1`, `protected_targets_probed=false`,
   `reserve_spend_applied=false` — the `generation_ed.csv` fixtures through
   `evidence_dimensions`/`fixture_refresh`, and the port acceptance/parity
   matrices), with `fixture_refresh --check` reporting `OK entries=12`.

## Honest limits

- The four closed rows are development rows; no sanctioned admission was
  performed here, and no coverage number moved.
- Cross-prime transfer beyond P-256/P-384/P-521 was blocked by the existing
  governance boundaries (reserve/held-out markers); the generic `bignum_cmul`
  shape is still unsupported. The mechanism is stated for any modulus
  `p = 2^n - delta` recovered from the goal, but no claim is made about
  untried routines.
- `x86.bignum_cmul_p521_alt` is computationally heavier (704.9 s inner) than
  the other rows; no timeout or cap was raised to accommodate it.
- The pre-existing `template_provenance --check` emitter-source census drift
  is unchanged and was not hand-edited. One accidental `python3 --version`
  probe by the Stage-B agent is recorded in the receipt and was not used for
  any work.
