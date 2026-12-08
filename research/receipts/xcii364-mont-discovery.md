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

## 6. Tests and lint (verbatim)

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

## 7. Files changed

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
