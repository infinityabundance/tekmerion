# XCII.24 — de-porting `arm.bignum_mul_4_8`

- **Date:** 2026-12-02
- **Branch:** `staging`, base commit `48f89ae`
- **Task:** `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT`
- **Result:** still **`OK`** at the unmodified official evaluator (original
  statement, `--mode answer`, one task per run, capped), and the verbatim-span
  detector reports a **largest own-upstream run of 9** (< 15), so the task is
  **`structural`**. Ledger `provenance` cell changed `ported` → `structural`;
  counts `93/28` → `94/27`.

Nothing under `.bench/s2n-bignum-bench/` (problem, setup, evaluator) was edited;
no object file is committed; no fixture changed; shared bridge files
(`tools/bridge_signed.ml`) are byte-identical to the base tree.

## 1. The 213-line span, classified

The detector's **pre-de-port** longest run (own run 213) was the entire emitted close, answer
lines 4–250, matched verbatim against
`.bench/s2n-bignum/arm/proofs/bignum_mul_4_8.ml` lines 254–500 — i.e. the whole
staged upstream proof: the two 32-bit `umull` assemblies with their
"retrofitted insertion" congruences, the low/high 2x2 blocks, the
sign-magnitude difference pair, the `H' = H + L_hi` add, the middle product, and
the `(1 + 2^128)(H'::L) + 2^128 (x_hi-x_lo)(y_lo-y_hi)` recombination. The
**pre-de-port** second-longest run (foreign, 59) was the sign-magnitude
difference block shared with the curve proofs (`edwards25519_*`,
`secp256k1_*`).

**Classification: (a) target-specific staged text, not a generic tail.** Every
data token (`x_*`, `sum_s*`, `carry_s*`, `q0..q3`, block boundaries) is
generated from the decoded plan, but the tactic script had been arranged
exactly as the upstream human proof, so the normalised lines coincided. The
foreign 59-line run was the same staged difference block, which is why it had to
be rewritten as well as the own-target text.

**Current (post-de-port) detector figures** — these, not the historical 213/59,
are what `xcii22-provenance-audit.json` now records. Generated from the JSON by
`tools/provenance_figures.sh`, not hand-copied:

```
$ tools/provenance_figures.sh arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT
  provenance:       structural
  own_upstream:     arm/bignum_mul_4_8.ml
  own_run:          9
  other_file:       arm/bignum_invsqrt_p25519.ml
  other_run:        9
  nontrivial_lines: 279
```

So the 59-line foreign run was correct **before** de-porting and is not a
current reading; the current foreign run is 9. The rewrite in §2 removed the
shared block that produced 59.

## 2. What was replaced

Only the Karatsuba-product close in `src/tools/emit.rs`
(`KARATSUBA_MUL_CLOSE` removed; `karatsuba_mul_tactic(plan, exec, backend,
spec)` generated) and one plan field in `src/tools/shape.rs` changed. All
simulation boundaries, accumulate subsets, step names, registers and wordlists
are read off `plan` (`lo`/`hi`/`diff_x`/`diff_y`/`sign_step`/`aug`/`mid`/
`final_*`); nothing is keyed on the task id, object length or operation.
The emitted body calls no upstream proof helper (`lemma0`, `lemma1`, `lemma2`,
`KARATSUBA12_TAC` do not appear).

- **32-bit `umull` assembly (2 insertions).** Each 64x64 product the block
  assembles from three 32x32 `umull`s is a generated congruence modulo `2^128`
  between the assembled word pair and the operand product. It is discharged by
  `BRIDGE_UMULL32_LIFT` and a **local, kernel-checked** `lsl #32` law
  `tekmerion_shl32_mod` proved in the answer itself by
  `REWRITE_TAC[GSYM MOD_MULT2] THEN ARITH_TAC` (0 hypotheses), then
  `BRIDGE_WORD_SPLIT32` for the 32-bit halves. The assembly's accumulator
  relations are dropped after the assertion, so the two words become the
  abstract 64x64 product; the upstream `SPEC_TAC` replay of instructions is not
  reproduced.
- **Low block, high block, middle product.** Generated block identities
  (`2^128 p_hi + p_lo = A*C`, `p_mid = B*D`, `&xmag*&ymag = &(middle words)`)
  closed by `BRIDGE_KARATSUBA_PRODUCT` (0 hypotheses) over the accumulator
  conjunction. The plan records that the middle block's first limb is the low
  half of a `mul` step, so it is named `mullo_sN` (new `low_word_is_mul` field).
- **Sign-magnitude difference.** Each factor `&minuend - &subtrahend =
  (-1)^bitval carry * &magnitude` is derived from the decoded borrow chain via
  `FLAG_FROM_CARRY_LT`; the combined sign is `BRIDGE_SIGN_REGISTER`. The two
  factor facts are local to the product subgoal, and the mask rewrites
  (`BRIDGE_SIGN_MAGNITUDE_DIFF`/`BRIDGE_SIGN_REGISTER`) are applied after each
  2x2 block simulation, including the middle one. This removes the 59-line
  block shared with the curve proofs.
- **`H' = H + L_hi`.** Generated `CONG_IMP_EQ` identity over the augment's own
  output words and the previously established low-block high half.
- **Recombination.** The final `(1+B)(p_lo + B p_hi_lo + B^2 p_hi_hi) +
  B(B-A)(C-D)` statement is generated from the plan's words and closed with
  `REAL_RING` over the block identities; the remaining accumulator discharge is
  `DESUM_RULE`/`DECARRY_RULE`/`REAL_INTEGER_TAC`, as in every close in this
  framework.

No block had to be left ported. The close remains *staged* (two 32-bit
abstraction points plus the five block identities) because that is the decoded
shape of the object, not because of the upstream text: the staged boundaries
are exactly the plan's `asm_step`/`out_step` fields.

## 3. Official evaluation (unmodified evaluator, one task per run)

`free -g` before the run: 84 GB available; disk 176 G free. Fresh single-task
work dir, `combine-answer-and-setup.py <dir> 1`, capped run:

```
arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT: syntactic check PASSED
cap.sh: group=2738017 rc=0 sampled_group_peak_rss_kb=925556 max_process_vmhwm_kb=850636
PROFILE arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT 3.295 OK
```

Judge file: `OK`. No cap fired (well under the 12 G per-process limit).

## 4. Detector re-run

Live sweep over all 121 accepted answers with the current tree
(`TEKMERION_REAL_OBJECTS=1 … real_objects_audit_matches_the_ledger`), verbatim
line for this task:

```
provenance arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT ledger=structural decided=structural own_run=9 other_run=Some(9) own=arm/bignum_mul_4_8.ml
```

- **own run = 9**, **other run = 9** (`arm/bignum_invsqrt_p25519.ml`), both
  `< VERBATIM_THRESHOLD (15)` → `structural` (not `mixed`: the foreign run is
  not strictly longer).
- The remaining 9-line run is the generic bound-then-`DESUM` fragment
  (`CONJ_TAC THENL / MATCH_MP_TAC(REAL_ARITH …) / ASM_SIMP_TAC / REWRITE_TAC /
  CONJ_TAC THEN BOUNDER_TAC`), also found in the curve proofs, with no
  target-specific stage boundary.

Audit counts changed `93 structural / 28 ported` → **`94 / 27`** (still 121;
0 mixed, 0 unknown). `research/receipts/xcii22-provenance-audit.json` was
regenerated by the detector; this task's entry changed
`own_run 213 → 9`, `other_run 59 → 9`,
`nontrivial_lines 218 → 279`, `answer_sha256 609208e3… → b6b40f58…`,
`provenance ported → structural`. Those current numbers are the output of
`tools/provenance_figures.sh arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` (it
reads the JSON), so the prose cannot drift from the audit. The pinned count
assertions in `tests/provenance_span.rs` and `tests/axis_a_ledger.rs` were
updated `93/28 → 94/27`. This is not a threshold change: `VERBATIM_THRESHOLD` is
still 15 and no detector logic changed.

## 5. Validation (verbatim)

```
cargo test --offline --test provenance_span               6 passed; 0 failed
cargo test --offline --test axis_a_ledger                 6 passed; 0 failed
cargo clippy --offline --all-targets -- -D warnings       Finished; no diagnostics
cargo test --offline                                      rc=0 (all suites)
```

`cap.sh` accounting for these runs:

```
cap.sh: group=2730336 rc=0 sampled_group_peak_rss_kb=1027060 max_process_vmhwm_kb=495572   (clippy)
cap.sh: group=2730985 rc=0 sampled_group_peak_rss_kb=0       max_process_vmhwm_kb=0        (provenance_span)
cap.sh: group=2731039 rc=0 sampled_group_peak_rss_kb=129308  max_process_vmhwm_kb=140004   (axis_a_ledger)
cap.sh: group=2731171 rc=0 sampled_group_peak_rss_kb=3584768 max_process_vmhwm_kb=1209744  (full cargo test)
```

## 6. Non-regression (sampled hashes, unchanged)

Emitted with the current tree; hashes equal the XCII.22/XCII.23 audit entries:

| task | SHA-256 |
|---|---|
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | `963e8e89be0ea7f2f6de82d2540d40d78f0042e93ebc6b09ac5227415dc06f27` |
| `arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | `8439a51a636f659ae881406ab35214bebc2ab0fa49c4983df2e0f745fd2077c6` |
| `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | `5f6aeb2e2a63bcd5210bab5096ef7dfab9dd91372efacd516a7746e6ac42dc9b` |

New `arm.bignum_mul_4_8` answer SHA-256:
`b6b40f58cb969e0b13ea9510f01165c3cff1f1a6412e89f0b7202fc9be8aaa3c`.

The `lsl #32` law is proved locally in the answer (a `let … = prove(…,
ARITH_TAC)`), not added to `tools/bridge_signed.ml`, precisely so that answers
which inline that shared file (the two squares above) remain byte-identical.

## 7. Residual, stated plainly

The close is no longer a port, but it is not block-free: it still proves the
2-way Karatsuba product by the five block identities the object computes
(`L`, `H`, `|l-h|` factors, `H'`, `M`) and recombines them. Those identities
are the mathematics of the decoded route; the difference is that every block is
now generated from the plan and closed by a kernel-checked certificate
(`BRIDGE_KARATSUBA_PRODUCT`, `BRIDGE_SIGN_REGISTER`, `BRIDGE_UMULL32_LIFT`,
`BRIDGE_WORD_SPLIT32`, plus a local `ARITH_TAC` lemma), with no ≥15-line run
against any upstream ARM proof.

## 8. Inference profile (XCII.26)

The contiguous-text detector cannot see a renamed port; the kernel's inference
profile can. Measured with the same stamped kernel and the same
`STAMP_INF_BODY` scope as the human baseline (the upstream proof with only the
`_CORRECT` tactic replaced by this answer; setup and `_SUBROUTINE_CORRECT`
kept). Full detail in `research/receipts/xcii26-inference-profile.md`.

| | human body | generated body | absolute Δ | ratio |
|---|---:|---:|---:|---:|
| `arm.bignum_mul_4_8` | 11 550 253 | **12 786 347** | +1 236 094 | **1.107019** (+10.70%) |

Classification: **clearly different** (outside the 5% near-identical bar, and
larger, not smaller). The extra inferences are the inlined certificate proofs
(`BRIDGE_*`, the `REAL_RING` recombination, the local `tekmerion_shl32_mod` law)
and the explicit per-goal congruence close.

**Solver status:** none. The applied tail contains no `CSAT_TAC`,
`BRIDGE_CSAT_TAC`, `CSAT_PROVE`, `CSAT_REFUTE`, `LRAT`, `cadical`, `MESON_TAC`
or `METIS`; it uses `REAL_RING`, `ARITH_TAC`, `REAL_INTEGER_TAC`,
`BOUNDER_TAC` and `TEKMERION_ARM_ACCSTEPS_TAC` (simulation).
