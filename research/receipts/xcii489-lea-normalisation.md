# XCII.489 — x86 `lea` normalised as a flag-preserving addition (T11.89.3)

Date: 2026-12-11. Branch: `staging` (HEAD `c13aa71`, `T11.89.14: record the
XCII.482 allowlist exception`). Scope: **semantic lowering + emission-level
sweep**. No HOL process was run (no newly emitted variant exists to check, §7).
`pass_close.rs` is unchanged. No commit and no push were made.

## Environment

```
               total        used        free      shared  buff/cache   available
Mem:             125          41          74           0          11          84
Swap:            125          58          66
```

```
/dev/nvme1n1p1  1.3T  1.2T   81G  94% /mnt/1tb_kingston
```

`emit_x86` binary digest (the build the sweep below ran):

```
ab6556c3c0aea6c5c4f8cb9712eb8ca054d60321030e8eaa0c1ecc3419c3da6f  target/debug/emit_x86
```

## Files changed (allowed set only)

```
 src/tools/arith_derive/eliminate.rs  |   4 +-
 src/tools/arith_derive/lift.rs       | 148 ++++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/arith_derive/sequential.rs |   3 ++
 tests/tools_arith_derive.rs          | 108 ++++++++++++++++++++++++++++++++++++
 4 files changed, 261 insertions(+), 2 deletions(-)
```

- `lift.rs`: the new `AddressAdd` typed value definition, the lea address parser,
  and the lea branch in `lift_body_events`.
- `sequential.rs`: one match arm so the lea destination joins the phase boundary.
- `eliminate.rs`: `split_x86_terms` and `x86_immediate` raised to `pub(crate)`
  so the lifter reuses the existing decoders. No other change.
- `tests/tools_arith_derive.rs`: three focused tests.

`shape.rs` and `sum.rs` `preserves_flags` already list `lea` (requirement 4 was
already satisfied), so neither was touched.

Source digests:

```
a18abd20421d32e65e1d1a1fdcbcfd298f531c13b9833f1f36d952bb5b10c9d0  src/tools/arith_derive/lift.rs
165dbf712b19aba75f9636b9e608bdfc04524c56c4093d69eb74cf0ba1e425f8  src/tools/arith_derive/sequential.rs
39d0cb52543cf1f6fd2e06a660977ca4b0b1f5388fdb8fff2384833868c7b93c  src/tools/arith_derive/eliminate.rs
486a0ca02d45bab5f2db5ca48fd9b5a7a76c90e98e55e91117aaa3510fe473f3  tests/tools_arith_derive.rs
```

## The mandated grep

```
$ grep -n "lea" src/tools/arith_derive/lift.rs
151:    /// The pre-loop preamble entry, where the carry register is cleared.
228:/// The distinction is structural, not a boolean: a witness either names an
473:/// [`ZeroCarryWitness`] ([`InitialCarry::Established`]) or leave the boundary
566:    /// The carry leaving the digit sum, when the step writes one.
651:    /// invariants, whose carry is a ghost boolean) and an explicit statement
910:    // `Arithmetic { equation: None }`), and leaves product-consuming adds to the
942:/// A typed x86 `lea` address computation, normalised to a 64-bit modular
946:/// `lea` reads its address registers and writes the destination register; it
965:    /// An x86 `lea` address addition.  A typed value definition, not a load: it
1196:        super::eliminate::parse_x86_lea_full(&text)
1229:/// A decoded x86 `lea` address expression, normalised to a 64-bit modular
1238:/// Parse a `lea` address operand into `base + index*scale + displacement`
1242:/// numeric displacement — are exactly what [`super::eliminate::parse_x86_lea_full`]
1249:fn lea_address_operand(operand: &str) -> Option<LeaAddress> {
1251:    if let Some((base, index, displacement)) = super::eliminate::parse_x86_lea_full(&lower) {
1363:            token.clear();
1609:            if matches!(mnemonic, "movzx" | "movsx" | "movsxd" | "lea") {
2095:        // T11.89.3: an x86 `lea` is a 64-bit modular addition of its address
2100:        if arch == Arch::X86 && step.mnemonic == "lea" {
2101:            if let Some(address) = step.operands.get(1).and_then(|op| lea_address_operand(op)) {
2305:        // consuming equation instead of leaving the mask word free: `d - (-c)`
2739:                    "mov" | "movz" | "movn" | "movk" | "movq" | "movl" | "lea" | "adr" | "adrp"
```

(Line 1609 is the old `movzx|movsx|movsxd|lea` load classification. The new lea
branch is taken before it; the old arm is left in place as the conservative
fallback for an unsupported address shape.)

## The new lowering

`lea dest, [base + index*scale + disp]` is now a typed value definition
`StateEffectKind::AddressAdd(AddressAdd)`:

```rust
pub struct AddressAdd {
    pub destination: String,            // SSA version of the written register
    pub base: String,                   // SSA version of the base read
    pub index: Option<(String, usize)>, // SSA version + scale in {1,2,4,8}
    pub displacement: i64,              // signed, as the decoder provides it
}
```

The obligations the lowering establishes, and the tests that pin them:

| obligation | how it is met |
|---|---|
| `dest = base + index*scale + disp (mod 2^64)` | the typed `AddressAdd` carries exactly those fields |
| no carry in/out | the effect is not a `StepEquation`; nothing enters `carry_writes` |
| no flag read/write | the lea branch never sets `flags_mentioned`; `preserves_flags` already lists `lea` |
| no memory read/write | the effect has no memory field; `Invalidation` is `None` |
| destination versioned as a normal write | `versioned_write(&mut register_version, dest)`; `base`/`index` are `versioned_read` |
| unsupported shapes not guessed | parser returns `None`; the step falls through to the existing conservative `Load` typing |

The address parser (`lea_address_operand`) reuses
`eliminate::parse_x86_lea_full` for `[reg]`, `[reg + reg*scale]`,
`[reg + disp]` and `[reg + reg*scale + disp]`. That decoder requires the index
to be written `register*scale`, so the one remaining form `[reg + reg]`
(two bare registers) is recovered from the same additive term grammar
(`split_x86_terms` + `x86_immediate`). RIP-relative and segment-qualified
operands are refused because `rip` is not a general register; a third register,
a comma, or an ARM `lsl` is also refused.

## Emission: instruction-substitution operator, generated-query arm

Baseline (recorded in `research/experiments/xcii464/receipts`/manifest, and
reproduced on the unmodified tree): **12 / 50 emitted**, 38 / 50
`outer-composition-refused`, 7 distinct answers. The baseline answers on disk
(`.bench/xcii464/answer/instruction_substitution_NNN.generated.answer`) are the
"before".

After the change: **12 / 50 emitted**, 38 / 50 `outer-composition-refused`.
No variant changed class. The 12 emitted answers are **byte-identical** to the
before (all 12 verified by `sha256sum` against the on-disk baseline):

```
variant 006  d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a
variant 007  5a89e25575e8ce3302c6565fe8d1f0284bdedb734e7a8d485ed151b9c4f9976b
variant 008  d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a
variant 013  f6bf4331d78caf89c63a21915c50d80fba21ae5cfb78fd42d54d347728fbe0c9
variant 015  d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a
variant 021  a3ce9cdebb120d1402c408eddf67a838bacc09aec1c463de8667ed594787a0cf
variant 029  d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a
variant 030  4d4f39df332a7bddab40cd82827078ac02a95972e15e8c0914444ce7eedbcd6e
variant 031  d00e6156cac658af929c044e6695aa6857e2efcd78a39f2904af1213ba4b5f5a
variant 034  6c96d0916664216b66b57232a846d78d595ca959c538b293a83f0c7a90037508
variant 036  f0d3797054e9303f4c14e21df2cf409b16011bc169988319686437b08b786c91
variant 043  4d4f39df332a7bddab40cd82827078ac02a95972e15e8c0914444ce7eedbcd6e
```

Duplicate groups: `d00e6156…` (5: 6,8,15,29,31), `4d4f39df…` (2: 30,43), and
five singletons — exactly the groups recorded in
`research/receipts/xcii464-register-mutations.md`.

Reproduction:

```
tools/cap.sh 8G -- cargo build --offline --bin emit_x86
# per variant 000..049:
target/debug/emit_x86 \
  --object .bench/s2n-bignum/x86/generic/bignum_madd_xcii464_instruction_substitution_NNN.o \
  --query  .bench/xcii464/query/instruction_substitution_NNN.query \
  --theorem BIGNUM_MADD_CORRECT --op madd --mode answer \
  --out .bench/t1189/final/is_NNN.answer
```

Driver: `.bench/t1189/run_subst.sh final` (git-ignored). Verbatim tail:

```
variant 047: rc=1 refused | the outer contract refuses: the two inner operand indices do not have a constant sum: expected two inner operand loads, decoded 1
variant 048: rc=1 refused | the outer contract refuses: the two inner operand indices do not have a constant sum: expected two inner operand loads, decoded 1
variant 049: rc=1 refused | the outer contract refuses: the two inner operand indices do not have a constant sum: expected two inner operand loads, decoded 0
TOTAL emitted=12 refused=38 out=/mnt/1tb_kingston/Tekmerion/.bench/t1189/final
```

## Why the lea lowering does not move these 38 (precise remaining refusal)

The 38 are *not* blocked by the lifter's view of `lea`. They are blocked because
the substitution **removes** the lea: `asm_mutations.py` rewrites
`lea dst,[base+index*scale+disp]` to

```
mov dst, index
add dst, dst     # × (log2(scale) - 1) times, i.e. ×3 for scale 8
add dst, base
add dst, disp
```

So 38 variants contain at least one such `mov`/`add` address sequence instead of
a lea. The outer index relation is derived from the **raw decoded steps** by
`OuterIndexRelation::derive` (`src/tools/arith_derive/eliminate.rs`), whose
`IndexTracker::apply_setup` handles the decoded lea directly (line 3678) but
accepts an `add` only in the three-operand ARM form:

```
src/tools/arith_derive/eliminate.rs:3708
            "add" | "adds" => {
                if operands.len() != 3 {
                    self.clobber(operands.first());
                    return;
                }
```

An Intel two-operand `add r12, r12` / `add r12, rcx` therefore reaches
`clobber`, the destination is no longer a tracked pointer, and the inner load
based on it is not counted. `derive` then refuses at line 3559:

```
src/tools/arith_derive/eliminate.rs:3559
        if loads.len() != 2 {
            return Err(OuterCompositionRefusal::IndexSumNotConstant {
                detail: format!("expected two inner operand loads, decoded {}", loads.len()),
            });
        }
```

The decoded count equals the number of *lea* instructions still present in the
setup slice, which is why:

- **11 variants** have both leas substituted → `decoded 0`.
- **27 variants** have one lea substituted and the other retained → `decoded 1`.
- the **12 emitted** variants are xor-only substitutions (no lea substituted;
  both original leas retained) → `decoded 2`, and they compose exactly as before.

The positional pointer derivation (`positional::derive_pointer_components_x86`)
also has no two-operand `add` arm (its `_` arm removes the register), so its
non-fatal `ROUTE_REASON reason=pointer-derivation-refused` agrees; but the fatal
refusal is the `OuterIndexRelation` one above.

**Exact missing piece** (not implemented here — it is a change to the shared
outer-index/carry derivation used by the sealed `madd` rows, outside the lea
lowering, and would need its own regression sweep): teach
`IndexTracker::apply_setup` (and, for consistency, `derive_pointer_components_x86`)
to recognise the in-place Intel sequence

```
mov d, r;  add d, d (×k);  add d, base;  add d, disp
```

as `pointer[d] = (base, index(r)·2^k / 8 limbs + disp/8 limbs)` when the byte
scale `2^k` is a whole limb (`k = 3`, i.e. scale 8) — the two-operand `add`
counterpart of the existing `lea` branch. Only then do the substituted address
sequences reconstruct the same base/index/offset as the original lea.

## Kernel verdicts

None required and none run. No variant was newly emitted, so the §7 condition
("if newly emitted variants exist, kernel-check up to three") is not triggered.
The 12 emitted answers are byte-identical candidates, still unchecked as before
(emission is not checking; T11.89.5 remains the checking item).

## Tests and static checks (all on the final tree)

```
tools/cap.sh --timeout 2400 8G -- cargo test --offline --lib
    test result: ok. 873 passed; 0 failed; 0 ignored

tools/cap.sh --timeout 2400 8G -- cargo test --offline --test tools_arith_derive
    test result: ok. 170 passed; 0 failed; 0 ignored
    (167 previous + x86_lea_lowers_to_a_typed_address_add_for_every_decoded_form,
     x86_lea_is_not_a_flag_write_or_a_memory_access,
     x86_lea_with_an_unsupported_address_keeps_the_conservative_classification)

tools/cap.sh --timeout 2400 8G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s)
```

The three new tests cover the four decoded forms (`[reg]`, `[reg+reg]`,
`[reg+reg*scale]`, `[reg+disp]`, `[reg+reg*scale+disp]`), assert the destination
is a versioned write, and are the regression controls: a lea lowered as a load
would fail `matches!(_, StateEffectKind::AddressAdd(_))`; a lea lowered as a flag
writer would additionally carry an invalidation, and the surrounding `adc` carry
chain would not compose to its two equations.

## Boundary and claims

- This is a **semantic normalisation within the `madd` family**: `lea` is now a
  typed 64-bit modular addition with no carry, flag or memory effect, instead of
  a load/move.
- **Coverage is unchanged.** The instruction-substitution emission rate is
  12/50 before and after; the 12 answers are byte-identical; the 38 refusals and
  their exact cause are named above. The lea normalisation alone does not reach
  the substituted `mov`/`add` address sequences.
- **No claim without a checked verdict.** No HOL was run; the emitted answers
  remain unverified candidates. The 38 refusals are shape/route refusals, not
  arithmetic failures (the substituted objects pass the semantic harness in
  `xcii464`).

## `git status --short`

```
 M src/tools/arith_derive/eliminate.rs
 M src/tools/arith_derive/lift.rs
 M src/tools/arith_derive/sequential.rs
 M tests/tools_arith_derive.rs
?? research/receipts/xcii489-lea-normalisation.md
```

Only allowed files changed. `.bench/t1189/**` (driver and emitter answers) is
git-ignored and not committed. No commit, no push.
