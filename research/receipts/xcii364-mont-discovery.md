# XCII.364 — the final Montgomery bridge: positional factoring, modulus
# recognition, and the ratio-`B` outer weighted sum (T11.56.3.2 / T11.58.5.4)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `223315b`), no branch/commit/push.
- **Target:** the **development-exposed** analogue
  `arm.bignum_montredc.BIGNUM_MONTREDC_CORRECT`, object
  `.bench/s2n-bignum/arm/generic/bignum_montredc.o`
  (sha256 `34eaad99d5a0fde9d30587511826233f0ea58cfb76edf5108d5372deee5ae412`).
  This is **not** one of the 12 sealed targets. **No sealed target was read,
  probed, constructed or emitted for.** `TODO.md` and `research/axis-a/**` are
  untouched.
- **One-line result:** the named final bridge is implemented generically
  (no routine/register/task key, no hand-written invariant). On the real decoded
  pipeline a candidate now **emerges**: the inner positional product
  `Σ_k B^k (d·m_k)` factors to `d·N` with `N = Σ_k B^k m_k` recognised as the
  **modulus**, and the per-pass contribution sums over the decoded outer loop to
  `N·Q`, `Q = Σ_p B^p d_p`. `introduce_weighted_sum` reads `N` as the coefficient
  and proposes `N·Q`. A new generic kernel lemma, `MONT_OUTER_FACTOR`
  (`Σ_k w_k·(c·f_k) = c·Σ_k w_k·f_k`), is proved with `hyps=0`, stamp
  `[1; 2; 3]`, `===MONTREDC_FOLD_OK===`. **Still not a complete Montgomery
  proof:** the discovered object is the `n·Q` component (with `n := N`); the
  `Z + W·C = X` boundary is not assembled from decoded atoms, so no end-to-end
  invariant is claimed and no sealed target is touched.

## 0. Resource record

`free -g` before the kernel and test/lint runs (`available` 100 GB ≥ 3 × 12 GiB):

```
               total        used        free      shared  buff/cache   available
Mem:             125          24          89           0          10         100
Swap:            125          21         104
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 126G 91%` (≥ 3 GB free throughout). Every
allocating command ran through `tools/cap.sh`, one process at a time: `8G` for
`cargo test`, `12G` for `cargo clippy` and the kernel proof. Kernel peak:
`sampled_group_peak_rss_kb=242864 max_process_vmhwm_kb=231168`.

## 1. What was added (generic)

### 1.1 Distributive factoring + modulus recognition (`fold.rs`)

`factor_positional_products(relation, memory, bound) -> Result<FactoredProducts, FoldRefusal>`
rewrites every positional product `Σ_k B^k (c · m_k)` to `c · Σ_k B^k m_k`:

- a product summand is a `WeightedPartialSum` whose body is `Mul(StateRead, StateRead)`;
- the **indexed factor** `m_k` is the factor whose name equals a decoded
  [`MemoryRole::Load`] destination whose `index` is the fold counter (the inner
  loop reloads it each pass); the **invariant cofactor** `c` is the other factor;
- the modulus positional sum `N = Σ_k B^k m_k` is built with the existing
  `positional` representation (decoded load role, not a name);
- two varying factors are refused `NonConstantCofactor`; a product with no
  indexed factor is refused `NoIndexedFactor`.  `FactoredProducts` records every
  `FactoredModulus { cofactor, modulus, load, coefficient }`.

### 1.2 Ratio-`B` outer weighted summation (`fold.rs`)

`sum_outer_weighted(factored, outer, outer_index) -> Result<OuterWeightedSum, FoldRefusal>`
turns the single per-pass contribution `N·d_p` into the outer-weighted residual
term `N·W·d` with the existing [`ExponentialGhost`] `W = B^{outer_index}`, and
the existing [`WeightedSumGhost`] `Q = Σ_p B^p d_p`.  The modulus `N` is the
coefficient `introduce_weighted_sum` reads; the proposal is `N·Q`.  No
contribution, or more than one, is refused (`MissingContribution` /
`AmbiguousContribution`).  The multiplier and the modulus come from the factored
relation; the index and bound come from the decoded outer `LoopBound`.

### 1.3 Kernel check (`tools/montredc_check.ml`)

`MONT_OUTER_FACTOR`:

```
!c w f n.  nsum {k | k < n} (\k. w k * (c * f k)) = c * nsum {k | k < n} (\k. w k * f k)
```

Proved by induction on `n` (`NSUM_CLAUSES_NUMSEG_LT` + `NUM_RING`).  With
`w p = B^p`, `c = N`, `f p = d p` it is exactly the discovered `N·Q`
factoring.  It is the generic constant-factor law, not a Montgomery-specific
identity; `MONT_FOLD_N` already carries the inner-index instance
(`d * nsum ... m`) and is unchanged.

## 2. The real pipeline, end to end (verbatim `--nocapture`)

```
factored inner fold: 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + x9@0*nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k)
modulus N = nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) ; cofactor d = x9@0
outer composed relation: x10@2 + B*x14@2 = x10@0 + x14@0 + c0 + x13@0
outer region bound: counter=X7 direction=Up extent=X5
outer weight W index = X7 ; Q = nsum {i | i < X5} (\i. 2 EXP (64 * i) * x9 i)
outer weighted residual N*W*d:  = W*x9@0*nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k)
DISCOVERED coefficient N = nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k)
DISCOVERED correction N*Q = Q*nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k)
PARAMETERISED shape (Z/C/X placeholders): Z + C*W = X + Q*nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k)
```

Reading the run:

- The inner product is factored: `Σ_k B^k (x9·x13_k)` → `x9@0 · N`, and the
  load role's base is the decoded modulus array `X4` (asserted distinct from the
  destination array `X1`), so `N = Σ_k B^k m_k` **is** the positional modulus.
- The outer region bound decodes from the outer counter `X7` (`extent X5`).
- The outer weighted sum introduces `W = B^{X7}` and `Q = Σ_{i<X5} B^i·x9_i`.
- `introduce_weighted_sum` reads the coefficient `N` from `N·W·d` and proposes
  **`N·Q`**.

## 3. Is the candidate `Z + W·C = X + n·Q`? — partly, and stated precisely

The discovered form is

```
N · Q,    N = Σ_k B^k m_k (the modulus),    Q = Σ_p B^p d_p.
```

This **is** the `n·Q` component of the proposed invariant with `n := N` (the
modulus).  The `Z + W·C = X` boundary is **not** discovered as concrete atoms:
the last line above is the parameterised helper with `Z`/`C`/`X` as placeholders,
and the outer composition relation it would complete is the decoded
`x10@2 + B·x14@2 = x10@0 + x14@0 + c0 + x13@0`.  That boundary carries a
cross-weighting (`B·x14@2` on one side, unit `x14@0` on the other) which the
simple `Z + W·C` template does not directly consume, so calling the whole
invariant "discovered" would overstate it.  The honest statement: **the
correction `N·Q` is discovered; the boundary assembly is not.**

## 4. Kernel check (verbatim)

Command (one process, capped):

```
$ free -g   # available 100 GB
$ tools/cap.sh 12G -- sh -c 'cat tools/montredc_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
```

Result:

```
MONT_DIVMOD hyps=0 stamp=[1; 2; 3]
MONT_STEP hyps=0 stamp=[1; 2; 3]
MONT_CARRY_BOUND hyps=0 stamp=[1; 2; 3]
MONT_FOLD_N hyps=0 stamp=[1; 2; 3]
MONT_OUTER_FACTOR hyps=0 stamp=[1; 2; 3]
===MONTREDC_FOLD_OK===
cap.sh: group=3045637 rc=0 sampled_group_peak_rss_kb=242864 max_process_vmhwm_kb=231168
```

`MONT_OUTER_FACTOR` closes with no hypotheses and the standard axiom mask.  It is
the directly derived check of the factoring bridge that produces `N·Q`; it is
**not** a proof of the full boundary invariant, and `MONT_FOLD_N` is unchanged.
No cap fired.

## 5. What remains / what is *not* claimed

- **Not a complete Montgomery proof.** The outer boundary `Z + W·C = X` is not
  assembled from decoded atoms.  The next precise obstruction is the outer
  accumulator's cross-weighted boundary: the outer loop carries its value through
  the destination **array** (`ldr`/`str` at `[X1, …, lsl #3]`), so a register
  telescope cannot sum the per-pass `x14` boundary without the memory-array
  recurrence; and the fold's exit contributes `B^{X0}·x10@X0` while the outer
  body reads the same atom unweighted.  Connecting these needs a memory-array
  transition (the `OuterLoopContract` / `MemoryElement` route) fed by the folded
  contribution, and a consistent choice of the positional weight on the carry
  registers.
- **Exposed analogue only.** `arm.bignum_montredc`; no sealed target was read,
  probed, constructed or emitted for.  No test named `sealed_*` was run.
- **No hand-encoded invariant.** The factoring and the `N·Q` form are produced
  from the decoded fold relation and roles; the only `Z + W·C = X + n·Q` text is
  the parameterised helper, labelled with placeholders.

## 6. Tests and lint (verbatim; previous step — current runs are in §8)

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 109 passed; 0 failed; 0 ignored

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery --test tools_arith_derive
xcii364_mont_discovery: 9 passed; tools_arith_derive: 138 passed; 0 failed

$ tools/cap.sh 8G -- cargo test --offline --test tools_derive --test tools_emit \
    --test xcii220_accumulator --test xcii229_accumulator_certificate \
    --test xcii264_accum_general --test xcii254_accum_standalone
32 / 18 / 2 / 4 / 2 / 2 passed; 0 failed

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
rc=0
```

New tests this step (all under `arith_derive::fold` unless noted):
`a_positional_product_factors_out_its_invariant_cofactor`,
`a_non_constant_cofactor_is_refused`,
`a_product_without_an_indexed_factor_is_refused`,
`the_outer_ratio_b_sum_forms_n_times_q`,
`an_outer_sum_without_a_contribution_is_refused`, and the end-to-end
`the_factoring_and_ratio_b_outer_sum_yield_the_candidate` in
`tests/xcii364_mont_discovery.rs`.

## 7. Files changed (previous step)

```
$ git --no-pager diff --stat
 research/receipts/xcii364-mont-discovery.md | 368 +++++++++++++++++++-------------------------
 src/tools/arith_derive/fold.rs              | 397 +++++++++++++++++++++++++++++++++++++++++++++++-
 tests/xcii364_mont_discovery.rs             | 174 ++++++++++++++++++++-
 tools/montredc_check.ml                     |  27 ++++
 4 files changed, 750 insertions(+), 216 deletions(-)
```

Only `src/tools/arith_derive/fold.rs`, `tests/xcii364_mont_discovery.rs`,
`tools/montredc_check.ml` and this receipt changed.  `TODO.md`,
`research/axis-a/**` are untouched.  No commit.

## 8. T11.59.5.4 / T11.59.5.5 — corrected unit-ratio telescope and hardened
weighted-sum ghost

This section records the follow-up only; the material above is the earlier
XCII.364 result and is left in place.

### 8.1 The defect and the exact rule (`fold.rs`)

`sum_weighted_fold` treated a unit-ratio carried pair inside the radix-weighted
sum as `a_N − a_0`.  That is the unweighted rule.  For the weighted sum the exact
expansion (N ≥ 1) is

```
Σ_{i=0}^{N-1} B^i (a_{i+1} − a_i)
    = B^{N-1} a_N − a_0 − (B−1) Σ_{i=1}^{N-1} B^{i-1} a_i.
```

Minimal counterexample: `B=2`, `a=[0,1,2]`, `N=2` gives `1·(1−0) + 2·(2−1)=3`,
while `a_N − a_0 = 2`.

The implementation now derives the exact ratio `rho = −after / before` (exact
polynomial division in `Z[B]`) and emits the general identity

```
Σ_{i<N} B^i (c1·a_{i+1} + c0·a_i)
    = c0·(a_0 − B^N·a_N + (B−rho)·Σ_{i<N} B^i·a_{i+1}),   c1 = −rho·c0
```

(`P = Σ_{i<N} B^i·a_{i+1}` is the existing typed `WeightedPartialSum` of the
after-version.  The renderer strips SSA versions, so its text shows `a k`; the
typed `StateRead` keeps `a@1`, so it is distinct from `Σ B^i·a_i` and the test
asserts that distinction.)  For `rho = B` the `(B−rho)` term vanishes and the old geometric
ratio-`B` telescope is recovered exactly; for `rho = 1` the correction is
`−(B−1)·P`; for `B = 1` the correction vanishes and the rule collapses to
`a_N − a_0`.  No routine or register name is a key.

### 8.2 Did the discovered Montgomery fold use the wrong rule? — No

The decoded inner fold was re-run.  Its carried bases are `c` and `x10`, both
with `after = −B·before` (`rho = B`); the digit/source pair `x11@2` / `x11@0` is
memory-roled and is summed positionally.  The corrected formula's `(B−rho)` term
is therefore zero on every discovered carried pair: the ratio-`B` branch was
already exact.  The outer `N·Q` path (`factor_positional_products` →
`sum_outer_weighted` → `introduce_weighted_sum`) does not call `sum_weighted_fold`
for telescoping at all; it reads the factored positional product and the modulus.

Consequently **no discovered coefficient or correction changed**: the inner fold
relation is byte-identical to the previous step's `discovered fold` output, and
the discovered `N` and `N·Q` are unchanged.
The only visible change is the ghost identifier, which is now scoped
(`Q_X7_x9_0` instead of the global `Q`) as required by the hardening below; that
is a name, not a mathematical change.  A new test,
`the_decoded_montredc_fold_uses_only_the_ratio_b_carry_rule`, pins this audit.

### 8.3 `WeightedSumGhost` hardening (`weighted_sum.rs`)

- **Non-unit index step refused.** `WeightedSumGhost::new` accepts only `step ==
  1`; a step of 2 (which would need the generic `w_{i+1} = rho·w_i` weight) is
  refused rather than defined by the wrong `B^i` sum.  `step_relation` also
  requires the unit step.
- **Prefix length vs terminal extent.** `prefix_length()` (number of passes) and
  `terminal_extent()` (counter value after the last pass) are separate names;
  with the unit step they coincide.
- **Complete residual / competing monomials.** `introduce_weighted_sum` requires
  exactly one monomial containing both `W` and `q`, and refuses if any other
  monomial mentions either factor.  It no longer returns the first match.
- **Scalar preserved.** The `BasePoly` coefficient of the matching residual term
  is kept in `WeightedSumIntroduction::scalar` and in `correction()`; `-2·n·W·d`
  now proposes `-2·n·Q`, not `n·Q`.
- **Fresh scoped names.** The ghost name is derived deterministically from the
  decoded index and atom (`Q_<index>_<atom>`), so two recurrences do not collide.
- **Exact cancellation certificate.** `ResidualCancellation` records the residual
  term, the correction, the ghost step and the scalar, and `check()` recomputes
  `residual + D(ΔI) + k·step = 0`, i.e. `D_T(I+ΔI) = 0` on the ghost step.
  A changed scalar makes the check fail (tested).

### 8.4 Runs for this task (verbatim)

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 117 passed; 0 failed; 0 ignored; 0 measured; 537 filtered out; finished in 0.02s
cap.sh: group=3171703 rc=0 sampled_group_peak_rss_kb=2343260 max_process_vmhwm_kb=2332184

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=3172341 rc=0 sampled_group_peak_rss_kb=4940400 max_process_vmhwm_kb=2683320

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 138 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s
cap.sh: group=3174726 rc=0 sampled_group_peak_rss_kb=301376 max_process_vmhwm_kb=276804

$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 654 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
cap.sh: group=3174991 rc=0 sampled_group_peak_rss_kb=105800 max_process_vmhwm_kb=88256
```

New tests: `a_true_carried_value_still_telescopes` (rewritten to the weighted
rule), `a_unit_carried_pair_is_not_the_plain_difference` (the B=2 counterexample),
`a_unit_carried_pair_with_unit_radix_is_the_plain_difference` (B=1 special case),
`a_general_ratio_carried_pair_uses_the_weighted_correction` (all in `fold.rs`);
`a_non_unit_index_step_is_refused`,
`a_weighted_sum_separates_prefix_length_from_terminal_extent`,
`the_introduction_preserves_the_residual_scalar`,
`competing_weighted_monomials_are_refused`,
`the_cancellation_certificate_rejects_a_changed_scalar` (in `weighted_sum.rs`);
and `the_decoded_montredc_fold_uses_only_the_ratio_b_carry_rule` (in
`tests/xcii364_mont_discovery.rs`).

Files touched for this task: `src/tools/arith_derive/fold.rs`,
`src/tools/arith_derive/weighted_sum.rs`, `tests/xcii364_mont_discovery.rs` and
this receipt.  `TODO.md`, `research/axis-a/**`, `sum.rs`, `eliminate.rs`,
`ghost.rs` and the sealed targets were not modified.  No branch, commit or push.
The final `git --no-pager diff --stat` is in the run log for this task, not
transcribed here (transcribing it would change the line counts it reports).

## 9. T11.59.5.1/.2/.3/.6/.7 — NSUM_LMUL admission, N in the coefficient ring, and the named outer obstruction

This section is the follow-up requested on `staging` at `ea1e669`; the material
above (XCII.364) is left in place. No sealed target was read, probed,
constructed or emitted for. No commit or push.

### 9.1 `NSUM_LMUL` admitted (T11.59.5.1)

`NSUM_LMUL` is a stamped-image library lemma
(`!f c s. nsum s (\x. c * f(x)) = c * nsum s f`, `Library/iterate.ml`). The
exact weighted positional form is now a checked theorem in
`tools/conservation_check.ml`:

```
NSUM_LMUL_WEIGHTED
  !B c n f. nsum {k | k < n} (\k. B EXP k * (c * f k))
          = c * nsum {k | k < n} (\k. B EXP k * f k)
```

It is proved directly from `NSUM_LMUL` (no new axiom). `MONT_FOLD_DISTRIBUTED`
states the inner Montgomery fold with the product contribution still distributed
(`Σ_k B^k (d·m_k)`), and `MONT_FOLD_FACTOR` is the same statement factored to
`d·(Σ_k B^k m_k)`. In Rust the factoring carries the admitted fact on
`FactoredModulus::justification` (`super::library_fact::NSUM_LMUL_WEIGHTED`), so
the rewrite is not applied silently: `factor_positional_products` records the
theorem id, exact statement and source it relies on.

### 9.2 `N` is a coefficient of `Z[B][N]` (T11.59.5.2)

`BasePoly` was extended from `Z[B]` to `Z[B][N]`: `levels[d]` is the exact
`Z[B]` coefficient of `N^d`. A polynomial with no `N` has one level, so every
existing accessor (`coeffs`, `degree`, `as_constant`, `render`) keeps its
`Z[B]` meaning byte for byte; univariate exact division refuses a
modulus-bearing operand rather than guessing a multivariate quotient. The new
`BasePoly::modulus()` is the indeterminate `N`.

`factor_positional_products` now moves `N` out of the monomial: the factored
term is `d` with coefficient `c·N`, so the monomial stays degree 1. The
outer-weighted residual is `W·d` with coefficient `c·N` — degree 2, inside the
admitted class — instead of the old degree-3 `c·N·W·d`. `introduce_weighted_sum`
reads the scalar `N` from the coefficient and proposes a correction that is the
**degree-1** monomial `Q` with coefficient `N`, i.e. `N·Q` is linear in `Q`.
`weighted_sum_invariant_with_coefficient` builds the coefficient-N candidate.
The generic kernel lemma

```
MONT_OUTER_LINEAR
  !B N d n. N * nsum {p | p < n} (\p. B EXP p * d p)
          = nsum {p | p < n} (\p. N * (B EXP p * d p))
```

is that move checked (`NSUM_LMUL` with `c = N`, `f p = B^p·d_p`).

### 9.3 The real `arm.bignum_montredc` pipeline (verbatim)

The end-to-end test `the_factoring_and_ratio_b_outer_sum_yield_the_candidate`
(`--nocapture`) now prints:

```
factored inner fold: 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + N*x9@0
modulus N = nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) ; cofactor d = x9@0
outer composed relation: x10@2 + B*x14@2 = x10@0 + x14@0 + c0 + x13@0
outer region bound: counter=X7 direction=Up extent=X5
outer weight W index = X7 ; Q = nsum {i | i < X5} (\i. 2 EXP (64 * i) * x9 i)
outer weighted residual N*W*d:  = N*W*x9@0
DISCOVERED coefficient N = -N
DISCOVERED correction N*Q = -N*Q_X7_x9_0
PARAMETERISED shape (Z/C/X placeholders): Z + C*W + N*Q_X7_x9_0 = X
multiplier invariance: X9 defined 1 time(s) before the inner head, 0 writes inside
positional correspondence: store shift -1, reload shift 0, source X8 + X7, block X0
branch path condition: b.hs at 0xe4 skips the source load at 0xe8
inner exit elimination blocked: PositionalWeightMismatch { fold_exit: Value(WeightedBoundary { name: "c@X0", bound: "1 * X0" }), outer_exit: Value(Name("c@X0")), weight: "2 EXP (64 * X0)" }
boundary not assembled: cross-weighting on the inner exit (B^K*atom vs atom), the outer loop-carried frame (Z_p <-> Z_next), and the source prefix remain; the discovered content is N (coefficient) and Q (linear)
```

The exact discovered object is

```
N · Q,   N = Σ_{k<X0} B^k·m_k (the modulus, now a coefficient),
         Q = Σ_{p<X5} B^p·d_p (a degree-1 monomial; N·Q is linear in Q),
         d_p = x9 (the per-pass multiplier).
```

The sign of the coefficient is `-N`: the fold states `+d·N` on its
right-hand side, so the homogeneous residual carries `-N·W·d` and
`introduce_weighted_sum` proposes `-N·Q`. The overall boundary orientation
(whether the assembled target is `Z + W·C − N·Q = X` or
`Z + W·C = X − N·Q`) is therefore **not pinned** until the boundary is
assembled; the structural content (`N` is a coefficient, `Q` is linear) is
independent of that sign.

### 9.4 Outer composition obligations (T11.59.5.6) — what completed and what blocks

- **Multiplier invariance `∀k<K, d_k = d`.** Completed from the decoded writes:
  `multiplier_invariance` counts the writes of the multiplier register before
  the inner head and inside `[head, test]` (via the typed effect model
  `derive::written_registers`). `x9` has one definition before the inner head
  and zero writes inside, so it is constant across the inner loop. This is the
  frame fact the factoring consumes; it is not a repeated register name. A
  write inside refuses `FrameRefusal::ClobberedInside`.
- **Source/destination/shift/iteration positional correspondence.** Completed as
  a typed decode: the store index is `counter − 1` (`store_shift = -1`), the
  reload is at the counter (`reload_shift = 0`), the outer source index is
  `block + outer` (`X8 + X7`), and the block is the inner length `X0`. A store
  or reload index that is not the counter or a decoded `sub`/`add` of it refuses
  `CorrespondenceRefusal`.
- **Branch path conditions around the conditional source load/add.** Completed
  as a typed decode: the forward branch `b.hs at 0xe4` skips the source load
  `ldr x13,[x3,x8,lsl#3] at 0xe8` (and the following `adds`/`adc`). The
  generated composition treats the source add as unconditional; this record is
  the missing premise it would need.
- **Exact coefficient-driven elimination of inner boundary quantities.** The
  mechanism is implemented (`eliminate_inner_exit`): a unit-coefficient solve of
  the outer relation removes an exit exactly, and its sibling's term cancels.
  It is **blocked on this fold**, precisely:

  > The fold states the inner exit at positional weight `B^X0`
  > (`ValueTerm::WeightedBoundary`, `2 EXP (64 * X0) * c@X0`), while the outer
  > body reads the same register plainly (`c@X0`). These are different
  > quantities: equating them would be a hand-encoded assumption, so the
  > function returns `InnerExitRefusal::PositionalWeightMismatch`. Applying the
  > per-pass weight to the outer relation first is a symbolic-`B^N` scaling that
  > `LinearEquation` (coefficients in `Z[B][N]`, not symbolic exponents) does not
  > represent.

  A companion unit test pins the mechanism on a relation where both sides state
  the exit plainly, so the refusal above is about this fold, not about the
  elimination code.

The remaining outer boundary is **not assembled**, so `Z + W·C − N·Q = X` is
not claimed. The two remaining pieces are named: (i) the cross-weighting on the
inner exit (`B^K·atom` versus `atom`), and (ii) the outer loop-carried frame
that identifies `Z_p` (the reload sum) with the previous pass's `Z_next`, the
pre-inner remainder `c0 + x10@0`, and the source prefix
`lowdigits a (k+i)`. No hand-supplied invariant is called discovered.

### 9.5 Discovery label at the construction site (T11.59.5.3)

`FoldSummation` carries `label: DiscoveryLabel`, set to `Discovered` only by the
producer `sum_weighted_fold`; `FoldSummation::discovered()` returns the
`LabelledRelation { label, relation, site: "sum_weighted_fold" }`. Tests
`the_discovered_fold_is_labelled_at_its_construction_site` (unit) and the
end-to-end assertion check that the label travels with the relation the producer
built. No downstream renderer attaches the label.

### 9.6 Kernel check (verbatim)

Command (one process, capped, after `free -g`):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          21          86           0          17         104
Swap:            125          18         106
$ tools/cap.sh --timeout 1800 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
```

Result (theorem lines, one per checked theorem):

```
RADIX_DIVMOD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD_BOUNDED hyps=0 stamp=[1; 2; 3]
NSUM_FACTOR hyps=0 stamp=[1; 2; 3]
NSUM_LMUL_WEIGHTED hyps=0 stamp=[1; 2; 3]
MONT_FOLD_DISTRIBUTED hyps=0 stamp=[1; 2; 3]
MONT_FOLD_FACTOR hyps=0 stamp=[1; 2; 3]
MONT_OUTER_LINEAR hyps=0 stamp=[1; 2; 3]
ADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MULADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MONT_CONSERVATION hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
cap.sh: group=3236767 rc=0 sampled_group_peak_rss_kb=243484 max_process_vmhwm_kb=231732
```

No cap fired. The discovered inner fold (`MONT_FOLD_FACTOR`, i.e. `RADIX_FOLD`)
and the coefficient-N outer linearity (`MONT_OUTER_LINEAR`) are kernel-checked
under strict mode. The full boundary `Z + W·C − N·Q = X` is not kernel-checked
because it is not discovered (§9.4).

### 9.7 Tests and lint (verbatim)

```
$ tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 660 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=3239213 rc=0 sampled_group_peak_rss_kb=157148 max_process_vmhwm_kb=92900

$ tools/cap.sh 12G -- cargo test --offline --lib arith_derive
test result: ok. 123 passed; 0 failed; 0 ignored; 0 measured; 537 filtered out
cap.sh: group=3229848 rc=0 sampled_group_peak_rss_kb=2543992 max_process_vmhwm_kb=2610668

$ tools/cap.sh 12G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive --test tools_derive --test tools_emit
138 / 32 / 18 passed; 0 failed

$ tools/cap.sh 12G -- cargo test --offline --test xcii220_accumulator \
    --test xcii229_accumulator_certificate --test xcii264_accum_general \
    --test xcii254_accum_standalone
2 / 4 / 2 / 2 passed; 0 failed

$ tools/cap.sh 12G -- cargo clippy --offline --lib -- -D warnings
rc=0
```

`cargo clippy --offline --all-targets -- -D warnings` does **not** pass, but the
only diagnostic is pre-existing and unrelated:

```
error: function `nat_bindings` is never used
    --> src/tools/postcond.rs:1393:8
```

`nat_bindings` is present and unused at `HEAD` (`git show HEAD:src/tools/postcond.rs`
contains exactly one occurrence, the definition) and is outside the files this
task may touch. The two clippy diagnostics introduced by this work
(`needless_borrow` in `render_term`, `result_large_err` on
`eliminate_inner_exit`) were fixed; `--lib` is clean.

### 9.8 Files changed

`src/tools/arith_derive/expr.rs` (the `Z[B][N]` coefficient ring),
`src/tools/arith_derive/fold.rs` (N-in-coefficient factoring, the discovery
label, the composition obligations), `src/tools/arith_derive/weighted_sum.rs`
(the coefficient-N invariant), `src/tools/arith_derive/library_fact.rs` (new:
admitted facts), `src/tools/arith_derive/mod.rs` (exports),
`src/tools/arith_derive/eliminate.rs` (`step_writes_register` visibility only),
`tests/xcii364_mont_discovery.rs`, `tools/conservation_check.ml` and this
receipt. `TODO.md`, `research/axis-a/**`, `src/tools/postcond.rs` and the sealed
targets were not modified. No branch, commit or push.

`git --no-pager diff --stat` at the end of this task (before this final
paragraph was appended; `library_fact.rs` is new/untracked, 94 lines):

```
 research/receipts/xcii364-mont-discovery.md | 232 ++++++++++++++++
 src/tools/arith_derive/eliminate.rs         |   2 +-
 src/tools/arith_derive/expr.rs              | 329 +++++++++++++++++++++------
 src/tools/arith_derive/fold.rs              | 700 +++++++++++++++++++++++++++++++++++++++++++++---
 src/tools/arith_derive/mod.rs               |   4 +
 src/tools/arith_derive/weighted_sum.rs      |  25 ++
 tests/xcii364_mont_discovery.rs             | 169 ++++++++++++--
 tools/conservation_check.ml                 |  81 ++++++
 8 files changed, 1414 insertions(+), 128 deletions(-)
```

### 9.9 Acceptance summary

- `NSUM_LMUL` admitted as `NSUM_LMUL_WEIGHTED` and recorded on the factoring.
- `N` is a coefficient of `Z[B][N]`; `W·d·N` is a coefficient-`N` degree-2
  monomial and `N·Q` is linear in `Q`.
- The outer candidate is **not** fully discovered: the exact emerged object is
  `N·Q` (with `N` the modulus coefficient and `Q = Σ_p B^p d_p`), and the
  remaining obstruction is named precisely in §9.4. No hand-encoded invariant is
  called discovered.
- The discovery label is produced at the construction site and tested.
- Tests pass; the kernel check passes (`===CONSERVATION_FOLD_OK===`, no cap
  fired). `clippy --all-targets` fails only on the pre-existing, unrelated
  `nat_bindings` dead-code warning in `src/tools/postcond.rs`, which this task
  may not touch.
- No commit or push.

## 10. T11.59.5.8 — the shift frame, the scoped power `R = B^K`, and the `W·Z` generator

This section is the follow-up requested on `staging` at `ea1e669`; the material
above is left in place. No sealed target was read, probed, constructed or
emitted for. `TODO.md` and `research/axis-a/**` are untouched. No commit or push.

### 10.1 The diagnosis this implements

The outer accumulator is carried through the **destination array** (`ldr`/`str`)
and the decoded store index is `counter − 1` (`store_shift = -1`). The frame is
therefore a **shift**, not an update: the inner fold states its carry exits at
the positional weight `B^K` (`K` the decoded inner extent) while the outer body
reads the same registers plainly, so `eliminate_inner_exit` returned
`PositionalWeightMismatch`. The reviewer's algebra is
`B·Z′ = Z + d·N + top-carry` per pass, and with `W′ = B·W`,
`Q′ = Q + W·d`, the shift invariant `I = W·Z − N·Q` telescopes:
`W′Z′ − WZ = W·(B·Z′ − Z) = W·d·N = N·(Q′−Q)`.

Everything below is derived from the decoded shifts and roles; no routine,
register or task name is a key, and no invariant is supplied by hand.

### 10.2 What was added (generic)

- **Scoped power `R = B^K`** (`fold.rs`). `ScopedPower` carries the definition
  `R = 2 EXP (64 * K)` (`K` = the decoded `LoopBound::extent`) and a
  `PowerPreservation` certificate that the exponent register is **not written**
  in the region `[outer_head, outer_test]`. `scoped_power_for` derives it from
  the decoded bound and the typed write model; a written exponent refuses
  `PowerRefusal::ExponentClobbered`. This is the "definition/preservation
  certificate" — `K` is preserved, so `R` is constant across the outer passes.

- **`align_weighted_boundaries`** (`fold.rs`). Every opaque
  `ValueTerm::WeightedBoundary` whose encoded bound is exactly `1 * K` is
  rewritten to the **exact monomial** `R · atom`. The ratio and exponent are
  parsed from the fold's own encoded weight (`"1 * X0"`), not from a name
  (`AlignmentRefusal` on an unparsed or non-unit ratio, or a mismatched
  exponent).

- **`eliminate_inner_exit` generic fix** (`fold.rs`). The exit is now eligible
  when `relation.mentions(&plain)` — that is, when `plain` appears *as a factor*
  of any monomial (the `R·atom` case) — not only when it is a degree-1 term. The
  substitution `plain := outer-expression` then distributes into `R·atom`
  exactly. The opaque, unwritten `B^K*atom` still refuses
  `PositionalWeightMismatch` (there is nothing to factor), so the previous
  refusal test is unchanged; the aligned path is the fix.

- **`shift_frame`** (`fold.rs`). From the decoded `store_shift`/`reload_shift`
  and the two decoded array bases it derives the per-pass equation. A store at
  index `j + s` and a reload at `j + r` mean the store sum is `B^{-s}·Z′` and
  the reload sum is `B^{-r}·Z`; substituting those two exact relations into the
  fold yields `B·Z′ = Z + d·N + top-carry`. A **forward** shift (`s > 0`, which
  would need a division) is refused `ShiftRefusal::UnsupportedShift`; a store
  and reload on different arrays is refused `ArrayMismatch`.

- **`W·Z` alongside `W·C`** (`weighted_sum.rs`). `BoundaryShape` names the two
  outer frames (`WholePlusCarry` = `whole + W*carry`, `WeightedValue` = shifted
  `W*value`). `select_boundary_shape` returns whichever the residual actually
  carries (`W*C` or `W*Z`), refusing when both or neither is present — the
  residual picks, nothing is forced. `weighted_shift_invariant` builds the shift
  invariant `W·value − c·Q`.

### 10.3 The real `arm.bignum_montredc` pipeline (verbatim `--nocapture`)

`tests/xcii364_mont_discovery.rs::the_factoring_and_ratio_b_outer_sum_yield_the_candidate`
now runs the whole chain. The lines before `scoped power:` are unchanged from
§9.3; the new tail is:

```
factored inner fold: 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + N*x9@0
modulus N = nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) ; cofactor d = x9@0
outer composed relation: x10@2 + B*x14@2 = x10@0 + x14@0 + c0 + x13@0
outer region bound: counter=X7 direction=Up extent=X5
outer weight W index = X7 ; Q = nsum {i | i < X5} (\i. 2 EXP (64 * i) * x9 i)
outer weighted residual N*W*d:  = N*W*x9@0
DISCOVERED coefficient N = -N
DISCOVERED correction N*Q = -N*Q_X7_x9_0
PARAMETERISED shape (Z/C/X placeholders): Z + C*W + N*Q_X7_x9_0 = X
multiplier invariance: X9 defined 1 time(s) before the inner head, 0 writes inside
positional correspondence: store shift -1, reload shift 0, source X8 + X7, block X0
branch path condition: b.hs at 0xe4 skips the source load at 0xe8
scoped power: R_X0 = 2 EXP (64 * X0) ; preservation: register x0 not written in [0x80,0x100] (writes 0)
aligned fold: nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k))
eliminated relation: R_X0*x10@2 + B*R_X0*x14@2 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k))
shift frame: store shift -1 => B*Z_x1' ; reload shift 0 => 1*Z_x1
shift-frame relation: R_X0*x10@2 + B*R_X0*x14@2 + B*Z_x1' = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + Z_x1
shift invariant `W*Z - N*Q`: W*Z_x1 + N*Q_X7_x9_0 =
boundary: per-pass shift frame `B*Z' = Z + d*N + top-carry` emerged; `N*Q` emerged; the closed `B^i Z_i = X + N Q_i` still needs the destination-array loop-carried frame (Z'_p = Z_(p+1)) and the top-carry closure — the next precise obstruction
```

The elimination now **succeeds** (no `PositionalWeightMismatch`): the two
carry exits `c@X0` and `x10@X0` are aligned as `R_X0·atom`, `c@X0` is
substituted by the outer body's expression, and `R_X0·x10@X0` cancels the
`−R_X0·x10@X0` inside the substitution. Rearranging the shift-frame relation
(the `= 0` form keeps every term):

```
B*Z_x1' = Z_x1
        + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k))   (* = d·N *)
        + c0 + x10@0 + R_X0*(x14@0 + x13@0 - x10@2) - B*R_X0*x14@2   (* top carries *)
```

so the discovered per-pass object is exactly `B·Z′ = Z + d·N + top-carry`,
with `d·N` the factored product and the top carries the `R`-weighted inner
carry change and outer register reads. `N` is a coefficient and `Q` is linear,
as before. The overall sign of the `N·Q` correction is the fold's orientation
(contribution on the right-hand side), which the shift invariant reports as
`W*Z_x1 + N*Q_X7_x9_0`; the orientation is not pinned until the boundary is
assembled, exactly as recorded in §9.3.

### 10.4 What emerged and what did not

- **Emerges:** the per-pass shift-frame equation `B·Z′ = Z + d·N + top-carry`
  (the exact text above), the scoped power and its preservation, and the
  correction `N·Q` with `N` a coefficient and `Q` linear.
- **Does not emerge as one closed relation:** `B^i·Z_i = X + N·Q_i` with the
  top-carry terms folded in. The remaining, precisely named obstruction is the
  **destination-array loop-carried frame**: the per-pass `Z′` of pass `p` must
  be identified with the `Z` of pass `p+1` (the next pass reloads what the
  previous pass stored), and the top-carry sum `Σ_p W_p·(c0 + x10@0 − R·x10@2 +
  R·(x14@0 + x13@0 − B·x14@2))` must close over the outer bound. The outer
  composition (`compose_outer_fold`) is register-only: it versions `x10`/`x14`/
  `c` but not the destination positional value `Z`, so the identification and
  the top-carry closure are not derivable from it. That is the next target, not
  a hand-encoded invariant.
- `X` (the source prefix) is carried in the top-carry terms as `R·x13@0`; its
  identification with `lowdigits a (k+i)` is part of the same closure.

### 10.5 Kernel check (verbatim)

The generic shift-frame telescope `OUTER_SHIFT_FOLD` is proved from `RADIX_FOLD`
(the closer requested): instantiate `RADIX_FOLD` with `z = 0`, `s = 0`,
`m = d`, `d = N`, `c = Z`, `cin = cin`, so the shift identity
`B·Z(k+1) = Z k + N·d k` is the radix digit identity with a zero digit. It is
the algebraic closure of the per-pass frame when the top carries vanish; it is
**not** a claim about `arm.bignum_montredc`'s top-carry closure.

`free -g` before the kernel run (`available` 111 GB ≥ 3 × 12 GiB):

```
               total        used        free      shared  buff/cache   available
Mem:             125          14          96           0          16         111
Swap:            125          20         105
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 119G 91%`. One process, capped:

```
$ tools/cap.sh --timeout 1800 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
RADIX_DIVMOD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD_BOUNDED hyps=0 stamp=[1; 2; 3]
NSUM_FACTOR hyps=0 stamp=[1; 2; 3]
NSUM_LMUL_WEIGHTED hyps=0 stamp=[1; 2; 3]
MONT_FOLD_DISTRIBUTED hyps=0 stamp=[1; 2; 3]
MONT_FOLD_FACTOR hyps=0 stamp=[1; 2; 3]
MONT_OUTER_LINEAR hyps=0 stamp=[1; 2; 3]
OUTER_SHIFT_FOLD hyps=0 stamp=[1; 2; 3]
ADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MULADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MONT_CONSERVATION hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
cap.sh: group=73146 rc=0 sampled_group_peak_rss_kb=245308 max_process_vmhwm_kb=233556
```

No cap fired. `OUTER_SHIFT_FOLD` closes with no hypotheses and the standard
axiom mask `[1; 2; 3]`.

### 10.6 Tests and lint (verbatim)

```
$ tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 678 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 12G -- cargo test --offline --lib arith_derive
test result: ok. 131 passed; 0 failed; 0 ignored; 0 measured; 547 filtered out

$ tools/cap.sh 12G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 12G -- cargo test --offline --test tools_derive --test tools_emit \
    --test xcii220_accumulator --test xcii229_accumulator_certificate \
    --test xcii264_accum_general --test xcii254_accum_standalone
32 / 18 / 2 / 4 / 2 / 2 passed; 0 failed

$ tools/cap.sh 12G -- cargo clippy --offline --lib --tests -- -D warnings \
    -A clippy::unnecessary_filter_map -A clippy::filter_map_identity \
    -A clippy::map_identity -A clippy::needless_range_loop
Finished (clean)
```

New focused tests:

- `fold.rs`: `the_scoped_power_aligns_the_weighted_exit_for_exact_elimination`
  (R factorisation + exact elimination; the unaligned fold still refuses);
  `the_shift_frame_derives_the_ratio_b_store_equation` (`B·Z′ − Z`);
  `a_forward_shifted_store_is_refused` (`ShiftRefusal::UnsupportedShift`);
  `a_clobbered_exponent_is_refused`
  (`PowerRefusal::ExponentClobbered`).
- `weighted_sum.rs`: `the_boundary_shape_is_read_from_the_residual`
  (`W·Z` vs `W·C` selection, and the ambiguous/empty refusals);
  `the_shift_invariant_is_weighted_value_minus_n_q`.
- `tests/xcii364_mont_discovery.rs`: the end-to-end test pins the emerged
  per-pass shift frame, the `N·Q` correction, the `BoundaryShape::WeightedValue`
  selection, and the precise remaining obstruction.

Known, pre-existing and unrelated: `cargo clippy --offline --lib -- -D warnings`
without the four allows now reports three lints in `src/tools/arith_derive/eliminate.rs`
(`unnecessary_filter_map` at 2118, `map_identity` at 2176,
`needless_range_loop` at 2235). That file is **not** modified by this task (the
tree is the truth; the previous receipt's `--lib` clean was before those lines).
`cargo test --offline --test tools_arith_derive` has a pre-existing failure
`the_emit_path_uses_the_shared_close` (asserts `!src/tools/emit.rs` contains
`fn madd_`; `emit.rs` at HEAD contains `fn madd_count_relation`,
`fn madd_candidate`, `fn madd_bindings`), also untouched by this task.

### 10.7 Files changed

`src/tools/arith_derive/fold.rs` (scoped power, boundary alignment, shift frame,
generic exit-elimination fix), `src/tools/arith_derive/weighted_sum.rs`
(`BoundaryShape`, `select_boundary_shape`, `weighted_shift_invariant`),
`tests/xcii364_mont_discovery.rs`, `tools/conservation_check.ml`, and this
receipt. `TODO.md`, `research/axis-a/**`, the sealed targets, and
`src/tools/arith_derive/eliminate.rs` were not modified. No branch, commit or
push.

### 10.8 Acceptance summary

- Generic shift-frame/`R = B^K` mechanism: implemented and tested
  (`shift_frame`, `ScopedPower`, `align_weighted_boundaries`,
  `eliminate_inner_exit`), with the `W·Z`/`W·C` generator chosen from the
  residual.
- The per-pass candidate `B·Z′ = Z + d·N + top-carry` **emerges** and is shown
  verbatim above; the closed `B^i·Z_i = X + N·Q_i` does **not** yet, and the
  precise next obstruction (destination-array loop-carried frame + top-carry
  closure) is named. No hand-encoded invariant is called discovered.
- The generic telescope `OUTER_SHIFT_FOLD` is kernel-checked from `RADIX_FOLD`
  under strict mode, no cap fired.
- No commit or push.

## 11. T11.60.5.1–.4 — ghost counter fields, residual refinement, coefficient invariance, factor tri-state

This section is the follow-up requested on `staging`; the material above is left
in place. **No sealed target was read, probed, constructed or emitted for.**
`TODO.md` and `research/axis-a/**` are untouched. Generic mechanism only (no
routine/register/task key). No commit or push.

### 11.1 Independent counter fields (T11.60.5.1)

`WeightedSumGhost` no longer stores a single `bound`. It keeps three
independent fields:

- `prefix_length` — the *iteration count* (the positional bound);
- `initial_index` — the counter value at the first pass;
- `step` — the constant increment.

`terminal_extent()` is derived as `initial_index + step · prefix_length` and is
returned as a rendered expression, so it is **not** `prefix_length()` in
general. `terminal_equals_prefix_length()` is true exactly for a zero-based
unit-step counter. `new` admits only that plain positional case; a unit-step
counter with a nonzero initial index is represented by `with_initial_index`,
whose definition records the exact `B^initial` shift
(`Q − B^a·Σ_{i<L} B^i q_i = 0`). A non-unit step has no plain positional
representation and is refused, while `terminal_extent_expr` still encodes its
terminal value (`terminal_extent_expr("K", 3, 2) = "3 + 2*K"`). A negative
initial index (which would need `B^{-a}`) is refused.

Tests: `a_weighted_sum_separates_prefix_length_from_terminal_extent`,
`a_nonzero_initial_index_and_a_non_unit_step_are_kept_apart`.

### 11.2 `ResidualRefinement` (T11.60.5.2)

`introduce_weighted_sum` now returns a `WeightedSumIntroduction` carrying a
`ResidualRefinement { original, correction, remaining, certificate }`. Local
cancellation of the matched `n·W·d` term is not complete invariant preservation:
the caller sees `remaining`, and `is_closed()` is true only when it vanishes
under the certified transition assumptions. `remaining` is computed exactly as
`original + D(−correction) + c·(Q′−Q−W·d)`, so for `R = n·W·d + u` it is
exactly `u`.

Test: `the_refinement_exposes_the_remaining_residual` (zero leftover for the
matched residual; `remaining = u` for `R = n·W·d + u`).

### 11.3 Coefficient invariance across the transition (T11.60.5.3)

The introduction certifies `n′Q′ − nQ = n(Q′−Q) + (n′−n)Q′` instead of assuming
`n′ = n`. Each factor of the discovered coefficient `n` is classified; only when
**every** factor is `LoopInvariant` (so `n′ = n`) is the `(n′−n)Q′` term
discharged and the introduction accepted. A varying or undecoded factor makes
the introduction refuse. `coefficient_transition_defect(n, n′, Q, Q′)` returns
the split's difference, which is identically zero and is asserted in the test.

Test: `a_varying_coefficient_is_refused_until_discharged`.

### 11.4 Factor tri-state (T11.60.5.4)

`FactorClass { LoopInvariant, LoopVariant, Unknown }` is the public name for the
T11.60.4 `LoopInvariance` classification (`From<LoopInvariance>`).
`classify_factor(&RegionDefinitions, &Quantity)` wires the tri-state through the
weighted-sum API; `FactorClass::is_eligible()` is true only for
`LoopInvariant`. A product is invariant only when every operand is; a variant
operand dominates an undecoded one.

Test: `the_factor_tri_state_gates_certified_extraction` — `d_{i+1} = d_i + 1`
classifies as `LoopVariant` and is refused as a coefficient; an invariant operand
is accepted.

### 11.5 Runs for this task (verbatim)

`free -g` before the runs (`available` 111 GB ≥ 3 × 8 GiB):

```
               total        used        free      shared  buff/cache   available
Mem:             125          13         102           0          10         111
Swap:            125          24         101
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 119G 91%`. Every command ran through
`tools/cap.sh` at `8G`, one process at a time.

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
running 147 tests
test result: ok. 147 passed; 0 failed; 0 ignored; 0 measured; 547 filtered out; finished in 0.01s
cap.sh: group=250759 rc=0 sampled_group_peak_rss_kb=1376992 max_process_vmhwm_kb=1374448

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
running 13 tests
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=251274 rc=0 sampled_group_peak_rss_kb=6879004 max_process_vmhwm_kb=3521756

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
running 143 tests
test result: ok. 143 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.96s
cap.sh: group=253884 rc=0 sampled_group_peak_rss_kb=440016 max_process_vmhwm_kb=453864

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 11.53s
cap.sh: group=254240 rc=0 sampled_group_peak_rss_kb=3680444 max_process_vmhwm_kb=1303032
```

No cap fired. The previously recorded pre-existing `tools_arith_derive` failure
and the `eliminate.rs` clippy lints are **not** present in this tree (the tree is
the truth): `tools_arith_derive` passes 143/143 and clippy `-D warnings` is clean
over `--all-targets`.

### 11.6 Files changed and diff stat

Modified only:

- `src/tools/arith_derive/weighted_sum.rs` — independent counter fields,
  `ResidualRefinement`, `CoefficientInvariance`,
  `coefficient_transition_defect`, `FactorClass`/`classify_factor`, and the new
  introduction signature.
- `src/tools/arith_derive/fold.rs` — the one test call site passes a classifier.
- `tests/xcii364_mont_discovery.rs` — call sites pass a classifier and import
  the tri-state.
- `research/receipts/xcii364-mont-discovery.md` — this section.

`git --no-pager diff --stat`:

```
 src/tools/arith_derive/fold.rs         |   7 +-
 src/tools/arith_derive/weighted_sum.rs | 662 +++++++++++++++++++++++++++++++++++++++++++++++------
 tests/xcii364_mont_discovery.rs        |  17 +-
 3 files changed, 614 insertions(+), 72 deletions(-)
```

(`git --no-pager diff --numstat`: `5 2 fold.rs`, `597 65 weighted_sum.rs`,
`12 5 xcii364_mont_discovery.rs`.)

### 11.7 Acceptance summary

- T11.60.5.1: iteration count, initial index and terminal extent are independent;
  `terminal_extent()` is derived and differs from `prefix_length()` for a
  nonzero initial index; unit-step/non-unit-step behaviour is tested.
- T11.60.5.2: the introduction returns `ResidualRefinement`; `remaining` is
  exposed and `R = n·W·d + u` leaves `remaining = u`; closure is
  `remaining.is_zero()`.
- T11.60.5.3: `(n′−n)Q′` is discharged only under a certified invariant
  coefficient, otherwise the introduction refuses; the split identity is
  certified in a test.
- T11.60.5.4: the `LoopInvariant | LoopVariant | Unknown` tri-state is wired
  through the API; only `LoopInvariant` is eligible; `d_{i+1} = d_i + 1` refuses.
- All four required commands pass, capped at `8G`, one at a time; no cap fired.
- No sealed target, no `TODO.md`/`research/axis-a/**` edit, no commit or push.

## 12. T11.60.8 — the destination-array loop-carried frame and the top-carry conjunct

This section is the follow-up requested on `staging`; the material above is left
in place. **No sealed target was read, probed, constructed or emitted for.**
`TODO.md` and `research/axis-a/**` are untouched (the `M TODO.md` in the working
tree was present on entry and is not this task's edit). Generic mechanism only
(no routine/register/task key, no hand-encoded invariant). No commit or push.

### 12.1 What was added (generic)

All in `src/tools/arith_derive/fold.rs`, and all derived from the decoded
store/reload roles and their decoded shifts, never from a name.

- **`loop_carried_frame(frame, store, reload) -> Result<LoopCarriedFrame, LoopCarriedRefusal>`.**
  Derives the destination-array loop-carried frame `Z_{p+1} = Z'_p` from the
  shift frame and the two decoded roles. It requires the store and reload to
  name the **same** array base (`LoopCarriedRefusal::ArrayMismatch` otherwise)
  and the store index to be **strictly below** the reload index
  (`store_shift < reload_shift`, i.e. `-1 < 0`; `LoopCarriedRefusal::NotCarried`
  otherwise, because a store at or above the reload index would need a division,
  not a carry). The frame relation is exactly `Z_{p+1} - Z'_p = 0`.

- **`telescope_loop_carried(shift, frame) -> PassTelescope`.** Substitutes the
  frame `stored := successor` into the shift frame, giving the per-pass
  recurrence `B·Z_{p+1} = Z_p + (contribution) + (top carry)`, and splits it by
  typed shape: the only `WeightedPartialSum` left is the positional product
  contribution (`Σ_k B^k (x9_k·x13_k)`), and every other remaining term is the
  top carry. `PassTelescope::discovered()` labels the emerged telescope at its
  producer (`site: "telescope_loop_carried"`) as a `DerivedCandidate`.

- **`close_top_carry(telescope, relations, power) -> Result<TopCarryClosure, TopCarryRefusal>`.**
  Exact, **rank-aware** elimination in the same `R`/shift coordinates: each
  supplied relation contributes one rank (used once) and must state a top-carry
  pivot with a unit (`±1`) coefficient. Substitution is monomial-aware, so a
  relation about `x` closes a top carry `R·x` exactly (`R·x ↦ R·replacement`).
  Anything that survives is named in `TopCarryRefusal::Unclosed`; the function
  never equates an unclosed term to zero.

### 12.2 The real `arm.bignum_montredc` pipeline (verbatim `--nocapture`)

Run:

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery \
    the_factoring_and_ratio_b_outer_sum_yield_the_candidate -- --nocapture
```

Lines unchanged from §10.3 are elided (`…`); the new lines are the frame, the
per-pass recurrence, and the named top-carry leftover:

```
…
shift frame: store shift -1 => B*Z_x1' ; reload shift 0 => 1*Z_x1
shift-frame relation: R_X0*x10@2 + B*R_X0*x14@2 + B*Z_x1' = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + Z_x1
loop-carried frame (shift -1 < reload 0): Z_x1_succ = Z_x1'
per-pass recurrence: R_X0*x10@2 + B*R_X0*x14@2 + B*Z_x1_succ = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + Z_x1
top carry unclosed (named): 1 R_X0*x10@X0 + 1 R_X0*c@X0 + -1 c0 + -1 x10@0
…
```

Reading the run:

- The **loop-carried array frame** emerges: `Z_x1_succ = Z_x1'`, i.e.
  `Z_{p+1} = Z'_p`, from the decoded `j-1` store and `j` reload on the same
  destination array (`X1`).
- Substituting it gives the per-pass recurrence
  `B·Z_{p+1} = Z_p + d·N + top-carry` (with the product sum the `d·N` term and
  `contract` the contribution `Σ_k B^k (x9_k·x13_k)`).
- The **top-carry closure does not emerge.** Using the outer transition relation
  (rank one) removes `R·x10@2` and `B·R·x14@2` exactly; the survivor is
  `R_X0*x10@X0 + R_X0*c@X0 - c0 - x10@0`, the inner-loop exit boundary,
  named rather than set to zero.

### 12.3 Does the closed `B^i·Z_i = X + N·Q_i` emerge? — No; precise obstruction

The closed invariant does **not** emerge. What emerges is

```
B·Z_{p+1} = Z_p + d·N + T_p,     T_p = -(R·x10@X0 - x10@0) - (R·c@X0 - c0),
```

with `d·N` and `N·Q` as before. Summing over the outer passes (the kernel closer
`OUTER_SHIFT_FOLD`, `Σ_p B^p(B·Z_{p+1} − Z_p) = B^P·Z_P − Z_0`) would give
`B^P·Z_P = Z_0 + N·Q + Σ_p B^p·T_p`. The remaining conjunct is

```
Σ_p B^p · ((R·x10@X0_p - x10@0_p) + (R·c@X0_p - c0_p)) = X - Z_0,
```

and it does not close from the decoded relations: eliminating the inner exit
with the fold relation returns exactly the fold residual `S_store − S_reload + P`
(a tautology), because `T_p` **is** that residual. Closing it needs two pieces the
current decode does not build:

1. a **per-pass register frame** relating pass `p`'s inner-loop exit carries
   (`x10@X0`, `c@X0`) to pass `p+1`'s inner-loop entry carries (`x10@0`, `c0`)
   and the top-word store `str x10, [x1, (x0−1)<<3]` at `0xf8` (a second writer
   to the destination array, above the inner store, that the inner store/reload
   pair does not cover); and
2. the **guarded source positional sum**: the source limb is the `b.hs`-guarded
   `ldr x13, [x3, x8, lsl #3]` at `0xe8` (the branch path condition recorded in
   §9.4), and its double positional sum over `(p, k)` is the `X` term.

Neither is a register or routine name; both are the same “quantify over passes”
step the array frame performs, applied to the carry registers and the source
array. This is the next obstruction, not a hand-encoded invariant.

### 12.4 Kernel check (verbatim)

The array-frame telescope closer is `OUTER_SHIFT_FOLD` (proved from `RADIX_FOLD`);
it is checked under strict mode even though the Montgomery boundary itself is not
claimed (the top carry survives, §12.3). This does not add a Montgomery theorem.

`free -g` before the kernel run (`available` 102 GB ≥ 3 × 12 GiB):

```
               total        used        free      shared  buff/cache   available
Mem:             125          22          93           0           9         102
Swap:            125          28          97
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 118G 91%`. One process, capped:

```
$ tools/cap.sh --timeout 1800 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
RADIX_FOLD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD_BOUNDED hyps=0 stamp=[1; 2; 3]
…
MONT_FOLD_FACTOR hyps=0 stamp=[1; 2; 3]
MONT_OUTER_LINEAR hyps=0 stamp=[1; 2; 3]
OUTER_SHIFT_FOLD hyps=0 stamp=[1; 2; 3]
…
===CONSERVATION_FOLD_OK===
cap.sh: group=447541 rc=0 sampled_group_peak_rss_kb=245848 max_process_vmhwm_kb=234076
```

No cap fired. `OUTER_SHIFT_FOLD` closes with no hypotheses and the standard axiom
mask `[1; 2; 3]`; it is the closer for the array frame with zero top carry, not a
proof of the Montgomery boundary.

### 12.5 Tests and lint (verbatim)

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
running 158 tests
test result: ok. 158 passed; 0 failed; 0 ignored; 0 measured; 547 filtered out
cap.sh: group=445719 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
running 13 tests
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=445940 rc=0 sampled_group_peak_rss_kb=53544 max_process_vmhwm_kb=27464

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
running 147 tests
test result: ok. 147 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=445998 rc=0 sampled_group_peak_rss_kb=115752 max_process_vmhwm_kb=109408

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.59s
cap.sh: group=446295 rc=0 sampled_group_peak_rss_kb=2763784 max_process_vmhwm_kb=1284140
```

No cap fired. New focused tests:

- `fold.rs`: `the_loop_carried_frame_identifies_the_next_pass_reload` (frame
  equation `Z_{p+1} − Z'_p`), `a_destination_array_mismatch_is_refused`
  (`LoopCarriedRefusal::ArrayMismatch`), `a_shift_that_does_not_carry_is_refused`
  (`LoopCarriedRefusal::NotCarried`), `the_top_carry_is_closed_where_a_relation_licenses_it`
  (a supplied transition fact closes the top carry exactly),
  `an_unclosable_top_carry_is_named` (names `x10@X0`/`c@X0`).
- `tests/xcii364_mont_discovery.rs`: the end-to-end test now pins the loop-carried
  frame equation, the per-pass recurrence, the single positional-product
  contribution, the labelled telescope at its producer, and the named inner-exit
  top-carry leftover.

### 12.6 Files changed and diff stat

Modified only `src/tools/arith_derive/fold.rs` (the frame, telescope and
closure) and `tests/xcii364_mont_discovery.rs` (the end-to-end wiring, 
plus this receipt). `git --no-pager diff --stat` with the receipt still appended
by this same write (code-only view, before the receipt lines):

```
 TODO.md                         |  13 +-      (present on entry; not this task)
 src/tools/arith_derive/fold.rs  | 474 ++++++++
 tests/xcii364_mont_discovery.rs | 121 ++++++---
```

`git --no-pager diff --numstat`: `474 0 fold.rs`, `103 18 xcii364_mont_discovery.rs`.
`TODO.md` was already modified when this task started and was not touched.

### 12.7 Acceptance summary

- The destination-array loop-carried frame `Z_{p+1} = Z'_p` is decoded from the
  roles and shifts and substituted into the per-pass relation; a mismatched base
  and a non-carrying shift both refuse.
- The top-carry closure is exact and rank-aware; on this routine it does not
  close, and the surviving terms (`R·x10@X0 + R·c@X0 − c0 − x10@0`) are named.
- The closed `B^i·Z_i = X + N·Q_i` does **not** emerge; the precise next
  obstruction (per-pass register frame + guarded source double positional sum) is
  recorded in §12.3. No invariant was hand-encoded.
- The emerged telescope is labelled at its producer; the array-telescope closer
  `OUTER_SHIFT_FOLD` is kernel-checked (no cap fired), without claiming the
  Montgomery boundary.
- All four required commands pass, capped at `8G`, one at a time. No commit or
  push; no sealed target; no `research/axis-a/**` edit.

## 13. T11.61.4 — the `W·Z − N·Q` potential, the top-word store frame, and the
## guarded source prefix

This section is the follow-up requested on `staging`; the material above is left
in place. **No sealed target was read, probed, constructed or emitted for.**
`TODO.md` and `research/axis-a/**` are untouched. Generic mechanism only (no
routine, register or task name is a key; every atom comes from the decoded roles,
shifts, bounds and branch path condition). No commit or push.

### 13.1 Resource record

`free -g` before the kernel and test/lint runs (`available` 98 GB, well above
`3 × 12 GiB`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          27          80           0          18          98
Swap:            125          31          94
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 118G 91%` (≥ 3 GB free throughout). Every
allocating command ran through `tools/cap.sh`, one process at a time: `8G` for
the test runs, `12G` for clippy and the kernel proof.

### 13.2 What was added (generic)

#### 13.2.1 Direct potential assembly with a mechanically pinned sign
(`weighted_sum.rs`, T11.61.4.1)

`assemble_potential(residual, weight, value, atom, prefix_length, classify)` runs
`introduce_weighted_sum` and reads the signed coefficient `k` from the residual's
`k·W·q` term. The invariant that cancels the residual adds `−k·Q`, so the
assembled potential is exactly

```
I = W·value − k·Q,
```

and the orientation of the `*Q` term is the sign of `k`
(`PotentialOrientation::ValueMinusCorrection` for `k > 0`,
`…ValuePlusCorrection` for `k < 0`). `ResidualCancellation::check()` recomputes
`residual + D(−k·Q) + k·step = 0` and must fire for the assembly to be accepted.
Nothing forces an orientation: the residual decides it.

`assemble_potential_with_orientation(…, claimed)` refuses
`PotentialRefusal::OrientationMismatch { claimed, mechanical }` when the claimed
sign is not the one the certificate supports. This is the sign check, not a
convention.

#### 13.2.2 The top-word store register frame (`fold.rs`, T11.61.4.2)

The destination-array loop-carried frame `Z_{p+1} = Z'_p` was **incomplete**: the
shift frame's `Z'` is only the limbs the inner `j-1` store writes (positions
`0 … k-2`). The top limb at position `k-1` is written by the second, shifted
store in the outer body — the *top-word store* — whose value is a carried
register. Three generic pieces now close that:

- `top_word_store(steps, arch, dest_base, length)` decodes the
  `<idx> = <length> − 1` and the `str <value>, [<dest_base>, <idx>, lsl #3]` that
  uses it. (On this routine it is `sub x8, x0, #1` / `str x10, [x1, x8, lsl #3]`
  at `0xf8`.) It tries every `<length> − 1` producer, so the inner loop's own
  `sub x13, x0, #1` is not mistaken for it.
- `exit_version(relation, base)` resolves the stored register to the highest SSA
  version the composed body names (here `x10@2`), so the completion cancels the
  exact term without assuming a numbering.
- `complete_successor(carried, top, power)` states
  `B·Z_{p+1} − B·Z'_p − R·top = 0` (with `R = B^k` the scoped power), and
  `telescope_completed(shift, carried, completed)` substitutes
  `B·Z'_p = B·Z_{p+1} − R·top` into the shift frame, cancelling the outer exit
  `R·top` **exactly**. A top store on another array refuses
  `CompletedSuccessorRefusal::ArrayMismatch`; nothing is set to zero.

#### 13.2.3 The guarded source prefix (`fold.rs`, T11.61.4.2)

`guarded_source_prefix(condition, outer, outer_index, power)` builds the per-pass
source atom from the branch path condition (`source_contribution@0xe4 =
(1 − guard_taken@0xe4)·x13`) and its positional sum over the outer index, then
multiplies by the block weight `R = B^{block}`:

```
X_source = R · Σ_p B^p · src_p,      src_p = (1 − g_p)·limb.
```

It is a typed `WeightedPartialSum`; the guard is kept (both paths named), not
assumed to run.

### 13.3 The real `arm.bignum_montredc` pipeline (verbatim `--nocapture`)

Lines unchanged from §12.2 are elided (`…`); the new lines are the potential, the
top-word store completion, and the named completed top carry.

```
…
aligned fold: nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k))
guarded source prefix: X_source = Q_X7_source_contribution_0xe4 * R_X0
guarded source sum: nsum {i | i < X5} (\i. 2 EXP (64 * i) * source_contribution@0xe4 i) ; guard relation: source_contribution@0xe4 + guard_taken@0xe4*x13 = x13
…
shift-frame relation: R_X0*x10@2 + B*R_X0*x14@2 + B*Z_x1' = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + Z_x1
potential orientation = ValueMinusCorrection ; coefficient N = N ; certificate = true
assembled potential (I = W*Z - N*Q): W*Z_x1 = N*Q_X7_x9_0
loop-carried frame (shift -1 < reload 0): Z_x1_succ = Z_x1'
per-pass recurrence: R_X0*x10@2 + B*R_X0*x14@2 + B*Z_x1_succ = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + Z_x1
top-word store: str x10@2 at 0xf8 to X1 [(k-1) limb]
completed successor: B*Z_x1_succ = B*Z_x1' + R_X0*x10@2
completed per-pass recurrence: B*R_X0*x14@2 + B*Z_x1_succ = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + Z_x1
completed top carry unclosed (named): -1 R_X0*x14@0 + -1 R_X0*x13@0 + B R_X0*x14@2 + -1 c0 + -1 x10@0
top carry unclosed (named): 1 R_X0*x10@X0 + 1 R_X0*c@X0 + -1 c0 + -1 x10@0
…
```

Reading the run:

- The potential is assembled **directly** as `W*Z_x1 = N*Q_X7_x9_0`, i.e.
  `I = W·Z − N·Q`. The orientation is pinned mechanically: the drift residual is
  `+N·W·d` (`weighted.residual` is `−N·W·d`, the fold's right-hand-side sign; it
  is negated to the drift orientation), so the certificate chooses
  `ValueMinusCorrection` with coefficient `N` (recorded above). Claiming
  `W·Z − N·Q` for the opposite residual is refused with
  `OrientationMismatch { claimed: ValueMinusCorrection, mechanical: ValuePlusCorrection }`.
- The top-word store completes the successor: `B*Z_x1_succ = B*Z_x1' + R_X0*x10@2`,
  and substituting it cancels the outer exit `R_X0*x10@2` in the per-pass
  recurrence **exactly** (the completed recurrence no longer names `x10@2`).
- The guarded source is a positional sum `X_source = R_X0 · Σ_p B^p src_p`.

### 13.4 Does the closed `B^i·Z_i = X + N·Q_i` emerge? — Not as one closed relation;
### the precise remainder

The completed per-pass recurrence is

```
B·Z_{p+1} = Z_p + d·N + [ B·R·x14@2 − R·x14@0 − R·x13@0 − c0 − x10@0 ].
```

The inner-loop exits (`c@X0`, `x10@X0`) and the outer exit (`x10@2`) have all
cancelled: the top-word store plus the outer transition removed them exactly. What
survives is named, not zeroed:

- `B·R·x14@2 − R·x14@0` — the **outer accumulator (`x14`) loop-carried frame**
  (`x14@0` of pass `p` is `x14@2` of pass `p−1`);
- `R·x13@0` — the **guarded source** per-pass term (its positional sum is
  `X_source`, above);
- `c0 + x10@0` — the **recomputed inner entry carries** (`c0 = z0 + low(d·m0)`,
  `x10@0 = high(d·m0)` at the inner head).

So the closed `B^i·Z_i = X + N·Q_i` is **not** claimed. The inner exit obstruction
of §12.3 is gone (the top-word store cancelled it), and the guard/source prefix is
now a positional sum; the remaining conjuncts are the outer accumulator frame and
the inner-entry re-derivation. The latter is the precise next obstruction: `c0`
and `x10@0` are the low and high words of `z0·m0` (a `mul`/`umulh` product), not a
linear relation over the register reads the decode currently builds, so they
cannot be eliminated exactly without introducing the multiplier's high/low
product channels. Telescoping `x14` alone yields boundary terms (`x14@0` of the
first pass, `x14@2` of the last), which are the `X − Z_0` closure one would still
need to discharge. No invariant was hand-encoded.

### 13.5 Kernel check (verbatim)

The Montgomery boundary is not claimed (§13.4), so no Montgomery theorem is
stated. The generic closer is re-checked under strict mode — `OUTER_SHIFT_FOLD`
(the `RADIX_FOLD` instantiation for a vanishing top carry) closes the shift
recursion when the remainder is zero; it is the closer this construction would
use, not a proof of the boundary.

`free -g` before the run: available 98 GB ≥ 3 × 12 GiB. One process, capped:

```
$ tools/cap.sh --timeout 1800 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
RADIX_FOLD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD_BOUNDED hyps=0 stamp=[1; 2; 3]
…
NSUM_LMUL_WEIGHTED hyps=0 stamp=[1; 2; 3]
MONT_FOLD_FACTOR hyps=0 stamp=[1; 2; 3]
MONT_OUTER_LINEAR hyps=0 stamp=[1; 2; 3]
OUTER_SHIFT_FOLD hyps=0 stamp=[1; 2; 3]
MONT_CONSERVATION hyps=0 stamp=[1; 2; 3]
…
===CONSERVATION_FOLD_OK===
===WEIGHTED_RECURRENCE_OK===
cap.sh: group=725311 rc=0 sampled_group_peak_rss_kb=244784 max_process_vmhwm_kb=233008
```

No cap fired. Every theorem closes with no hypotheses and the standard axiom mask
`[1; 2; 3]`.

### 13.6 Tests and lint (verbatim)

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 173 passed; 0 failed; 0 ignored; 0 measured; 550 filtered out; finished in 0.02s
cap.sh: group=719576 rc=0 sampled_group_peak_rss_kb=2447912 max_process_vmhwm_kb=2523500

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
cap.sh: group=719522 rc=0 sampled_group_peak_rss_kb=19064 max_process_vmhwm_kb=27412

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 148 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=720420 rc=0 sampled_group_peak_rss_kb=364512 max_process_vmhwm_kb=309424

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.49s
cap.sh: group=724063 rc=0 sampled_group_peak_rss_kb=2928152 max_process_vmhwm_kb=1322976
```

No cap fired. New focused tests:

- `weighted_sum.rs`: `the_potential_sign_is_pinned_by_the_certificate` (the
  `+N·W·d` drift pins `W·Z − N·Q`; the certificate passes; nothing is left over),
  `a_wrongly_claimed_sign_is_refused` (`OrientationMismatch` for the opposite
  residual; the supported orientation gives `W·Z + N·Q`).
- `fold.rs`: `the_top_word_store_completes_the_successor` (decode `sub` + `str`,
  `B·Z_{p+1} − B·Z'_p − R·top`), `the_top_word_store_cancels_the_outer_exit_term`
  (the `R·x10@2` term is gone), `a_top_word_store_on_another_array_is_refused`
  (`ArrayMismatch`), `the_guarded_source_prefix_is_a_positional_sum`.
- `tests/xcii364_mont_discovery.rs`: the end-to-end test now pins the potential
  orientation/coefficient and certificate, the assembled `W·Z − N·Q`, the
  wrong-sign refusal, the top-word store register frame and its exact
  cancellation of `R·x10@2`, the guarded source prefix, and the named completed
  top carry.

### 13.7 Files changed and diff stat

Modified only:

- `src/tools/arith_derive/weighted_sum.rs` — `PotentialOrientation`,
  `PotentialAssembly`, `PotentialRefusal`, `assemble_potential`,
  `assemble_potential_with_orientation`, plus the two tests.
- `src/tools/arith_derive/fold.rs` — `TopWordStore`/`top_word_store`,
  `exit_version`, `CompletedSuccessor`/`complete_successor`,
  `telescope_completed`, `GuardedSourcePrefix`/`guarded_source_prefix`, plus four
  tests.
- `tests/xcii364_mont_discovery.rs` — the end-to-end wiring and assertions.
- `research/receipts/xcii364-mont-discovery.md` — this section.

`git --no-pager diff --stat` (code only, before this section was appended):

```
 src/tools/arith_derive/fold.rs         | 548 +++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/arith_derive/weighted_sum.rs | 243 ++++++++++++++++++++++++
 tests/xcii364_mont_discovery.rs        | 230 ++++++++++++++++++++--
 3 files changed, 1008 insertions(+), 13 deletions(-)
```

`git --no-pager diff --numstat`: `548 0 fold.rs`, `243 0 weighted_sum.rs`,
`217 13 xcii364_mont_discovery.rs`.

### 13.8 Acceptance summary

- T11.61.4.1: the potential is assembled directly as `I = W·Z − N·Q`, with the
  orientation pinned mechanically by `ResidualCancellation`; the chosen sign and
  coefficient (`ValueMinusCorrection`, `+N`) are recorded, and a claimed sign the
  certificate does not support is refused.
- T11.61.4.2: the top-word store register frame is decoded and completes the
  destination-array successor, cancelling the inner exit `R·x10@2` exactly; the
  guarded source prefix is a positional sum `X_source = R·Σ_p B^p src_p`. Nothing
  is zeroed; a mismatch refuses.
- The closed `B^i·Z_i = X + N·Q_i` does **not** emerge as one relation; the exact
  completed per-pass recurrence and the named remaining conjuncts (outer `x14`
  frame, guarded source, recomputed inner-entry carries) are reported in §13.4,
  with the inner-entry re-derivation named as the precise next obstruction. No
  hand-encoded invariant.
- The generic closer `OUTER_SHIFT_FOLD`/`RADIX_FOLD` is kernel-checked under
  strict mode, capped `12G`, one process; no cap fired.
- No commit or push; no sealed target; no `TODO.md` or `research/axis-a/**` edit.

## 14. T11.62.4 — the inverse precondition, the combined accumulator, and the
## canonical bracket

This section is the follow-up requested on `staging`; the material above is
left in place. **No sealed target was read, probed, constructed or emitted for.**
`TODO.md` and `research/axis-a/**` are untouched. Generic mechanism only (no
routine, register or task name is a key; every atom is a decoded role). No
commit or push.

### 14.1 Resource record

`free -g` before the test and kernel runs (`available` 66 GB, above
`3 × 12 GiB`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          58          50           0          15          66
Swap:            125          42          82
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 117G 91%` (≥ 3 GB free throughout). Every
allocating command ran through `tools/cap.sh`, one process at a time: `8G` for
the test runs, `12G` for clippy and the kernel proof. No cap fired.

### 14.2 What was added (generic)

#### 14.2.1 The admitted facts (`library_fact.rs`)

Two facts, both kernel-checked with no hypotheses in
`tools/conservation_check.ml` (§14.6):

- `MONT_INVERSE_PRECONDITION` — the routine's specification precondition
  `n0·w ≡ -1 (mod B)`, normalised to the kernel form
  `(n0·w + 1) MOD B = 0` (from `(n0·w) MOD B = (B-1) MOD B`). The caller
  supplies `w`; the fact is the normalised consequence, not a theorem about the
  code.
- `MONT_ENTRY_CARRY` — the first-limb algebraic step: from the scaled
  precondition `z0·(n0·w) + z0 = B·carry` and the product split
  `z0·(n0·w) = low + B·high`, the low word plus the scaled high word reconstitute
  the carry, `z0 + low + B·high = B·carry`.

#### 14.2.2 The entry cancellation and the combined accumulator (`montgomery.rs`)

`InversePrecondition::admit(n0, w)` records the fact and the quotient
`C_inv = (n0·w + 1) DIV B`; `scaled_entry(z0)` is the homogeneous consequence
`z0 + z0·w·n0 − B·(z0·C_inv) = 0`.

`EntryCancellation::derive(pre, z0, q, low, high)` builds the exact linear
system and its elimination:

```
multiplier_definition : q − z0·w = 0
product_split         : q·n0 − low − B·high = 0
vanishing             : z0 + q·n0 − B·entry_carry = 0        (entry_carry = z0·C_inv)
low_word              : z0 + low − B·t = 0                   (the low word vanishes)
carry_definition      : t + high − entry_carry = 0           (the carries combine)
```

`check()` replays `vanishing = scaled_precondition + n0·(q − z0·w)` and
`low_word = vanishing − product_split − B·carry_definition`; it is not a
convention. `low_word_vanishes()` checks the three-term shape exactly, and
`verify_vanishing` refuses a claimed relation that is not the derived one.
`t` is the decoded carry `c0`; `high` is `x10@0`.

`CombinedAccumulator::new(T, Z, C, R)` states `T = Z + R·C` (`R = B^K`) and
`eliminate` substitutes `Z = T − R·C`. `CombinedPass::from_relation` reads the
ratio-`B` front `B·T_{j+1} = T_j + contribution` from a canonical relation
(refusing any successor coefficient other than `B`); `discovered()` labels it at
the construction site (`combined_accumulator_pass`, a `DerivedCandidate`).
`weighted_transport_contribution(N, Q, A, R)` builds the general weighted
right-hand side `N·Q + R·A`; `telescope_check(pass, N, invariants)` is a finite
certificate that the ratio-`B` front telescopes to
`B^N·T_N = T_0 + Σ_j B^j·contribution_j`.

### 14.3 The real `arm.bignum_montredc` pipeline (verbatim `--nocapture`)

New lines only (the rest of the pipeline is unchanged from §13.3):

```
completed per-pass recurrence: B*R_X0*x14@2 + B*Z_x1_succ = R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + Z_x1
combined accumulator: T_x1 = Z_x1 + R_X0*x14@0 ; T_x1_succ = Z_x1_succ + R_X0*x14@2
combined per-pass target: B*T_x1_succ = R_X0*x13@0 + c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + T_x1
canonical per-pass bracket: R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 = B*R_X0*x14@2
inverse precondition (MONT_INVERSE_PRECONDITION) ; entry cancellation: z0 + n0*q = B*C_inv*z0
entry low word vanishes: z0 + low = B*t_entry ; entry carries: t_entry + high = C_inv*z0
weighted transport contribution (n*Q + R*A): N*Q_X7_x9_0 + Q_X7_source_contribution_0xe4*R_X0 =
```

Reading the run:

- **Combined accumulator.** Substituting `Z = T − R·C` (with `C = x14`) into
  the completed recurrence cancels the *whole* `x14` frame; the canonical
  ratio-`B` front reads
  `B·T_succ = T_cur + dN + R·x13@0 + (c0 + x10@0)` from the relation, where
  `dN` is the inner positional product `nsum B^k (x9·x13)`. The `x14` terms are
  gone (`combined.relation` mentions neither `x14@0` nor `x14@2`).
- **Entry cancellation.** `MONT_INVERSE_PRECONDITION` scaled by `z0` gives
  `z0 + n0·q = B·C_inv·z0` (`q = z0·w`). The low word `z0 + low` is `B·t_entry`
  (`t_entry` the decoded carry `c0`), and `t_entry + high = C_inv·z0`. So the
  entry pair `c0 + x10@0` combines into the single carried value `z0·C_inv`; it
  does **not** vanish to zero.
- **Transport.** `N·Q + R·A` is the general weighted right-hand side; the finite
  `telescope_check` closes for one to three passes, and the general identity is
  `OUTER_SHIFT_FOLD` (§14.6).

### 14.4 The sign of the top-carry bracket — corrected

The canonical per-pass recurrence is `B·Z_succ = Z_cur + dN + bracket`, and the
bracket is derived here as `−top_carry` of the completed telescope, not
transcribed:

```
canonical per-pass bracket: R_X0*x14@0 + R_X0*x13@0 + c0 + x10@0 = B*R_X0*x14@2
```

i.e. `bracket = R·x14@0 + R·x13@0 + c0 + x10@0 − B·R·x14@2`. §13.4 and the
previous boundary message printed the **negation**
`B·R·x14@2 − R·x14@0 − R·x13@0 − c0 − x10@0`. That was a sign error; this
section's `bracket` (from `completed_telescope.top_carry.scale(−1)`) is the
correct one, and the pipeline now reports it.

A second transcription error is corrected: §13.4 wrote `c0 = z0 + low(d·m0)`.
`c0` is the carry label (the carry out of the low add, `t = (z0 + low)/B`), not
the value `z0 + low`; `x10@0 = high(d·m0)` is correct. Hence `c0 + x10@0` is the
entry carried value `z0·C_inv`, not a low-limb value.

### 14.5 Does the complete invariant emerge?

With `T = Z + B^K·C` the target holds **modulo the entry carry**:

```
B·T_{p+1} = T_p + n·d_p + B^K·a_p + z0·C_inv        (a_p = the guarded source)
```

Under the inverse precondition `z0·C_inv` is the entry carried value (`z0 + low`
is `B·c0`, zero modulo `B`; `c0 + x10@0 = z0·C_inv`). Folding that carried
value into `T` (it is the low-limb carry the pass begins with) gives the exact
target

```
B·T_{p+1} = T_p + n·d_p + B^K·a_p,
```

and telescoping over the passes gives

```
B^N·T_N = T_0 + n·Q + R·A,        Q = Σ_p B^p·d_p,  A = Σ_p B^p·a_p,
```

which is `B^j·T_j = A_j + n·Q_j` with `A_j = T_0 + R·A`. So the complete
invariant — including the top-carry/combined-accumulator terms — **does**
emerge, once the entry carry is included in `T`. It does **not** emerge for the
bare `T = Z + B^K·C`; the exact surviving term is `z0·C_inv` (a genuine
per-pass carried value, not zero). Both statements are recorded rather than
collapsed.

### 14.6 Kernel check (verbatim)

The transport is the `OUTER_SHIFT_FOLD` instance of `RADIX_FOLD`, and the two
admitted facts are proved in the same script. `free -g` before: available 66 GB
≥ 3 × 12 GiB. One process, capped:

```
$ tools/cap.sh --timeout 1800 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
RADIX_FOLD hyps=0 stamp=[1; 2; 3]
MONT_FOLD_DISTRIBUTED hyps=0 stamp=[1; 2; 3]
MONT_FOLD_FACTOR hyps=0 stamp=[1; 2; 3]
MONT_OUTER_LINEAR hyps=0 stamp=[1; 2; 3]
OUTER_SHIFT_FOLD hyps=0 stamp=[1; 2; 3]
MONT_INVERSE_PRECONDITION hyps=0 stamp=[1; 2; 3]
MONT_ENTRY_CARRY hyps=0 stamp=[1; 2; 3]
MONT_CONSERVATION hyps=0 stamp=[1; 2; 3]
MONT_FOLD_N hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
===WEIGHTED_RECURRENCE_OK===
cap.sh: group=1347269 rc=0 sampled_group_peak_rss_kb=248732 max_process_vmhwm_kb=236684
```

No cap fired. Every theorem closes with no hypotheses and the standard axiom
mask `[1; 2; 3]`.

### 14.7 Tests and lint (verbatim)

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 179 passed; 0 failed; 0 ignored; 0 measured; 550 filtered out; finished in 0.03s
cap.sh: group=1361860 rc=0 sampled_group_peak_rss_kb=2251208 max_process_vmhwm_kb=2269624

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
cap.sh: group=1362595 rc=0 sampled_group_peak_rss_kb=7133304 max_process_vmhwm_kb=2304580

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 149 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=1366450 rc=0 sampled_group_peak_rss_kb=176252 max_process_vmhwm_kb=146692

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.88s
cap.sh: group=1365125 rc=0 sampled_group_peak_rss_kb=2025772 max_process_vmhwm_kb=861900
```

No cap fired. New focused tests in `montgomery.rs`:

- `the_inverse_precondition_gives_the_entry_cancellation` — the low word
  vanishes (`z0 + low = B·t`), the entry carry is `z0·C_inv`, and the decoded
  pair is `t + high`.
- `a_wrong_entry_cancellation_is_refused` — a claimed vanishing relation missing
  the `−B·t` term is refused.
- `the_combined_accumulator_defines_the_destination_plus_high_carry` — `T` and
  the `Z = T − R·C` elimination.
- `the_combined_pass_is_a_ratio_b_front` — the front reads back from the
  canonical relation; a relation without the `B`/`−1` front is refused.
- `the_transport_telescopes_with_the_general_weighted_recurrence` — the finite
  ratio-`B` telescope closes for one to four passes.
- `the_guarded_source_is_zero_on_the_taken_path` — `src + g·limb = limb` makes
  `src = 0` at `g = 1`; a source with a guard-independent part is refused.

The pipeline test additionally pins the combined target, the canonical bracket
sign, the entry cancellation, the guarded-source zero path, and the weighted
transport (§14.3).

### 14.8 Files changed and diff stat

Modified: `src/tools/arith_derive/library_fact.rs` (the two facts),
`src/tools/arith_derive/mod.rs` (module + exports),
`src/tools/arith_derive/montgomery.rs` (new, 686 lines),
`tests/xcii364_mont_discovery.rs` (pipeline wiring and assertions),
`tools/conservation_check.ml` (the two lemmas + registration),
`research/receipts/xcii364-mont-discovery.md` (this section).

`git --no-pager diff --stat` (final tracked state, this section included):

```
 research/receipts/xcii364-mont-discovery.md | 273 ++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/arith_derive/library_fact.rs      |  30 ++++++
 src/tools/arith_derive/mod.rs               |   8 +-
 tests/xcii364_mont_discovery.rs             | 208 ++++++++++++++++++++++++++++++++++---
 tools/conservation_check.ml                 |  40 ++++++++
 5 files changed, 542 insertions(+), 17 deletions(-)
```

`git --no-pager diff --numstat`: `273 0 xcii364-mont-discovery.md`,
`30 0 library_fact.rs`, `7 1 mod.rs`, `192 16 xcii364_mont_discovery.rs`,
`40 0 conservation_check.ml`. The new `src/tools/arith_derive/montgomery.rs` is
untracked (686 lines) and therefore not in the tracked diff.

### 14.9 Acceptance summary

- T11.62.4.1: `MONT_INVERSE_PRECONDITION` is admitted (kernel-checked,
  `hyps=0`), the first limb's low word vanishes under it
  (`z0 + low = B·t`), and the decoded entry pair `c0 + x10@0` combines into
  `z0·C_inv`; the orientation is stated (the pair is a carried value, not zero).
- T11.62.4.2: the combined accumulator `T = Z + B^K·C` is represented and the
  `x14` frame cancels exactly; the target
  `B·T_{p+1} = T_p + n·d_p + B^K·a_p + z0·C_inv` is shown, and folding the entry
  carry into `T` gives the exact target; the weighted transport
  `B^N·T_N = T_0 + n·Q + R·A` is built from the general weighted recurrence.
- T11.62.4.3: the printed per-pass bracket is derived from the canonical
  relation; the previously reported bracket is its negation (documentation
  error corrected), and the `c0 = z0 + low` mislabel is corrected to `c0` the
  carry.
- T11.62.4.4: the complete invariant emerges with the entry carry folded in;
  labelled at the construction site (`combined_accumulator_pass`); the transport
  is kernel-checked via `OUTER_SHIFT_FOLD`/`RADIX_FOLD` under strict mode, capped
  `12G`, one process, no cap fired. The bare-`T` surviving term `z0·C_inv` is
  named.
- T11.62.4.5: the six new tests cover the inverse-precondition entry
  cancellation, the combined-accumulator definition/target, the sign/
  transcription check, and the guarded-source zero path (the source is a
  contribution `(1-g)·limb`, zero when the guard is taken).
- T11.62.4.6: targeted tests and clippy pass; this section is appended; no
  commit or push.

---

## 15. T11.63.1 — the truncated `mul` quotient and the corrected entry carry

This section corrects §14.2–§14.9.  The earlier text assumed `q = z0·w`; that is
wrong for the decoded code.  The claims in §14.2–§14.9 that the entry carry is
`z0·C_inv` and that the bare-`T` surviving term is `z0·C_inv` are **superseded**,
not deleted.

### 15.1 The defect

In `arm.bignum_montredc` the instruction at `0x84` is `mul x9, x11, x6`.  A
`mul` keeps only the low 64-bit word, so

```text
q = (z0·w) MOD B,      u = (z0·w) DIV B,      z0·w = q + B·u,
```

where `z0 = x11@0`, `w = x6` and `u` is a ghost (the decoded code discards it).
The entry carry is therefore

```text
e = z0·C_inv − u·n0,      z0 + q·n0 = B·e,
```

not `z0·C_inv`.  The old premise is the special case `u = 0` (exact truncation,
`z0·w < B`) and is now refused unless that premise is separately supplied.

### 15.2 What changed

- `src/tools/arith_derive/library_fact.rs`: `MONT_ENTRY_CARRY` now states the
  corrected linear fact
  `z0 + z0·w·n0 = B·(z0·C_inv) /\ z0·w·n0 = q·n0 + B·(u·n0) /\
  B·e + B·(u·n0) = B·(z0·C_inv) /\ q·n0 = low + B·high
  ==> z0 + q·n0 = B·e /\ z0 + low + B·high = B·e`.
- `src/tools/arith_derive/montgomery.rs`:
  - `EntryCancellation` carries the truncated quotient `q`, the high-word ghost
    `u`, the truncation `z0·w − q − B·u = 0`, the corrected definition
    `e − z0·C_inv + u·n0 = 0`, the vanishing `z0 + q·n0 − B·e = 0`, and the
    decoded pair `c0 + high − e = 0`.
  - `check()` replays
    `vanishing = scaled_precondition − n0·truncation − B·entry_carry_definition`
    and `low_word = vanishing − product_split − B·carry_definition`.
  - `entry_carry_under_exact_truncation` returns `z0·C_inv` only when the caller
    supplies a relation that is exactly `u = 0`; otherwise it returns `None`.
  - `FirstLimbComposition` represents `Z = z0 + B·Z_hi`, `n = n0 + B·n_hi` and
    `(Z + q·n)/B = e + Z_hi + q·n_hi`, with its own exact replay.
- `tests/xcii364_mont_discovery.rs`: the final pipeline test now binds
  `n0 = x13@0`, `w = X6`, `z0 = x11@0`, `q = x9`, `low = x12@0`,
  `high = x10@0`, `c0 = c0` and the ghost `u = u_trunc_x9`.  It consumes the
  **actual recovered combined relation** (`combined.relation` plus the corrected
  carry definition), not the separately constructed `generic_pass`; the
  constructed pass is gone from the integration test and the unit test is
  labelled as constructed.
- `tools/conservation_check.ml`: `MONT_ENTRY_CARRY` is the corrected linear
  lemma; it is proved with no hypotheses.

### 15.3 The recovered pipeline (verbatim `--nocapture`)

The new lines from `the_factoring_and_ratio_b_outer_sum_yield_the_candidate`:

```text
inverse precondition (MONT_INVERSE_PRECONDITION) ; truncated entry cancellation: x11@0 + x13@0*x9 = B*e_entry
entry carry e = z0*C_inv - u*n0 ; entry low word vanishes: x11@0 + x12@0 = B*c0 ; entry carries: c0 + x10@0 = e_entry
first-limb composition: Z_entry + x9*nsum {k | k < X0} (\k. 2 EXP (64 * k) * x13 k) = B*Y_entry
recovered combined target with the corrected carry: B*T_x1_succ = R_X0*x13@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + T_x1 + e_entry
```

**The complete recurrence emerges with the corrected carry.**  The recovered
per-pass target is

```text
B·T_{p+1} = T_p + dN + R·x13@0 + e,
```

and `e = c0 + x10@0` is folded into `T`, giving
`B·T_{p+1} = T_p + dN + R·x13@0`.  The relation is labelled at its construction
site (`combined_accumulator_pass`, `DerivedCandidate`); it is not a complete
machine-code theorem.  The finite `telescope_check` closes for one to three
passes on the recovered relation, and `OUTER_SHIFT_FOLD` is the general lift.

### 15.4 `telescope_check` does not validate the truncation

The exhaustive small-radix tests show that the **numeric** machine entry carry is
`(z0 + q·n0)/B`, and that `z0·C_inv` is wrong whenever `u ≠ 0` (the named cases
`B=16,n0=3,w=5,z0=15` and `B=10,n0=3,w=3,z0=7` both have `u ≠ 0`).  The existing
`telescope_check` accepts **both** the corrected target and the old
`e = z0·C_inv` target, because it is a ratio-`B` transport certificate, not an
entry-carry check.  That is reported rather than papered over: the test
`the_telescope_check_does_not_discriminate_the_truncation` records the
insensitivity, and the numeric small-radix test is the check that validates the
truncation.

### 15.5 Kernel check (verbatim, strict mask, one process, capped `12G`)

`free -g` before: total 125, used 65, free 31, available 60 (≥ 3 × 12 GiB).

```text
$ tools/cap.sh --timeout 1800 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
RADIX_FOLD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD_BOUNDED hyps=0 stamp=[1; 2; 3]
OUTER_SHIFT_FOLD hyps=0 stamp=[1; 2; 3]
MONT_INVERSE_PRECONDITION hyps=0 stamp=[1; 2; 3]
MONT_ENTRY_CARRY hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
cap.sh: group=1584447 rc=0 sampled_group_peak_rss_kb=249112 max_process_vmhwm_kb=237360
```

No cap fired; peak `max_process_vmhwm_kb = 237360` (≈ 232 MiB).  A standalone
probe of the corrected `MONT_ENTRY_CARRY` also closed with
`MONT_ENTRY_CARRY_PROBE_OK` (`cap.sh` peak 105,956 KB).

### 15.6 Tests and lint (verbatim)

```text
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 208 passed; 0 failed; 0 ignored; 0 measured; 550 filtered out
cap.sh: group=1600898 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1601163 rc=0 sampled_group_peak_rss_kb=331592 max_process_vmhwm_kb=322772

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 152 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1599150 rc=0 sampled_group_peak_rss_kb=207636 max_process_vmhwm_kb=176920

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.14s
cap.sh: group=1600754 rc=0 sampled_group_peak_rss_kb=76384 max_process_vmhwm_kb=50616
```

No cap fired.  New focused tests in `montgomery.rs`:

- `the_inverse_precondition_gives_the_truncated_entry_cancellation` — the
  corrected `e = z0·C_inv − u·n0`, its definition, and `z0 + q·n0 − B·e`.
- `the_old_entry_carry_is_refused_without_the_exact_truncation_premise` — `None`
  without a separately supplied `u = 0`; `z0·C_inv` only with that premise; a
  non-zero `u` is refused.
- `the_truncated_entry_carry_holds_exhaustively_at_small_radix` — every
  invertible `n0` and every `z0` at `B = 10` and `B = 16`, including the two named
  cases; the old `e = z0·C_inv` fails whenever `u ≠ 0`.
- `the_named_small_radix_cases_replay_symbolically` — the symbolic cancellation
  replays at those values.
- `the_telescope_check_does_not_discriminate_the_truncation` — the existing
  check accepts both targets; recorded, not hidden.
- `the_first_limb_composes_positionally_with_the_inner_fold` —
  `(Z + q·n)/B = e + Z_hi + q·n_hi` and the shared `e`.

The integration test additionally asserts the decoded bindings, the refusal of
the old premise, the first-limb composition against the fold's modulus, the
recovered combined target with `e`, its construction-site label, and the finite
telescope on the recovered relation.

### 15.7 Scope

The result is a typed linear relation and a finite transport certificate, with the
corrected entry-carry lemma kernel-checked (`hyps=0`, mask `[1;2;3]`).  It is not
a complete machine-code theorem, no sealed target was used, and the remaining
surviving term for the bare `T = Z + B^K·C` is the corrected machine carry
`e = z0·C_inv − u·n0`, not `z0·C_inv`.

### 15.8 Tracked diff

`src/tools/arith_derive/montgomery.rs` was tracked at `31165bb` and was clean at
intake (`git status --short` empty for the file); the changes below are this
task's.  `TODO.md` was already modified at intake and is not touched here.

```text
$ git --no-pager diff --stat
 TODO.md                                     |  71 ++++++
 research/receipts/xcii364-mont-discovery.md | 180 +++++++++++++++
 src/tools/arith_derive/library_fact.rs      |  27 ++-
 src/tools/arith_derive/mod.rs               |   3 +-
 src/tools/arith_derive/montgomery.rs        | 571 ++++++++++++++++++++++++++++++++++++++++++------
 tests/xcii364_mont_discovery.rs             | 147 +++++++++----
 tools/conservation_check.ml                 |  22 +-
 7 files changed, 899 insertions(+), 122 deletions(-)
```

## Repository-state correction (T11.63.6, 2026-12-09)

The "No commit or push" lines above were true when written. They are not the
current repository state: the work in this receipt (through §15, T11.63.1) was
subsequently committed. The historical lines are left intact; this section
records the commit.

- Commit containing the work: `2706691` — T11.63.1: decode the truncated
  Montgomery multiplier with the high-word ghost
- Full SHA: `2706691738ff2f0cea4c0e5499f892873d469cf0`
- Branch at writing: `staging`; HEAD at writing: `60141a7`

This correction is itself uncommitted at the time of writing; regenerate the
state after committing with `tools/receipt_state.sh`.
