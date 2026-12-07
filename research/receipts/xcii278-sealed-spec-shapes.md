# XCII.278 — parse the ARM sealed postcondition shapes as named route gaps

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `737d6f9`, `737d6f91…`). Change staged, then committed as
  XCII.278 (see the commit hash in the task report; the receipt is part of that commit).
- **Working tree:** `src/tools/emit.rs` modified (239 insertions, 0 deletions) and this
  receipt added.
- **Deliverable:** teach the emitter's specification parser to recognise the
  postcondition shapes of five ARM sealed targets so the object-driven path classifies
  them and refuses with a **named mathematical route gap** instead of the generic parse
  error `unrecognised postcondition equality shape`.
- **Result in one line:** all five targets now parse into new `VarArith` forms and refuse
  with `REFUSED at close: … parses as variable-length <token> … no structural close is
  registered … - needs …`; **no target is proved**, coverage is unchanged (254/898), and
  the two byte-identity anchors are unchanged.

## 1. The five actual postcondition shapes

From `research/sealed/queries/<task>.txt` (whitespace collapsed by the parser):

1. `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT`
   `bignum_from_memory (z,val k) s = n DIV 10` **and**
   `C_RETURN s = word(n MOD 10)`.
2. `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT`
   `bignum_from_memory(z,val k) s = lowdigits (10 * n + val d) (val k)` **and**
   `C_RETURN s = word(highdigits (10 * n + val d) (val k))`.
3. `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT`
   `bignum_from_memory (z,val k) s = lowdigits (a DIV val m) (val k)`.
4. `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT`
   `(ODD n ==> (bignum_from_memory (z,val k) s == inverse_mod n (2 EXP (64 * val p)) * lowdigits a (val k + val p)) (mod n))`.
5. `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT`
   `(ODD n ==> bignum_from_memory (z,val k) s = 2 EXP (128 * val k) MOD n)`.

## 2. Parser rule (`src/tools/emit.rs`)

Five new `VarArith` variants were added (existing variants untouched). Each has a
`token()` and a `needs()`:

| variant | `token()` | `needs()` |
|---|---|---|
| `DivRemConst` | `divrem_const` | long division of a k-limb value by a small constant with a remainder word return |
| `MulAddConst` | `muladd_const` | a per-limb multiply-by-small-constant plus addend with a high-digits carry return |
| `DivExact` | `div_exact` | long division of a k-limb value by a variable divisor, truncated to low digits |
| `AMontLowdigits` | `amont_lowdigits` | a Montgomery-reduction congruence whose multiplicand is a truncated lowdigits window |
| `ConstPowMod` | `const_pow_mod` | a constant-base power modulo an odd modulus |

`parse_variable_arith` gains five branches, appended **after** every existing branch so
none can shadow an existing form. Selection remains a whole-statement shape match,
never a task id or routine name.

- `DivExact`: `lowdigits (` **and** ` DIV val `, and not `2 EXP (val`.
- `MulAddConst`: `lowdigits (` **and** ` * ` **and** ` + val `.
- `AMontLowdigits`: `(mod ` (lowercase) **and** `inverse_mod ` **and** `lowdigits `.
- `ConstPowMod`: `ODD n` **and** ` MOD n` **and** not `== inverse_mod`, and the exponent of
  `2 EXP (<factor> * val <ident>)` has a numeric factor other than 64. The `Modifier`
  branch (exponent `64 * val`) is still tried first, and the `factor != 64` guard makes
  `ConstPowMod` disjoint even if the order changed.
- `DivRemConst`: `C_RETURN s = word(` **and** ` MOD ` **and** a bare constant divisor
  ` DIV <digits>` (not ` DIV val`) **and** not `DIV 2 EXP`.

New helpers: `pow_exponent_factor` (numeric factor of a `2 EXP (<factor> * val …)`
subterm) and `const_divisor` (first ` DIV <digits>`). Both are additive.

`last_val_destination` returns `(z, k)` for all five (verified by the unit tests), and
`parse_short_spec` needs no special exit handling because every statement names a numeric
`pc + 0x…` exit. For an unregistered `VarArith` form the existing wildcard arm prints
`ROUTE_REASON reason=variable-arith form=<token> …` and returns the
`REFUSED at close: … no structural close is registered … - needs …` message.

## 3. Tests

Added the `sealed_spec_shape_tests` module (six tests) embedding the five literal sealed
queries; each asserts the parsed `VarArith` form and `result="z"`, `count="k"`:

- `sealed_divmod10_classifies_as_divrem_const`
- `sealed_muladd10_classifies_as_muladd_const`
- `sealed_cdiv_exact_classifies_as_div_exact`
- `sealed_amontredc_classifies_as_amont_lowdigits`
- `sealed_montifier_classifies_as_const_pow_mod`
- `modifier_shape_still_classifies_as_modifier` (regression: the existing `Modifier`
  shape still parses as `Modifier`)

Verbatim from `cargo test --offline`:

```
test tools::emit::sealed_spec_shape_tests::modifier_shape_still_classifies_as_modifier ... ok
test tools::emit::sealed_spec_shape_tests::sealed_divmod10_classifies_as_divrem_const ... ok
test tools::emit::sealed_spec_shape_tests::sealed_amontredc_classifies_as_amont_lowdigits ... ok
test tools::emit::sealed_spec_shape_tests::sealed_cdiv_exact_classifies_as_div_exact ... ok
test tools::emit::sealed_spec_shape_tests::sealed_muladd10_classifies_as_muladd_const ... ok
test tools::emit::sealed_spec_shape_tests::sealed_montifier_classifies_as_const_pow_mod ... ok
```

`tools/check_claims.sh src/tools/emit.rs 63` → `check_claims: OK src/tools/emit.rs: cited 63, actual 63`
(this is the file-level `#[test]` count; the six above are the new ones).

## 4. Object-driven probe — before and after

Memory before the runs: `free -g` reported `available 75` GiB.

Command template (objects and ops from `research/sealed/targets.json`):

```
target/debug/emit --object <o> \
  --query research/sealed/queries/<task>.txt \
  --theorem <THEOREM> --op <op> --mode answer --out /tmp/<x>.tactic
```

| target | before (HEAD `737d6f9`) | after |
|---|---|---|
| `arm.bignum_amontredc` | rc=1, `unrecognised postcondition equality shape` | rc=1, `amont_lowdigits` named refusal |
| `arm.bignum_cdiv_exact` | rc=1, `unrecognised postcondition equality shape` | rc=1, `div_exact` named refusal |
| `arm.bignum_divmod10` | rc=1, `unrecognised postcondition equality shape` | rc=1, `divrem_const` named refusal |
| `arm.bignum_muladd10` | rc=1, `unrecognised postcondition equality shape` | rc=1, `muladd_const` named refusal |
| `arm.bignum_montifier` | rc=1, `unrecognised postcondition equality shape` | rc=1, `const_pow_mod` named refusal |

The before line was re-confirmed directly for `divmod10` at HEAD (calling the pre-change
`target/debug/emit`); the task ledger records the same line for the other four. In every
after run the exit is rc=1, **no output file is written**, and the last stderr line is the
named refusal — never `unrecognised postcondition equality shape`.

### After, verbatim

`arm.bignum_amontredc` (rc=1, `/tmp/p_amd.tactic` not created):

```
ROUTE_REASON reason=variable-arith form=amont_lowdigits phases=5 direction=up counter=X7 head=0x80 test=0x100 ret=0x130
ROUTE_REASON reason=principal-loop principal=3 head=0x80 tail=0x104 test=0x100 counter=X7 direction=up carry=X14:adc(["X14"]) nested=[3:X10:umulh]
ROUTE_REASON reason=phase-detail idx=0 head=0x48 tail=0x58 test=0x54 counter=X7 dir=up loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x64 tail=0x70 test=0x6c counter=X7 dir=up loads=0 base=None
ROUTE_REASON reason=phase-detail idx=2 head=0xa4 tail=0xd0 test=0xd0 counter=X8 dir=up loads=2 base=None
ROUTE_REASON reason=phase-detail idx=3 head=0x80 tail=0x104 test=0x100 counter=X7 dir=up loads=3 base=None
ROUTE_REASON reason=phase-detail idx=4 head=0x110 tail=0x12c test=0x12c counter=X8 dir=up loads=2 base=None
ROUTE_REASON reason=multitail-exits form=amont_lowdigits stated=0x130 decoded=0x130
REFUSED at close: "BIGNUM_AMONTREDC_CORRECT" parses as variable-length amont_lowdigits (phases=5 direction=up counter=X7 head=0x80 test=0x100 ret=0x130); no structural close is registered [exit0@0x130 phase=4 source_loads=2 pad=false] - needs a Montgomery-reduction congruence whose multiplicand is a truncated lowdigits window
```

`arm.bignum_cdiv_exact` (rc=1, `/tmp/p_cdiv.tactic` not created):

```
ROUTE_REASON reason=variable-arith form=div_exact phases=1 direction=up counter=X6 head=0x68 test=0xb0 ret=0xb8
ROUTE_REASON reason=principal-loop principal=0 head=0x68 tail=0xb4 test=0xb0 counter=X6 direction=up carry=X8:cset(["X9", "X8"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x68 tail=0xb4 test=0xb0 counter=X6 dir=up loads=1 base=None
ROUTE_REASON reason=multitail-exits form=div_exact stated=0xb8 decoded=0xb8
REFUSED at close: "BIGNUM_CDIV_EXACT_CORRECT" parses as variable-length div_exact (phases=1 direction=up counter=X6 head=0x68 test=0xb0 ret=0xb8); no structural close is registered [exit0@0xb8 phase=0 source_loads=1 pad=false] - needs long division of a k-limb value by a variable divisor, truncated to low digits
```

`arm.bignum_divmod10` (rc=1, `/tmp/p_div10.tactic` not created):

```
ROUTE_REASON reason=variable-arith form=divrem_const phases=1 direction=down counter=X0 head=0x14 test=0x40 ret=0x48
ROUTE_REASON reason=principal-loop principal=0 head=0x14 tail=0x40 test=0x40 counter=X0 direction=down carry=X4:ubfx(["X4"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x14 tail=0x40 test=0x40 counter=X0 dir=down loads=1 base=None
ROUTE_REASON reason=multitail-exits form=divrem_const stated=0x48 decoded=0x48
REFUSED at close: "BIGNUM_DIVMOD10_CORRECT" parses as variable-length divrem_const (phases=1 direction=down counter=X0 head=0x14 test=0x40 ret=0x48); no structural close is registered [exit0@0x48 phase=0 source_loads=1 pad=false] - needs long division of a k-limb value by a small constant with a remainder word return
```

`arm.bignum_muladd10` (rc=1, `/tmp/p_mul10.tactic` not created):

```
ROUTE_REASON reason=variable-arith form=muladd_const phases=1 direction=up counter=X3 head=0x8 test=0x30 ret=0x3c
ROUTE_REASON reason=principal-loop principal=0 head=0x8 tail=0x34 test=0x30 counter=X3 direction=up carry=X2:adc(["X2"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x8 tail=0x34 test=0x30 counter=X3 dir=up loads=1 base=None
ROUTE_REASON reason=multitail-exits form=muladd_const stated=0x3c decoded=0x3c
REFUSED at close: "BIGNUM_MULADD10_CORRECT" parses as variable-length muladd_const (phases=1 direction=up counter=X3 head=0x8 test=0x30 ret=0x3c); no structural close is registered [exit0@0x3c phase=0 source_loads=1 pad=false] - needs a per-limb multiply-by-small-constant plus addend with a high-digits carry return
```

`arm.bignum_montifier` (rc=1, `/tmp/p_mont.tactic` not created; phase-detail lines
elided only in this receipt excerpt — full run prints 20, all with `form=const_pow_mod`):

```
ROUTE_REASON reason=variable-arith form=const_pow_mod phases=20 direction=down counter=X4 head=0x1f0 test=0x25c ret=0x3c8
ROUTE_REASON reason=principal-loop principal=13 head=0x1f0 tail=0x25c test=0x25c counter=X4 direction=down carry=X6:adcs(["X6"]) nested=[2:X7:ldr;13:X10:adcs;13:-;17:X9:umulh]
ROUTE_REASON reason=multitail-exits form=const_pow_mod stated=0x3c8 decoded=0x3c8
REFUSED at close: "BIGNUM_MONTIFIER_CORRECT" parses as variable-length const_pow_mod (phases=20 direction=down counter=X4 head=0x1f0 test=0x25c ret=0x3c8); no structural close is registered [exit0@0x3c8 phase=19 source_loads=2 pad=false] - needs a constant-base power modulo an odd modulus
```

Each run contains `ROUTE_REASON reason=variable-arith form=<token>` with the token named in
the table above.

## 5. Byte-identity anchors

Verbatim (`TEKMERION_STRICT_ZT=1` for `madd`):

```
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/g_madd.tactic
rc=0
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/g_madd.tactic
470313 /tmp/g_madd.tactic

$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/g_add.tactic
rc=0
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/g_add.tactic
376129 /tmp/g_add.tactic
```

Required ARM `madd` `9b72b5a0…` (470313 B) and ARM `add` `fec6d538…` (376129 B):
**both match.**

## 6. Build, tests, clippy, diff

```
$ tools/cap.sh 12G -- cargo build --offline
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.17s
cap.sh: group=2530878 rc=0 sampled_group_peak_rss_kb=5137820 max_process_vmhwm_kb=1580616

$ tools/cap.sh 12G -- cargo test --offline
cap.sh rc=0; 181 "test result: ok" blocks; 0 "FAILED"; 0 non-ok result lines

$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
cap.sh: group=2574646 rc=0

$ git --no-pager diff --stat
 src/tools/emit.rs | 239 ++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 239 insertions(+)
```

The first `edit_file` write reformatted the whole file (the known pitfall:
`git diff --stat` showed 1853 changed lines). The file was restored with
`git checkout -- src/tools/emit.rs` and every intended block was spliced in as bytes. The
final diff is purely additive (239 insertions, 0 deletions) and changes no existing line.

## 7. Scope

- This only **classifies** the five shapes and names the missing mathematics. It does not
  register a structural close for any of them, and no target was run through HOL.
- No coverage, kernel, benchmark, or sealed artefact was modified. `research/axis-a/` is
  untouched; `research/axis-a/coverage-summary.json` still records `official_accepted`
  254 of `total` 898 (arm 120, x86 134), so **coverage is unchanged at 254/898** and no
  accepted answer changed.
- `/tmp/g_madd.tactic` and `/tmp/g_add.tactic` are byte-identical to the required anchors.
- The trusted base changed (`src/tools/emit.rs`), so a re-freeze is still required before
  any pilot run.
