# XCII.279 — parse the x86 sealed postcondition shapes as named route gaps

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `0c1c6b3`, `XCII.278b`). Change staged, then committed as
  XCII.279 (the receipt is part of that commit).
- **Working tree:** `src/tools/emit.rs` modified (191 insertions, 2 deletions) and this
  receipt added. The 2 deletions are the two replaced lines named in §2.3; every other
  change is additive.
- **Deliverable (T11.50.1.6, part B):** continue XCII.278 for the four x86 sealed targets
  so each object-driven probe classifies its postcondition and refuses with a **named
  mathematical route gap** instead of `unrecognised postcondition equality shape` or
  `cannot find nonoverlapping shape in query`.
- **Result in one line:** `cmnegadd`, `cmod` and `modexp` now parse into new `VarArith`
  forms (`linear_minus`, `word_mod`, `pow_mod`) and refuse with the wildcard
  `REFUSED at close: … parses as variable-length <token> … no structural close is
  registered … - needs …`; `cdiv` already classified as `div_exact` at the base commit
  (XCII.278 added that branch) and needed no change. **No target is proved**; coverage is
  unchanged at **254/898**; the three byte-identity anchors are unchanged.

## 1. The four actual postcondition shapes

From `research/sealed/queries/<task>.txt` (whitespace collapsed by the parser):

1. `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT`
   `bignum_from_memory (z,val k) s = lowdigits (a DIV val m) (val k)` **and**
   `C_RETURN s = word(a MOD val m)` (both under `~(val m = 0)`).
2. `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT`
   `&(bignum_from_memory (z,val p) s) = (&d - &(val c) * &a) rem (&2 pow (64 * val p))`
   **and** `(val n <= val p ==> &(bignum_from_memory (z,val p) s) - &2 pow (64 * val p) *
   &(val(C_RETURN s)):int = &d - &(val c) * &a)`.
3. `x86.bignum_cmod.BIGNUM_CMOD_CORRECT`
   no memory write; postcondition is only
   `(~(val m = 0) ==> C_RETURN s = word(a MOD val m))`; the dividend `a` is read from
   `bignum_from_memory (x,val k)` in the precondition, and there is no `nonoverlapping`
   premise.
4. `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT`
   `(ODD n ==> bignum_from_memory(z,val k) s = (x EXP y) MOD n)` with
   `bignum_from_memory(a,val k) s = x`, `bignum_from_memory(p,val k) s = y`,
   `bignum_from_memory(m,val k) s = n`.

## 2. Parser rule (`src/tools/emit.rs`)

### 2.1 New `VarArith` variants

Three new variants were added **after** `ConstPowMod`; existing variants are untouched.
Each has a `token()` and a `needs()`:

| variant | `token()` | `needs()` |
|---|---|---|
| `LinearMinus` | `linear_minus` | a signed linear residual `d - c*a` reduced mod 2^(64p) with a high-word carry return |
| `WordMod` | `word_mod` | a single-word modular remainder return from a k-limb dividend |
| `PowMod` | `pow_mod` | a variable-base, variable-exponent power modulo an odd modulus |

### 2.2 Branches appended to `parse_variable_arith`

Appended **after** every existing branch (so none shadows an existing form); selection is
still a whole-statement shape match, never a task id or routine name:

- `LinearMinus`: ` rem (&2 pow` **and** `&(val ` **and** ` * &`, and not `int_sgn`.
  (Disjoint from `Sub`, whose branch matches the parenless ` rem &2 pow`, and from
  `OptSubAdd`, which requires `int_sgn(ival`.)
- `PowMod`: `ODD ` **and** `(x EXP ` **and** ` MOD `, and not `== inverse_mod`.
  `ConstPowMod` is tried first and still owns the numeric-base `2 EXP (…) MOD n` shape;
  the `(x EXP ` guard makes the two disjoint even if the order changed.
- `WordMod`: `C_RETURN s = word(` **and** ` MOD val ` and **no** `bignum_from_memory` in
  the postcondition half. The helper `postcondition_part` takes the slice from the second
  `(\s.` onward, so the dividend read in the *precondition* does not disqualify `cmod`,
  while `cdiv`'s memory-writing postcondition would (it is `DivExact` first anyway).

### 2.3 `WordMod` has no memory destination

`parse_variable_arith` previously required `last_val_destination(&flat)?`. It now branches
only for `WordMod`:

```rust
let (result, count) = if form == VarArith::WordMod {
    (String::new(), String::new())
} else {
    last_val_destination(&flat)?
};
```

An empty `result` is harmless in `parse_short_spec` (it inserts `""` into the pointer set,
but no variable is named `""`, so no `var_types` entry is misclassified) and `Spec.result`
is already empty for the word-return families. No other form loses its destination.

### 2.4 Exit-congruence gate

The generic `resolve_x86_exit` check validates where a *registered* close's simulation
stops. `modexp`'s statement observes RIP at the shared end label, which the raw object
places four bytes after the trimmed constant (an `endbr64` the `_tmc` omits), so the raw
offsets do not reconcile and the check refused before the wildcard arm. The new forms reach
the wildcard refusal regardless of exit, so the check is skipped for them (as `CopyRow`
already is). `DivExact` and every pre-existing form keep the check unchanged.

## 3. Tests

Five tests were added to `sealed_spec_shape_tests`, embedding the literal sealed queries:

- `sealed_x86_cdiv_classifies_as_div_exact` (regression; `result="z"`, `count="k"`)
- `sealed_x86_cmnegadd_classifies_as_linear_minus` (`z`, `p`)
- `sealed_x86_cmod_classifies_as_word_mod_without_destination` (`result=""`, `count=""`)
- `sealed_x86_modexp_classifies_as_pow_mod` (`z`, `k`)
- `sealed_montifier_stays_const_pow_mod_not_pow_mod` (regression: the numeric-base
  `2 EXP (128 * val k) MOD n` shape stays `ConstPowMod` and is **not** `PowMod`)

Verbatim from `cargo test --offline --lib sealed_`:

```
test tools::emit::sealed_spec_shape_tests::sealed_x86_cmnegadd_classifies_as_linear_minus ... ok
test tools::emit::sealed_spec_shape_tests::sealed_x86_cmod_classifies_as_word_mod_without_destination ... ok
test tools::emit::sealed_spec_shape_tests::sealed_montifier_stays_const_pow_mod_not_pow_mod ... ok
test tools::emit::sealed_spec_shape_tests::sealed_x86_cdiv_classifies_as_div_exact ... ok
test tools::emit::sealed_spec_shape_tests::sealed_x86_modexp_classifies_as_pow_mod ... ok
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 460 filtered out; finished in 0.00s
```

`tools/check_claims.sh src/tools/emit.rs 68` →
`check_claims: OK src/tools/emit.rs: cited 68, actual 68`
(file-level `#[test]` count; the base had 63, so the five above are the new ones).

## 4. Object-driven probe — before and after

Memory before the runs: `free -g` reported `available 76` GiB; every command ran under
`tools/cap.sh 12G`, one at a time. Commands use the objects/ops from
`research/sealed/targets.json`:

```
target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_<op>.o \
  --query research/sealed/queries/<task>.txt \
  --theorem <THEOREM> --op <op> --mode answer --out /tmp/xcii279/<op>.tactic
```

| target | before (base `0c1c6b3`) | after |
|---|---|---|
| `x86.bignum_cdiv` | rc=1, already `div_exact` named refusal | rc=1, `div_exact` named refusal (unchanged) |
| `x86.bignum_cmnegadd` | rc=1, `unrecognised postcondition equality shape` | rc=1, `linear_minus` named refusal |
| `x86.bignum_cmod` | rc=1, `cannot find nonoverlapping shape in query` | rc=1, `word_mod` named refusal |
| `x86.bignum_modexp` | rc=1, `cannot find nonoverlapping shape in query` | rc=1, `pow_mod` named refusal |

`cdiv` is listed as unchanged because XCII.278 had already added the `DivExact` branch that
this shape shares (the x86 postcondition is the ARM `cdiv_exact` shape plus the
`C_RETURN s = word(a MOD val m)` clause). The before line was re-confirmed directly at the
base commit: `ROUTE_REASON reason=variable-arith form=div_exact …` followed by the named
refusal. No new variant was created for it.

In every after run the exit is rc=1, **no output file is written**, the run contains
`ROUTE_REASON reason=variable-arith form=<token>`, and the last line is the named refusal —
never `unrecognised postcondition equality shape` or `cannot find nonoverlapping shape in
query`.

### After, verbatim

`x86.bignum_cdiv` (rc=1, `/tmp/xcii279/cdiv.tactic` not created):

```
ROUTE_REASON reason=variable-arith form=div_exact phases=2 direction=up counter=RBX head=0x204 test=0x23d ret=0x24e
ROUTE_REASON reason=principal-loop principal=1 head=0x204 tail=0x240 test=0x23d counter=RBX direction=up carry=R13:sbb(["R14", "R13"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0xfb tail=0x11c test=0x11c counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x204 tail=0x240 test=0x23d counter=RBX dir=up loads=1 base=None
ROUTE_REASON reason=multitail-exits form=div_exact stated=0x245 decoded=0x24e
ROUTE_REASON reason=x86-exit-epilogue exit=0x245 ret=0x24e len=0x9 steps=6
REFUSED at close: "BIGNUM_CDIV_CORRECT" parses as variable-length div_exact (phases=2 direction=up counter=RBX head=0x204 test=0x23d ret=0x24e); no structural close is registered [exit0@0x24e phase=1 source_loads=1 pad=false] - needs long division of a k-limb value by a variable divisor, truncated to low digits
```

`x86.bignum_cmnegadd` (rc=1, `/tmp/xcii279/cmnegadd.tactic` not created):

```
ROUTE_REASON reason=variable-arith form=linear_minus phases=2 direction=down counter=RCX head=0x37 test=0x5b ret=0x8e
ROUTE_REASON reason=principal-loop principal=0 head=0x37 tail=0x5b test=0x5b counter=RCX direction=down carry=RDX:sub(["R11", "RBX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x37 tail=0x5b test=0x5b counter=RCX dir=down loads=2 base=Some(1)
ROUTE_REASON reason=phase-detail idx=1 head=0x7a tail=0x84 test=0x84 counter=RDI dir=down loads=0 base=Some(1)
ROUTE_REASON reason=multitail-exits form=linear_minus stated=0x8d decoded=0x8e
REFUSED at close: "BIGNUM_CMNEGADD_CORRECT" parses as variable-length linear_minus (phases=2 direction=down counter=RCX head=0x37 test=0x5b ret=0x8e); no structural close is registered [exit0@0x8e phase=1 source_loads=0 pad=false] - needs a signed linear residual `d - c*a` reduced mod 2^(64p) with a high-word carry return
```

`x86.bignum_cmod` (rc=1, `/tmp/xcii279/cmod.tactic` not created):

```
ROUTE_REASON reason=variable-arith form=word_mod phases=1 direction=down counter=RDI head=0xec test=0x10d ret=0x16d
ROUTE_REASON reason=principal-loop principal=0 head=0xec tail=0x10d test=0x10d counter=RDI direction=down carry=RDX:adc(["RDX", "R11"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0xec tail=0x10d test=0x10d counter=RDI dir=down loads=1 base=None
ROUTE_REASON reason=multitail-exits form=word_mod stated=0x16d decoded=0x16d
REFUSED at close: "BIGNUM_CMOD_CORRECT" parses as variable-length word_mod (phases=1 direction=down counter=RDI head=0xec test=0x10d ret=0x16d); no structural close is registered [exit0@0x16d phase=0 source_loads=1 pad=false] - needs a single-word modular remainder return from a k-limb dividend
```

`x86.bignum_modexp` (rc=1, `/tmp/xcii279/modexp.tactic` not created; 27 `phase-detail`
lines elided here — the run prints all 27, each `form=pow_mod`):

```
ROUTE_REASON reason=variable-arith form=pow_mod phases=27 direction=up counter=R13 head=0x507 test=0x59a ret=0x710
...
ROUTE_REASON reason=multitail-exits form=pow_mod stated=0x14d decoded=0x151,0x478,0x5d6,0x6ec,0x710
REFUSED at close: "BIGNUM_MODEXP_CORRECT" parses as variable-length pow_mod (phases=27 direction=up counter=R13 head=0x507 test=0x59a ret=0x710); no structural close is registered [exit0@0x151 phase=- source_loads=0 pad=false; exit1@0x478 phase=15 source_loads=2 pad=false; exit2@0x5d6 phase=20 source_loads=1 pad=false; exit3@0x6ec phase=25 source_loads=1 pad=false; exit4@0x710 phase=26 source_loads=2 pad=false] - needs a variable-base, variable-exponent power modulo an odd modulus
```

## 5. Byte-identity anchors

Verbatim (`TEKMERION_STRICT_ZT=1` for `madd`):

```
$ TEKMERION_STRICT_ZT=1 target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/g_madd.tactic
rc=0
9b72b5a0d89dcb6ae3fdaf7f3811eaa166ff7da48d6a63a915600c4d56c5f2d0  /tmp/g_madd.tactic
470313

$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/g_add.tactic
rc=0
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  /tmp/g_add.tactic
376129

$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/g_xadd.tactic
rc=0
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  /tmp/g_xadd.tactic
372319
```

The x86 add probe used `--task` because `research/sealed/queries/x86.bignum_add.…` does
not exist (the sealed query set carries only the four targets above plus `kmul_16_32` and
`montredc`). All three required anchors — ARM `madd` `9b72b5a0…` (470313 B), ARM `add`
`fec6d538…` (376129 B), x86 `add` `04a6a56e…` (372319 B) — **match**.

## 6. Build, tests, clippy, diff

```
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.23s
cap.sh: group=2581587 rc=0 sampled_group_peak_rss_kb=5091276 max_process_vmhwm_kb=1547024

$ tools/cap.sh 12G -- cargo test --offline
cap.sh rc=0; 181 "test result: ok" blocks; 0 "FAILED"; passed=1682 failed=0

$ tools/cap.sh 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
cap.sh: group=2639000 rc=0

$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.96s
cap.sh: group=2637695 rc=0

$ git --no-pager diff --stat
 src/tools/emit.rs | 193 +++++++++++++++++++++++++++++++++++++++++++++++++++++-
 1 file changed, 191 insertions(+), 2 deletions(-)
```

The block count is unchanged at 181 because the five new tests live in the existing lib
test binary; the total passed count rose from 1677 to 1682.

The first `edit_file` write reformatted the whole file (the known pitfall: `git diff
--stat` showed 1864 changed lines). The file was restored with `git checkout --
src/tools/emit.rs` and every intended block was spliced in as bytes. The final diff is 191
insertions and 2 deletions; the 2 deletions are exactly the two lines replaced in §2.3 and
§2.4 — no other existing line changed.

## 7. Scope

- This only **classifies** the shapes and names the missing mathematics. It registers no
  structural close, proves no target, and runs nothing through HOL (Rust-only).
- No coverage, kernel, benchmark, or sealed artefact was modified. `research/axis-a/`,
  `tools/bridge.ml` and the sealed manifest are untouched;
  `research/axis-a/coverage-summary.json` still records `official_accepted` 254 of
  `total` 898 (arm 120, x86 134), so **coverage is unchanged at 254/898** and no accepted
  answer changed.
- `/tmp/g_madd.tactic`, `/tmp/g_add.tactic` and `/tmp/g_xadd.tactic` are byte-identical to
  the required anchors.
- The trusted base changed (`src/tools/emit.rs`), so a re-freeze is still required before
  any pilot run.
