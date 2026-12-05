# XCII.131 — complete state effects and independent `ExactInt` (T11.22.3, T11.22.5)

**Outcome in one line.** `lift_body_events` is now the single machine-state lifter:
every decoded instruction contributes a typed effect or an `Invalidation`, so an
unmodelled write between the two halves of a widening pair (or between two
equations) is refused instead of silently joining two different values. In
parallel, `ExactInt` is validated against a base-10 reference implementation
written only in the tests. The full suite is green (1202/0/7), clippy is clean,
the ledger is untouched, and all six anchors are byte-identical. No HOL build and
no evaluator ran. The `ExactInt` work is differential evidence, **not** a
refinement proof.

---

## 1. Environment and limits

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          45          32           0          47          79
Swap:            125          15         110
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          43          34           0          48          82
Swap:            125          19         106
```

Cap = `min(12 GiB, available/3)` = `min(12, 26)` = **12 GiB** before and
`min(12, 27)` = **12 GiB** after. Every build/test/clippy run went through
`tools/cap.sh 12G --`; every emit through `tools/cap.sh --timeout 300 4G --`,
one process at a time. Disk:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  161G  88% /mnt/1tb_kingston
```

No network, no HOL build, no proof ran, no evaluator ran. `.bench/` artefacts are
not committed.

---

## 2. One lifter, every instruction accounted for (T11.22.3)

`lift_body_events` used to `continue` on `info.form.is_none()`, so `mov`, `ldr`,
`str`, `cmp` and unknown instructions were invisible between arithmetic steps.
It is now the complete lifter. For each instruction it records exactly one
`StateEffect`:

| Kind | Example | Invalidation |
| --- | --- | --- |
| `Arithmetic` | `adcs`, `adds`, `subs` | none (the equation models the write) |
| `Widening` | `mul`/`umulh`, x86 `mul`/`mulx` | none |
| `FlagWrite` | `cmp`, `ands`, `sbb r,r` | none |
| `Load` | `ldr`, `pop`, x86 `mov` from memory | if the destination was live |
| `Store` | `str`, `push`, x86 `mov` to memory | typed memory write |
| `Move` | `mov`, `csel`, x86 `mov` reg,reg | if the destination was live |
| `Control` | branches, `ret`, `nop` | none |
| `Unmodelled` | unknown mnemonic | destination/flags/memory conservatively |

An unmodelled instruction that writes a register already mentioned in the body
is version-bumped and carries an `Invalidation` with the canonical base name
(`x11`, not `x11@0`). Pairing and elimination consult those invalidations:

- `pair_widening_writes` refuses with
  `CompositionRefusal::WideningProductInvalidated { register, mnemonic }` when a
  product operand is overwritten between the two halves;
- `compose_body` runs `invalidated_across_equations` and refuses with
  `RegisterInvalidated` or `FlagInvalidated` when a live register/flag falls
  between two equations that read it.

### 2.1 Consolidation

There is one lifter. `lift_body_events` holds the implementation; `lift_body` is
now a **projection** of it:

```rust
pub fn lift_body(arch: Arch, body: &[Step]) -> Result<Vec<StepEquation>, LiftRefusal> {
    let lifted = lift_body_events(arch, body)?;
    let equations = lifted.equations.into_iter()
        .filter(|equation| equation.carry_in.is_some())
        .collect();
    if equations.is_empty() { return Err(LiftRefusal::NoArithmeticStep); }
    Ok(equations)
}
```

The projection keeps carry-consuming equations and drops loop-control arithmetic
and product-consuming adds, which matches the old `lift_body` on the bodies the
rest of the library uses it for. The composition path (`compose_body`,
`widening_products`) always used `lift_body_events`; it now uses the complete
version, including effects. No emitted byte changed: §5 shows the six anchors
byte-identical. `state_effects(arch, body)` exposes the per-instruction effect
stream.

### 2.2 Refusal tests

All in `tests/tools_arith_derive.rs`:

- `a_move_between_a_mul_and_an_umulh_invalidates_the_pairing` — the required
  `mul x13,x11,x12; mov x11,x15; umulh x14,x11,x12` is refused with
  `WideningProductInvalidated { register: "x11", .. }`, from both
  `widening_products` and `compose_body`.
- `a_load_between_a_pair_invalidates_the_pairing` — `mul; ldr x11,[x0]; umulh`
  is refused the same way.
- `a_move_that_does_not_touch_the_operands_does_not_invalidate` — `mov x15,x16`
  between the halves leaves the pair established; both halves still read
  `x11@0 * x12@0`.
- `the_consolidated_lifter_still_composes_the_two_adcs_body` — the projected
  `lift_body` still yields `x4@1`, `x4@2`, and `compose_body` still renders
  `x4@2 + B*c2 + (B-1)*c1 = x4@0 + x8@0 + x9@0 + c0`.
- `every_instruction_contributes_a_typed_state_effect` — a mixed body
  (`ldr`, `mul`, `umulh`, `mov`, `str`, `b.ne`) yields one effect per
  instruction, the expected kinds, and an invalidation on the clobbering `mov`.

---

## 3. `ExactInt` validated independently (T11.22.5)

`tests/exact_int.rs` contains a **base-10 signed reference implementation**
(`RefInt`) that shares no code with `arith_derive::ExactInt`. Every comparison is
made by rendering both sides to decimal strings; `cmp` is compared directly.

| Test | Count / seed |
| --- | --- |
| `differential_random_inputs_match_the_reference` | 2000 pairs, seed `0x5eed0badf00d1234` |
| `differential_limb_boundaries_match_the_reference` | 21 values → 441 pairs |
| `the_algebraic_properties_hold` | 500 triples, seed `0xa5a5a5a5a5a5a5a5` (XOR of the base seed) |
| `adversarial_carry_and_borrow_chains_agree` | 5 all-ones limb widths + single-limb overflow + 40-step alternating chain |
| `a_huge_b_to_the_four_coefficient_agrees_between_constructor_and_checker` | `B^4 = 2^256` |

Output on the passing run:

```
test differential_random_inputs_match_the_reference ... ok
test differential_limb_boundaries_match_the_reference ... ok
test the_algebraic_properties_hold ... ok
test adversarial_carry_and_borrow_chains_agree ... ok
test a_huge_b_to_the_four_coefficient_agrees_between_constructor_and_checker ... ok

test result: ok. 5 passed; 0 failed; 0 ignored
```

The randomised values are built from 0–6 little-endian `u64` limbs biased toward
`0`, `1`, `u64::MAX`, `2^63` and `2^32-1`, with a random sign. The boundary set
is `0`, `±1`, `i64::{MIN,MAX}`, `2^63-1`, `±2^63`, `2^64-1`, `±(2^64-1)`,
`±2^64`, `±(2^64+1)`, `2^128-1`, `±2^128`, `2^128+1`.

The algebraic test checks `(a+b)+c = a+(b+c)`, `(ab)c = a(bc)`,
`a(b+c) = ab+ac`, `(a+b)c = ac+bc`, `--a = a`, `a-a = 0`, `a+(-a) = 0`, and
`cmp(a,b) = reverse(cmp(b,a))`. The adversarial test checks `(B^k-1)+1 = B^k`,
`(B^k-1)-1`, `(B^k-1)^2` for `k = 1..5`, `(u64::MAX)+1 = B`,
`(B-1)^2 = B^2-2B+1`, and a 40-step alternating-sign chain.

The huge-coefficient test constructs `B^4 = 2^256` by repeated multiplication and
by the reference, checks `BasePoly::base_pow(4)` against
`BasePoly::from_exact_coeffs`, and runs `compose` with a multiplier whose single
exact coefficient is `B^4`; `EliminationCertificate::check` replays it and the
composed relation carries the exact `B^4` coefficient.

**Scope.** These are differential/example/property tests over the listed inputs.
They are evidence that constructor and checker agree with an independent
implementation on those inputs. They are **not** a refinement proof: no theorem
here states that `ExactInt` implements mathematical integers for all inputs, and
the checker still shares the `ExactInt` implementation with the constructor.

---

## 4. Validation (verbatim tails)

### 4.1 Full suite (debug)

`tools/cap.sh --timeout 1800 12G -- cargo test --offline` — **1202 passed /
0 failed / 7 ignored** across 101 suites (previous 1192 + 5 `tools_arith_derive`
+ 5 `exact_int`). Per-suite tails:

```
     Running tests/exact_int.rs (target/debug/deps/exact_int-8058513365ca020d)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
...
     Running tests/tools_arith_derive.rs (target/debug/deps/tools_arith_derive-2dd809a4e9fbf5c0)
test result: ok. 83 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### 4.2 Arithmetic tests in release

`tools/cap.sh --timeout 1800 12G -- cargo test --release --offline --test
tools_arith_derive --test exact_int`:

```
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 83 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### 4.3 Clippy

`tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.09s
cap.sh: group=1764681 rc=0 sampled_group_peak_rss_kb=87808 max_process_vmhwm_kb=66352
```

No warning was emitted.

---

## 5. Six anchors byte-identical

Rebuilt `target/debug/emit` and `target/debug/emit_x86` from this tree, then
re-emitted one capped process at a time:

```
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out .bench/xcii131/anchors/arm_add.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit     --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out .bench/xcii131/anchors/arm_sub.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out .bench/xcii131/anchors/x86_add.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out .bench/xcii131/anchors/x86_sub.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT --mode answer --out .bench/xcii131/anchors/x86_add_windows.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT --mode answer --out .bench/xcii131/anchors/x86_sub_windows.txt
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   377206
```

Each is `cmp`-identical to the XCII.130 snapshot under
`.bench/xcii130/anchors/`:

```
arm_add byte-identical
arm_sub byte-identical
x86_add byte-identical
x86_sub byte-identical
x86_add_windows byte-identical
x86_sub_windows byte-identical
```

`src/tools/emit.rs`, the ledger, aggregates, `REPORT.md`, evaluator/setup/objects,
README and tags were not touched. `git status` shows only `CHANGELOG.md`,
`TODO.md`, `src/tools/arith_derive.rs`, `tests/tools_arith_derive.rs` and the new
`tests/exact_int.rs` (plus this receipt). The ledger count remains 253 because no
ledger/aggregate file is modified.

---

## 6. What remains

- **T11.22.5:** a general refinement theorem that `ExactInt` implements
  mathematical integers (not just agreement on these inputs), and an
  independent checker path rather than a shared `ExactInt`.
- **T11.22.3:** the unmodelled-instruction classifier is conservative,
  destination-first on both syntaxes; an unknown mnemonic invalidates its
  operand 0, flags and (if bracketed) memory. It does not decode every operand
  form. A future instruction decoder would narrow the invalidations, not widen
  the trust.
- **T11.22.6:** loop bounds are still supplied, not certified.
- **T11.22.11/T11.22.12:** the certified `LoopSummary` abstraction and the
  responsibility split of `arith_derive.rs` remain open.
- The `madd` end-to-end close still refuses at the terminal range condition and
  kernel instantiation (T11.26.1); this change does not claim a judge `OK`.
