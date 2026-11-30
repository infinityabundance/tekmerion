# LXXII — P-521 shipped: strict 3,745,339 (112.7×), solver-free, and one measured regression

- **Date:** 2026-11-30
- **Branch:** `staging`, HEAD `c42ef42` + this change. Tracked changes: `tools/bridge.ml` (sections 11b/11c),
  `src/tools/emit.rs` (`SEEDED_CLOSE_TASKS` and the `ref_entry` mapping), `tests/ix89/lever_report.sh`
  (the `inapplicable` token), `tests/tools_receipt.rs` (digest/phrase/statement pins),
  `tests/fixtures/answers/**` (30 re-recorded), `tests/fixtures/curve_check_bridge.txt`.
- **Baseline:** `arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` at **421,975,664** strict inferences
  (`l-p3a`, LV bridge).
- **Result: 3,745,339 strict — 112.7×** — identical across four plain runs and one phase run, on the same
  accounting, with `STATEMENT_OK task=arm.bignum_add_p521 aconv=1 hyps=0 axioms=3`. The pre-registered
  **100×** target (≤ 4,219,756) is met on the strict metric. The 422× stretch (≤ 1,000,000) is not.

## 1. What shipped

- `tools/bridge.ml` §11b: `BIASED_RESIDUE_SUB`, `BIASED_BORROW_A2`, `BIASED_TOP_TEST`, the constant-borrow
  accumulator lemmas, the seeded chain matcher/order/fold, the SBC reconstruction and the biased plan.
  §11c: `BRIDGE_ADD_SEEDED_ALG_TAC`, which routes to the seeded plan when the goal has a proven constant
  carry seed, otherwise to the folded plan, and falls back to the weighted algebra close on refusal —
  the old reference route is preserved as the explicit fallback.
- `src/tools/emit.rs`: `SEEDED_CLOSE_TASKS = ["arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT"]`, a **separate
  list** from `ALGEBRAIC_CLOSE_TASKS` (which is unchanged at three entries), so the folded gate stays
  exactly as measured. `ref_entry` maps a seeded additive task to `BRIDGE_ADD_SEEDED_ALG_TAC`.
- `tests/ix89/lever_report.sh`: `LEVER aggregate-cache result=inapplicable` is now a **declared skip**
  rather than the silent absence the `absent` verdict exists to catch. This is the route-sensitivity
  change: the seeded route never had an aggregate cache or a carry certificate, and now says so.
- All 30 answer fixtures re-recorded; `BRIDGE_DIGEST`, the inlined part count (390 → 427), the
  `curve_check` statement count (118 → 143), the instrument phrase count (346 → 383), the instrument
  digest and the four inline-answer digests updated from the actual values.

## 2. The measurement

| run | mode | strict `STAMP_INFERENCES` | statement |
|---|---|---:|---|
| 1 | plain | 3,745,339 | `STATEMENT_OK aconv=1 hyps=0 axioms=3` |
| 2 | plain | 3,745,339 | idem |
| 3 | plain | 3,745,339 | idem |
| 4 | plain | 3,745,339 | idem |
| 5 | phase | 3,745,339 | idem, `LEVER_REPORT_OK`, rc 0 |

`STAMP_INFERENCES` in the plain assembly is the **strict** total — the same field, the same accounting
that produced 421,975,664 (the LV receipt records p521 as `strict STAMP_INFERENCES`). So this is a
strict-to-strict comparison, which is the qualification the review asked for:

| quantity | value |
|---|---:|
| baseline (LV bridge) | 421,975,664 |
| same-bridge reference would be (baseline + measured support delta) | 422,325,580 |
| **shipped** | **3,745,339** |
| ratio vs published baseline | **112.66×** |
| ratio vs derived same-bridge reference | **112.76×** |
| 100× threshold | 4,219,756 — **met** |
| 422× stretch | 1,000,000 — not met (3.75× away) |

Wall time: 25 s. Peak group RSS ~1.1 GB (cap 12 G, not fired).

## 3. Solver-free, demonstrated rather than asserted

There is **no `cadical` binary anywhere on this host** (`command -v cadical` → nothing). The reference
route shells out to it and fails:

```
sh: line 1: cadical: command not found
Fatal error: exception Failure("CSAT: cadical did not report UNSAT, exit 127")
```

The seeded route builds the same theorem with no solver present. That is a stronger statement than
"SAT invocation excluded by a shim": the proof was produced on a machine that cannot run the solver.

## 4. Route-sensitive certificate events (from `arm_add_p521.phase.correct`)

```
TEKMERION_BIASED_CLOSE fired=1 kind=add-seeded
LEVER modular-projection result=checked reason=seeded-residue
LEVER aggregate-cache result=inapplicable reason=seeded-residue
LEVER carry-certificate result=inapplicable reason=seeded-residue
```

and the report:

```
LEVER aggregate cache fired=0 skipped=1 reasons=inapplicable-seeded-residue
LEVER carry certificate fired=0 skipped=1 reasons=inapplicable
LEVER modular-projection fired=1 skipped=0 reasons=none
LEVER_REPORT_OK
```

## 5. The regression — measured, and the contract item is **not** met

`tools/bridge.ml` is inlined into every answer, so the seeded block is paid by every task. A/B on the
same tree, old bridge vs new (plain assembly, strict):

| task | old bridge | new bridge | delta |
|---|---:|---:|---:|
| add p25519 | 2,314,256 | **2,664,172** | +349,916 |
| sub p25519 | 2,256,952 | **2,606,868** | +349,916 |
| neg p25519 | 2,261,413 | **2,611,329** | +349,916 |
| add p521 | 421,975,664 | **3,745,339** | −418,230,325 |

The delta is exactly the same on all three (−349,916), so it is the support-library cost of §11b, not a
change in behaviour. **Task-only costs are unchanged** (740,901 / 683,597 / 688,058), so no arithmetic
result moved — but the strict metric, which the project publishes alongside them, regresses by 15.1 % on
add and 15.5 % on sub and neg.

Named fix, not yet done: make §11b's lemmas lazy so only a route that uses them pays. `BIASED_RESIDUE_SUB`
alone is 103,439 of the 349,916 and is heavier than a `MOD_UNIQ` proof needs to be.

## 6. What could not be measured

- **The matched reference control on this host.** It needs `cadical`, which is absent, so the
  same-bridge reference total is **derived** (baseline + the measured support delta), not measured. The
  published 421,975,664 remains the measured baseline from `l-p3a`.
- **p521 task-only.** `matched_session.sh` is p25519-only, so the strict/task split for p521 is not
  measured in the shipped assembly. The probe measured 2,655,167 prefix + 43,194 bridge = 2,698,361 on
  the probe assembly; the shipped strict is 3,745,339, which puts the shipped support near 1.05 M.
- **Net support increase vs lemma-construction cost.** The 349,916 is the net inlined-support delta on
  the p25519 routes; the lemma construction itself accounts for 138 k of it (103,439 + 8,408 + 24,539 +
  1,899 + the SBC/IFF lemmas). The two quantities are not the same and neither substitutes for the other.

## 7. Verification

- `cargo test --offline`: **490 passed, 0 failed** (all suites).
- `cargo clippy --offline --all-targets -- -D warnings`: clean.
- 30 answer fixtures re-recorded and green; `curve_check` and `instrument` goldens regenerated.
- Four plain runs and one phase run identical; phase `LEVER_REPORT_OK` and rc 0.

## 8. Honest position

P-521 is shipped: the first route outside Curve25519 closed by an arithmetic certificate, at 112.7× on
the strict accounting the target was registered against, and solver-free by construction. That is a real
breakthrough and it is now in the tree.

It is not free, and the price is recorded above rather than absorbed into a rounded headline: every
existing answer now carries ~350 k more support inference. Until the seeded block is made lazy or its
lemmas are made cheap, the p25519 strict totals are worse than they were yesterday while their task-only
totals are unchanged.
