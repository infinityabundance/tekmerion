# L — P3a: the cross-width add profile, and three corrections to the cost model

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `4e88e48`; the only tracked change is the harness generalisation
  (`tests/ix89/run_gen.sh`, `tests/ix89/stmt_check.sh`, +29/−5), which defaults to `p25519` and leaves
  the two-argument invocation byte-identical.
- **Method:** six `phase add` builds, sequentially, each under the script's own
  `tools/cap.sh 12G -- make -j1`; 90 GB available afterwards; no cap fired.
- **Result:** only `p25519` takes the algebraic close. The other five add families are **SAT-bound**:
  strict **107.9 M – 422.0 M** inferences, with `C = 0` and `D = 0` on every one. Three numbers in the
  previous cost model are corrected below.

## 1. The measurements

| family | strict `STAMP_INFERENCES` | B simulation | C carry | D arithmetic | E finalisation+bridge | `INT_RING` | statement |
|---|---:|---:|---:|---:|---:|---:|---|
| p25519 | **3,341,180** | 504,346 | 0 | 85,882 | 1,251,096 | 545,616 | OK |
| p256 | 118,597,580 | 595,913 | 0 | 0 | 116,501,807 | 0 | OK |
| p256k1 | 115,282,692 | 586,950 | 0 | 0 | 113,195,890 | 0 | OK |
| p384 | 240,212,655 | 1,061,268 | 0 | 0 | 237,650,563 | 0 | OK |
| p521 | 421,975,664 | 1,374,918 | 0 | 0 | 419,098,370 | 0 | OK |
| sm2 | 107,949,568 | 600,655 | 0 | 0 | 105,849,053 | 0 | OK |

Ratios to `p25519`: p256 **35.50×**, p256k1 **34.50×**, p384 **71.89×**, p521 **126.29×**, sm2
**32.30×**. `STATEMENT_OK … aconv=1 hyps=0 axioms=3` and `GEN_UPSTREAM_UNCHANGED 1` on all six.

Top segment, `p25519` (`C = 0`, `D` = `INT_ARITH` 85,882, `E` = 1,251,096): `08 rewrite` 202,866;
then four `bridge:algebra-arith` spans 117,157 / 104,371 / 64,049 / 56,191; `G:INT_ARITH:close-end`
85,660; `bridge:close-exit` 80,728; `G:INT_RING:flat-start` 51,463; `bridge:pre-close` 41,098.

For the other five the top deltas are `bridge:prove-entry` and `bridge:post-replay` in the tens of
millions, i.e. the certified-SAT bridge. Their `# TACTIC` table is all zeros: no `INT_RING`, no
`INT_ARITH`.

## 2. Correction 1 — the 887,384 "combined candidate" was an over-count

The reviewer's model added `INT_RING` 545,616 and `bridge:algebra-arith` 341,768 and assumed they were
disjoint. They are **not** additive:

- the parser's `# TACTIC INT_RING` total is 545,616 (flat-start 332,746 + flat-end 182,246 + agg-start
  27,079 + agg-end 3,545);
- the parser's `# ITEM bridge:algebra-arith` row is only **3,316**;
- the 341,768 comes from four **closing spans** whose starting markers are a
  `G:INT_RING:flat-end` (117,157 + 64,049) or a `bridge:algebra` (104,371 + 56,191). Those spans are
  already inside the flat-end and algebra rows.

So the additive, non-overlapping candidate region is **545,616 + 3,316 = 548,932**, not 887,384. The
correction is 338,452 in the wrong direction for the plan, and it matters because the replacement
budget was computed from the larger figure.

## 3. Correction 2 — the ≤ 1,150,000 target cannot be reached by replacing `INT_RING`

With matched `p25519` = 1,844,583:

- replace `INT_RING` (548,932) with a zero-cost certificate → **1,295,651**;
- also replace `D` (85,882) → **1,209,769**.

Even a free replacement of both leaves the proof 59,769 above the pre-registered target. The target
therefore requires the **finalisation / close architecture** as well (`08 rewrite` 202,866,
`bridge:close-exit` 80,728, `bridge:pre-close` 41,098), not one call replaced.

This does not invalidate the target; it invalidates the mechanism attached to it. Two honest options,
to be chosen explicitly before the next run: (a) keep ≤ 1,150,000 and pre-register a **close-level**
intervention; or (b) pre-register a new, reachable target (for example ≤ 1,300,000 for the
`INT_RING`-only experiment) and keep 1,150,000 as the later goal. A target changed after a run is a
new pre-registration, never a revision.

## 4. Correction 3 — the lever gate is over-strict for SAT routes

All five non-`p25519` runs exit 1 with:

```
LEVER_REPORT_FAIL aggregate cache:absent,carry certificate:absent
```

while `GEN_RUN … rc=0` and `STATEMENT_OK` are printed. The proofs are fine; the **gate** is wrong: it
requires `aggregate cache` and `carry certificate` unconditionally, but those mechanisms are absent by
design on a SAT route. The sealed-contract work fixed the opposite failure (a missing optional lever
being ignored); this is the required-lever list being route-blind. `lever_report.sh` needs per-route
required sets, or a contract that declares `absent` an allowed outcome for SAT tasks.

## 5. Correction 4 (for the coverage claim) — the 36 are not uniformly cheap

Axis A's 36/36 verifies, and the arithmetic-close win is real **on `p25519` only**. The other five add
families verify through the SAT bridge at 32–126× the `p25519` strict cost. "36 accepted proofs" and
"generated proofs are cheap" are different statements, and only the first is true across the surface.

The largest Axis B prize is therefore not another `p25519` optimisation: it is **extending the
algebraic close to the other five add shapes**, where the present cost is 100 M+.

## 6. Verification performed by the orchestrator

```
git --no-pager diff --stat  -> 2 files, +29/-5; default fam=p25519 -> dir=curve25519
bash -n tests/ix89/run_gen.sh tests/ix89/stmt_check.sh  -> OK
for each family: STAMP_INFERENCES -> 3341180, 118597580, 115282692, 240212655, 421975664, 107949568
p256 phase buckets -> PRE 1498061, A 1799, B 595913, E 116501807 (C and D absent)
```

## 7. Not established

- No algebraic-close comparison across widths exists: `ref_entry` gates on `ALGEBRAIC_CLOSE_TASKS`,
  which lists only the three `p25519` task ids. Extending it is an `src/tools/emit.rs` change and was
  out of scope for this run.
- Limb counts were extracted only for `p25519` (4, from the aggregate markers); the others reported no
  limb tokens. Branch counts were not extracted.
- The write-scope rule forbade editing the emitter, so the five SAT profiles measure the **current
  shipped route**, not a hypothetical algebraic one.
