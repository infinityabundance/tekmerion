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
   **Update 2026-12-23 (T11.118.9 production wiring):** the shared
   decoded-program adapter is implemented and the ARM/x86 `montmul`/`montsqr`
   routes now call the product-lattice adapter and validate the derived
   `MontOutputContract` through `MontConstructionCore`; see the appendix and
   `research/receipts/t11_118_9_production_wiring.md`.
5. **Process check.** The wiring report's `rule` field records this rule and
   `tests/t11_118_9_product_lattice_wiring.rs` asserts that every recognised
   fixture is wired while refusals remain refused.

## Consequences

- A future standalone recogniser or prototype must include its adapter,
  consumer, fixture exercise and refusal behaviour before it is considered
  complete.
- Frozen-oracle parity is preserved by adding reports/schemas rather than
  changing frozen parity-emitting modules.

## Appendix — T11.118.9 production wiring update (2026-12-23)

- **Emitter route wiring.** `src/tools/emit.rs` calls
  `mont_product_lattice_preflight` on the decoded `montmul`/`montsqr` route for
  both ARM and x86.  The helper renders the decoded product region to the
  explicit-architecture recogniser (`recognize_decoded_instructions`), falling
  back to the emitter's decoded plan shape
  (`ProductLatticeRecognition::from_decoded_plan`) only when the source-text
  recogniser refuses a mixed product/reduction phase.  Both paths lower through
  the same `ProductLatticeRecognition` -> `MontConstructionCore` adapter and
  `MontOutputContract`; the additive `--lattice-preflight` flag records the
  validated contract/obligations or returns its typed refusal.  With the flag
  absent no emitted or stdout byte changes (verified by `tools_emit`).
- **Exact remaining blocker.** The assembly-source product-lattice recogniser
  requires a pure product phase; accepted Montgomery routines interleave
  product and reduction (`product_last >= reduction_first`), so the source
  recogniser refuses them until a product-phase splitter exists.  The decoded
  plan lowerer is deliberately recorded as the sound fallback, not a claim that
  the source recogniser parsed the mixed routine.
- **Review correction (2026-12-23).** Relabel this work as **preflight/
  cross-check**, not production wiring: with the flag off output is unchanged,
  the source recogniser refuses real interleaved routines, and the shape comes
  from the decoded plan. Do NOT build the product/reduction splitter; the
  modular-closure solve (T11.137.2) makes it unnecessary, and if that fails it
  names exactly what information a splitter would have to add. `emit.rs` changed,
  so refreeze once before any sealed run after solver work lands.
- **v4 single source of truth.**
  `reserve_scope::validate_v4_contract_fields` is called by
  `derive_target_contract_from_query` (emission) and by
  `load_target_contracts_v4`/`evaluate_candidate_v4` (eligibility), validating
  every supported row through `derive_v4_mont_contract` and the shared
  `MontOutputContract`.  `constant_multiply_mod` remains the shared calculus's
  deliberate `V4NoMontgomeryOperation` typed refusal.  Frozen v4 contract bytes
  are unchanged.
- **OCaml bridges deliberate separation.** `tools/bridge_fwd_mont.ml`
  (sha256 `070e4cd0176592ed8702b97cc2b14b49e31dcc3b217c9ffd97cb93e59510a423`)
  and `tools/bridge_cmul.ml` (sha256
  `afaba16b768fec63eb021aee018b44b63a0e617a3053c9ad252fca14175ff107`) were
  not edited: active T11.135.1 root-elimination work is in flight and the
  bridges carry discovered-level proof state.  Migration plan: after T11.135.1
  lands, move the bridge output-contract selection to the shared
  `MontOutputContract`/typed roles, prove byte-identical or deliberately
  re-recorded emission, and add parity tests.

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
