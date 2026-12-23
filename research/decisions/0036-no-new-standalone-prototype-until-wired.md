# 0036 — No new standalone prototype until wired and demonstrably useful (T11.118.9)

- **Status:** Accepted (process rule; enforced by tests/reports; no verdict-path change)
- **Date:** 2026-12-22
- **Task:** T11.118.9
- **Related:**
  - `research/receipts/t11_118_canonicalisation_wiring_and_worker_scaling.md`
  - `src/tools/product_lattice_wiring.rs`
  - `src/tools/arith_derive/product_lattice_bridge.rs`
  - `src/tools/v4_mont_contract.rs`
  - `tests/t11_118_9_product_lattice_wiring.rs`

## Context

The T11.118 review asks for no new standalone prototype unless it is wired into
a production or shared construction path and demonstrably useful. The existing
standalone product-lattice recogniser (`src/tools/product_lattice.rs`) returned
a diagnostic JSON report only; its recognition result was not lowered into the
shared arithmetic-derivation path.

## Decision

1. **Rule.** A new prototype is not accepted on its own. It must either be wired
   into a shared/production construction path and exercised on fixtures or a
   real workload, or its brief must state the exact blocker and the integration
   plan. Standalone diagnostic output alone is not completion evidence.
2. **Product-lattice wiring.** The recognition result is now lowered through a
   typed adapter (`ProductLatticeRecognition` -> `MontConstructionCore`) into
   the shared Montgomery construction core for the `montmul` (rectangular) and
   `montsqr` (square) product stages. The wiring report
   (`tekmerion.product-lattice-wiring/v1`) records every recognised fixture as
   wired and preserves recogniser refusals verbatim; no routine, modulus,
   register or literal is special-cased.
3. **v4 contract derivation.** Eligibility fields for the five v4-supported
   public contracts are derived from the same shared `MontOutputContract` in an
   additive report (`tekmerion.v4-mont-contract/v1`). The frozen
   `reserve_v4_metadata` oracle-parity output is not changed.
4. **Blocked items remain explicit.** The production emitter's `montmul`/
   `montsqr` selector still consumes the decoded-object shape recogniser, not
   the assembly-source product-lattice recogniser; connecting them needs a
   shared decoded-program adapter and is recorded as the exact integration
   blocker. `bridge_fwd_mont.ml` and `bridge_cmul.ml` stay untouched while the
   active T11.135.1 OCaml root-elimination work is in flight; deliberate
   separation and the later migration plan are recorded in the receipt.
5. **Process check.** The wiring report's `rule` field records this rule and
   `tests/t11_118_9_product_lattice_wiring.rs` asserts that every recognised
   fixture is wired while refusals remain refused.

## Consequences

- A future standalone recogniser or prototype must include its adapter,
  consumer, fixture exercise and refusal behaviour before it is considered
  complete.
- Frozen-oracle parity is preserved by adding reports/schemas rather than
  changing frozen parity-emitting modules.

## Appendix — T11.136.14 compliance audit (2026-12-23)

The new `src/tools` Rust modules added by the T11.118–T11.128 commits are
recorded in the checked deterministic ledger
`research/decision-0036-module-audit.json` (rendered
`research/decision-0036-module-audit.md`, schema
`schemas/tekmerion.decision-0036-module-audit.v1.json`). The checker is
`src/tools/decision_0036_audit.rs` (`decision_0036_audit --root . --check
--git-check`), with tests in `tests/t11_136_14_decision_0036_audit.rs`.

Audited universe: 45 modules added under `src/tools` by the recorded 11
commits for T11.118, T11.120–T11.125, T11.127 and T11.128 (T11.119 and
T11.126 added no new `src/tools` modules). Checked statuses at audit time are:
1 `wired_production_path` (`canonical_equivalence`, opt-in `--canonical-preflight`
in `src/tools/emit.rs`), 1 `wired_shared_path` (`rehearsal_path_guard`, called
from `src/tools/sealed_spend_gate.rs`), 28
`prototype_awaiting_integration`, and 15 `diagnostic_tool` report/checker
modules. Each non-wired prototype records its exact blocker and integration
plan; diagnostic tools are explicitly not construction prototypes and not on
the verdict path. The `--git-check` mode re-derives the added-module universe
from the recorded commits and fails closed on any unlisted relevant module or
wrong commit attribution. No production or verdict claim is made beyond the
checked wiring evidence.
