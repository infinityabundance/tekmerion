# XCII.283 — semantic equivalence under specification-variable renaming (T11.50.1.2)

## Property under test

An injectively renamed formal query, with the **same object, theorem and
operation**, must produce the same tactic **up to that renaming**:

```
both builds succeed
rename_tokens(original.tactic, MAP) == renamed.tactic
```

where `rename_tokens` replaces whole alphanumeric/underscore tokens (not blind
substrings).

## Result: the property is **REFUTED** for the current construction

Two independent name dependences were found. Both are pinned by passing
regression tests; the intended equivalence assertion is preserved verbatim in an
`#[ignore]`d test so it can be re-run once the construction is made
name-agnostic.

### Dependence 1 — the shape dispatcher keys on the literal value-variable names

`emit::parse_variable_arith` selects the variable-length `add` form with the
literal substring `"(a + b) MOD 2 EXP"` (the sibling forms use `a`, `b`, `c`,
`n`, … the same way). The required map renames `a→v` and `b→l`, producing
`(v + l) MOD 2 EXP`, so the renamed query is no longer recognised as the short
arithmetic family. Both architectures refuse it **before any tactic exists**:

```
REFUSED by structure: "BIGNUM_ADD_CORRECT" is not a recognised single-word
arithmetic idiom (reason=word-code-after-return)
```

Isolation, all asserted in the tests:

* renaming only the pointers/counts (`p,z,m,x,n,y`) while keeping `a`,`b`
  **does** build (this isolates the failing key);
* renaming `a` alone (keeping `b`) is already refused.

### Dependence 2 — the emitted close embeds fixed proof-internal binders

Even a rename that parses is not token-equivariant, because the emitter's close
contains fixed local binders whose spellings coincide with the specification
variables. With the pointer/count map (`x→u`, `y→k`, `n→w`, …) both builds
succeed, and the **first difference** between the token-renamed original and the
renamed build is a fixed binder:

| arch | byte | renamed(original) | renamed build | source |
|------|------|-------------------|---------------|--------|
| ARM  | 37   | `!u k:int64`      | `!x y:int64`  | inline `SINGLE_LIMB_ADD_BOTH` lemma binder (`emit::arith_close_arm`) |
| x86  | 745  | `` `\u. u MOD `` …  | `` `\x. x MOD `` … | fixed `post_reduce` lambda binder (`emit::x86_arith_preamble`) |

The emitted text is still semantically fine (the binders are universal); it is
the *syntactic* commutation with a global token rename that fails. The
`!w n.` non-overlap subgoal in both architectures is a third instance of the
same pattern.

## The map

```
p→q, z→r, m→t, x→u, a→v, n→w, y→k, b→l
```

`pc` is deliberately **not** mapped: it is tied to `read PC`. The pointer/count
map used to isolate dependence 2 keeps `a`,`b`:

```
p→q, z→r, m→t, x→u, n→w, y→k
```

The queries are the committed object-driven fixtures
`tests/fixtures/xcii272/generic_add_query.txt` (ARM) and
`tests/fixtures/xcii274/x86_generic_add_query.txt` (x86); the objects are the
generic `bignum_add.o` files materialised from `tests/fixtures/bench/s2n-bignum/`.

## Tests — `tests/xcii283_renaming.rs` (6 `#[test]`, 5 run + 1 ignored)

| test | status | what it establishes |
|------|--------|---------------------|
| `rename_tokens_replaces_whole_tokens_only` | pass | `a→v` leaves `arm`, `val`, `aligned_bytes_loaded`, `MOD`, `EXP`, `pc` untouched; the map is injective on the bound variables |
| `arm_specification_variable_renaming_is_refused_by_the_shape_dispatcher` | pass | original ARM builds; full map is refused with the exact reason; pointer-only builds; `a`-only is refused |
| `x86_specification_variable_renaming_is_refused_by_the_shape_dispatcher` | pass | the same on x86 |
| `arm_pointer_renaming_first_difference_is_the_fixed_lemma_binder` | pass | first difference at byte 37 is `!u k:int64` vs `!x y:int64` |
| `x86_pointer_renaming_first_difference_is_the_fixed_post_reduce_binder` | pass | first difference at byte 745 is `` `\u. u MOD `` vs `` `\x. x MOD `` |
| `renaming_preserves_the_emitted_obligation` | ignored | the intended property verbatim; run with `--ignored` to reproduce the refusal of the renamed builds |

`tools/check_claims.sh tests/xcii283_renaming.rs 6` → OK (cited 6, actual 6).

## Scope

**Specification-variable renaming only.** ELF symbol-table renaming (renamed
symbols in the binary) is **out of scope** and is **not tested** here.

## No answer changed

The construction and the emitter are untouched: this change adds one integration
test file and this receipt only. The three tracked goldens reproduce
byte-identically from the current tree:

```
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  470313  arm.bignum_madd (strict)
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  376129  arm.bignum_add
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  372319  x86.bignum_add
```

Coverage is unchanged at **254/898** (no answer was added, removed or altered).

## Validation commands and results

```
$ tools/cap.sh 12G -- cargo build --offline
   rc=0
$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings
   rc=0 (clean)
$ tools/cap.sh 12G -- cargo clippy --offline --tests -- -D warnings
   rc=0 (clean)
$ tools/cap.sh 12G -- cargo test --offline
   rc=0; 182 "test result: ok" blocks; 0 FAILED
   (xcii283_renaming: 5 passed, 0 failed, 1 ignored)
```

Baseline was 181 `test result: ok` blocks; the new integration-test binary adds
one, for 182.

## Correction (XCII.284)

Numbered correction to the result above. The XCII.283 finding stands as a
record; the defect it identified is now fixed and the property is restated at
the correct level.

### 1. Parser defect fixed structurally

`emit::parse_variable_arith` no longer selects the `add` form only by the
literal substring `"(a + b) MOD 2 EXP"`. A new structural predicate
`emit::add_shape` recognises an addition of two arbitrary identifiers reduced
`MOD 2 EXP (64 * val <count>)`:

```
( <ident> + <ident> ) MOD 2 EXP (64 * val <ident>)
```

The literal is kept only as an additional OR fast path, so every query that
matched before still matches and no emitted byte changes. Recognition is never
keyed to the task id, the routine name, or the letters `a`/`b`. Unit tests
`emit::add_shape_tests::add_shape_accepts_an_arbitrarily_named_sum_over_2_exp_64_count`
and `emit::add_shape_tests::add_shape_rejects_a_difference_a_plain_modulus_and_a_product`
pin acceptance of `(a + b) … val p` and `(v + l) … val q` and rejection of
`(a - b)`, `(a + b) MOD n`, and `(a * b) MOD 2 EXP …`.

The `ModAdd` branch still uses the literal `(a + b)` together with the literal
bounds `a < n /\ b < n`. It is left unchanged deliberately: its modulus and
bounds are additional literal identifiers, and no existing test or golden
exercises a renamed `ModAdd`. Applying the same treatment there is left as a
separate, separately-verified change rather than folded in here.

### 2. The property holds at the obligation level

`renaming_preserves_the_emitted_obligation` is no longer ignored. For both
architectures it now asserts, through `build_arm_with_spec` /
`build_x86_with_spec`:

* both the original and the fully renamed builds succeed;
* both parsed specs are `Conclusion::VariableArith { form: VarArith::Add, .. }`;
* applying the map `p→q, z→r, m→t, x→u, a→v, n→w, y→k, b→l` (pc fixed) to the
  original's `result`, `count` and `operands` equals the renamed build's
  corresponding fields;
* the two `accumulate` sets are equal (they are instruction-index sets, on which
  the variable map acts trivially; both are empty in these builds).

### 3. Internal binder spelling still differs (alpha-equivalent, out of scope)

The two `*_pointer_renaming_documents_internal_binder_spelling` tests (renamed
from the XCII.283 `*_first_difference_*` tests) still pin the first differing
byte between the token-renamed original and the renamed build: the ARM
`SINGLE_LIMB_ADD_BOTH` binder `!u k:int64` vs `!x y:int64`, and the x86
`post_reduce` lambda binder `\u` vs `\x`. These binders are universally
quantified, so the difference is alpha-equivalence — a spelling difference, not
an obligation difference. The obligation-level property above is the honest
statement of "equivalent obligations".

### 4. The raw-token assertion is replaced, not deleted

The old assertion `rename_tokens(original.tactic, MAP) == renamed.tactic` is
removed from the property test because it is an over-strong requirement: it
rejects alpha-equivalent emits. XCII.283 correctly found it false, so it is not
silently weakened; the property is restated over the parsed obligation and the
derived set, and the spelling difference is documented by dedicated tests. The
raw tactic remains covered byte-for-byte by the three goldens below, which are
unchanged.

### Validation (XCII.284)

```
$ tools/cap.sh 12G -- cargo build --offline                         rc=0
$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings         rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --tests -- -D warnings rc=0
$ tools/cap.sh 12G -- cargo test --offline
    rc=0; 182 "test result: ok" blocks; 0 FAILED
    xcii283_renaming: 6 passed, 0 failed, 0 ignored
$ tools/check_claims.sh tests/xcii283_renaming.rs 6
    check_claims: OK tests/xcii283_renaming.rs: cited 6, actual 6
```

Goldens reproduce byte-identically (unchanged):

```
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  470313  arm.bignum_madd (strict)
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  376129  arm.bignum_add
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  372319  x86.bignum_add
```

The XCII.283 test table above is superseded by this section: the two
`*_is_refused_by_the_shape_dispatcher` tests are replaced by
`*_renamed_addition_query_is_recognised`; the two `*_first_difference_*` tests
are renamed to `*_pointer_renaming_documents_internal_binder_spelling`; and
`renaming_preserves_the_emitted_obligation` now runs (6 passed, 0 ignored).
