# LIX — the folded additive close is shipped: 740,901 task-only (0.4016×)

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `04feb59` + this change; tree otherwise clean.
- **Result:** `arm.bignum_add_p25519` ships at **task-only 740,901**, inside the pre-registered
  **≤ 780,000** by 39,099 and inside the original **≤ 1,150,000** even when the whole library increase
  is charged to it. Three plain runs and one phase run report **identical** counts; `sub` and `neg` are
  **unchanged**. Rust tests 477/477, clippy clean.

## 1. The measurement

| quantity | before (solver-free assembly) | shipped | delta |
|---|---:|---:|---:|
| **task-only (`MATCHED_TASK`)** | 1,844,583 | **740,901** | **−1,103,682 (−59.83 %)** |
| `L7` | 1,198,423 | 1,573,355 | +374,932 |
| strict total | 3,043,006 | **2,314,256** | **−728,750 (−23.95 %)** |

Against the phase baseline (L7 1,496,597, total 3,341,180) the strict improvement is **−1,026,924
(−30.74 %)**.

Ratios on task-only: **0.4016×** the previous add proof, **0.4008×** Harrison's original (1,848,494),
**0.4699×** Harrison on the Tekmerion engine (1,576,920).

Conservative charges, so the headline cannot be read as moving cost off the books:

- charging the phase-baseline L7 increase: 740,901 + 76,758 = **817,659** (≤ 1,150,000);
- charging the whole solver-free-baseline L7 increase: 740,901 + 374,932 = **1,115,833** (≤ 1,150,000).

Both under the original target. The task-only figure is the acceptance metric.

`STATEMENT_OK task=arm.bignum_add_p25519 aconv=1 hyps=0 axioms=3` on all four runs; the phase run prints
`LEVER_REPORT_OK` with `LEVER modular-projection … result=checked` and
`TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256`.

`sub`/`neg` re-measured at **683,597** and **688,058**, exactly as before.

## 2. What changed

`tools/bridge.ml` (+410 lines): a new section 11 with

```
ADD_RESIDUE_FOLD:
  !p K M N S Z E:num (c8:bool) (c13:bool).
    0 < p /\ p + K = E /\ 2 * p <= E /\
    M < p /\ N < p /\
    M + N = S + E * bitval c8 /\
    S + K = Z + E * bitval c13 /\
    S < E /\ Z < E
    ==> (M + N) MOD p = (if c13 then Z else S)
```

and a planner that discovers the sum and correction chains, extracts the base from the telescope's own
`2 EXP (64 * LENGTH xs)`, proves the correction base equal, and closes with `BIGNUM_BOUND`. The gated
`add` entry keeps its emitted name and dispatches to the residue planner, with the previous algebra
close retained as the fallback.

Review points from `LVIII.1.2`:

| point | status |
|---|---|
| (a) radix parameterised, chain length derived | **done** — `E` is a parameter, extracted from the telescope; no `2^256` in the certificate |
| (b) general bignum bound reused | **done** — `S < E`, `Z < E` from `BIGNUM_BOUND` at the discovered limb count |
| (c) `ADD_FLAG_ARITH` dropped | **done** — not defined; the fold derives the flag relation |
| (d) narrow handlers | **done** — no `with _` in the new section; only `Failure`/`Not_found` are caught |

**Recorded limitation (explicit, not silent):** both telescopes must share one base `E`; a machine whose
correction chain is wider than its sum chain is rejected by the base-equality check and takes the
fallback. The limitation is stated in the section comment and the `TEKMERION_RESIDUE_CLOSE fallback=1
reason=…` note.

The 27 answer fixtures and the receipt pins were re-recorded by the repository's own procedure; a
`bridge.ml` phrase change necessarily moves every full-library answer.

## 3. Verification performed by the orchestrator

```
gen/arm_add_p25519.plain.correct  -> STAMP_INFERENCES 2314256 ; STATEMENT_OK aconv=1 hyps=0 axioms=3
gen/arm_add_p25519.phase.correct  -> STAMP_INFERENCES 2314256 ; STATEMENT_OK
matched add  -> L7 1573355 / TASK 740901 / TOTAL 2314256
matched sub  -> TASK 683597
matched neg  -> TASK 688058
cargo test --offline                     -> 477 passed, 0 failed, rc 0
cargo clippy --all-targets -- -D warnings -> rc 0
grep ADD_RESIDUE_FOLD tools/bridge.ml     -> present; no ADD_FLAG_ARITH; no 2 EXP 256 in it
```

## 4. Not established

- The **two-carry general theorem** (`LVIII.1.3`) is not proved; this close still requires `2p ≤ R`.
- Other widths are untouched; the five SAT-bound add routes still cost ~1.004 B strict.
- Held-out evaluation is not run.
- No fresh proof object or HOLTrace trace of the **shipped** add proof exists yet (`KF.00b`).
- The strict total is 2,314,256, still 1.252× Harrison's original; only task-only and the conservative
  task+library charges beat it.
