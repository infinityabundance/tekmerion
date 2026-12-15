# XCII.630 — obstruction-directed certificate discovery (T11.105.4, P0)

Task **T11.105.4 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, dispatch HEAD `87e7a35` (`87e7a352e203d5a767409fc7fa36a8f448fb94ce`).
**No commit, push, branch switch or tag was made.** No subagent was spawned.
No network was used.

**Outcome in one line:** an out-of-span target now yields an exact rational
right-nullspace witness `A v = 0`, `e^T v != 0` with a deterministic, honest
classification, wired to the residual representation through a typed bridge
that refuses polynomial/`Z[B]` relations explicitly; all in-span certificates,
emitted answers, budgets and census matches are unchanged.

## 0. Resource record and stop rule

`free -g` before the first run:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          34          51           0          38          91
Swap:            125          36          88
```

`free -g` immediately before the census refresh:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          35          73           0          16          89
Swap:            125          37          88
```

Available memory was `91` GiB at start and `89` GiB before the census, far
above `3 × 12G`. Every potentially allocating command ran sequentially through
`tools/cap.sh` (12G for the build/tests/clippy/census, 8G for non-regression).
No cap fired and no timeout occurred.

## 1. Files changed

| path | change |
|---|---|
| `src/tools/arith_derive/linear_certificate.rs` | obstruction witness API, deterministic classifier, budgeted entry points, unit tests |
| `src/tools/arith_derive/defect.rs` | residual/`LinearEquation` bridge to the obstruction API (typed nonlinear refusal) |
| `src/tools/arith_derive/mod.rs` | re-exports the new public obstruction API |
| `tests/obstruction_witness.rs` | new integration tests for the defect-residual bridge |
| `research/axis-a/current-emission.csv` | census identity columns refreshed by `tools/emission_census.py` (only) |
| `research/receipts/xcii630-obstruction-witness.md` | this receipt (new) |

`research/axis-a/evidence-dimensions.csv` was refreshed via the tool and
reported `changed 0`, so it is not modified in the working tree. No other
tracked file was edited. `TODO.md`, `README.md`, `research/axis-a/**` by hand,
`research/sealed/**`, `coverage.csv`, existing receipts, `.bench/s2n-bignum/**`,
`.bench/ml_files/**`, `research/DASHBOARD.md` and `dashboard.json` were not
manually edited.

## 2. API summary

### 2a. `src/tools/arith_derive/linear_certificate.rs`

- `pub struct ObstructionWitness { vector: Vec<(String, Fraction)>, constant: Fraction, target_dot: Fraction, eliminations: u64, fill_in: u64 }`
  - `vector` holds the nonzero atom coordinates of `v` in sorted atom order;
    `constant` is the constant-column coordinate (zero unless a form carried a
    nonzero constant).
  - `coordinate(atom)`, `dot(form)`, `satisfies(facts, target)` (independent
    exact re-check of every `fact_i · v = 0` and `target · v = target_dot != 0`),
    `support()`, `render()`.
- `pub enum ObstructionClass { MissingMachineStateRelation, InsufficientCarryRepresentation, MissingAccumulatorBound, DependencyLostAtComposition, NonlinearOrOutsideFragment, Unclassified }`
- `pub struct ObstructionContext { nonlinear: bool, atom_classes: BTreeMap<String, ObstructionClass> }`
  with builders `outside_linear_fragment()` and `with_atom_class(atom, class)`.
- `pub struct Obstruction { witness: ObstructionWitness, class: ObstructionClass, rule: String }`
  where `rule` names the rule and evidence atom that selected the class.
- `pub enum ObstructionRefusal { Budget(BudgetExceeded), OutsideLinearFragment { detail: String } }`
  with `class()` (`NonlinearOrOutsideFragment` for the conversion boundary,
  `None` for a budget stop) and `Display`.
- `pub fn obstruction_witness_with_budgets(facts, target, budgets) -> Result<Option<ObstructionWitness>, ObstructionRefusal>`
  solves the exact rational system `A v = 0`, `e^T v = 1` with the existing
  `solve_linear_sparse` and the same atom order, atom/row checks and budgets as
  `find_certificate_with_budgets` (coefficient-bit, elimination and fill-in
  ceilings included). `Ok(None)` = in span; `Ok(Some(w))` = out of span with
  exact witness (`debug_assert!(w.satisfies(facts, target))`);
  `Err(Budget(_))` = budget stop, distinct from in-span.
- `pub fn classify_obstruction(witness, facts, target, context) -> (ObstructionClass, String)`
- `pub fn find_obstruction_with_budgets(facts, target, context, budgets) -> Result<Option<Obstruction>, ObstructionRefusal>`
- `pub fn find_obstruction(facts, target) -> Result<Option<Obstruction>, ObstructionRefusal>`
  (default budgets and default context)
- `pub fn find_obstruction_with_context(facts, target, context) -> Result<Option<Obstruction>, ObstructionRefusal>`
- All new public items are re-exported from `arith_derive::*` in `mod.rs`.
  Existing `find_certificate`, `find_certificate_with_budgets`, `Certificate`,
  budgets and emitted paths are untouched.

### 2b. `src/tools/arith_derive/defect.rs` — residual bridge

- `pub fn linear_form_of_relation(&LinearEquation) -> Result<LinearForm, ObstructionRefusal>`
  converts a defect-module relation into the QQ `LinearForm` space only when
  every monomial is degree 1 and every `BasePoly` coefficient is an integer
  constant (`BasePoly::as_constant`). A degree >= 2 monomial, a `B`-dependent
  (or otherwise non-constant) coefficient, or two distinct quantities rendering
  to the same atom name refuses with
  `ObstructionRefusal::OutsideLinearFragment { detail }` (whose `class()` is
  `NonlinearOrOutsideFragment`). This is the honest boundary: polynomial /
  `Z[B]` residuals are not silently linearised.
- `pub fn obstruction_for_linear_equations(facts: &[LinearEquation], target: &LinearEquation, context, budgets)`
- `pub fn obstruction_for_fact_set(facts: &CertifiedFactSet, target: &LinearEquation, context, budgets)`
- `pub fn obstruction_for_residual(facts: &CertifiedFactSet, residual: &AlgebraicResidual, context, budgets)`
- `AlgebraicResidual::obstruction(&self, facts: &CertifiedFactSet, context, budgets)`
  is the production residual-analysis entry point; it delegates to
  `obstruction_for_residual` and is re-exported through `defect::*`.

## 3. Classification rule (deterministic, recorded verbatim in code)

`classify_obstruction` evaluates, in order:

0. `context.nonlinear == true` → `NonlinearOrOutsideFragment`
   (rule `context:outside_linear_fragment`).
1. Explicit `context.atom_classes` tags on atoms with a nonzero coordinate in
   the witness vector. If several tagged support atoms disagree, the fixed
   priority `NonlinearOrOutsideFragment` > `DependencyLostAtComposition` >
   `MissingAccumulatorBound` > `InsufficientCarryRepresentation` >
   `MissingMachineStateRelation` wins, then the lexicographically smallest
   atom (rule `context:atom:<atom>`). Tags on atoms outside the witness support
   are ignored.
2. `MissingMachineStateRelation`: a support atom has nonzero coefficient in the
   target and zero coefficient in every fact (rule
   `structural:atom-absent-from-facts:<atom>`).
3. `InsufficientCarryRepresentation`: a support atom name contains `bitval`,
   `carry`, or `borrow` (case-insensitive substring; rule
   `name:carry-token:<atom>`).
4. `MissingAccumulatorBound`: a support atom name contains `prod`, `mul`,
   `accum`, `acc_`, or `overflow` (case-insensitive substring; rule
   `name:accumulator-token:<atom>`).
5. `DependencyLostAtComposition`: a support atom name contains `@0`, `@1`,
   `phase`, or `stage` (case-insensitive substring; rule
   `name:composition-token:<atom>`).
6. Otherwise `Unclassified` (rule
   `linear-insufficiency:no-matching-support-evidence`): linear insufficiency
   with no semantic evidence, not a guess.

Observed on real module fixtures:

- `fold_facts(4)` with the terminal carry `z7` coefficient added (the
  `dropping_the_terminal_carry_atom_drops_out_of_span` fixture) yields an exact
  witness with support `r3`, `z7`, `e^T v = 1`, class `Unclassified` (both
  atoms occur in facts and carry no vocabulary token): honest linear
  insufficiency.
- `montmul_system(4)` with the net-top `acarry_*/borrow_*` rows dropped yields
  an exact witness with support `acarry_0_7`, `e^T v = 1`, class
  `MissingMachineStateRelation` (rule
  `structural:atom-absent-from-facts:acarry_0_7`): the dropped net-top relation
  is exactly the missing state relation.

## 4. Tests added

In `src/tools/arith_derive/linear_certificate.rs` (`mod tests`):

- `an_in_span_target_yields_no_obstruction_and_keeps_the_certificate` — in-span
  `fold_facts(4)` target gives `None` and the certificate (ranks, `lambda`,
  denominator, eliminations, fill-in) is byte-for-byte identical before/after;
  the synthetic in-span fixture also yields `None`.
- `an_out_of_span_target_yields_a_missing_state_relation_witness` — synthetic
  `y` target gives the exact witness and `MissingMachineStateRelation`.
- `dropping_the_terminal_carry_atom_yields_an_exact_obstruction_witness` —
  real fold fixture: exact `A v = 0`, fractional support `r3`, `z7`,
  `e^T v = 1`.
- `the_shift_fixture_before_the_shift_fact_has_an_exact_witness` — the existing
  shift fixture before adding the shift fact yields an exact witness.
- `a_carry_atom_witness_is_classified_as_insufficient_carry_representation` —
  synthetic `bitval carry_s23` witness, exact rational coordinate `1/2`.
- `a_product_atom_witness_is_classified_as_a_missing_accumulator_bound` —
  synthetic `prod_0_0` witness.
- `an_obstruction_without_semantic_evidence_stays_unclassified` — synthetic
  neutral names stay `Unclassified`.
- `explicit_context_distinguishes_composition_and_nonlinear_categories` —
  atom tag, nonlinear context, out-of-support tag ignored, and `@1` state
  version marker rule.
- `a_budget_stop_is_a_typed_refusal_and_not_an_in_span_none` — `MaxAtoms` and
  `MaxEliminations` refusals versus `Ok(Some)` out-of-span.
- `the_montmul_system_without_the_net_top_rows_has_an_exact_missing_relation_witness`
  — real montmul width 4 dropped net-top fixture, exact witness and class.
- `assert_exact_witness` helper independently checks every fact dot is zero,
  `target_dot == dot(target) != 0`, and sorted nonzero support.

In `tests/obstruction_witness.rs` (new):

- `a_constant_coefficient_relation_converts_to_a_linear_form_exactly`
- `a_b_dependent_coefficient_is_refused_as_outside_the_linear_fragment`
- `a_degree_two_monomial_is_refused_as_outside_the_linear_fragment`
- `the_residual_bridge_returns_an_exact_witness_for_an_out_of_span_residual`
  (uses `reduce_residual` and `AlgebraicResidual::obstruction`)
- `the_raw_equation_bridge_agrees_on_in_span_and_budget_refusal`
- `a_polynomial_fact_set_is_refused_by_the_bridge_into_the_nonlinear_class`

## 5. Validation commands and verbatim outputs

All commands ran sequentially through `tools/cap.sh` from
`/mnt/1tb_kingston/Tekmerion`. Test outputs are shown with their exact
`test result:` summary and `cap.sh:` line; long per-test lists are omitted from
this receipt but are the verbatim terminal output of those commands.

### 5a. Focused certificate tests (final)

```console
$ tools/cap.sh 12G -- cargo test --offline --lib linear_certificate 2>&1 | tail -50
```

```text
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 990 filtered out; finished in 0.73s

cap.sh: group=1973587 rc=0 sampled_group_peak_rss_kb=4442848 max_process_vmhwm_kb=4703420
```

### 5b. New bridge tests

```console
$ tools/cap.sh 12G -- cargo test --offline --test obstruction_witness 2>&1 | tail -40
```

```text
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1980690 rc=0 sampled_group_peak_rss_kb=26968 max_process_vmhwm_kb=153552
```

### 5c. Clippy (`-D warnings`, all targets)

```console
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings 2>&1 | tail -100
```

```text
    Checking tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.87s
cap.sh: group=1980776 rc=0 sampled_group_peak_rss_kb=3401436 max_process_vmhwm_kb=1613948
```

### 5d. Lib arithmetic tests

```console
$ tools/cap.sh 12G -- cargo test --offline --lib arith 2>&1 | tail -60
```

```text
test result: ok. 379 passed; 0 failed; 0 ignored; 0 measured; 641 filtered out; finished in 0.73s

cap.sh: group=1982114 rc=0 sampled_group_peak_rss_kb=41324 max_process_vmhwm_kb=25720
```

### 5e. `tools_arith_derive`

```console
$ tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive 2>&1 | tail -40
```

```text
test result: ok. 177 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.33s

cap.sh: group=1982596 rc=0 sampled_group_peak_rss_kb=517700 max_process_vmhwm_kb=490220
```

### 5f. `axis_a_ledger`

```console
$ tools/cap.sh 12G -- cargo test --offline --test axis_a_ledger 2>&1 | tail -35
```

```text
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=1982947 rc=0 sampled_group_peak_rss_kb=270304 max_process_vmhwm_kb=284100
```

### 5g. Build and census refresh

```console
$ tools/cap.sh 12G -- cargo build --offline 2>&1 | tail -20
```

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 21.05s
cap.sh: group=1983270 rc=0 sampled_group_peak_rss_kb=7594240 max_process_vmhwm_kb=3822676
```

```console
$ tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
    --tasks-file .bench/xcii613/tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
```

(run with the required command; the terminal transcript tail showed the 272
per-task lines ending at `x86.word_popcount.WORD_POPCOUNT_CORRECT`):

```text
  x86.word_popcount.WORD_POPCOUNT_CORRECT emitted=29162b36c4a55842fc7458b2f3b47cbbcb28bba59c7d9e31d3b741d191362182 audit=29162b36c4a55842fc7458b2f3b47cbbcb28bba59c7d9e31d3b741d191362182 matches=yes emitter=dc189e4b1c15501aa0b0861f5daea33648e861399e63923761c32d6ee46cc2a0
cap.sh: group=1985146 rc=0 sampled_group_peak_rss_kb=337964 max_process_vmhwm_kb=190828
```

Census diff scope verified against `git show HEAD:research/axis-a/current-emission.csv`:

```console
$ python3 -c 'import csv,subprocess,io
old=list(csv.DictReader(io.StringIO(subprocess.check_output(["git","show","HEAD:research/axis-a/current-emission.csv"],text=True))))
new=list(csv.DictReader(open("research/axis-a/current-emission.csv")))
print("rows old/new",len(old),len(new))
for f in old[0].keys():
    changed=sum(1 for a,b in zip(old,new) if a[f]!=b[f])
    print(f,changed)
print("tasks_identical", [a["task"] for a in old]==[b["task"] for b in new])
print("emitted_identical", all(a["emitted_sha256"]==b["emitted_sha256"] for a,b in zip(old,new)))
print("audit_identical", all(a["audit_sha256"]==b["audit_sha256"] for a,b in zip(old,new)))
print("matches_identical", all(a["matches"]==b["matches"] for a,b in zip(old,new)))
print("matches_yes", sum(1 for a in new if a["matches"]=="yes"), "no", sum(1 for a in new if a["matches"]=="no"))
'
```

```text
rows old/new 272 272
task 0
emission_path 0
emitted_sha256 0
audit_sha256 0
matches 0
command 0
compiler_revision 272
emitter_sha256 272
emitter_bytes_sha256 272
emitter_source_sha256 272
tasks_identical True
emitted_identical True
audit_identical True
matches_identical True
matches_yes 226 no 46
```

Only the four identity columns (`compiler_revision`, `emitter_sha256`,
`emitter_bytes_sha256`, `emitter_source_sha256`) changed on all 272 rows;
`task`, `emission_path`, `emitted_sha256`, `audit_sha256`, `matches` and
`command` are unchanged, with 226 `yes` / 46 `no` matches.

```console
$ tools/cap.sh 12G -- python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
```

```text
refreshed research/axis-a/evidence-dimensions.csv
  rows 272
  changed 0
  emitter_source_sha256 899de6d803d0487de1f66f12497b6f9b3a52d2580efd5a5133d9fd5ca6676702
cap.sh: group=1992587 rc=0 sampled_group_peak_rss_kb=34736 max_process_vmhwm_kb=35964
```

### 5h. `evidence_lifecycle`

Before the census refresh, the pre-refresh full run failed its stale-census
check (`regenerated_dimensions_reproduce_the_hand_guided_row`,
`cap.sh: group=1982999 rc=101`); after the refresh it passes. Final runs:

```console
$ tools/cap.sh 12G -- cargo test --offline --test evidence_lifecycle regenerated_dimensions_reproduce_the_hand_guided_row 2>&1 | tail -40
```

```text
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.38s

cap.sh: group=1992713 rc=0 sampled_group_peak_rss_kb=27392 max_process_vmhwm_kb=27392
```

```console
$ tools/cap.sh 12G -- cargo test --offline --test evidence_lifecycle 2>&1 | tail -45
```

```text
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.67s

cap.sh: group=1992926 rc=0 sampled_group_peak_rss_kb=429264 max_process_vmhwm_kb=56908
```

### 5i. Non-regression

```console
$ tools/cap.sh 8G -- python3 .bench/xcii589/nonreg.py 2>&1 | tail -60
```

```text
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=1992763 rc=0 sampled_group_peak_rss_kb=76592 max_process_vmhwm_kb=61612
```

## 6. Stale generated documents note

`research/DASHBOARD.md` and `research/CLAIMS.md` are generated from canonical
sources and may be stale after the census identity-column refresh; they were
**not** hand-edited, and the orchestrator should regenerate them if needed.

## 7. `git --no-optional-locks status --short`

```text
 M research/axis-a/current-emission.csv
 M src/tools/arith_derive/defect.rs
 M src/tools/arith_derive/linear_certificate.rs
 M src/tools/arith_derive/mod.rs
?? research/receipts/xcii630-obstruction-witness.md
?? tests/obstruction_witness.rs
```
