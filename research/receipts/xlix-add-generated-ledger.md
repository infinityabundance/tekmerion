# XLIX — the generated add ledger, and the lever contract settled

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `6748623`; tree clean before and after.
- **Two capped builds, sequential**, each through `run_gen.sh`'s own
  `tools/cap.sh 12G -- make -j1`: `phase add`, then `phase sub`. Peak available RAM 95 GB, disk 236 GB
  free, no cap fired.
- **Result 1 (P2):** the sealed lever contract **passes on a real run**: `borrow` fires once,
  `modular-projection` fires once, `LEVER_CONTRACT_OK`, exit 0. The missing line in
  `xl-borrow-certificate-shipped.md` §3 was a stale report, not a missing mechanism.
- **Result 2 (corrects the addition plan):** the generated `arm.bignum_add_p25519` proof has
  **`C = 0`** — it has no carry-characterisation block. The 734,221 `DECARRY` expenditure belongs
  entirely to Harrison's proof; there is nothing of that kind in ours to replace.

## 1. The generated add, measured (not derived)

```
GEN_RUN arm_add_p25519.phase rc=0 phase_marks=700 statement_rc=0
STAMP_INF_BEFORE 67646907
STAMP_INFERENCES 3341180
STAMP_INF_AFTER 70988087
STATEMENT_OK task=arm.bignum_add_p25519 aconv=1 hyps=0 axioms=3
GEN_UPSTREAM_UNCHANGED 1
```

3,341,180 − L7 1,496,597 = **1,844,583** matched, i.e. the published add figure is reproduced exactly
by this run.

| phase | strict inferences | share of matched (1,844,583) |
|---|---:|---:|
| PRE (library) | 1,498,061 | (L7; outside matched) |
| A init/digitise | 1,795 | 0.10 % |
| B simulation | 504,346 | 27.34 % |
| **C carry characterisation** | **0** | **0 %** |
| D final arithmetic | 85,882 | 4.66 % |
| E finalisation + bridge + close | 1,251,096 | 67.83 % |
| **strict total** | **3,341,180** | |

Tactic buckets: `INT_RING` **545,616**, `INT_ARITH` **85,882**.

Ten largest segment deltas, computed independently from the artifact's `PHASE_MARK` cumulative
counters (sum 3,341,180, diff 0):

| # | label | inferences |
|---:|---|---:|
| 1 | `08 rewrite` | 202,866 |
| 2 | `bridge:algebra-arith` | 117,157 |
| 3 | `bridge:algebra-arith` | 104,371 |
| 4 | `G:INT_ARITH:close-end` | 85,660 |
| 5 | `bridge:close-exit` | 80,728 |
| 6 | `bridge:algebra-arith` | 64,049 |
| 7 | `bridge:algebra-arith` | 56,191 |
| 8 | `G:INT_RING:flat-start` | 51,463 |
| 9 | `bridge:pre-close` | 41,098 |
| 10 | `B:step05:plain` | 39,739 |

## 2. Why this corrects the addition plan

The pre-registered addition experiment (`XLVIII.2`, `XLI.4.1`) proposed an **additive carry
certificate**: `M + N + b = S + R·c`, `0 ≤ S < R ⟹ c = 1 ⇔ R ≤ M + N + b`, modelled on the borrow
certificate, motivated by Harrison's 734,221 `DECARRY`.

The measurement says that motivation does not transfer:

- our add's `C` bucket is **zero**; the emitted route never runs `DECARRY`/`BOUNDER`;
- the cost is `E` (67.8 % of matched) and `D` (4.7 %), with `INT_RING` 545,616 the single largest
  arithmetic procedure and `bridge:algebra-arith` blocks ~341,768 between them;
- the same-engine gap to close is 267,663 (`xxxiv-2x2.json`), which is *smaller* than `INT_RING` alone.

So an additive carry certificate would replace a block that costs nothing. It may still be the right
mechanism for **other** widths whose generated routes do have a `C` block — that is now a measurement
question (`XLIX.4`), not an assumption.

**The identity is not wrong; the target is.** The revised proposal is a certificate for the final
algebra (`INT_RING` 545,616 and the `bridge:algebra-arith` blocks), or a direct-residue close for
addition analogous to `BRIDGE_SUB_RESIDUE_ALG_TAC`. The pre-registered number (≤ 1,150,000) stays; the
mechanism attached to it changes, and the change is recorded here rather than silently substituted.

## 3. The lever contract, settled

`phase sub` on the current tree:

```
GEN_RUN arm_sub_p25519.phase rc=0 phase_marks=31 statement_rc=0
STAMP_INFERENCES 2180194
STATEMENT_OK task=arm.bignum_sub_p25519 aconv=1 hyps=0 axioms=3
```

The events themselves:

```
LEVER borrow chain=4 limbs=4 result=checked
LEVER modular-projection limbs=4 k=255 mask_bits=63 result=checked
LEVER aggregate-cache result=replaced-by-residue reason=modular-projection
LEVER carry-certificate result=replaced-by-residue reason=modular-projection
LEVER hoist result=replaced-by-residue reason=modular-projection
```

Contract check, run twice (through `lever_report.sh` and directly):

```
LEVER_CONTRACT liveness fires=1 skips=0 min=1 max=1
LEVER_CONTRACT frame fires=17 skips=0 min=17 max=none
LEVER_CONTRACT supersede fires=10 skips=0 min=1 max=none
LEVER_CONTRACT aggregate-cache fires=0 skips=1 min=0 max=0
LEVER_CONTRACT carry-certificate fires=0 skips=1 min=0 max=0
LEVER_CONTRACT hoist fires=0 skips=1 min=0 max=0
LEVER_CONTRACT selector-fold fires=0 skips=0 min=0 max=0
LEVER_CONTRACT borrow fires=1 skips=0 min=1 max=1
LEVER_CONTRACT modular-projection fires=1 skips=0 min=1 max=1
LEVER_CONTRACT_OK task=arm.bignum_sub_p25519.BIGNUM_SUB_P25519_CORRECT
DIRECT_RC=0
```

The `xl` report's missing `modular-projection` line is therefore **stale**, not a silent skip. The
contract stays as sealed; it is now known to pass on a real artefact, which is what makes it evidence.

## 4. New measurement question (recorded, not assumed)

Does any *other* generated add route have a non-zero `C`? The eight `bignum_add_*` tasks span five
widths and two architectures; this ledger covers `arm.bignum_add_p25519` only. Until that is measured,
the additive-carry certificate has no measured target at all.

## 5. Verification performed by the orchestrator

```
git status --short                                        -> empty
grep -m1 '^STAMP_INFERENCES' add artifact                 -> 3341180
parse_gen.awk # PHASE                                     -> PRE 1498061, A 1795, B 504346, C 0, D 85882, E 1251096
grep -m1 '^STAMP_INFERENCES' sub artifact                 -> 2180194
target/debug/lever_contract <sealed> <sub artifact>       -> LEVER_CONTRACT_OK, DIRECT_RC=0
```

## 6. Not established

- No additive certificate exists; this receipt removes an assumption, it does not add a result.
- Other widths' `C` buckets are unmeasured.
- `INT_RING` and `bridge:algebra-arith` are located by phase markers, not yet attributed to individual
  calls.
