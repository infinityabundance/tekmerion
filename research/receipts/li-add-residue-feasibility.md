# LI — the additive residue certificate: feasibility result is negative, and one measurement is now open

- **Date:** 2026-11-29
- **Branch:** `staging`, HEAD `aaa4d3f`; tree clean. Work confined to `.bench/p4/`; no tracked file
  touched. Five builds, one at a time, capped; no cap fired.
- **Outcome:** **no measured saving.** The replacement compiles and reaches the proof, then aborts with
  `Failure("solve_goal: Too deep")` before any stamp or statement check. The result also corrects two
  beliefs: `INT_RING` is not one close, and the proposed flag lemma was false as stated.

## 1. `INT_RING` is 288 invocations, not a call site

Verified from the phase artifact:

```
grep -c 'G:INT_RING:flat-start'  -> 284
grep -c 'G:INT_RING:agg-start'   -> 4
```

284 are `bridge_flat_conv` canonicalisations (`prove(mk_eq(tm, flat), CONV_TAC INT_RING)`) and 4 are
`bridge_chain_aggregate` ring identities. The 545,616 bucket is therefore the cost of a **canonicalisation
pass**, not of one decision procedure. “Replace the `INT_RING` call” is not a well-defined edit, and the
direct-residue idea has to replace the *canonicalisation strategy*, not a single tactic.

## 2. The goal a certificate must actually close

Surviving from the last build (`.bench/p4/dropin/arm/curve25519/bignum_add_p25519.correct`):

```
ADD_RESIDUE_FAIL Failure("solve_goal: Too deep") goal=
((val m_0 + 2 EXP 64 * val m_1 + 2 EXP 128 * val m_2 + 2 EXP 192 * val m_3) +
 val n_0 + 2 EXP 64 * val n_1 + 2 EXP 128 * val n_2 + 2 EXP 192 * val n_3) MOD
57896044618658097711785492504343953926634992332820282019728792003956564819949 =
val (if ~carry_s13 then sum_s3 else sum_s10) + ...
```

with the eight integer accumulator equations (`2^64·carry + sum = …`) in the context. The modular step
is *not* what `INT_RING` discharges; `INT_RING` only canonicalises its operands.

## 3. The flag lemma was false as proposed — a real correction

Proposed (and wrong):

```
!A B S E (b:bool) (c:bool).
   A + B + E * bitval b = S + E * bitval c /\ S < E
   ==> (c <=> E <= A + B + bitval b)
```

Counterexample: `A = B = S = 0`, `E = 2`, `b = c = T` satisfies the antecedent (`0 + 0 + 2 = 0 + 2`)
and falsifies the conclusion (`2 <= 1`). The incoming carry is one unit, not a whole radix.

Corrected form (verified as a lemma in the probe):

```
!A B S E (b:bool) (c:bool).
   A + B + bitval b = S + E * bitval c /\ S < E
   ==> (c <=> E <= A + B + bitval b)
```

This is the additive counterpart of `SUB_FLAG_ARITH` and it matches the identity
`M + N + b = S + R·c` the plan is built on.

## 4. The chain telescope already exists

`CARRY_CHAIN_ADD_STEP` (`tools/bridge.ml:5150`), `CARRY_CHAIN_ADD_BASE` (5163), `ADD_ACC_NUM_0` (5233)
and `ADD_ACC_NUM` (5242) already implement the additive chain fold; `BRIDGE_CARRY_CONSERVE_TAC` folds
with them. Only the flag lemma and the residue close were missing, so the certificate is smaller than
the plan assumed — and correspondingly less of the 545,616 is reachable by it.

## 5. Where it failed

```
Fatal error: exception Failure("solve_goal: Too deep")
```

`ARITH_TAC` cannot telescope the four limb equations at `2^64 … 2^192` coefficients
(`linear_ineqs: no contradiction`), and the explicit conditional split then overflows the goal solver.
The mathematics is not the blocker: every lemma proves. The blocker is that HOL Light's arithmetic
cannot carry the 256-bit chain and the conditional close in one step.

**Next experiment (queued):** fold each chain explicitly with `CARRY_CHAIN_ADD_STEP` to get
`M + N = S + 2^256·c8` and `S + (2^256 − p) = S' + 2^256·c13`, apply the corrected `ADD_FLAG_ARITH`,
then close each branch with `MOD_LT` / `MOD_UNIQ` rewrites instead of one `ARITH_TAC` at 256-bit
constants. That is a new mechanism and needs a fresh build budget.

## 6. One claim is **not** accepted, and is being re-measured

The probe reported a baseline of **3,043,006** strict inferences for `--mode answer`, i.e. 298,174 below
the published 3,341,180, and suggested the difference is the CSAT library source embedded by the phase
emission. That is **not established**:

- the artefact was overwritten by the failed build, so the number cannot be re-read from disk;
- `--mode answer` with an algebraic tactic takes `inlined_answer_solver_free`, which is a **different
  assembly** (161,914 bytes for `p25519` add, against 360,815 for a CSAT answer), not merely a different
  stamp;
- the reported `STAMP_INF_BEFORE 67,646,907` is identical to the phase run's, which is inconsistent
  with omitting a library unless the omitted proofs are not in the pre-task load.

If it is real, the official solver-free answers are *cheaper* than the published matched numbers — which
would strengthen every cost claim and could make add an equal-backend win. If it is an assembly
artefact, publishing it would be wrong. It is therefore **open**, and a clean measurement is the next
task: emit the solver-free answer, assemble with `--stamp`, record `STAMP_INF_BEFORE`/`STAMP_INFERENCES`/
`STATEMENT_OK` for add/sub/neg, and compare against the phase assembly under the same L7.

## 7. Verification performed by the orchestrator

```
git status --short                        -> empty
grep -c 'G:INT_RING:flat-start'           -> 284
grep -c 'G:INT_RING:agg-start'            -> 4
CARRY_CHAIN_ADD_STEP / ADD_ACC_NUM        -> present at 5150/5163/5233/5242
surviving .correct tail                   -> ADD_RESIDUE_FAIL … solve_goal: Too deep
answer sizes                              -> p25519 161,914 vs p256 360,815 (different assemblies)
```

## 8. Not established

- No additive residue close; no theorem; no cost change.
- Whether `--mode answer` is 298,174 cheaper under matched-session accounting. Do not cite 3,043,006 or
  1,546,409 until the clean measurement lands.
