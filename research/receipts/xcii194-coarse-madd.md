# XCII.194 — the coarse destination partition and the coarse conservation assembly

Date: 2026-12-06. Branch: `staging`. Scope: TODO T11.41.8.1–T11.41.8.5 and
T11.41.1.4. All numbers and command lines below are pasted command output;
nothing is hand-typed.

## What changed

- `src/tools/arith_derive/destination.rs` (new)
  - A. `DestinationPartition { affected_limb, unaffected_region,
    positional_weight, preservation, whole_array_update, node }` and
    `destination_partition(&MaddRelations, &mut CoarseGraph)`.  The node is
    `MathematicalStructure::MemoryPartition`, the interface fills all five
    fields, the evidence is `EvidenceStatus::Definitional`.
  - B. `CoarseAssembly { components, coefficients, target }` with `check()`, and
    `assemble_coarse_conservation(&MaddRelations) -> Result<..>`.  Each component
    is derived from a decoded relation and replayed before it is stored; a failed
    derivation is an `Err`, not a fabricated form.
  - C. `CoarseningMeasurement { level, atoms, providers, monomials }`,
    `measure_madd_levels`, and `madd_residual_forms` (a receipt accessor over the
    same exact path).
  - D. `carry_chain_signature(Arch, &[Step]) -> Result<String, String>` (the
    ISA-neutral coarse carry signature from `lift_step`).
- `src/tools/arith_derive/mod.rs`: register `mod destination; pub use
  destination::*;` (2 lines).
- `tests/xcii194_destination.rs` (new): the six behaviours.
- `research/receipts/xcii194-coarse-madd.md` (this file).

Not touched: `src/tools/emit.rs`, `src/bin/capture_outcome.rs`,
`src/tools/arith_derive/{coarsen,signature,multiscale,inverse,solve,construct,ghost,remainder,lift,expr}.rs`,
`coverage.csv`, `TODO.md`, HOL files.

## Resource preflight (AGENTS.md §7, §7a)

`free -g` and `/proc/pressure/memory` before the run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          92           0          15         107
Swap:            125          25          99
some avg10=0.04 avg60=0.60 avg300=0.47 total=1058506065
full avg10=0.04 avg60=0.59 avg300=0.46 total=1049762675
```

```
mem_guard: available_gb=105 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
```

`free -g` and `/proc/pressure/memory` after the run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          16          93           0          16         108
Swap:            125          28          96
some avg10=0.00 avg60=0.84 avg300=0.83 total=1062732338
full avg10=0.00 avg60=0.83 avg300=0.81 total=1053819007
```

## Commands and cap lines (verbatim)

Every build/test/clippy command ran one at a time under `tools/cap.sh 12G`.  The
first test run (`rc=101`) is the pre-fix failure: the per-pass carrier expansion
used `B^2` on the high word instead of `B`, producing `B^3*carried_out_high`
instead of the decoded `B^2*carried_out_high`.  The coefficient was corrected
(`C_{k+1} = low@1 + B*high@1`, so the step's `B^2` is `B * (B*high)`), and the
subsequent runs are green.

```
cap.sh: group=1117667 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=1117709 rc=0 sampled_group_peak_rss_kb=493260 max_process_vmhwm_kb=477936
cap.sh: group=1120325 rc=0 sampled_group_peak_rss_kb=4636980 max_process_vmhwm_kb=2994764
cap.sh: group=1122807 rc=101 sampled_group_peak_rss_kb=2836 max_process_vmhwm_kb=11664
cap.sh: group=1122965 rc=0 sampled_group_peak_rss_kb=5210324 max_process_vmhwm_kb=2147552
cap.sh: group=1127451 rc=0 sampled_group_peak_rss_kb=2250088 max_process_vmhwm_kb=1098524
cap.sh: group=1128558 rc=0 sampled_group_peak_rss_kb=8990860 max_process_vmhwm_kb=2053248
cap.sh: group=1143134 rc=0 sampled_group_peak_rss_kb=5365032 max_process_vmhwm_kb=1956464
cap.sh: group=1145883 rc=0 sampled_group_peak_rss_kb=1847652 max_process_vmhwm_kb=712292
cap.sh: group=1146943 rc=0 sampled_group_peak_rss_kb=9557240 max_process_vmhwm_kb=1081380
cap.sh: group=1164307 rc=0 sampled_group_peak_rss_kb=115848 max_process_vmhwm_kb=89484
cap.sh: group=1164444 rc=0 sampled_group_peak_rss_kb=75492 max_process_vmhwm_kb=47012
cap.sh: group=1164538 rc=0 sampled_group_peak_rss_kb=564564 max_process_vmhwm_kb=545720
cap.sh: group=1168630 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The decisive final commands were:

```
tools/cap.sh 12G -- cargo test --offline --test xcii194_destination -- --nocapture
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/cap.sh 12G -- cargo test --offline
```

## Exact test summaries

Dedicated target — `tests/xcii194_destination.rs`:

```
running 6 tests
test arm_adcs_and_x86_adc_share_the_coarse_carry_signature_but_not_the_fine_equations ... ok
test the_destination_partition_has_the_five_interface_fields ... ok
test one_generator_replaces_two ... ok
test the_residual_shrinks_from_four_monomials_to_two ... ok
test the_coarse_assembly_replays_exactly ... ok
test the_family_table_reports_derived_or_refused_without_coverage_claims ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Library unit tests (includes the new `destination::tests::the_coarse_signature_ignores_register_names`):

```
test result: ok. 446 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
```

Doc-tests:

```
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

The full run reported `124` `test result: ok` binaries and `0` `FAILED` lines:

```
$ grep -c "test result: ok" .bench/xcii194-test.log
124
$ grep -c "FAILED" .bench/xcii194-test.log
0
```

## Clippy

`cargo clippy --offline --all-targets -- -D warnings` finished with no warning
output and `rc=0` (line above). Clean.

## `git diff --stat`

```
 src/tools/arith_derive/mod.rs | 2 ++
 1 file changed, 2 insertions(+)
```

`git status --short` (the new files are untracked, as expected):

```
M src/tools/arith_derive/mod.rs
?? research/receipts/xcii194-coarse-madd.md
?? src/tools/arith_derive/destination.rs
?? tests/xcii194_destination.rs
```

No file outside the allowed set was modified.

## A. The destination partition interface (actual output)

From `the_destination_partition_has_the_five_interface_fields`:

```
interface: affected=["x1[x9]"] weight=Some("2 EXP (64 * x9)") update=Some("nsum {j | j < P} (\\j. 2 EXP (64 * j) * x1[j]') + 2 EXP (64 * x9) * x1[x9] = nsum {j | j < P} (\\j. 2 EXP (64 * j) * x1[j]) + 2 EXP (64 * x9) * x1[x9]'")
```

The five `SemanticInterface` fields are all populated: `affected = ["x1[x9]"]`
(the affected limb), `unaffected` = the deleted positional complement `R`,
`weight = 2 EXP (64 * x9)` (the positional weight `B^k`), `obligation` = the
typed preservation statement (`forall j. j < P ==> j <> x9 ==> ...`), and
`update`.  The `update` renders as `Z' + B^k*z_k = Z + B^k*z'_k`, i.e.

```
Z' - Z - B^k*z'_k + B^k*z_k = 0
```

which the test asserts with exact `same_as` against
`whole(true) - whole(false) - term(true) + term(false)`.  The node kind is
`MathematicalStructure::MemoryPartition`, the evidence is
`EvidenceStatus::Definitional`, and the graph remains a DAG.

## C. The recorded counts and residual forms (actual output)

From `the_residual_shrinks_from_four_monomials_to_two` and
`one_generator_replaces_two`:

```
flat = CoarseningMeasurement { level: Flat, atoms: 5, providers: 2, monomials: 4 }, grouped = CoarseningMeasurement { level: GroupCarriers, atoms: 3, providers: 1, monomials: 2 }
flat residual: W*x6 + B*W*x7 = B*W*x6' + B^2*W*x7'
grouped residual: C*W = B*C'*W
providers: flat=2 (over 4 monomials), grouped=1 (over 2 monomials)
```

`render_monomials_with` writes `lhs = rhs`; the flat form is
`W*X6 + B*W*X7 - B*W*X6' - B^2*W*X7'` and the grouped form is `W*C - B*W*C'`
with `C = X6 + B*X7`.  The residual shrinks from four monomials to two; the
providers (unprimed `W*q` generator monomials) go from two (`W*X6`, `B*W*X7`) to
one (`W*C`).  Atoms go `{W, X6, X7, X6', X7'}` (5) to `{W, C, C'}` (3).

`ArraysAsValues` is not measured: the frame residual is over the carried words,
not the destination array, so no whole-array atom occurs and that step is a
no-op here.  This is stated in `measure_madd_levels`'s documentation.

## B. The coarse assembly (actual output)

From `the_coarse_assembly_replays_exactly`:

```
coarse target: dZ + B*2 EXP (64 * x9) * C_{k+1} = 2 EXP (64 * x9) * C_k + dS
```

i.e. `dZ + B^{k+1}*C_{k+1} - B^k*C_k - dS = 0`.  `check()` replays
`frame + B^k * per-pass - weighted` — applying the symbolic weight `B^k` (read
from the frame component) to the per-pass step — and requires exact
`same_as(target)`.  The components are derived from the decoded relations and
verified before storage:

- frame: `remainder_out - remainder_in` with `dZ = Z_{k+1} - Z_k` (the
  complement `R` cancels; the typed `MemoryElement` is relabelled to the plain
  limb name, the same object);
- per-pass: the decoded step unfolded under `C_k = low@0 + B*high@0` and
  `C_{k+1} = low@1 + B*high@1`;
- weighted: relation (5) with `dS = S_{k+1} - S_k`.

## D. Cross-ISA equivalence (actual output)

From `arm_adcs_and_x86_adc_share_the_coarse_carry_signature_but_not_the_fine_equations`:

```
coarse: form=add;lhs=[Result, CarryOut];rhs=[Left, Right, CarryIn];carry_in=flag;carry_out=flag;word=none
arm fine: Arm:x4=x4+x8;carry_in=Some(CarryTerm { register: "CF", encoding: BooleanFlag });carry_out=Some(CarryTerm { register: "CF", encoding: BooleanFlag })
x86 fine: X86:rcx=rcx+r9;carry_in=Some(CarryTerm { register: "CF", encoding: BooleanFlag });carry_out=Some(CarryTerm { register: "CF", encoding: BooleanFlag })
```

The coarse carry signature is equal for ARM `adcs x4, x4, x8` and x86
`adc rcx, r9`; the fine equations differ (architecture and register names).  Both
carry chains lift, so no x86 refusal had to be recorded.

## E. The family table (actual output and fixture evidence)

From `the_family_table_reports_derived_or_refused_without_coverage_claims`:

```
family table: [("add loop (one-word carry)", Derived), ("madd", Derived), ("cmadd", NotAvailable("no decoded cmadd instruction slice exists in the tree")), ("column-wise mul", Refused("the column-wise body has two independent carry-threading steps, so no single stored value is determined (LiftRefusal::AmbiguousCarryWriter)")), ("Montgomery reduction", NotAvailable("only provenance proof/answer text exists; no decoded instruction slice and no coarsening path in arith_derive"))]
```

The `derived` rows are re-derived in the test, not asserted into it: `madd` by
assembling and replaying the conservation law, `add` by forward telescoping with
`StepEquation::sum` (the task permits this; the add invariant is a telescope, not
an outer/inner coarsening).  The test asserts that the derived set is exactly
`{add loop (one-word carry), madd}` and that every non-derived row names a
nonempty reason.

Fixture evidence for the `not available` / `refused` rows:

```
$ ls tests/fixtures/fastmul/decoded/arm/fastmul/ | sort
bignum_mul_4_8_alt.txt
bignum_mul_4_8.txt
bignum_mul_6_12_alt.txt
bignum_mul_6_12.txt
bignum_mul_8_16_alt.txt
bignum_mul_8_16.txt
bignum_sqr_4_8_alt.txt
bignum_sqr_4_8.txt
bignum_sqr_6_12_alt.txt
bignum_sqr_6_12.txt
bignum_sqr_8_16_alt.txt
bignum_sqr_8_16.txt
$ find tests/fixtures -iname '*cmadd*' | sort
$ find tests/fixtures -iname '*mont*' | sort
tests/fixtures/provenance/arm-montmul-p256-alt.answer.txt
tests/fixtures/provenance/arm-montmul-p256-alt.upstream.txt
tests/fixtures/provenance/arm-montsqr-p521-alt.answer.txt
tests/fixtures/provenance/arm-montsqr-p521-alt.upstream.txt
tests/fixtures/provenance/x86-amontmul-p384-alt.answer.txt
tests/fixtures/provenance/x86-amontmul-p384-alt.upstream.txt
tests/fixtures/provenance/x86-montmul-p256.answer.txt
tests/fixtures/provenance/x86-montmul-p256.upstream.txt
tests/fixtures/provenance/x86-montsqr-p521-alt.answer.txt
tests/fixtures/provenance/x86-montsqr-p521-alt.upstream.txt
```

- **add loop (one-word carry): derived.**  A single carry-threading `adcs`/`adc`
  lifts and telescopes (`StepEquation::sum`); the coarse carry signature is
  produced by `carry_chain_signature` (§D).
- **madd: derived.**  The real decoded ARM `bignum_madd` slice drives
  `decoded_madd_relations`, `assemble_coarse_conservation`, and
  `measure_madd_levels`; the assembly replays exactly (§B, §C).
- **cmadd: not available.**  `find tests/fixtures -iname '*cmadd*'` is empty:
  there is no decoded cmadd instruction slice in the tree.
- **column-wise mul: refused.**  Decoded `bignum_mul_*` slices exist, but the
  single-step lifter that builds the coarse carry signature refuses a column-wise
  body — it has two independent carry writers — with
  `LiftRefusal::AmbiguousCarryWriter` (the exact reason above).  The coarsening
  layer's decoded composition path (`decoded_madd_relations` / `compose_outer`) is
  wired only for the `madd` outer/inner loop shape; there is no
  `decoded_mul_relations`.
- **Montgomery reduction: not available.**  Only provenance proof/answer text
  exists (`tests/fixtures/provenance/*montmul*`, `*montsqr*`); there is no
  decoded instruction slice and no coarsening path.

No coverage is claimed: the derived set is exactly `{add, madd}`, and the
remaining three families are recorded as `refused` or `not available` with
reasons, not as wins.

## Honest limits

- A `DestinationPartition` and a `CoarseAssembly` are discovery-layer candidates.
  No kernel call is made; `is_evidence_of_closure()` is not involved and nothing
  here reports closure.
- The destination node's evidence is `Definitional` because the partition
  identity holds by unfolding the finite positional sum, not by a theorem proved
  in this cycle.
- The coarse signature deliberately omits architecture, register names and
  operand arity.  It includes the algebraic form, the recurrence roles, the
  carry presence and the carry encoding class, so two ISAs that carry the same
  chain at the coarse level share one signature.
- The measurement uses a placeholder ghost atom `W`; the counts (monomials,
  atoms, providers) are independent of the ghost's concrete identity, and the
  residual forms match the XCII.192 test fixture (`madd_flat_residual`) exactly.
