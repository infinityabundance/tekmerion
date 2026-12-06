# XCII.226–234 — the T11.43 intake: observed closures, pilot hardening, and the first forensic layer

Session date: 2026-12-06. Branch `staging`. Everything in the 16:39 review, the six follow-up
changes, and the FRF/Gemel proposals was filed in `TODO.md` §T11.43 before work began.

## What changed, by cycle

| Receipt | Scope | Key result |
|---|---|---|
| `xcii226-p3-observed.md` | T11.43.1 | Strict run (`TEKMERION_STRICT_P3`, `THEN NO_TAC`, no `TRY`): **P3 closes strictly** — the capture is `Residual` at 2, not `TacticFailed`. |
| `xcii227-strata.md` | T11.43.3 | 12 targets classified from object code only: S1 0, S2 3, S3 7, S4 2. Expected baseline **0/12**; any `Close` is the informative event. |
| `xcii228-sealed-freeze.md` | T11.43.7 | `frozen.json` pins the release engine, `Cargo.lock`, the 11-package closure, the kernel scripts, the stamped prelude, rustc 1.98.0, OCaml 5.4.0. Queries all `absent` (never taken from the proof). `sealed_guard.sh` self-test passes. |
| `xcii229-accumulator-certificate.md` | T11.43.4 | `AccumulatorCertificate` from `solve_complete` (`(1,1,−1)`), consumed by the emitter via a typed component→lemma mapping; `TEKMERION_STRICT_ACC` shows the accumulator closes unguarded. |
| `xcii230-selector-invariance.md` | T11.43.3 follow-up | The selector is freeze-epoch scoped; later receipts naming sealed ops cannot change the selection; manifest still `4437f90f…`. |
| `xcii231-ablation-aligned.md` | T11.43.2 | One target for all eight arms. Only the full difference arm certifies the back-edge conservation; the pre-store arms cannot state the target. |
| `xcii232-lint-and-numbers.md` | T11.43.5/.6/.0 | Lint fails closed on empty input and gates the evidence path (3 sites allowed with reasons); the `madd` inventory is 21/8/13 and all 13 are listed. Numbers reconciled: XCII.222 is 421091/34676, not 418899/36195. |
| `xcii233-forensics.md` | T11.43.11 P0 | Typed `Assumption`/`AssumptionUse`/`Defeater`; `trace_unavailable`; the XCII.8–9 ledger with four hypotheses and a per-obligation `LocallyResolved` disposition. |

## Verified by the orchestrator

- `xcii226` 3, `xcii227` 5, `xcii228` 4, `xcii229` 4, `xcii218` 5, `xcii230` 3, `xcii231` 6,
  `xcii232` 6, `xcii233` 6 — each re-run here.
- The freeze file and `strata.json` are byte-identical across runs; the sealed manifest is still
  `4437f90f…`.
- `sealed_guard.sh --self-test` exits 0; `check_claims.sh tests/xcii216_construction.rs 5` is `OK`.
- Full suite: 158 `test result: ok` blocks, no failures; clippy clean.

## Honest limits

- P3's certificate selects the same terms the hand combination used; the strict run proves the
  *closure*, not that the discovery produced a different proof text.
- The standalone P3 theorem was **not** attempted: its statement would restate the whole
  `NESTED_CONSERVATION` context. The strict in-context capture is the evidence.
- The accumulator certificate drives lemma-name/numerals selection and the gate, not the
  `REAL_ARITH` skeleton; the default artifact is byte-identical.
- All 12 pilot queries are `absent` locally; the retrieval step is required and is not run.
- 13 unlabelled `TRY`s remain in the `madd` tactic (listed, not fixed).
- FRF is a narrow typed layer plus one replay; support-algebra revocation, discriminating probes,
  coarsened failure explanations and the literature register are **not** implemented.
- Gemel is **not started**: no adapter, no trajectory ingestion, no memory domains, no leverage
  measurement.

## Next, in order

1. The two remaining `madd` goals (the prologue accumulator and the zero-trip body), then the
   evaluator and an independent admission.
2. The pilot: retrieve the 12 queries, run under the freeze + guard, report against the strata.
3. FRF P1: support-algebra revocation and the discriminating-probe schedule; then the Gemel
   adapter, narrowly, after the mathematical closure.
