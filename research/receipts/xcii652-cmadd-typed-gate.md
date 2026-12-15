# XCII.652 — cmadd route gated on the typed postcondition closure shape

Date: 2026-12-15
Branch: `staging` (base commit `96f0ae2`, working tree started clean)
Scope: `src/tools/emit.rs`, `src/tools/postcond.rs`, `tests/tools_arith_derive.rs`.
No git commit/push/tag/branch operations were performed. No `research/axis-a`
ledger, evidence, or census file was modified.

## 1. Old gate

In `src/tools/emit.rs`, inside the sequential two-phase route selection:

```rust
if answer_tactic.is_none()
    && plan.nested.is_empty()
    && sequential_summaries.len() >= 2
    && query.contains("highdigits")
{
    match cmadd_principal_answer_tactic(...)
```

The last conjunct was a raw string containment test over the whole query. Any
query mentioning `highdigits` (including one whose postcondition is not the
cmadd closure) could attempt the route, and a cmadd-shaped query phrased without
that exact token would miss it. The existing plan checks
(`plan.nested.is_empty()`, `sequential_summaries.len() >= 2`) and the
`cmadd_principal_answer_tactic` checks (two phases, decoded guard target,
`C_ARGUMENTS` roles) are retained unchanged; the string containment was the
defect.

## 2. Typed shape and its definition

The cmadd statement parses through `parse_short_spec` as
`Conclusion::VariableArith { form: VarArith::Madd, result: "z", count: "p", .. }`
because its `lowdigits (d + val c * a) (val p)` write matches `select_madd`.
That representation captured the write expression but not the distinct
conditional highdigits closure, so a minimal typed shape was added in
`src/tools/postcond.rs`:

```rust
pub struct HighdigitsClosureShape {
    pub destination: String,
    pub count: String,
    pub bound: String,
    pub value: ArithmeticExpr,
    pub lowdigits: ArithmeticExpr,
    pub return_word: ArithmeticExpr,
}

pub fn parse_highdigits_closure(
    postcondition: &str,
) -> Result<HighdigitsClosureShape, ParseError>
```

The parser constructs the shape from parsed `ArithmeticExpr` trees and guard
structure, requiring:

1. a destination anchor
   `bignum_from_memory (<dest>, val <count>) s = lowdigits (V) (val <count>)`
   with an identifier `<dest>` and parsed destination count `val <ident>`;
2. the `lowdigits` value `V` and count to parse, with the lowdigits count
   matching the destination count (canonical expression text);
3. the write to be directly conjoined (`/\`) with a parenthesised conditional
   return;
4. the return to be preceded by a top-level `==>` directly before
   `C_RETURN s =`, and the guard to split at a single top-level `<=`;
5. the guard's right side to equal the destination count and its left side to
   parse as `val <bound>`, with `<bound>` distinct from `<count>`;
6. the return to be exactly `word(highdigits (V') (val <count>'))`, where `V'`
   has the same canonical parsed expression as `V` (so commutative reorderings
   of `+`/`*` agree) and the highdigits count matches the destination count.

Variable spelling is not fixed: a consistent renaming of all roles produces the
same shape. The predicate is structural (parsed expressions and guard), not a
substring search.

The emit-side gate in `src/tools/emit.rs`:

```rust
fn cmadd_typed_closure_gate(
    spec: &Spec,
    query: &str,
) -> std::result::Result<postcond::HighdigitsClosureShape, String>
```

requires the parsed conclusion to be
`Conclusion::VariableArith { form: VarArith::Madd, result, count, .. }`,
checks that the closure destination/count equal the parsed madd
result/count, then binds the closure to the statement roles read by
`cmadd_roles` (`C_ARGUMENTS` and the quantifier): destination = `roles.z`,
count = `roles.p`, bound = `roles.n`, and the combined expression canonically
equal to the role-bound `roles.d + val roles.c * roles.a`. It refuses with a
typed structural message on any mismatch. The route now uses that gate instead
of `query.contains("highdigits")`, and preserves the existing
`cmadd_principal_answer_tactic` fail-closed checks.

## 3. Tests added

`src/tools/postcond.rs` (`mod tests`):

- `highdigits_closure_parses_the_cmadd_shape_and_a_consistent_renaming`
- `highdigits_closure_rejects_a_token_mention_without_the_typed_shape`
- `highdigits_closure_rejects_a_mismatched_expression_or_count`
- `highdigits_closure_rejects_a_missing_or_wrong_guard`

`src/tools/emit.rs` (`mod cmadd_typed_gate_tests`):

- `the_cmadd_gate_accepts_the_parsed_closure_shape`
- `a_highdigits_substring_without_the_typed_shape_is_not_admitted`
- `a_perturbed_typed_closure_is_refused_with_a_structural_reason`
- `existing_non_cmadd_madd_statements_do_not_enter_the_cmadd_route`
- `the_cmadd_gate_no_longer_uses_a_raw_highdigits_substring_test`

`tests/tools_arith_derive.rs`:

- `the_cmadd_route_refuses_a_token_only_or_perturbed_typed_closure` (uses the
  live `.bench` cmadd object/query; four perturbations: token-only return,
  mismatched highdigits expression, missing `==>` guard, non-order `=` guard;
  each must exit non-zero, must not emit `reason=cmadd-principal-answer`, and
  must report `reason=cmadd-shape-refused` with the typed reason)
- existing `the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front`
  still passes and still pins the sealed sha256.

## 4. Commands and outputs

All cargo/test/emit runs were wrapped in `tools/cap.sh`; no two proof builds
ran at once. Available memory checked before the runs: `free -g` reported
`Mem: 125 total, 68 free, 97 available`; disk had 27G free (`>= 3 GB`).

### Narrow new-unit tests

```text
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --lib highdigits_closure
running 4 tests
test tools::postcond::tests::highdigits_closure_rejects_a_token_mention_without_the_typed_shape ... ok
test tools::postcond::tests::highdigits_closure_rejects_a_missing_or_wrong_guard ... ok
test tools::postcond::tests::highdigits_closure_rejects_a_mismatched_expression_or_count ... ok
test tools::postcond::tests::highdigits_closure_parses_the_cmadd_shape_and_a_consistent_renaming ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 1032 filtered out; finished in 0.00s

cap.sh: group=67761 rc=0 sampled_group_peak_rss_kb=4610740 max_process_vmhwm_kb=4797080
```

```text
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --lib cmadd_typed_gate_tests
running 5 tests
test tools::emit::cmadd_typed_gate_tests::existing_non_cmadd_madd_statements_do_not_enter_the_cmadd_route ... ok
test tools::emit::cmadd_typed_gate_tests::a_highdigits_substring_without_the_typed_shape_is_not_admitted ... ok
test tools::emit::cmadd_typed_gate_tests::the_cmadd_gate_accepts_the_parsed_closure_shape ... ok
test tools::emit::cmadd_typed_gate_tests::a_perturbed_typed_closure_is_refused_with_a_structural_reason ... ok
test tools::emit::cmadd_typed_gate_tests::the_cmadd_gate_no_longer_uses_a_raw_highdigits_substring_test ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 1031 filtered out; finished in 0.00s

cap.sh: group=72712 rc=0 sampled_group_peak_rss_kb=4463588 max_process_vmhwm_kb=4801304
```

### Required acceptance suites

```text
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline --test tools_arith_derive
running 178 tests
...
test result: ok. 178 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.96s

cap.sh: group=78592 rc=0 sampled_group_peak_rss_kb=187372 max_process_vmhwm_kb=81336
```

```text
$ tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_emit
running 18 tests
...
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.84s

cap.sh: group=78862 rc=0 sampled_group_peak_rss_kb=636696 max_process_vmhwm_kb=452628
```

```text
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline --lib tools::emit
running 249 tests
...
test result: ok. 249 passed; 0 failed; 0 ignored; 0 measured; 787 filtered out; finished in 0.29s

cap.sh: group=79519 rc=0 sampled_group_peak_rss_kb=128012 max_process_vmhwm_kb=111624
```

```text
$ tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.5.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.85s
cap.sh: group=79813 rc=0 sampled_group_peak_rss_kb=4033056 max_process_vmhwm_kb=1615072
```

The known unrelated pre-existing full-lib failure
`tools::config::tests::declared_binary_vars_match_the_source` was not
encountered because the requested lib filter (`tools::emit`) was used; it was
not modified.

### Emitted answer byte identity (sealed hash)

Build and emit:

```text
$ tools/cap.sh --timeout 600 12G -- cargo build --offline --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 20.90s
cap.sh: group=81100 rc=0 sampled_group_peak_rss_kb=3216352 max_process_vmhwm_kb=3344208

$ tools/cap.sh --timeout 300 12G -- target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --query .bench/xcii449/cmadd.query \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --mode answer --out /tmp/xcii652-cmadd.answer
...
ROUTE_REASON reason=sequential-summed count=2 phases=[0:RCX:N0,1:RDI:N1]
ROUTE_REASON reason=cmadd-principal-answer bytes=218680
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=218680 outer_composed=false summed=[]
wrote /tmp/xcii652-cmadd.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
cap.sh: group=81623 rc=0 sampled_group_peak_rss_kb=137748 max_process_vmhwm_kb=138672
```

Digest and size:

```text
$ sha256sum /tmp/xcii652-cmadd.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  /tmp/xcii652-cmadd.answer
$ wc -c /tmp/xcii652-cmadd.answer
249701 /tmp/xcii652-cmadd.answer
```

This matches the sealed/ledger answer
`316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`
(249,701 bytes), and the existing
`the_live_cmadd_route_sums_both_phases_through_the_verified_stored_limb_front`
asserts the same digest.

### Non-regression emission census (temporary output only)

The canonical `research/axis-a/current-emission.csv` was not touched. The
emission census tool was run for the cmadd task with a temporary `--out` and a
temporary sealed-query directory containing the same cmadd query:

```text
$ tools/cap.sh --timeout 300 12G -- python3 tools/emission_census.py \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --out /tmp/xcii652-census.csv \
    --sealed-queries /tmp/xcii652-sealed
wrote /tmp/xcii652-census.csv rows=1
compiler_revision 96f0ae234df18283c390d636948cd105e2e37838
emitter_source_sha256 115296a52f24b4d1ac11c1b00994564206a1c7f54893b0f8f023336b7e137190
  x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes emitter=61b1ce6812379cc7f21cd48ba3efd9e4702d9c00e69929b34dd237f218116ea5
cap.sh: group=81693 rc=0 sampled_group_peak_rss_kb=232308 max_process_vmhwm_kb=188944
```

Non-cmadd route answers were also checked by the existing byte-identity tests in
`tests/tools_emit.rs` (all 18 passed) and the existing non-cmadd unit tests in
the `tools::emit` lib filter (all 249 passed).

## 5. Grep evidence

The old containment expression is gone:

```text
$ grep -n 'query.contains("highdigits")' src/tools/emit.rs
$ echo grep_rc=$?
grep_rc=1
```

`grep -n highdigits src/tools/emit.rs` still reports 108 lines
(`grep -n highdigits src/tools/emit.rs | wc -l` == `108`). None is a
route-selection containment test over the query. The remaining occurrences are
legitimate proof-text / shape / test uses:

- doc comments describing postcondition forms or proof facts (e.g. lines 571,
  737, 8179, 8217, 16692, 17001, 17007, 17082, and the XCII.652 gate comment);
- `parse_opt_add` fixed postcondition marker strings for the separate optadd
  family (`let hi = "C_RETURN s = word(highdigits ("`, line 8218) and the
  `muladd_const` marker list (`["lowdigits (", "highdigits ("]`, line 17014) —
  separate typed/fixed families, not the cmadd route gate;
- generated HOL tactic/invariant text and lemma names (e.g. `highdigits {..}`,
  `SIMP_TAC[lowdigits; highdigits; ...]`, `HIGHDIGITS_*`), and diagnostic
  refusal prose;
- the new tests in `cmadd_typed_gate_tests` and the existing
  `sealed_spec_shape_tests`, which construct statement literals or assert the
  gate/refusal text.

## 6. Limits

- The new parser uses the existing `postcond` targeted flattened-statement scan
  for this closure conjunct, not a whole-HOL-statement token tree. It requires
  the lowdigits write to be conjoined directly with the guarded conditional
  return in the `cmadd` statement shape.
- The guard is required to be the count relation `val <bound> <= val <count>`
  with `<bound>` distinct from `<count>`; other comparison spellings are refused
  fail-closed.
- The combined expression must canonically match the statement roles
  `roles.d + val roles.c * roles.a` (commutativity of `+`/`*` accepted, exact
  role names derived from the statement, not hardcoded routine names).
- ARM statements with the same closure shape still reach
  `cmadd_principal_answer_tactic` and are refused by its existing x86-only
  check; they are not newly accepted.
- No HOL/kernel proof run was performed in this task; byte identity is checked
  against the existing sealed answer digest and the cached kernel-checked
  artifact.
- Only the vetted filters above were run; the unrelated pre-existing
  `tools::config` lib test was not run and was not changed.
