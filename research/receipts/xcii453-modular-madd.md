# XCII.453 — parse the modular multiply-add postcondition as a named form

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `b0208a6` (the change and this receipt are uncommitted;
  nothing was committed or pushed).
- **Working tree:** `src/tools/emit.rs` modified (+122, −0; additive only) and this receipt
  added. The `.bench/xcii453/` run artefacts are git-ignored.
- **Task:** T11.77.19. `x86.bignum_madd_n25519` and `x86.bignum_madd_n25519_alt` refused
  **before any route** with `unrecognised postcondition equality shape`. Recognise the
  modular equality form generally and refuse by name otherwise.
- **Result in one line:** both siblings now **decode** to the named typed form
  `nat_mul_add_mod` (`(a * b + c) MOD p`, operands `[m;n;r]`, modulus `n_25519`, 4 limbs)
  and refuse at the close with a named residual — **no candidate answer is written**. This
  is a *parser/representation* result, not a proof: the two target rows are unchanged, and
  no `CheckedVerdict` exists because there is no answer to seal.

## 1. The statement shape

The statements are the benchmark queries, extracted verbatim from `.bench/problems.json`
(the `"query"` field), never from a `proofs/<base>.ml` or `ml_files/**` file:

| target | query file | bytes | sha256 |
|---|---|---:|---|
| `x86.bignum_madd_n25519.BIGNUM_MADD_N25519_CORRECT` | `.bench/xcii449/madd_n25519.query` | 744 | `a6ae9351683530e54aacef094f9babb1221a84d6790a6228e763407c7c0793b5` |
| `x86.bignum_madd_n25519_alt.BIGNUM_MADD_N25519_ALT_CORRECT` | `.bench/xcii449/madd_n25519_alt.query` | 748 | `65d2176db28f9b4ddac3c792c58656cf766f74017c0e4a35949ad386bf0875c9` |

The postcondition (identical in both, save the routine name and exit offset) is a **modular
multiply-add**:

```
bignum_from_memory (z,4) s = (m * n + r) MOD n_25519
```

with the three inputs read as `bignum_from_memory (x,4) s = m`, `(y,4) s = n`,
`(c,4) s = r`, and the result span `(z,8 * 4)` (4 limbs). There is no modular guard
premise (`m < n_25519` etc.); the equality is unconditional.

Objects (referenced only; not read as proof):

| object | bytes | sha256 |
|---|---:|---|
| `.bench/s2n-bignum/x86/curve25519/bignum_madd_n25519.o` | 2176 | `3aabf52e2aaf304d9da54e8ad6553f91c91cc726669287381d51a038d28c6dd5` |
| `.bench/s2n-bignum/x86/curve25519/bignum_madd_n25519_alt.o` | 2144 | `fdc595c34171247b512c4e113a049665f2bac9b1fb2db522d099d752ad8be3b2` |

## 2. Why it was refused

`parse_conclusion` (`src/tools/emit.rs`) reached `find_nat` → `parse_nat_at`, which
extracted the inner term `m * n + r` and called `classify_nat_inner`. That function parsed
`first = m`, ate `*`, parsed `second = n`, then required `c.i == s.len()` — but the term
has a trailing ` + r`, so it returned `None`. No other `find_*` classifier matched, and
`parse_conclusion` returned `Err("unrecognised postcondition equality shape")` before any
route selection.

## 3. The parser change (`src/tools/emit.rs`, +122 / −0)

### 3.1 New typed conclusion

`Conclusion::NatMulAddMod { left, right, addend, modulus }` (added after
`NatProductMod`). It is **genuinely different** from both neighbours:

- `Conclusion::NatProductMod` has no addend;
- `VarArith::Madd` truncates modulo `2^(64k)` (`lowdigits (a*b+c) k`), whereas this reduces
  modulo the **declared field modulus** `n_25519`.

So a new typed form is used rather than overloading `VarArith::Madd` with a misleading
`needs()` ("two-word carry across the `m + n <= p` return"), which does not describe a
modular reduction. `modulus()` returns the field modulus; `kind()` returns
`"nat_mul_add_mod"`.

### 3.2 Recognition in `classify_nat_inner`

After parsing `first * second`, a lookahead admits exactly one tail form, `+ <ident>`,
with a symbolic left factor (a numeral left factor stays the existing small-multiple
`NatMulN` path):

```rust
if p.eat(b'+').is_some() {
    p.skip_ws();
    if let Some(addend) = p.word() {
        if p.i == s.len() && first.parse::<u64>().is_err() {
            return Some(Conclusion::NatMulAddMod { left: first, right: second, addend, modulus });
        }
    }
    return None; // any other tail is unclassified -> refuse, never guess
}
```

Any other tail (`a * b - c`, a further factor `a * b * c`, ...) is left unclassified, so
the parser still refuses with `unrecognised postcondition equality shape` (covered by the
refusal test).

### 3.3 Guard-free admission and named refusal

- `parse_spec` admits `NatMulAddMod` in the "no postcondition guard" list, so an
  unconditional modular equality parses.
- `build_x86_with_spec` recognises the form immediately after `parse_spec` (before
  object/family resolution) and refuses **by name**, carrying the decoded operands,
  modulus and limb count:

```
ROUTE_SELECTION basis=conclusion class=mod-mul-add
ROUTE_REASON reason=modular-arithmetic form=nat_mul_add_mod operands=[m;n;r] modulus=n_25519 limbs=4
REFUSED at close: ... parses as modular multiply-add `(a * b + c) MOD p` (form=nat_mul_add_mod, operands=[m;n;r], modulus=n_25519, limbs=4); no structural close is registered - needs a modular reduction of the product-plus-addend modulo the declared modulus
```

No routine-name branch, no hand-written proof text, no `pass_close.rs` edit.

## 4. Runs (verbatim)

Both were run through `tools/cap.sh 8G` (emitter; no HOL proof run was needed). `free -g`
before the runs: total 125, used 59, free 17, available 65 (≥ 3×8 G).

### 4.1 `x86.bignum_madd_n25519`

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519.o \
    --query .bench/xcii449/madd_n25519.query \
    --theorem BIGNUM_MADD_N25519_CORRECT --op madd_n25519 \
    --mode answer --out .bench/xcii453/madd_n25519.answer
ROUTE_SELECTION basis=conclusion class=mod-mul-add
ROUTE_REASON reason=modular-arithmetic form=nat_mul_add_mod operands=[m;n;r] modulus=n_25519 limbs=4
REFUSED at close: "BIGNUM_MADD_N25519_CORRECT" parses as modular multiply-add `(a * b + c) MOD p` (form=nat_mul_add_mod, operands=[m;n;r], modulus=n_25519, limbs=4); no structural close is registered - needs a modular reduction of the product-plus-addend modulo the declared modulus
cap.sh: group=2258412 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Exit `rc=1`; no `.bench/xcii453/madd_n25519.answer` is written.

### 4.2 `x86.bignum_madd_n25519_alt`

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/curve25519/bignum_madd_n25519_alt.o \
    --query .bench/xcii449/madd_n25519_alt.query \
    --theorem BIGNUM_MADD_N25519_ALT_CORRECT --op madd_n25519_alt \
    --mode answer --out .bench/xcii453/madd_n25519_alt.answer
ROUTE_SELECTION basis=conclusion class=mod-mul-add
ROUTE_REASON reason=modular-arithmetic form=nat_mul_add_mod operands=[m;n;r] modulus=n_25519 limbs=4
REFUSED at close: "BIGNUM_MADD_N25519_ALT_CORRECT" parses as modular multiply-add `(a * b + c) MOD p` (form=nat_mul_add_mod, operands=[m;n;r], modulus=n_25519, limbs=4); no structural close is registered - needs a modular reduction of the product-plus-addend modulo the declared modulus
cap.sh: group=2258428 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Exit `rc=1`; no `.bench/xcii453/madd_n25519_alt.answer` is written.

### 4.3 Honest outcome

The decoded form is **named** (`nat_mul_add_mod`) and the **named residual** is a modular
reduction of the three-operand product-plus-addend; neither candidate reaches a route and
neither is emitted. Because no answer exists, **no sealed `CheckedVerdict` was run** (the
12 G sealed-capture budget was not spent). The two target rows stay unsupported.

## 5. Unit tests (positive and refusal)

Added to `mod mul_slice_grammar_tests`:

- `a_modular_multiply_add_postcondition_is_recognised` — parses the n25519 statement into
  `NatMulAddMod { left: "m", right: "n", addend: "r", modulus: "n_25519" }`, kind
  `nat_mul_add_mod`, 4 digits, inputs `[x, y, c]`, empty guard.
- `an_unsupported_modular_product_shape_is_refused` — a three-factor product
  `(m * n * r) MOD n_25519` still refuses with exactly
  `unrecognised postcondition equality shape`.

## 6. Production controls (verbatim)

```
cargo test --offline --lib            => test result: ok. 869 passed; 0 failed  (867 baseline + 2 new)
cargo test --offline --test tools_arith_derive
                                      => test result: ok. 154 passed; 0 failed
ARM madd golden   arm.bignum_madd     => rc=0 bytes=123568 sha256=3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
x86 madd golden   x86.bignum_madd     => rc=0 bytes=169177 sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
```

Both golden answers are **byte-identical** to the published controls (`123568 B /
3bee1769…` and `169177 B / ac6c4c0e…`), confirming the parser change does not disturb the
existing `madd` close.

## 7. Files changed

- `src/tools/emit.rs` — +122, −0 (new `Conclusion::NatMulAddMod`; `modulus()`/`kind()`
  arms; `classify_nat_inner` `+`-tail recognition; `parse_spec` guard-free admission;
  `build_x86_with_spec` named refusal; two unit tests).
- `research/receipts/xcii453-modular-madd.md` — this receipt.

Untouched, as required: no `proofs/<base>.ml`, no `.bench/ml_files/**`, no blind holdout
`math/big` `mulAddVWW`, no `pass_close.rs`, no `TODO.md`/`CLAIMS.md`, no kernel.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
