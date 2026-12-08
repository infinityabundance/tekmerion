# XCII.364 — a typed postcondition-expression AST and parser (T11.56.4.1)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `9252044`).
- **Task:** T11.56.4.1 (P0) — build the typed arithmetic AST and recursive-descent
  parser that the `emit.rs` route classifier will later dispatch on, replacing the
  `else if flat.contains("…")` chain (around `emit.rs:6270–6320`) that recognises a
  single surface spelling rather than the mathematical structure.
- **Result in one line:** new self-contained module `src/tools/postcond.rs` parses
  postcondition text into a typed `ArithmeticExpr`, with a renaming-invariant
  `shape_key` and a `canonical_text`; its 20 tests pass and the full lib suite is green.
  **The `emit.rs` classifier is NOT rewired** — that is the P1 follow-up T11.57.2.3.
  No goldens were touched.

---

## 1. What was added

- **Created `src/tools/postcond.rs`** — `std`-only module, no new dependencies.
  - `pub enum ArithmeticExpr` with `Var`, `Constant`, `Add(Vec)`, `Mul(Vec)`,
    `Sub(Box,Box)`, `Neg(Box)`, `Exp{base,exponent}`, `Div{value,divisor}`,
    `Mod{value,modulus}`, `LowDigits{value,count}`, `HighDigits{value,count}`,
    `Word(Box)`. `Add`/`Mul` are n-ary and kept flat (associativity normalised).
  - `pub fn parse(input: &str) -> Result<ArithmeticExpr, ParseError>` — a
    precedence-climbing recursive-descent parser over a small token stream,
    handling `+ - * /`, `MOD`, `DIV`, `EXP`, `^`, parentheses, and the prefix
    forms `lowdigits (…) (…)`, `highdigits (…) (…)`, `word(…)`, `val …`.
    Both `lowdigits (a * b + c) p` and `lowdigits (a * b + c) (val p)` are accepted.
    `val x` folds to `Var("x")`. `if … then … else …` is rejected with a clear
    `Err`; malformed input always returns `Err`, never panics.
  - `pub fn shape_key(&self) -> String` — renames variables to positional
    placeholders (`#0`, `#1`, …) in first-occurrence order and sorts `Add`/`Mul`
    operands by their own renaming-invariant key, so it is renaming-invariant and
    order-insensitive for `+`/`*`, and structure-sensitive otherwise.
  - `pub fn canonical_text(&self) -> String` — stable human-readable rendering.
- **Edited `src/tools/mod.rs`** — exactly one line added, in alphabetical order:
  ```rust
  pub mod postcond;
  ```

No other file changed.

## 2. Design notes

- **Constants vs expressions.** `Constant(String)` stores canonical text; a power
  of two pure numerals folds to a constant (`2^256` → `Constant("2^256")`), while
  `2 EXP (64 * val p)` is an `Exp` because its exponent is an expression, not a
  literal. Numerals are canonicalised by stripping leading zeros; no bigint
  dependency is introduced.
- **`shape_key` naming discipline.** Each `Add`/`Mul` sorts its operands by a
  *fresh-environment* shape key; because that key is renaming-invariant,
  isomorphic operands tie and the stable sort preserves their order, so shared
  first-occurrence numbering stays consistent across commutative spellings
  (`a + b` == `b + a`, `a * b + c` == `x * y + z`).
- **No behaviour change yet.** The module is additive; `emit.rs`, `shape.rs` and
  every other existing Rust file are untouched, so no golden can drift.

## 3. Required commands and verbatim outputs

All commands run from the repository root, each through `tools/cap.sh`.

### 3.1 `tools/cap.sh --timeout 600 8G -- cargo build --offline`

```
Blocking waiting for file lock on build directory
   Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.73s
cap.sh: group=2400118 rc=0 sampled_group_peak_rss_kb=3372532 max_process_vmhwm_kb=1929280
```

rc = 0.

### 3.2 `tools/cap.sh --timeout 600 8G -- cargo test --offline --lib postcond`

The filter matches the 20 new `tools::postcond::tests::*` cases plus 11 pre-existing
`tools::emit::*` tests whose names contain "postcondition" (29 in total; all pass).

```
running 29 tests
...
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 554 filtered out; finished in 0.00s

cap.sh: group=2404466 rc=0 sampled_group_peak_rss_kb=2578252 max_process_vmhwm_kb=2658648
```

The 20 new postcond cases that ran:

```
tools::postcond::tests::if_then_else_is_rejected_with_message ... ok
tools::postcond::tests::addition_is_flat ... ok
tools::postcond::tests::canonical_text_is_commutative ... ok
tools::postcond::tests::malformed_inputs_are_errors ... ok
tools::postcond::tests::multiplication_is_flat ... ok
tools::postcond::tests::numeral_power_folds_to_constant ... ok
tools::postcond::tests::parses_lowdigits_mul_add_const ... ok
tools::postcond::tests::parses_lowdigits_of_div_pow ... ok
tools::postcond::tests::parses_lowdigits_of_exp_val ... ok
tools::postcond::tests::parses_lowdigits_of_shifted_var ... ok
tools::postcond::tests::parses_lowdigits_with_val_count ... ok
tools::postcond::tests::parses_mod_of_double ... ok
tools::postcond::tests::parses_mod_of_exp ... ok
tools::postcond::tests::parses_trailing_application_count ... ok
tools::postcond::tests::shape_key_distinguishes_structure ... ok
tools::postcond::tests::shape_key_ignores_parenthesised_spelling ... ok
tools::postcond::tests::shape_key_is_commutative ... ok
tools::postcond::tests::shape_key_is_commutative_for_products ... ok
tools::postcond::tests::shape_key_is_renaming_invariant ... ok
tools::postcond::tests::word_wraps_expression ... ok
```

### 3.3 `tools/cap.sh --timeout 900 8G -- cargo test --offline --lib`

Baseline before these 20 tests was 563; the new total is **583**.

```
test result: ok. 583 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s

cap.sh: group=2406009 rc=0 sampled_group_peak_rss_kb=103872 max_process_vmhwm_kb=89612
```

rc = 0.

### 3.4 `git --no-optional-locks status --short`

```
M src/tools/mod.rs
?? src/tools/postcond.rs
```

Only `src/tools/mod.rs` (one added line) and the new `src/tools/postcond.rs` changed.
The receipt file (`research/receipts/xcii364-postcond-ast.md`) is added by this task.

## 4. Acceptance criteria check

- [x] Module compiles; all its tests pass; full lib suite passes (583/583).
- [x] `shape_key` renaming-invariant and order-insensitive for `+`/`*`; structure-sensitive.
- [x] Malformed input (`lowdigits (`, `a +`, `if x then y else z`, …) returns `Err`, never panics.
- [x] No file other than `src/tools/postcond.rs`, `src/tools/mod.rs`, and this receipt changed.
- [x] `emit.rs` classifier **NOT** rewired — deferred to P1 follow-up **T11.57.2.3**.
- [x] No goldens touched.
