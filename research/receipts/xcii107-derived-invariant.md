# XCII.107 — derive the conservation invariant (T11.6.1, T11.6.2, T11.5.2)

Branch `staging`, base `0d2511a`. One commit. All proof emission is unchanged:
the six published anchor answers are byte-identical.

## Resources

`free -g` before the runs (cap = min(12 G, available/3) = 12 G; available 85 G):

```
              total        used        free      shared  buff/cache   available
Mem:             125          40           4           1          79          85
Swap:            125           0         125
```

Every build/test/clippy command ran through `tools/cap.sh 12G --`, one at a time.
No HOL rebuild, no network.

## What was a string

The three arithmetic renderers built the loop invariant from literal `format!`
templates. There were nine such sites:

| site | old text |
|---|---|
| `arith_close_arm` `rel` | `2 EXP (64 * ({idx})) * {carried} + … = …` |
| `arith_close_arm` `post_goal` | `2 EXP (64 * {p}) * val(read {r0} s) + … = …` |
| `arith_close_arm` sub pad invariant | `2 EXP (64 * ({base} + i)) * bitval(~carryout) + … = …` |
| `arith_close_x86` `rel` | `2 EXP (64 * ({idx})) * bitval(read {cf} s) + … = …` |
| `arith_close_x86` `rel_ret` | `… * val(read {ret} s) + … = …` |
| `arith_close_x86` `post_goal` | `2 EXP (64 * {p}) * val(read {ret} s) + … = …` |
| `arith_close_x86_sub` `rel` | `2 EXP (64 * ({idx})) * bitval(read {cf} s) + lowdigits … = …` |
| `arith_close_x86_sub` `post_goal` | `2 EXP (64 * {p}) * val(read {ret} s) + lowdigits … = …` |
| `arith_close_x86_sub` fill invariant | `2 EXP (64 * ({base} + i)) * bitval carryout + … = …` |

They now come from one typed pipeline in `src/tools/arith_derive.rs`.

## The typed AST

```rust
pub struct StepEquation {
    pub arch: Arch, pub form: Form,
    pub result: String, pub left: String, pub right: String,   // decoded operands
    pub carry_in: CarryTerm, pub carry_out: CarryTerm,          // register + CarryEncoding
    pub word: Option<CarryTerm>,                               // SBB r,r materialisation
}

pub enum Role { Result, Left, Right, CarryIn, CarryOut }
pub struct Recurrence { pub lhs: Vec<Role>, pub rhs: Vec<Role> }

pub struct InvariantTerm { pub lhs: Vec<Atom>, pub rhs: Vec<Atom> }
pub enum Atom {
    WeightedCarry { exponent: Expr, carry: CarryValue },  // B^exponent * carry
    LowDigits     { array: String, count: Expr },         // lowdigits array count
    BignumFromMemory { pointer: String, count: Expr },    // bignum_from_memory(ptr,count) s
}
pub enum CarryValue {
    Encoded { register: String, encoding: CarryEncoding }, // bitval(read CF s), bitval(~read CF s)
    Bool    { name: String, negated: bool },               // ghost pad/fill boolean
    Word    { register: String },                          // val(read RAX s)
}
pub enum Expr { Var(String), Add(Box<Expr>, Box<Expr>) }   // `i`, `n + i`
```

`RenderStyle` (one renderer, three cosmetic styles that preserve the archived
whitespace): `INVARIANT` parenthesises the index and writes
`bignum_from_memory(...)`; `POSTCONDITION` leaves the index bare and writes
`bignum_from_memory (...)`; `GHOST_FILL` parenthesises the index but keeps the
space.

## T11.6.1 — lift the step equation

`lift_step(arch, body)` scans the decoded body using the existing
`derive::default_semantics()` / `derive::x86_semantics()` tables. A candidate is
an add/sub form that **reads the carry**; the link is the one that also
**writes** it (the loop-carried step, `adcs`/`sbcs` on ARM, `adc`/`sbb` on x86).
The form, the destination operand and the two source operands come from
`InstructionSemantics::{form,dest,sources}`; the flag is
`derive::carried_flag_register`; the encoding is `derive::carry_encoding(arch,
form == Sub, flag, semantics)`. No routine name and no second mnemonic table.

For `adcs x4, x4, x8` (a one-instruction body):

```
form   = Add
result = x4, left = x4, right = x8
carry_in = carry_out = { register: "CF", encoding: BooleanFlag }
recurrence.lhs = [Result, CarryOut]
recurrence.rhs = [Left, Right, CarryIn]
```

This is the carry recurrence `z + B*c_out = x + y + c_in`. The lift is also
refused, with a typed `LiftRefusal`, when there is:

* no add/sub-with-carry step (`NoArithmeticStep`),
* a carry read that nothing writes (`NoCarryFlag`),
* two carry links with conflicting forms (`AmbiguousForm { candidates }`),
* a carry step that is not a two-operand digit sum (`UnsupportedShape`).

## T11.6.2 — sum by weight and telescope

`StepEquation::recurrence()` states the orientation from the **decoded form**,
not from an "is subtraction" flag:

```
add:  z + B*c_out = x + y + c_in
sub:  x + B*b_out = z + y + b_in
```

`sum`/`sum_with` weight every step by `B^j`, sum over `j < i`, and telescope:
`Σ B^{j+1} c_{j+1} − Σ B^j c_j = B^i c_i − c_0`. The initial `c_0` is zero, so it
is dropped; the surviving boundary is the weighted carry term. The two sides map
the recurrence roles to the statement arrays:

```
add:  lhs = [ WeightedCarry(B^i, c_i), Bignum(z,i) ]
      rhs = [ LowDigits(a,i), LowDigits(b,i) ]

sub:  lhs = [ WeightedCarry(B^i, b_i), LowDigits(a,i) ]
      rhs = [ Bignum(z,i), LowDigits(b,i) ]
```

The carry/borrow value is the `CarryEncoding` of the decoded flag:

* ARM `ADCS` → `BooleanFlag` → `bitval(read CF s)`;
* ARM `SBCS` → `InvertedBooleanFlag` → `bitval(~read CF s)`;
* x86 `ADC`/`SBB` → `BooleanFlag` → `bitval(read CF s)`;
* the x86 mask word (`SBB r,r`) → `MaskThenNegate { width: 64 }`;
* the postcondition word after `NEG` → `WordValue`, rendered `val(read R s)`.

The three-iteration test (`summation_yields_the_weighted_invariant`) asserts the
typed aggregate for `i = 3`: boundary `2 EXP (64 * (3))`, one `WeightedCarry`,
one `BignumFromMemory`, two `LowDigits`, and the initial `c_0` absent.

## Renderer equality with the old text

`InvariantTerm::render()` is `render_with(RenderStyle::INVARIANT)`. The old
`format!` strings are kept **only in the test** as the fixture. The test
`the_rendered_invariant_is_byte_identical_to_the_previous_text` compares:

| close | renderer output == old `format!` |
|---|---|
| ARM add | `2 EXP (64 * (i)) * bitval(read CF s) + bignum_from_memory(z,i) s = lowdigits a (i) + lowdigits b (i)` |
| ARM sub | `2 EXP (64 * (i)) * bitval(~read CF s) + lowdigits a (i) = bignum_from_memory(z,i) s + lowdigits b (i)` |
| x86 add | `2 EXP (64 * (i)) * bitval(read CF s) + bignum_from_memory(z,i) s = lowdigits a (i) + lowdigits b (i)` |

The pad/fill invariants are derived as `GHOST_FILL` terms with a `Bool` carry
(`bitval(~carryout)` on ARM sub, `bitval carryout` on the x86 fill); the line
break inside the x86 fill template is kept in the surrounding string, so the
rendered sides land on the same bytes.

## The six anchors (hard non-regression)

The live identity guard (`TEKMERION_XCII30_LIVE=1`, restricted with
`TEKMERION_XCII30_ONLY` to the six tasks) re-emits each answer and compares its
SHA-256 with `research/receipts/xcii22-provenance-audit.json`. **All six pass:**

| task | SHA-256 | bytes |
|---|---|---|
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` | 376129 |
| `arm.bignum_sub.BIGNUM_SUB_CORRECT` | `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9` | 376644 |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` | 372319 |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` | 376452 |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` | 373177 |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` | 377206 |

The fixture byte-identity tests (`tests/tools_emit.rs`) also pass for all 18 ARM
and 9 x86 fixture tasks, which exercises the same renderer paths.

## Command tails

`free -g` is above. `cargo test --offline --test tools_arith_derive`:

```
running 5 tests
test a_subtraction_chain_lifts_to_the_borrow_form ... ok
test an_empty_classification_is_a_typed_refusal_not_a_guess ... ok
test summation_yields_the_weighted_invariant ... ok
test the_lift_of_an_adcs_step_is_the_carry_recurrence ... ok
test the_rendered_invariant_is_byte_identical_to_the_previous_text ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo test --offline --test tools_emit answers_are_byte_identical`:

```
running 2 tests
test x86_answers_are_byte_identical ... ok
test arm_answers_are_byte_identical ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out
```

`TEKMERION_XCII30_LIVE=1 … cargo test --offline --test xcii30_identity live_answers_match_the_audit_identities`:

```
running 1 test
test live_answers_match_the_audit_identities ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out
```

`cargo test --offline` (whole suite) ended `rc=0`; every test binary reported
`test result: ok`, the last being:

```
Doc-tests tekmerion
running 5 tests
test src/tools/holes.rs - tools::holes::Search (line 1022) ... ignored
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2987) - compile ... ok
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2977) - compile fail ... ok
test src/tools/dropin.rs - tools::dropin::DiagnosticComparison (line 2914) - compile fail ... ok
test src/tools/verdict.rs - tools::verdict (line 18) - compile fail ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.51s
```

## Diff

```
 src/tools/emit.rs          | 159 +++++++++++++++++++++++++++-------------------
 src/tools/mod.rs           |   1 +
 src/tools/arith_derive.rs  | new
 tests/tools_arith_derive.rs| new
```

(The `emit.rs` diff is confined to the three arithmetic renderers plus the one
import; no routine logic, offsets, simulation lists, or other emitters changed.)

## Honest statement of what is still templated

1. **The symbolic sum is a constructor, not a simplifier.** `sum`/`sum_with`
   encode the telescoping identity `Σ B^{j+1}c_{j+1} − Σ B^j c_j = B^i c_i − c_0`
   in its construction: the prefix `Σ B^j value_j` becomes the typed atom at the
   boundary index and `c_0 = 0` is dropped. There is no general algebraic engine
   that rewrites `Σ_{j<i} B^j f(j)`; the index arithmetic is by construction.
   The *orientation* and *carry value* are derived (from `Form` and
   `CarryEncoding`), which is the part that was previously two hand-written
   `if sub` branches.
2. **The operand-to-array map is still selected by the caller.** The decoded
   instruction names registers (`x4`, `rcx`, …); the statement names memory
   arrays (`a`, `b`, `z`). Which statement array plays `left`, `right`, `result`
   is taken from the contract's `parse_val_refs` operand order in `emit.rs`, not
   from the decoded memory addresses. The lift derives the *roles*; mapping them
   to the statement's arrays is a statement-level choice.
3. **The clamp and frame hypotheses are still template text.** The
   initialization relation `bignum_from_memory(x,MIN m p) s = lowdigits a p`, the
   `highdigits`/`bignum_from_memory` suffix facts, and the `word_neg` carry-word
   facts are not the weighted conservation invariant and were left as they were.
   The nine conservation formulas listed above are gone.
4. **`arith_close_x86_sub` is not shared.** Its fill loop, entry-dependent base
   and mask materialisation are still a separate renderer (T11.5.3). Only its
   conservation formulas are now derived.
5. **No large-renderer deletion.** T11.5.1 (shared mathematical layer) and the
   decisive T11.6.5 vertical slice remain open; this change is the typed
   conservation layer they need, not the whole consolidation.
