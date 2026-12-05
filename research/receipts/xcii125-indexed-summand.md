# XCII.125 — the summand is a typed indexed expression (T11.22.7)

Scope: replace `PartialSum { term: quantity.render(), index: "k" }` with a
typed indexed expression, capture-avoiding substitution, the kernel
`seq_sum` renderer, and a recorded invariance fact. Base commit `b887eae`
(`staging`). No HOL rebuild, no proof construction, no network. `src/tools/emit.rs`
was not touched.

## Resources

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          65          10           0          44          59
Swap:            125           6         119
```

Cap = min(12 GiB, 59/3 = 19.6 GiB) = **12 GiB**. Every build, test and clippy
invocation below ran through `tools/cap.sh`. Sample wrapper lines:

```
cap.sh: group=1542744 rc=0 sampled_group_peak_rss_kb=2017076 max_process_vmhwm_kb=1001920   # clippy
cap.sh: group=1546566 rc=0 sampled_group_peak_rss_kb=9716884 max_process_vmhwm_kb=2422724   # cargo test (first full run)
cap.sh: group=1567635 rc=0 sampled_group_peak_rss_kb=338448 max_process_vmhwm_kb=312148     # cargo test (rerun, warm build)
```

One build at a time; no two proof builds; no HOL image was rebuilt.

## The AST

The rendered-string summand is gone. `src/tools/arith_derive.rs` now has:

```rust
pub struct IndexVar(String);                 // the binder, e.g. `k`

pub enum InvarianceFact {
    NotWrittenInRegion { base: String },     // the SSA justification
}

pub struct StateRead {
    quantity: ValueTerm,
    index: Option<IndexVar>,                 // Some(k): read at the iteration
    invariance: Option<InvarianceFact>,      // Some(...) iff index is None
}

pub enum Expr {
    Var(String),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    StateRead(Box<StateRead>),
    Bind(IndexVar, Box<Expr>),               // a nested binder
}

pub struct IndexedExpr { var: IndexVar, body: Expr }

pub enum ValueTerm {
    // ...
    PartialSum { body: Box<IndexedExpr>, bound: String, outer: Option<String> },
}
```

`StateRead` is reachable only through `Expr`; the `Box` at `StateRead`/`Bind`
and at `PartialSum::body` keeps the mutually recursive types finitely sized.
`ValueTerm::PartialSum` is boxed so the `Quantity` inside refusal variants stays
below clippy's `result_large_err` threshold (the unboxed form failed `-D warnings`
with 8 `result_large_err` errors).

`RegionWrites` is the SSA summary the builder consults:

```rust
pub struct RegionWrites { known: bool, written: BTreeSet<String> }
impl RegionWrites {
    pub fn unknown() -> Self;                       // index every read
    pub fn of_written<I, S>(bases: I) -> Self;      // known region
    pub fn from_body(arch: Arch, body: &[Step]) -> Self;
    pub fn writes(&self, base: &str) -> bool { !self.known || self.written.contains(base) }
}
```

A read of a base the region writes becomes `StateRead { index: Some(k) }`.
A read of a base it does not write becomes `StateRead { index: None,
invariance: Some(InvarianceFact::NotWrittenInRegion { base }) }`. The
conservative `unknown()` region indexes every read, which is the direction that
can never invent an unfounded invariance; the old renderer was the opposite
(it never indexed anything).

## The substitution rule

`Expr::subst(&self, var: &IndexVar, term: &Expr) -> Expr` is capture-avoiding:

- `Var(n)`: replace with `term` iff `n == var`, else unchanged.
- `Add`/`Mul`: recurse on both operands.
- `StateRead`: if `index == Some(var)` and `term` is a plain variable, replace
  the index; otherwise unchanged (a state-read index is a variable slot).
- `Bind(binder, body)`:
  - if `binder == var`, the binder shadows `var`, so the node is unchanged;
  - else if `term` has `binder` free, choose `fresh` not in
    `free_vars(body) ∪ free_vars(term) ∪ {var}`, rename the binder, substitute
    the renamed body, then substitute `var := term`;
  - else recurse under the binder.

`free_vars` collects `Var` names, state-read indices, and the free variables of
binder bodies (subtracting the binder). The shadowing case is the classic
`(\k. j + k)[j := k]`, which becomes `\k_f1. k + k_f1`: the substituted free `k`
is not captured, and the renamed variable is bound.

## The renderer

There is one renderer for the sum. `IndexedExpr::render_sum(bound)` emits

```
seq_sum (\k. <body>) <bound>
```

which is exactly the kernel fact `TELESCOPE_STEP` in `tools/telescope_check.ml`
(`seq_sum` is the num-indexed recursion defined there, not the set-based `nsum`).
The weighted (schoolbook positional) form is `render_weighted_sum`, emitting
`seq_sum (\k. 2 EXP (64 * (outer + k)) * <body>) <bound>`; it is left unused by
the current caller because `PartialSum::outer` is still `None` at this layer.
`StateRead::render` emits `base k` when indexed and the versioned symbol (e.g.
`x11@0`) when invariant.

## The tests (five; the first two carry the defect)

All in `tests/tools_arith_derive.rs`. The pre-change renderer emitted
`(SUM k < N. x11@0*x12@0)` — a constant in `k`; the targeted assertions below
fail against that output. The new tests are part of the committed suite and pass
here.

1. `the_summand_of_a_varying_operand_depends_on_the_index`. With
   `RegionWrites::of_written(["x12"])`, a read of `x12@0` renders
   `seq_sum (\k. x12 k) N`; the assertion rejects `x12@0`. In the product
   `x11@0 * x12@0`, `x12 k` varies and `x11@0` is fixed. **This is the `k`
   dependence the old string summand could not express.**
2. `a_loop_invariant_operand_may_stay_unindexed_and_records_why`. `x11` is not
   written in the region, so its read is unindexed and carries
   `InvarianceFact::NotWrittenInRegion { base: "x11" }`; the rendering is
   `seq_sum (\k. x11@0) N`.
3. `substitution_avoids_capture`. `(\k. j + k)[j := k]` renames the binder; the
   body is `k + k_f1`, the substituted `k` stays free, and the renamed variable
   is bound by the outer binder.
4. `the_indexed_sum_renders_to_the_kernel_form`. From the decoded inner loop
   (`RegionWrites::from_body`) the sum renders in the `seq_sum (\k. ...)` form,
   the loaded `x12` is indexed, and the fixed `x11` is not.
5. `the_certificate_records_the_index_and_the_invariance_fact`. The certificate's
   `index` is `k`; its `result` carries the typed `IndexedExpr`; the invariant
   read stores the `NotWrittenInRegion` fact, and another read is indexed.

Targeted suite result:

```
running 58 tests
...
test a_loop_invariant_operand_may_stay_unindexed_and_records_why ... ok
test substitution_avoids_capture ... ok
test the_certificate_records_the_index_and_the_invariance_fact ... ok
test the_indexed_sum_renders_to_the_kernel_form ... ok
test the_summand_of_a_varying_operand_depends_on_the_index ... ok
test result: ok. 58 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## The rendered inner-loop sum (printed)

`RegionWrites::from_body(Arch::Arm, decoded_inner_loop())` writes
`{x12, x14, x6, x7, x8, x13}` and not `x11` (the fixed `a[i]`). The test prints:

```
inner-loop sum: x6@N + B*x7@N + B^2*x8@N = x6@0 + B*x7@0 + B^2*x8@0 + seq_sum (\k. (x11@0 * x12 k)) N
```

Before the change the same relation rendered `... + (SUM k < N. x11@0*x12@0)`,
with no index. The summand is now a real function of the iteration.

## Non-regression

`cargo test --offline`, 100 suites: **1171 passed / 0 failed / 7 ignored**,
exit `0`. The body suite of `tools_arith_derive` is 58/58 (the targeted tail
above). Doc-test tail:

```
running 8 tests
test src/tools/arith_derive.rs - tools::arith_derive::DischargedObligation (line 4904) - compile fail ... ok
test src/tools/arith_derive.rs - tools::arith_derive::ZeroCarryWitness (line 318) - compile fail ... ok
...
test result: ok. 7 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.80s
cap.sh: group=1542744 rc=0 sampled_group_peak_rss_kb=2017076 max_process_vmhwm_kb=1001920
```

The six anchors, re-hashed from the recorded anchor files
(`.bench/xcii123/anchors/`; the same bytes as `xcii115`/`xcii117`):

| anchor | task | bytes | SHA-256 |
|---|---|---:|---|
| `fec6d538…` | `arm.bignum_add` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` |
| `74f29f03…` | `arm.bignum_sub` | 376644 | `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9` |
| `04a6a56e…` | `x86.bignum_add` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` |
| `674d3ed9…` | `x86.bignum_sub` | 376452 | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` |
| `9e5fe2d5…` | `x86.bignum_add` (`BIGNUM_ADD_WINDOWS_CORRECT`) | 373177 | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` |
| `035e1634…` | `x86.bignum_sub` (`BIGNUM_SUB_WINDOWS_CORRECT`) | 377206 | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` |

`src/tools/emit.rs` is untouched, so the byte-identical emission tests pass in
the full suite. The ledger `research/axis-a/coverage-summary.json` still reads
`"official_accepted": 253` and was not modified. No proof ran; no evaluator ran.

`git diff --stat` for this change:

```
 CHANGELOG.md                |  29 ++++
 TODO.md                     |  22 ++-
 src/tools/arith_derive.rs   | 565 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++----
 tests/tools_arith_derive.rs | 222 +++++++++++++++++++++++--
 4 files changed, 789 insertions(+), 49 deletions(-)
```

## What remains

T11.22.7 is done for the register-level inner sum. Still missing, and not
claimed:

- **Outer-loop composition.** The summed inner relation is not yet composed with
  the enclosing loop; the accumulator words still have to be carried as channels
  across the two loops.
- **Positional weights.** The schoolbook reading is
  `P_{i,k} = Σ_{j<k} B^{i+j} a_i b_j`. `PartialSum::outer` is `None`, and
  `render_weighted_sum` is the renderer for that shape, but no caller has
  established the per-pass positional advance. The parse of `B^(i+j)` remains
  the next missing fact.
- **Range and termination obligations.** `T11.22.6` (certified bound/termination)
  and the range obligation `A + x*y < B^3` are still stated, not proved. The
  no-`OK` position for `madd` is unchanged.
- **SSA source.** `sum_over_bound` defaults to `RegionWrites::unknown()` (every
  read indexed). The decoded `RegionWrites::from_body` is exercised by the tests;
  the production path in `emit.rs` was not modified to pass a region, so it stays
  on the conservative default. That is sound (over-indexing never invents
  invariance) but it does not yet record the real `x11` invariance on the
  emission path.
