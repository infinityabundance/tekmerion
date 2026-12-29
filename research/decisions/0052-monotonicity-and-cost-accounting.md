# 0052 — Capability monotonicity and cost accounting (T11.139.21)

- **Status:** Accepted (orchestrator finalised) for the T11.139.21 measurement work
- **Date:** 2026-12-28
- **Author:** T11.139.21 measurement agent; orchestrator finalisation
- **Related:**
  - `TODO.md` T11.139.21 (P1 capability monotonicity and cost accounting)
  - `research/receipts/t11_139_monotonicity_and_cost.md` and
    `research/receipts/t11_139_monotonicity_and_cost_measurements/`
  - `research/receipts/t11_139_seven_construction_verification.md` (T11.139.27),
    `research/receipts/t11_139_certificate_substitution.md` (T11.139.29),
    `research/receipts/t11_139_quotient_envelope_implementation.md` (T11.139.38),
    `research/axis-a/marginal-cost.json`, `research/receipts/t11_138_tomont_branch_cost.md`
  - Decisions 0044, 0045, 0049, 0050

## Scope

Measurement and receipt only: no production code, bridge, freeze, ledger or
coverage change. The work accounts for `tomont_p256` runtime under comparable
conditions, collects the inference cost/benefit evidence for the T11.139.29
certificate substitution, and records a provenance-bound capability-monotonicity
table across the frozen-engine generations.

## Findings

1. **Fresh `tomont_p256` close under the current frozen engine (`535daf1b…`).**
   - Emission: `target/release/emit_x86 --task
     x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --mode answer` produced
     856,378 bytes, sha256 `542fff15eea4cabe9503dfea7142f0616b5e6d9560dec9953e24af1806a3217c`,
     0.238 s, group peak 64,832 KB (16G cap, 78 GiB available).
   - Capture (exact T11.139.27 driver shape, 16G/900 s outer, 16G/600 s inner):
     `===CLOSED===`, `EMITTED_SUBGOALS=0`, inner 74.882 s / 422,320 KB, outer
     98.808 s / 888,780 KB (max VmHWM 872,524 KB), problem identity
     `0624b4a7…` matching prior runs. The driver runs no adjudicator so it
     exits 20/`Residual` by convention; this is a 0-subgoal tactic close, not
     a fresh `CheckedVerdict`.
   - Comparable-condition comparison: T11.139.27 (`ce512129…`) inner 67.430 s
     / 421,948 KB, outer 90.392 s / 824,948 KB, 821,641 B; T11.139.21 fresh
     inner 74.882 s / 422,320 KB, outer 98.808 s / 888,780 KB, 856,378 B.
     Honest delta: inner +7.452 s (+11.05%), inner peak +372 KB (+0.09%),
     outer +8.416 s (+9.31%), outer peak +63,832 KB (+7.74%), bytes +34,737
     (+4.23%). Same mathematical outcome; no runtime improvement claimed.

2. **Inference cost/benefit of T11.139.29.** The audit found 516 callsites
   (382 fixed kernel lemmas, 134 bounded runtime proofs, 0 class-C), 12
   replaced/guarded. Historical pre-substitution inference counts are recorded
   (slim close 56,296–109,733; full close 126,614–178,866; aggregate-fact
   phase 1,511,696 total; the CMUL `INT_ARITH_TAC` diagnosis 1.088 GB in
   0.481 s). Before/after CMUL timings (4 GiB cap): `p256` 68.946→69.911 s
   inner, `p256_alt` 77.139→79.648 s, `p384_alt` 65.971→66.825 s,
   `p521_alt` 704.907→731.177 s; all four remain `===CLOSED===`. **Honest
   negative result:** no measured runtime speedup; slight cost increase,
   notably `p521_alt` (+26.270 s inner). No per-phase timers or before/after
   per-callsite inference counters exist in the capture logs, and
   `marginal-cost.json` measures only 5/286 accepted rows.

3. **Capability monotonicity across frozen generations.** The receipt records
   a generation-by-generation table: `ce512129…` baseline (seven constructions
   + 283-row gate); `4d3458d8…` adds `cmul_p256`/`p256_alt` closures with
   seven-construction byte identity retained; `1a386754…` adds fresh
   `CheckedVerdict`s and admission 283→286 with same engine/closure;
   `09eed656…`, `ae112db0…`, `28e4800c…` progressively reduce P-384/P-521
   residuals and add the two new closures (`cmul_p384_alt` 65.971 s,
   `cmul_p521_alt` 704.907 s) while retaining `p256`/`p256_alt`; `535daf1b…`
   (current) has 0 class-C callsites, fresh `tomont_p256` close, four fresh
   CMUL closes, and the 286-row gate `RC0=286 EMITTED=286 FAILED=0`. Un-replayed
   tomont rows remain historical evidence; no row lost a capability. The
   current `tomont_p256` emission bytes differ from the historical admitted
   artifact while the kernel close is retained; no ledger change was made.

## Honest limits

- The fresh capture is a 0-subgoal tactic close, not a fresh `CheckedVerdict`;
  the remaining six T11.139.27 constructions were not replayed in this task
  and are cited as historical evidence.
- No runtime speedup was measured for the certificate substitution; only the
  T11.139.29 audit's pre-substitution inference counts and the CMUL/tomont
  timing table are available.
- `marginal-cost.json` lacks measured construction costs for `tomont_p256` and
  `_alt` (null); the report does not extrapolate.
- No coverage, admission, freeze, artifact-store or protected-boundary change.
