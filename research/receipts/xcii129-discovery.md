# XCII.129 — split the defect operator and discover the correction (T11.25.1, T11.25.2, T11.25.6)

Scope: `Transition::defect` fused two operations — substituting the post-state
outputs (the literal `F(s') - F(s)`) and reducing modulo the certified facts.  They
are now separate.  A second, new path discovers the overflow correction from
**primitive per-instruction facts only** instead of reconstructing it from a
pre-built corrected relation.  The correction solver now reports existence,
non-uniqueness and discovery distinctly, with an exact-divisibility rule over
`Z[B]`.  Base commit `d5ce7f4` (`staging`).  No network, no HOL rebuild, no proof
run (this task is pure Rust algebra).  `src/tools/emit.rs`, the ledger, the
evaluator and the six anchor paths were not touched.

## Resources

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          51          30           0          44          74
Swap:            125           7         118
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          50          30           0          45          75
Swap:            125           9         115
```

Cap = `min(12 GiB, available/3)` = `min(12, 24)` = **12 GiB** before and
`min(12, 25)` = **12 GiB** after.  Every `cargo check`, `cargo test` and
`cargo clippy` ran through `tools/cap.sh`, one process at a time.  Disk after the
work: `161G` free on `/mnt/1tb_kingston` (>= 3 GB floor).  No HOL build was
needed; the stamp was not consulted.  `.bench/` artefacts are not committed.

---

## 1. The two operations (T11.25.2)

The old fused `Transition::defect` is now expressed as two public operations over
new typed wrappers:

```rust
pub fn transition_difference(
    invariant: &StateExpression,
    transition: &SemanticTransition,
) -> TwoStateExpression;

pub fn reduce_residual(
    expression: &TwoStateExpression,
    facts: &CertifiedFactSet,
) -> AlgebraicResidual;
```

* `transition_difference(F, T)` is the literal `F(s') - F(s)`: it renames the
  `@0` state values of `F` to `@1`, subtracts the original, and keeps everything
  else.  It performs **no** output substitution and **no** reduction; both state
  versions survive in the result.
* `reduce_residual(D, facts)` eliminates the quantities the facts define.  Each
  admitted fact `c*pivot + rest = 0` with a unit `c` is used to substitute
  `pivot = -rest/c`; the substitution repeats to a fixed point, so a pivot
  introduced by an earlier fact is itself eliminated.  Unit pivots keep it exact
  and total on the admitted triangular systems.

`CertifiedFactSet::new` refuses a pivot without a unit coefficient
(`DefectRefusal::FactSetRefused`), which is exactly the restricted triangular
class.  `FactOrigin` distinguishes `Instruction { mnemonic }` (one instruction's
semantic relation) from `Derived`, so a fact set can be checked to contain only
primitive relations.

Tests (separate):
`the_unreduced_difference_retains_both_state_versions` and
`reduction_eliminates_both_state_versions`.

---

## 2. Discovery from primitive facts (T11.25.1)

The old `derive_overflow_correction()` builds `window.true_relation()` with the
overflow channel **already inserted**, then offers that channel and recovers its
coefficient — algebraic reconstruction.  The new path starts from primitive
facts only.  The `madd` inner slice is four instructions, each one equation:

```
mul  x14, x11, x12 : x14 - x11*x12 = 0
adds x6, x6, x14   : x6' + B*c1 = x6 + x14
adcs x7, x7, xzr   : x7' + B*c2 = x7 + c1
adc  x8, x8, xzr   : x8' + B*q  = x8 + c2
```

`q` is the carry out of the top word — the overflow the additions leave.  It is a
primitive carry variable that already occurs in the `adc` fact; no constructor
inserts it.

The naive invariant is `F = A' - A - x11*x12` with `A = x6 + B*x7 + B^2*x8`.
`discover_primitive_correction(&naive, &facts)` reduces `F` modulo the facts,
offers every fact-set quantity the facts do not determine as a correction channel,
and lets the solver select one.  The entry point's signature has **no parameter
for a corrected relation** (`a_pre_built_corrected_relation_is_not_required`).

Printed run (`cargo test ... -- --nocapture --exact the_overflow_correction_is_discovered_from_primitive_facts`):

```
discovery: defect = `(-B^3)*q`
discovery: outcome = Discovered { coefficients: [BasePoly { coeffs: [ExactInt { negative: false, limbs: [] }, ExactInt { negative: false, limbs: [] }, ExactInt { negative: false, limbs: [] }, ExactInt { negative: true, limbs: [1] }] }], corrections: [Value(Name("q"))] }
discovery: selected correction = `q` with coefficient `-B^3`
discovery: invariant = `(1)*x6@1 + (B)*x7@1 + (B^2)*x8@1 + (-1)*x6@0 + (-B)*x7@0 + (-B^2)*x8@0 + (-1)*x11@0*x12@0 + (B^3)*q`
discovery: D_T I = ``
```

`D_T I = ` empty is the zero residual (`reduce_residual` of `I` is the empty
linear form).  So: the defect is `-B^3*q`; the selected correction is the
overflow quantity `q` itself (not a supplied channel); its coefficient is exactly
`-B^3` (the `Z[B]` polynomial with a single `-1` at degree 3), and `D_T I = 0`.

The test also asserts `facts.all_instruction_relations()`: every equation in the
input fact set is a per-instruction semantic relation.

---

## 3. The three solver outcomes (T11.25.6)

`solve_correction_channels(target, channels)` classifies `M lambda = d` over
`Z[B]`:

* `NoCorrection` — `d` is not the image of `M` (including a non-exact division:
  a coefficient that does not divide is refused, never rounded).
* `NonUnique { free }` — an exact solution exists but `ker M != {0}`; `free`
  names the shared directions.
* `Discovered { coefficients, corrections }` — an exact, unique solution.

Printed outcomes from the three tests:

```
uncorrectable: outcome = NoCorrection
non-unique: outcome = { free: [Value(Name("q"))] }        # CorrectionOutcome::NonUnique { free: [q] }
non-divisible: outcome = NoCorrection
```

`-B^3*q = lambda * 2*q` has `lambda = -B^3/2`, which is not a polynomial in
`Z[B]`; the division goes through `BasePoly::div_exact_poly`, returns `None`, and
the solver reports `NoCorrection` rather than rounding.

---

## 4. Restricted completeness — stated, not overclaimed

The solver decides exact solvability only for the **admitted triangular
systems**: a correction basis whose defect columns each own a pivot quantity with
a unit coefficient in `Z[B]`.  Full column rank is certified by peeling columns
that own a quantity unique among the remaining columns; a failed peel leaves the
stuck columns as kernel directions.

This is **not** a general completeness theorem, and it is **not** claimed that
every residual is correctable.  When `d` falls outside `im M` the solver reports
`NoCorrection`; expanding the basis is left explicit and open:

> **Basis-expansion question.**  Which additional channels must be admitted so
> that `im M` covers a given residual, and does a finite complete basis exist for
> the transitions the decoder admits?  Not answered here.  Over `Z[B]` the
> relevant statement is `M lambda = 0 => lambda = 0` for the finite basis (full
> column rank / a left inverse), not field elimination; exact divisibility, not a
> rational solve, is the criterion.

The same restricted statement is in the doc comment on `CorrectionOutcome` in
`src/tools/arith_derive.rs`.

---

## 5. Tests

New tests in `tests/tools_arith_derive.rs` (all pass):

```
test the_unreduced_difference_retains_both_state_versions ... ok
test reduction_eliminates_both_state_versions ... ok
test the_overflow_correction_is_discovered_from_primitive_facts ... ok
test a_pre_built_corrected_relation_is_not_required ... ok
test an_uncorrectable_defect_reports_no_correction ... ok
test a_non_unique_correction_reports_its_free_directions ... ok
test a_non_divisible_coefficient_is_refused_not_rounded ... ok
```

`cargo test --offline --test tools_arith_derive`:

```
test result: ok. 75 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

(Previous suite size 68; the seven new tests account for 75.)

---

## 6. Non-regression

### 6.1 Six anchors byte-identical

`src/tools/emit.rs` is untouched (`git status` shows only the two files below).
Re-hashed from the recorded anchor files (`.bench/xcii123/anchors/`, identical to
`.bench/xcii121/anchors/`, not modified):

| anchor | task | bytes | SHA-256 |
|---|---|---:|---|
| `fec6d538…` | `arm.bignum_add` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` |
| `74f29f03…` | `arm.bignum_sub` | 376644 | `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9` |
| `04a6a56e…` | `x86.bignum_add` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` |
| `674d3ed9…` | `x86.bignum_sub` | 376452 | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` |
| `9e5fe2d5…` | `x86.bignum_add` (`BIGNUM_ADD_WINDOWS_CORRECT`) | 373177 | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` |
| `035e1634…` | `x86.bignum_sub` (`BIGNUM_SUB_WINDOWS_CORRECT`) | 377206 | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` |

Each is `cmp`-identical to `.bench/xcii121/anchors/`.

### 6.2 Full suite

`cargo test --offline`, aggregated over all suites:

```
suites=100 passed=1189 failed=0 ignored=7
```

No `FAILED` line and no `panicked at`.  The previous total was 1182; the seven
new tests account for the difference.  The ledger test ran; the ledger is
untouched at **253** (`research/axis-a/coverage-summary.json` still reads
`"official_accepted": 253`).

`cap.sh: group=1651219 rc=0 sampled_group_peak_rss_kb=9767192 max_process_vmhwm_kb=2326248`

### 6.3 Clippy

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.25s
cap.sh: group=1648519 rc=0 sampled_group_peak_rss_kb=2030488 max_process_vmhwm_kb=1003404
```

rc = 0, no warning.  `rustfmt --edition 2021 --check src/tools/arith_derive.rs
tests/tools_arith_derive.rs` is clean (rc = 0).

### 6.4 Diff

```
$ git diff --stat
 src/tools/arith_derive.rs   | 630 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 tests/tools_arith_derive.rs | 361 +++++++++++++++++++++++++++++++++++--
 2 files changed, 980 insertions(+), 11 deletions(-)
```

---

## 7. What remains

- **Kernel-certified transition (T11.25.7).**  The primitive facts here are the
  decoded instruction semantics, not a HOL Light theorem.  Deriving
  `!s. transition(s, s')` from the AArch64 model in HOL Light, and binding it to
  the discovery path, is not done.
- **Outer-loop composition.**  The discovery is at the single-iteration register
  slice.  Composing the inner sum with the outer `madd` loop — the register words
  as channels across the two loops and the schoolbook weight `B^(i+j)` — is still
  open (the obstruction recorded in XCII.121 §4).
- **General completeness / basis expansion.**  Only the admitted triangular
  systems are decided; the basis-expansion question in §4 is named, not answered.
- The `madd` routine still refuses; no answer was emitted and no judge `OK` is
  claimed.
