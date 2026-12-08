# XCII.364 — liveness-aware carry-chain lifter and the fold-consuming outer
# composition for `arm.bignum_montredc` (T11.56.3.2 / T11.58.5.4)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `21d9236`), no branch/commit/push.
- **Target:** the **development-exposed** analogue
  `arm.bignum_montredc.BIGNUM_MONTREDC_CORRECT`, object
  `.bench/s2n-bignum/arm/generic/bignum_montredc.o`
  (sha256 `34eaad99d5a0fde9d30587511826233f0ea58cfb76edf5108d5372deee5ae412`).
  This is **not** one of the 12 sealed targets. **No sealed target was read,
  probed, constructed or emitted for.** `TODO.md`, `research/axis-a/**` and
  `tools/montredc_check.ml` are untouched.
- **One-line result:** the generic **liveness-aware carry-chain lifter** is
  implemented. On the **real** decoded outer body `compose_outer_fold` now
  composes the carry/source pass **and** substitutes the inner fold, so the outer
  per-pass residual `D_T F` is **formed** and printed. `introduce_weighted_sum`
  still **refuses**: the residual carries no free per-pass multiplier `d` and no
  outer exponential weight `W`. This is a **precise negative**, not a candidate.
  The exact next obstruction is the **distributive factoring** of `d` out of the
  inner positional modulus sum plus an **outer weighted summation** (§4). The
  inner positional fold still emerges. No kernel check is attempted (no
  candidate); `MONT_FOLD_N` remains the closer. No live complete Montgomery proof
  is claimed.

## 0. Resource record

`free -g` before the final tests/clippy (`available` 100–101 GB ≥ 3 × 12 GiB):

```
               total        used        free      shared  buff/cache   available
Mem:             125          23          88           0          12         101
Swap:            125          21         104
```

Disk: `/dev/nvme1n1p1 1.3T 1.2T 126G 91%` (≥ 3 GB free throughout). Every
allocating command ran through `tools/cap.sh`: `8G` for `cargo test`, `12G` for
`cargo clippy --all-targets`. No proof-bearing build was run in this step (no
candidate emerged), so there is no new kernel cap/peak; the previous step's
`MONT_FOLD_N` reconfirmation (peak 242,696 KB) stands.

## 1. What was added (generic, no routine/register/task keys)

### 1.1 Liveness-aware carry-chain lifter (`lift.rs`, `lift_body_events`)

Three generic rules, all derived from the decoded semantics, not names:

1. **Flag-only arithmetic form.** An instruction with `info.form.is_some()` but
   `info.dest.is_none()` (`cmp`/`cmn`, `ccmp`/`ccmn`) is lifted as a
   `StateEffectKind::FlagWrite` — it reads its sources, writes the carry flag, and
   contributes **no** digit equation. Previously this hit
   `let dest = info.dest.ok_or(LiftRefusal::UnsupportedShape)`.
2. **Carry-live non-carry add/sub.** A pre-pass computes, for every carry-writing
   instruction, whether its carry-out is consumed by a later `reads_carry`
   instruction before any intervening carry-flag write (widening multiplies do
   not clobber; a `cmp`/`cmn`/unmodelled flag writer does). A non-carry,
   product-free `adds`/`subs` whose carry is live is now lifted as a digit add
   (`if !reads_carry && !consumes_product && !carry_live[i]` drops it instead of
   `!reads_carry && !consumes_product`). So `adds x10,x10,x13; adc x14,x14,xzr`
   is a genuine chain step, while a loop-control `adds`/`subs` before a branch is
   still omitted.
3. **Flag write as a typed boundary.** The `cmp` records a flag invalidation only
   when a carry was already live; the liveness decision is made by
   `invalidated_across_equations` (§1.2).

### 1.2 Liveness-aware flag invalidation (`eliminate.rs`)

`invalidated_across_equations` no longer refuses whenever *any* carry equation
precedes and *any* carry reader follows. The new `carry_live_across(lifted,
position)` refuses only when a carry **used at a later equation** has its
**producer at an earlier equation** (or is the loop-entry carry `c0`, produced
outside the body). A carry already dead at the `cmp` is not disturbed, so the
`cmp` between the inner run (ending at `adc x14,xzr,xzr`) and the source run
(starting at `adds x10,x10,x13`) is not a continuity refusal.

### 1.3 `compose_all` side-condition scoping (`eliminate.rs`)

A pre-existing latent bug surfaced once the source add became part of the
elimination: the global `SideCondition::InitialCarry` was attached to **every**
pairwise compose certificate, but an intermediate sub-chain (the `x14` top-carry
run) legitimately does not mention `c0`, so its certificate failed
`CertificateError::SideCondition`. `compose_all` now keeps the `InitialCarry`
condition only for a pair that actually contains the boundary carry (so a
boundary dropped by a cancellation is still refused), and passes the other side
conditions (limb base, operand width) through unchanged.

### 1.4 Tests

- `tests/tools_arith_derive.rs`: `a_flag_only_compare_lifts_and_the_outer_carry_chain_composes`
  (outer carry/source body lifts as `cmp`→`FlagWrite`, `adds`→digit add, and
  composes), `a_loop_test_does_not_become_a_digit_add` (loop-control `adds` +
  `cmp` contribute no equation), `a_carry_clobbered_while_live_still_invalidates`
  (`FlagInvalidated { instruction: 1 }`).
- `src/tools/arith_derive/fold.rs`:
  `an_outer_body_that_does_not_read_the_fold_exit_is_refused`
  (`OuterFoldRefusal::MissingBoundary`).
- `tests/xcii364_mont_discovery.rs`: the old "refuses at the lifter" test is
  replaced by `the_fold_consuming_outer_composition_forms_and_a_candidate_is_sought`,
  which runs the real decoded outer body through the fold substitution and the
  residual, and pins the current negative structurally (no free multiplier, no
  outer weight).

## 2. The inner fold (still emerging)

On the decoded inner body `[0xa4, 0xcc]` `sum_weighted_fold_composition` still
produces:

```
discovered fold: 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0
  + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k)
  = c0 + x10@0
  + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k)
  + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k))
fold scale=1 carry_pairs=["c", "x10"]
```

## 3. The real outer body now composes: exact verbatim result

Outer body (after the inner latch `0xd0`, through the outer test `0x100`), 12
steps:

```
[(212,"adcs"), (216,"adc"), (220,"add"), (224,"cmp"), (228,"b.hs"),
 (232,"ldr"), (236,"adds"), (240,"adc"), (244,"sub"), (248,"str"),
 (252,"add"), (256,"cmp")]
```

`compose_outer_fold` on this body (verbatim, `--nocapture`):

```
outer composed relation: x10@2 + B*x14@2 = x10@0 + x14@0 + c0 + x13@0
substitution: [("c0", "c@X0"), ("x10@0", "x10@X0")]
combined relation (fold + outer): 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * store_x11_2 k) + x10@2 + B*x14@2 = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * reload_x11_0 k) + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + x10@X0 + x14@0 + c@X0 + x13@0
outer per-pass residual D_T F: 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0 + x10@2 + B*x14@2 = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + x10@X0 + x14@0 + c@X0 + x13@0
NO c*W*q monomial in the residual (recorded negative, not fabricated): 2 EXP (64 * 1 * X0) * c@X0 + 2 EXP (64 * 1 * X0) * x10@X0 + x10@2 + B*x14@2 = c0 + x10@0 + nsum {k | k < X0} (\k. 2 EXP (64 * k) * (x9 k * x13 k)) + x10@X0 + x14@0 + c@X0 + x13@0
```

So the outer relation **is** formed (`x10@2 + B·x14@2 = x10@0 + x14@0 + c0 +
x13@0`), the fold's two carry bases `c` and `x10` **are** substituted
(`c0 → c@X0`, `x10@0 → x10@X0`), and the residual `D_T F` **is** formed. But
`introduce_weighted_sum` finds no `c·W·q` monomial. **No candidate
`Z + W·C = X·+n·Q` (or any other form) emerges.**

## 4. The exact next obstruction

The residual is one decoded pass; it has neither factor `introduce_weighted_sum`
needs:

- the **outer exponential weight** `W = B^{X7}` never occurs (asserted
  `residual.coefficient(&outer_weight.quantity()).is_none()`), and
- the **per-pass multiplier** `d = X9` occurs only *inside* the inner positional
  product sum `nsum {k | k < X0} (\k. B^k · (x9 k * x13 k))`, never as a free
  factor (asserted `residual.coefficient(&X9).is_none()`).

Two generic capabilities are therefore still missing:

1. **Distributive factoring out of a positional weighted sum.** The inner
   contribution is `Σ_k B^k (d · m_k)` with `d` the per-pass multiplier and `m_k`
   the modulus limbs. Pulling the common factor out gives
   `d · (Σ_k B^k m_k)`, and `Σ_k B^k m_k` is the positional **modulus** `N`. The
   product sum is currently an opaque `PartialSum` atom; a generic rule to expand
   a product over a positional sum and re-collect a factor common to every
   summand is needed. This is the `Σ B^k(d·m_k) = d·Σ B^k m_k` bridge named in
   the previous step; it is still the first missing piece.
2. **Outer summation with the exponential weight.** Even after (1) the residual
   is a single pass holding `d·N`, with no `W`. Summing the per-pass residual
   over the decoded outer bound introduces `W = B^p` and makes `d` the indexed
   per-pass multiplier `d_p`; the modulus term becomes `N·Σ_p B^p d_p = N·Q`.
   The existing `compose_outer`/`OuterLoopContract` path sums a **unit-front**
   `Summation`, whereas the fold is a `FoldSummation` with **ratio-`B`** fronts
   and is not consumed by that path; extending it to consume a fold (or lifting
   the fold to an outer-bound `Summation`) is the second missing piece.

Together, (1)+(2) would present `introduce_weighted_sum` the monomial `N·W·d`
(`c = N`, `q = d`) and propose `N·Q`, `Q = Σ_p B^p d_p`. No hand-encoded
invariant was substituted for this derivation; the run above is the raw pipeline
output.

## 5. Kernel check

No candidate invariant emerged, so no new kernel check was attempted in this
step. `MONT_FOLD_N` remains the kernel closer and was reconfirmed at this HEAD in
the previous step (`hyps=0`, stamp `[1; 2; 3]`, `===MONTREDC_FOLD_OK===`, peak
242,696 KB). `tools/montredc_check.ml` is byte-identical. No proof artifact
connects it to the inner fold, and no close of the discovered fold/invariant is
claimed.

## 6. Tests and lint (verbatim)

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
test result: ok. 104 passed; 0 failed; 0 ignored; 0 measured; 526 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 138 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --test tools_derive --test tools_emit \
    --test xcii220_accumulator --test xcii229_accumulator_certificate \
    --test xcii264_accum_general --test xcii254_accum_standalone
tools_derive: 32 passed; tools_emit: 18 passed; xcii220: 2 passed;
xcii229: 4 passed; xcii254: 2 passed; xcii264: 2 passed; 0 failed (each).

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile ...; rc=0
```

New tests this step: `a_flag_only_compare_lifts_and_the_outer_carry_chain_composes`,
`a_loop_test_does_not_become_a_digit_add`,
`a_carry_clobbered_while_live_still_invalidates`,
`an_outer_body_that_does_not_read_the_fold_exit_is_refused`, and
`the_fold_consuming_outer_composition_forms_and_a_candidate_is_sought`.

## 7. Scope and what is *not* claimed

- **Exposed analogue only.** `arm.bignum_montredc`; no sealed target was read,
  probed, constructed or emitted for. The sealed `x86.bignum_montredc` was not
  read. No test named `sealed_*` was run.
- **Composition forms; no candidate.** The outer pass now composes, the inner
  fold substitutes, and `D_T F` forms, but `introduce_weighted_sum` refuses. There
  is no discovered outer invariant. The §3 text is the pipeline's own output, not
  a hand-encoded relation.
- **No live complete Montgomery proof.** `MONT_FOLD_N` remains a standalone
  kernel-checked lemma; the partial route still reports its residuals and is never
  judged `OK`.
- **No hand-encoded invariant presented as discovery.** The only
  `Z + W·C = X + n·Q` text in the tests is built by the parameterised accumulator
  helper on a **constructed** residual and is labelled `CONSTRUCTED (not
  discovered)`.

## 8. Files changed

```
$ git --no-pager diff --stat
 src/tools/arith_derive/eliminate.rs | 234 +++++++++++++++++++++++++++++++++++++++++++++++++++-----
 src/tools/arith_derive/lift.rs      | 170 +++++++++++++++++++++++++++++++++++++++-
 src/tools/arith_derive/mod.rs       |   4 +
 src/tools/arith_derive/sum.rs       | 138 ++++++++++++++++++++++++++++++---
 tests/tools_arith_derive.rs         | 174 +++++++++++++++++++++++++++++++++++++++--
 5 files changed, 681 insertions(+), 39 deletions(-)

$ git --no-pager status --short
 M src/tools/arith_derive/eliminate.rs
 M src/tools/arith_derive/lift.rs
 M src/tools/arith_derive/mod.rs
 M src/tools/arith_derive/sum.rs
 M tests/tools_arith_derive.rs
?? research/receipts/xcii364-mont-discovery.md
?? src/tools/arith_derive/fold.rs
?? src/tools/arith_derive/weighted_sum.rs
?? tests/xcii364_mont_discovery.rs
```

The `diff --stat` is the whole working-tree delta over base `21d9236` (the prior
steps' uncommitted work plus this step). This step's own edits are `lift.rs`
(liveness lifter), `eliminate.rs` (`carry_live_across`, `compose_all` side-condition
scoping), `fold.rs` (missing-boundary test), `tests/tools_arith_derive.rs` and
`tests/xcii364_mont_discovery.rs`. No other file changed: `TODO.md`,
`research/axis-a/**` and `tools/montredc_check.ml` are byte-identical.
