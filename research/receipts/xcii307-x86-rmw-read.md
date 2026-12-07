# XCII.307 — model the implicit x86 destination read in the carried-state scan

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `58aa652`, the XCII.306 commit).
- **Task:** XCII.307, **derive analysis only**. The outer-contract scan
  `carried_state` decided read-before-write from the explicit sources only
  (`operands.iter().skip(1)`), which is the ARM three-operand convention. x86 is
  two-operand, so the inner accumulator words `r14`/`r15` were not both seen as
  read. Model the implicit destination read and confirm the later named gap.
- **Result in one line:** the x86 `bignum_madd` accumulator words are now
  `carried ["r14", "r15"]`; the live route no longer emits “expected two carried
  accumulator words” and refuses at the next named gap, the positional
  renderer’s inability to express `B^(r10 - 1)`. **No close; coverage 254/898.**

---

## 1. The defect

`carried_state` decides whether a register is read before written. It collected
only the **explicit sources**:

```rust
let sources: Vec<String> = step
    .operands
    .iter()
    .skip(1)
    .filter_map(|operand| register_token(operand))
    .collect();
```

That is the ARM three-operand form (`adcs x6, x6, x8`: the destination is
repeated as a source). x86 uses the two-operand form: `adc r14, rdx` means
`r14 = r14 + rdx + CF`, so `r14` is read even though it is not repeated.

For the inner carry chain

```asm
add r13, rax
adc r14, rdx
adc r15, 0x0
```

the accumulator words decode as `["r14", "r15"]` (the x86 `add r13, rax` is not
in the `adds|adcs|adc|adcx|adox` carry set), but only `r15` was classified as
carried — and only because the outer header `xor r15, r15` repeats its
destination in the ARM-style rule. The outer contract therefore refused:

```
the per-pass outer transition is not covered: expected two carried accumulator
words, decoded accumulator ["r14", "r15"] carried ["r15"]
```

Measured from `target/release/emit_x86` rebuilt at `58aa652`:

```console
$ target/release/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out /tmp/xmrw_before.tactic
...
the outer composition refuses: the per-pass outer transition is not covered:
expected two carried accumulator words, decoded accumulator ["r14", "r15"] carried ["r15"].
rc=1
no output file
```

## 2. The rule

A new helper decides whether `operands[0]` is also read:

```rust
fn destination_is_read(step: &Step, arch: &str) -> bool
```

- **ARM** keeps the existing rule: the destination is read only when it is
  repeated as a source (the read-modify-write form). `adds x6, x6, x8` reads
  `x6`; `add x11, x9, #1` and `mov x14, x13` do not.
- **x86** reads the destination for read-modify-write ALU forms, identified by
  the **decoded mnemonic** (never a task id):

  ```
  add  adc  sub  sbb  and  or  xor  shl  shr  sal  sar  rol  ror
  inc  dec  neg  not  adcx adox
  ```

  plus the **two-operand** `imul` (one-operand `imul`/`mul` reads an implicit
  accumulator, not `operands[0]`). The byte/word/dword/qword suffixed spellings
  (`addq`, `adcl`, …) are included.
- x86 **pure writes** do not read the destination: `mov`, `movabs`, `lea`,
  `pop`, `set*`, `movzx`, `movsx`. This holds even when the destination is
  repeated (`mov r14, r14` is still a write).

`carried_state` now calls the helper for the destination read; the explicit
source reads in the `else` arm are unchanged. The previously collected
`sources` vector was removed (the ARM decision moved into the helper).

### The `xor r, r` decision

`xor r10, r10` is classified as a **read** by `destination_is_read` (x86 `xor` is
a genuine read-modify-write). This does **not** conflict with the counter path:

- `classify_counter_update` does not treat `xor` as a counter update at all
  (`sum.rs`).
- `assignment_value` independently records the zeroing idiom as assigning the
  concrete value zero (`sum.rs`).

The read is required in this scan because the outer accumulator top word `r15`
is read-before-write only through the outer header `xor r15, r15`. Suppressing
the zeroing-idiom read would drop `r15` from the carried pair and re-open the
“expected two carried accumulator words” refusal (the true low word `r13` is
not in the decoded accumulator set). The test below pins both facts.

## 3. Inner-load scan and counter update

- **Inner-load scan** (`OuterIndexRelation::derive`): it identifies loads
  (`ldr`, x86 `mov reg, <mem>` / `mul` / `imul <mem>`) and their memory operands.
  It does not compute register liveness, so the implicit destination read is
  not needed there.
- **Counter update** (`classify_counter_update`, `assignment_value`): both name
  the written register directly (`inc`/`dec`, `add/sub r, imm`, `xor r, r` as a
  zero assignment). Neither consults a read set, so there is no second place to
  apply the rule. No helper existed there to reuse; nothing is duplicated.

## 4. Tests

All in `src/tools/arith_derive/eliminate.rs` (`mod tests`):

| test | asserts |
| --- | --- |
| `an_x86_two_operand_alu_form_reads_its_destination` | `add/adc/sub/sbb/and/or/xor/shl/shr/sar/rol/ror/inc/dec/neg/not` read the destination; two-operand `imul` does, one-operand does not |
| `an_x86_pure_write_does_not_read_its_destination` | `mov/movabs/lea/pop/movzx/movsx/setne` do not; `mov r14, r14` still a write |
| `the_arm_repeated_source_still_marks_the_destination_read` | `adcs x6, x6, x8` reads; `add x11, x9, #0x1` and `mov x14, x13` do not |
| `the_x86_zeroing_idiom_is_a_destination_read_for_the_carried_scan` | `xor r10, r10` is a read here; `classify_counter_update` returns `None` for it |
| `the_x86_madd_carries_both_accumulator_words_if_the_bench_is_present` | live object: accumulator `["r14","r15"]`, carried contains `r14` and `r15` (skips cleanly if `.bench` absent) |

Focused run:

```console
$ tools/cap.sh 12G -- cargo test --offline --lib arith_derive::eliminate
running 22 tests
...
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 491 filtered out
```

Claim count (mechanically checked):

```console
$ tools/check_claims.sh src/tools/arith_derive/eliminate.rs 22
check_claims: OK src/tools/arith_derive/eliminate.rs: cited 22, actual 22
```

Full suite:

```console
$ tools/cap.sh 12G -- cargo test --offline
...
183 test-result blocks, 1732 tests passed, 0 FAILED; rc=0
```

## 5. The live x86 route — the carried-pair clause is gone

The route was observed with a release build from this source
(`target/release/emit_x86`, sha256 `0fba72c2…`), then reproduced identically with
the debug build after the sealed release artifact was restored (see §8):

```console
$ target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --mode answer --out /tmp/xmrw.tactic
...
REFUSED at close: "x86.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length
madd (phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e); ... the
defect operator refuses: the relation is not a covered accumulator window: the
recurrence must have exactly one negative contribution; the outer composition
refuses: the positional weight is taken at B^(r10 - 1); the renderer cannot
express a non-zero positional offset safely. ...
rc=1
no output file
```

- `grep -c 'expected two carried accumulator words'` on the run = **0**.
- The next named gap is the positional renderer:
  `the outer composition refuses: the positional weight is taken at B^(r10 - 1); the renderer cannot express a non-zero positional offset safely.`
  This is the `PositionalOffsetUnsupported` refusal threaded in XCII.306.
- rc=1, no output file. The route neither panics nor emits a non-proving tactic.

## 6. Emission goldens — byte-identical

Debug build from the changed source (emission is untouched; the change is in the
derive analysis):

```console
$ target/debug/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT    --mode answer ...
8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14   29473

$ target/debug/emit     --task arm.bignum_madd.BIGNUM_MADD_CORRECT  --mode answer ...
f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05  123653

$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT    --mode answer ...
2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d   25663
```

All three match the pinned values. No accepted answer changed bytes.

## 7. Build and clippy

```console
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile ... rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile ... rc=0
```

## 8. Sealed-engine artifact note

`research/sealed/frozen.json` pins `target/release/emit_x86`
(`951697bc…`, 5,216,792 B) and `target/release/emit` (`0891f513…`), the engine
frozen at XCII.304 (`384cc47`). Rebuilding release from any later source changes
those bytes and would break `tests/xcii228_sealed_freeze.rs`. Rebuilding at
`384cc47` in place reproduces both pinned digests exactly; the release artifacts
were left at that sealed state after observing the route, so the freeze test
stays green. Release artifacts are git-ignored and are not part of this commit.
No re-freeze was performed: the emitted answers are unchanged (§6), and growing
the trusted base is a separate decision.

## 9. Resource record

`free -g` before the runs: total `125`, used `46`, free `69`, available `79` G —
far above 3× the 12 G cap. No HOL/proof build and no `.ml` proof was opened;
every build/test/run went through `tools/cap.sh 12G`.

## 10. Status

The x86 two-operand destination read is modelled in the carried-state scan; both
`madd` accumulator words `r14`/`r15` are now carried. The live x86 route refuses
later, at the positional renderer’s inability to express `B^(r10 - 1)`, and
writes no output.

**No close; coverage 254/898.** Still blocking the x86 `madd` close: the shared
positional renderer must express `B^(counter + offset)` for the role-X
`positional_offset = -1`, and the inner defect operator still reports the
`madd` recurrence is not a covered accumulator window.
