# 0045 — Generic quotient-error certificates in the CMUL bridge and native refreeze (T11.139.28)

- **Status:** Accepted for the T11.139.28 implementation (working tree; orchestrator
  review required before commit)
- **Date:** 2026-12-27
- **Author:** T11.139.28 implementation agent
- **Related:**
  - `TODO.md` T11.139.28 (P1 CMUL quotient-error invariant and general
    quotient certificates)
  - `tools/bridge_cmul.ml` (`CMR_QUOT_STANDALONE`, generic quotient-error
    closure helpers)
  - `tests/bridge_cmul_quot_selftest.sh`,
    `tests/bridge_cmul_quot_selftest_driver.ml` (25 generic kernel checks)
  - `src/tools/tomont_memory_diagnosis.rs` (measurement-only anchor update and
    unit-test fixture path)
  - `research/sealed/frozen.json` (sealed-engine-freeze/v2)
  - `research/receipts/t11_139_cmul_quotient_invariant.md` and
    `research/receipts/t11_139_cmul_quotient_invariant_measurements/`
  - Decision 0044 (freeze v2 binds loaded construction sources and
    configuration)
  - Decision 0036 (production wiring plus tests, no standalone prototype)

## Defect

The CMUL route closed all but eight residual quotient atoms of the decoded
row system for `x86.bignum_cmul_p256`. The residual was not in the rational
row span modulo the modulus, and the mask relation
`mask = (2^32 - 1) * carry_s29` could not be derived as a single linear
certificate even with the related equalities and bounds. The failure was not a
rational infeasibility: the system is satisfiable and the obstruction is the
integer/binary case structure of the quotient error and its sign-dependent
endpoint values.

## Decision

1. **Shared generic machinery.** `tools/bridge_cmul.ml` gains the standalone
   block `CMR_QUOT_STANDALONE` and generic close helpers that operate only on
   decoded linear rows, word widths, bounds and the goal modulus:
   - exact kernel lemmas for word splitting, mask low-half meaning, joins,
     shifts, product upper bounds and the integer quotient lemmas;
   - structural word-operation linearisation (`word_and` with a `2^k - 1`
     mask, `word_subword (word_join ...)`, shifts, split rows) producing proven
     rows and tight bounds with fresh half atoms;
   - product-bound derivation from decoded `K * H + L = U * V` rows in both
     factor orientations (commutativity of integer multiplication is used for
     the second orientation);
   - quotient-error closure: select candidate quotient atoms from rows by their
     relation to the modulus (coefficients `±p`, or the 3-atom scaled-product
     shape) without naming any task, register, modulus or atom; prove
     `-p <= r < p` for `r = dividend - q * p`; split on `r < 0 \/ 0 <= r`
     with the kernel lemma `CMQ_INT_LT_LE_CASES`; in each branch force only
     bound-endpoint values that are themselves proved by bounded exact
     certificates (48 global and 80 per-branch attempts, new bounded caps, not
     an increase to any existing guard or split limit); prove
     `dividend = Q * p + W` with `W < p` and `Q = q - 1` on the negative
     branch or `Q = q` on the nonnegative branch; use
     `CMQ_INT_QUOTIENT_NONNEG` and `CMR_MOD_UNIQ` to conclude the written
     result is `(c * x) MOD p`.
   The two branches are exactly the two-case correction `z = r + p` if
   `r < 0`, else `z = r`; the branch identity is `P = (q - 1) * p + z` in the
   negative branch and `P = q * p + z` in the nonnegative branch.

2. **Production wiring.** `cmr_close_branch_tac` invokes word-operation
   linearisation, product-bound derivation, quiet endpoint forcing and the
   quotient-error close before the old residual path. No existing guard,
   memory cap, split limit or route selection was changed. No target-specific
   branch exists; the extracted blocks contain no task, register, modulus or
   atom literal.

3. **Native refreeze.** Because freeze v2 binds `tools/bridge_cmul.ml`, the
   production source change necessarily invalidates `research/sealed/frozen.json`.
   The freeze was regenerated with the native
   `target/debug/freeze_sealed_engine` binary built from the committed v2
   source (`2fb3c85c…`; the pre-existing release freeze binary predates the
   `--verify` subcommand and was not used):
   - old frozen digest
     `ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1`;
   - new frozen digest
     `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`;
   - `tools/bridge_cmul.ml` old
     `083e0babb00be5fe1e9feb7015ec1c3db63989dfb474d69c36db2f5efd07dcca`
     (100,736 bytes) to new
     `28d63a883328d07b2da97b4a7e931a116d0564ab0d664481cbb8f5612044ef17`
     (147,322 bytes);
   - construction-source closure old
     `b2e7da411812a4a55f0eaae91f6ceacbfed414841769edf6de3b6bfb07761e54`
     to new
     `ff05e56c97cde5b89028b963a3fcb1373edcd14c64decfb8679a0e4f9d8c6bc8`;
   - release engine binaries unchanged (`emit` `d703b3b4…`, `emit_x86`
     `2a6a5706…`).

   `freeze_sealed_engine --verify` reports `verify=ok`; two independent native
   generations are byte-identical to the committed document.

4. **Freeze-pinned digest ripple.** The only content changes outside the
   construction sources are the live records that pin the frozen digest:
   - `tests/fixtures/t11_131_7h/xcii703.json` (`frozen_json_sha256`);
   - `tests/fixtures/t11_131_7h/cli_refusals.json` (three expected stderr
     digest strings);
   - the `research/sealed/frozen.json` evidence entry of four admitted
     construction records (validated natively: `admitted 1` each);
   - the two `frozen_sha256` pins in
     `research/receipts/t11_118_18-entrypoint-rehearsal.json`, after native
     `reserve_entrypoint_reachability rehearse` reruns for the two private
     development witnesses (native audit still reports one eligible private
     witness and no protected target probed or spent).

   No admission decision, coverage ledger row, sealed target, query or proof
   was changed; coverage remains 283/898 and the 279-row frozen gate remains
   byte-identical. The fixture root
   `tests/fixtures/t11_131_6b/freeze_sealed_engine/` has its own stub sources
   and its expected document is unchanged.

## Honest limits

- The host's available memory (about 14-16 GiB while `zed-editor` held about
  42 GiB) prevented recompiling the Rust crate under the mandatory memory cap.
  The changed `src/tools/tomont_memory_diagnosis.rs` is a measurement-only
  harness; its unit test path was updated to the new emitted tactic, and every
  instrumentation anchor was independently checked to occur exactly once in
  the new tactic (`anchor_check.out`: 45 checks, 0 failures). Freeze and ripple
  tests were executed from the prebuilt test binaries of the unchanged modules
  and passed; the orchestrator should rebuild and rerun the unit test on a free
  host. The cargo cap-fire attempts are recorded in the T11.139.28 receipt.
- The freeze remains a byte-provenance descriptor and is not on the verdict
  path. The kernel remains the authority for mathematical validity.

## Consequences

- `x86.bignum_cmul_p256` closes in a real kernel capture (`===CLOSED===`) with
  the generic quotient-error route, and the public
  `x86.bignum_cmul_p256_alt` transfers and closes as well.
- The freeze-bound source closure has a new digest and the live pins were
  updated with a decision record; refreeze requires this native path for any
  future bridge change.
- The changed source must be reviewed for generality: no task, register,
  modulus or atom name appears in the new blocks; bounds, widths and modulus
  are derived from semantics and the goal.
