# XCII.216–225 — the T11.42 intake: kernel connection, deconfounded ablation, sealed targets, and the accumulator

Session date: 2026-12-06. Branch `staging`. Every item in the 13:23 review and the five follow-up
items was filed in `TODO.md` §T11.42 before work began.

## What changed, by cycle

| Receipt | Scope | Key result |
|---|---|---|
| `xcii216-construction.md` | T11.42.1 | P3 is built from `discover_madd_correction`'s certificate and marked `construction=discovered`; the residual stays 3 and P3 still closes. Artifact `a157be3a…`. |
| `xcii217-ablation.md` | T11.42.2 | 2×2×2 on one modern input. All four pre-store arms return `Candidate{Decomposition}`; the old "no ghost ⇒ obstruction" was a **basis artifact**, as the reviewer said. |
| `xcii218-sealed-targets.md` | T11.42.3 | 12 sealed targets (6 ARM / 6 x86, 11 ops), manifest `4437f90f…`, deterministic and frozen in `PROTOCOL.md`. |
| `xcii219-lint-and-claim.md` | T11.42.6, .8 | `fail_open.rs`; the real `madd` tactic has 19 `TRY`s (8 allowed, 11 reported). `2x+y=1` is `UnsupportedAlgebraicShape`; the docs are qualified. |
| `xcii220-accumulator.md` | T11.42.5 | Corrected: XCII.216's "accumulator" was a reverted body premise. The body now runs; goal 0 is the real accumulator. |
| `xcii221-reindex.md` | T11.42.5 | Keep-step accumulate stepper; the body memory preservation proves universally (`!addr. read (bytes64 addr) s8 = … s1`). |
| `xcii222-accumulator-algebra.md` | T11.42.5 | `A < 2^192`, the RHS via `NSUM_BOUND` + `ACC_BOUND_3WORD`, `integer z = 0`; goal 0 becomes one integer congruence. |
| `xcii223-identity.md` | T11.42.5 | **The accumulator closes.** Register nomination, the `NSUM_APPEND_ONE` split, the product identity, the carry telescope, `INTEGER_CLOSED`. Residual **3 → 2**. |
| `xcii224-ensures.md` | T11.40.8.4/.5 | The `b.ls` split; both survivors are now pure arithmetic (the symbolic conditional PC is gone). |

## The state that matters

- `madd` residual: **2 goals**, down from 5 at XCII.205. Both are pure arithmetic:
  - goal 0: the inner-prologue accumulator `X6 + B*X7 + B²*X8 = B*h0 + l0 + Z[i]` plus bounds and
    three pointer/index equalities — needs the `z[i]` memory transport;
  - goal 1: `word_add (word i) 1 = word (i+1)` and the `CONSERV_ZERO`-shaped outer conservation —
    needs the store frame and carry chain.
- Artifact `0b92f6e8…` (436247 B), capture `Residual`, snapshot `d3d73df5…` (10780 B).
- Coverage **253/898**; no evaluator run; `madd` rows still `superseded`.

## Verified by the orchestrator (not taken from reports)

- `xcii216` 4, `xcii217` 6, `xcii218` 5, `xcii219` 2+5, `xcii220` 5, `xcii221` 2, `xcii222` 4,
  `xcii223` 4, `xcii224` 3 — each re-run here.
- The sealed manifest is byte-identical across two runs and matches `research/sealed/targets.json`.
- Full suite: 151 `test result: ok` blocks, no failures; clippy clean at each commit.

## Honest limits

- P3's certificate selects the same terms the hand combination used, so the *proof text* is
  unchanged; the marker reports the construction path, not a different proof.
- The deconfounded ablation **weakened** the earlier claim: on modern input, coarsening derives the
  pre-store split with or without `W`. The ghost is needed only for the difference-frame arm.
- 11 unlabelled `TRY`s remain in the emitted `madd` tactic; the lint inventories them.
- The solver is not complete over `Z[B]`: `2x+y=1` is `UnsupportedAlgebraicShape` although
  `x=0,y=1` exists.
- `T11.42.4` (a DSFB experiment with real coarse ambiguity) and `T11.42.7` (semantic-coarsening
  certificates) are not started. The D-vs-E result on `madd` remains a **loss** on the
  DSFB-causality scoreboard: it showed retrieval consistency, not a temporal decision advantage.

## Next, in order

1. Close goal 0: the `z[i]` memory transport from `s16` to `s0` (the keep-step mechanism again).
2. Close goal 1: instantiate `CONSERV_ZERO` from the store frame and carry chain.
3. If both close: official evaluator → judge `OK` → a separate verifier admits the row → 254.
4. Then the sealed pilot on `4437f90f…`; then T11.42.4 and T11.42.7.
