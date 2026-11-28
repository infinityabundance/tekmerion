# XXXIX — two-sided borrow certificate: 4,050 inferences replace 258,897

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `8d78ea3`
- **Status:** **feasibility probe**, not yet shipped. The tactic text used is scratch; the result is a
  measured, kernel-checked proof with `STATEMENT_OK`.
- **Verdict:** the early borrow characterisation drops from **258,897** (generated transplant) /
  **293,158** (human path) to **4,050** inferences (**64×** smaller). The sub proof becomes
  **task-only 683,298**, i.e. **0.5325× the human proof** and **0.6891× the human proof on the same
  Tekmerion engine**. This is the first place where a generated decision procedure is *cheaper* than
  the human proof's, not merely parameterised from it.

## 1. Measured

| | baseline (generated) | certificate | human |
|---|---:|---:|---:|
| characterisation block | **258,897** | **4,050** | 293,158 |
| task-only (`MATCHED_TASK`) | 938,444 | **683,298** | 1,283,174 |
| strict `STAMP_INFERENCES` | 2,435,041 | **2,179,895** | — |
| L7 | 1,496,597 | 1,496,597 | — |

- Block: **1.38 % of the human path (72.4×)**, **1.56 % of the generated transplant (63.9×)**.
- Against the pre-registered targets: **31.96× inside < 129,449 (2×)**, **12.78× inside < 51,779
  (5×)**; also inside the human-based < 146,579 / < 58,632.
- Task-only saving **−255,146 (−27.19 %, 0.7281×)**. Versus human 1,283,174: **0.5325×**; versus
  human-on-Tekmerion 991,532: **0.6891×**.
- Deterministic: three plain builds, one phase build and the instrumented build all return 4,050 /
  2,179,895. `STATEMENT_OK task=arm.bignum_sub_p25519 aconv=1 hyps=0 axioms=3` every time. The
  `08→09→12` deltas are byte-identical to the baseline: the rest of the proof, residue close
  included, closes unchanged.

**Accounting note.** The bracket undercounts the human block by 299 because the replaced tactic term
is built eagerly: its `GSYM REAL_OF_NUM_ADD/MUL/POW` (78, confirmed by a control build adding exactly
those three) plus other rule values (221) are charged before the first mark. The true comparison is
**259,196 → 4,050**.

## 2. The certificate

Block replacement (one line in the scratch answer):

```
csat_mark "07 rewrite" THEN
SUBGOAL_THEN `carry_s8 <=> m < n` SUBST_ALL_TAC THENL
 [BRIDGE_EARLY_BORROW_TAC; ALL_TAC] THEN
```

`BRIDGE_EARLY_BORROW_TAC` is `BRIDGE_CMP_FLAG_TAC` (bridge §9c) with its modulus/`FLAG_LE` tail
removed, plus a reconciliation:

1. scan the `SBC` accumulator pattern, convert via `SBC_ACC_NUM[_0]`, extract the subtraction pattern;
2. order the chain by borrow-in and fold with `CARRY_CHAIN_SUB_STEP` / `CARRY_CHAIN_SUB_BASE`;
3. the only bound: `BIGNUM_BOUND` instantiated at the discovered limb count;
4. the two-sided certificate `SUB_CHAIN_FLAG` applied to `M + R·b = N + S`, `S < R`, discharged by
   `SUB_FLAG_ARITH` (`A + E·bitval cf = B + S ∧ S < E ⇒ cf ⇔ A < B`) as a **kernel lemma** — one
   case split, no `DECARRY_RULE`, no `BOUNDER_TAC`, no per-use `INT_ARITH_TAC`;
5. reconcile `bignum_of_wordlist xs ↔ m`, `ys ↔ n` (`BIGNUM_OF_WORDLIST_CONV` + `ARITH_TAC`).

The framework already proves `SUB_CHAIN_FLAG` and `SUB_FLAG_ARITH` over `:num`; the probe found them
rather than rebuilding them. Cost split: **2,798** of the 4,050 is the bignum reconciliation,
**1,252** the certificate.

## 3. What is discovered

Nothing in the route uses 64, 256, 19 or `p25519`. The chain order is discovered from the borrow-in
structure; the weight is `R = 2^(64·LENGTH xs)`; the bound comes from the limb count; the two-sided
split is the lemma's, not a tactic's. The reconciliation is the one ad-hoc part (currently `ARITH_TAC`
on `bignum_of_wordlist` equalities) and must be parameterised.

## 4. To ship it

1. Add `BRIDGE_BORROW_FLAG_TAC` to `tools/bridge.ml` (not scratch), keeping the ADC branch for
   addition and the generic scanner.
2. Parameterise the `bignum_of_wordlist ↔ m/n` reconciliation; no fixed variable names or indices.
3. Point the emitter at it for the sub shape, preserving the old route as the fallback.
4. Re-record; verify `sub` and no regression on `add`/`neg`; then measure the same certificate on
   addition (top carry `p ≤ m+n`) and negation (zero test `n = 0`), which is the `P1a` arithmetic-parity
   target.

## 5. Integrity

- `git status --short` empty; no tracked file touched; no commit/tag/branch.
- `.bench/human-baseline` manifest identical; `.bench/dropin` proof restored to `bc54029e…`;
  `framework_check.sh hashes` → `UPSTREAM_UNCHANGED 1`.
- Twelve builds, all `tools/cap.sh 12G -- make -j1`, sequential, cap never raised (peak ≈ 1.8–2.0 GB);
  68 GB available before, 71 GB after. Artefacts `.bench/xxxix-borrow/`.

## 6. One-line verdict

```
BORROW CERT: char 258,897 (generated) / 293,158 (human) -> 4,050 (64x smaller); sub task-only 938,444 -> 683,298 (0.5325x human, 0.6891x human-on-Tek). SUB_CHAIN_FLAG + SUB_FLAG_ARITH kernel lemmas; discovery, no Curve25519 literals. Probe, not shipped. Next: BRIDGE_BORROW_FLAG_TAC in bridge.ml, then add/neg.
```
