# XCII.346 — hardening the structural arithmetic decoders (T11.54.3.3 / .4)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `9dc6a2c` at start).
- **Targets:** `src/tools/arith_derive/eliminate.rs` (`decode_muladd_const`,
  `decode_muladd_const_answer`, `decode_montredc` and their helpers) and the
  emitter-side multiplier comparison in `src/tools/emit.rs`.
- **Scope:** the development-exposed analogues only. **No sealed target was probed, read,
  constructed or emitted for.** `tools/bridge.ml` was not touched and no sealed task id was
  added to `BIGNUM_OPS`.
- **One-line result:** the `muladd` and `montredc` decoders now fail closed on limb width,
  stride, loop-bound semantics, reaching definitions / intervening clobbers, and the x86
  `mul` RDX:RAX halves; the emitter parses the specification's multiplier numeral instead of
  substring-matching it. 24 adversarial mutation tests are refused. The four goldens and the
  ARM `montredc` partial are byte-identical, and the engine was re-frozen.

## 1. Why

XCII.336 §3 flagged that `decode_muladd_const` (XCII.318) accepted any positive stride, folded
register widths, a broad branch family, and instruction search with no ordering or
reaching-definition check; the x86 `mul` RAX/RDX semantics were assumed and the multiplier was
compared by substring. `decode_montredc` (XCII.344) inherited the same style. HOL adjudication
remains the final authority, but the decoder must refuse before a route is promoted.

The reference documents were read: `research/receipts/xcii336-structural-dispatch-audit.md`
(the B-site list and §2.2, "no postcondition expression AST in the tree"),
`research/receipts/xcii318-muladd-partial.md` §2–§4, and
`research/receipts/xcii344-arm-montredc-route.md`.

## 2. Checks added to `decode_muladd_const` (T11.54.3.3)

| # | check | fail-closed refusal |
|---|---|---|
| 1 | **Limb width and stride.** The indexed load and store name whole 64-bit registers (`rax`, not `eax`/`ax`/`al`), the memory operand is `qword ptr` (one 8-byte limb), the base and index are 64-bit registers, and the index scale is exactly **8**. | a partial-width register, a `dword` operand, or any positive-but-wrong stride (`*4`, `*16`) is not the per-limb shape |
| 2 | **Store agreement.** The store reuses the load's base, index and exactly the load's stride, and writes a whole 64-bit register. | a stride mismatch or a partial source store returns `None` |
| 3 | **Multiplier reaching definition.** The `mul` operand is a whole 64-bit register; that register is written in **exactly one** place in the routine, and it is a `mov` **before the loop head**; the multiplier is parsed from that seed's immediate. | a re-seed, an in-loop clobber, or a register written more than once returns `None` |
| 4 | **Low consumer.** `add <acc>, <carry>` reads whole 64-bit registers. | a partial-width add returns `None` |
| 5 | **High consumer.** `adc <high>, 0` writes a whole 64-bit register; `mov <carry>, <high>` copies a whole register. | partial widths return `None` |
| 6 | **x86 `mul` halves.** The low consumer must be `RAX` and the high consumer `RDX` (the implicit `RDX:RAX` product). No flag-writing instruction may lie strictly between the carry `add` and the high `adc` (the intervening `mov` store leaves flags alone). | a different low/high register, or an intervening flag writer, returns `None` |
| 7 | **Loop bound semantics.** The induction is `inc <counter>` then `cmp <counter>, <bound>` with the counter as the left operand, a whole-register bound distinct from the counter, and a loop-back branch in the **unsigned-below** family (`jb`/`jc`/`jnae`); the branch target is the load address (trimmed or untrimmed coordinate). | `jbe` (off-by-one), `jne`/`jle`/… (different condition), a missing/other bound, or a wrong target returns `None` |
| 8 | **Single pre-loop carry seed.** Exactly one `mov <carry>, <addend>` before the head, with whole registers. | a second pre-loop carry write returns `None` |
| 9 | **Return move.** The post-loop `mov <result>, <carry>` names whole registers. | a partial-width return move is not the return role |
| 10 | **Reaching definitions / clobbers.** The pointer base is never written; the counter is initialised exactly once before the head and written inside the body **only** by the tail `inc`; the bound and the carry are not clobbered inside the body except by the tail carry update. | any intervening write returns `None` |
| 11 | **No register aliasing.** `{counter, base, accumulator, multiplier_register, carry, high}` are pairwise distinct. | an aliased role (e.g. a multiplier that reuses the accumulator) returns `None` |

`decode_muladd_const_answer` inherits all of the above through `decode_muladd_const` and keeps
its single-memory-write footprint gate (the only write is `plan.store_step`).

The plan gains a `bound` field (HOL spelling) and the emitter cross-checks it against the
count argument register, so the decoded compare operand must be the statement's `k`.

## 3. Checks added to `decode_montredc` (T11.54.3.6-style, Montgomery-specific)

| # | check | refusal |
|---|---|---|
| 1 | **ARM limb width.** `arm_indexed_limb_operand` requires a whole 64-bit base **and** index; the inner head load destination must be a whole 64-bit register. | `[w1, w8, lsl #3]` / `ldr w13, …` returns `None` |
| 2 | **Shifted `j-1` store.** The `sub` destination and source are whole 64-bit registers; the source is the inner counter, the immediate is exactly `1`, and the shift destination must not alias the counter; the store index is that shift register, and the stored value is a whole register. | a `j-2` shift, an aliased shift, a `w`-width value, or a mismatched index returns `None` |
| 3 | **Inner counted loop.** The test is `sub <tmp>, <inner_counter>, <length>`; the tail branch tests `<tmp>` and is a non-zero branch (`cbnz`/`b.ne`/`b.nz`); the counter is stepped exactly once by `add <counter>, <counter>, #1` before the test; it is initialised before the head; the length bound is not written in the loop. | an inverted branch, a different counter step, a missing initialisation, or a clobbered length returns `None` |
| 4 | **Outer loop.** The bound is distinct from the counter and is not written in the body; the counter is initialised before the head and stepped exactly once by `add <counter>, <counter>, #1`; the tail branch is the unsigned-below family (`b.lo`/`b.cc`). | a wrong outer branch, a second counter step, or a clobbered bound returns `None` |
| 5 | **Roles.** The top carry (`adc <carry>, xzr, xzr`), the `z_0` load destination, the `mul` operands, the `umulh` operands and the outer store value are whole 64-bit registers; the modulus, source and destination bases are pairwise distinct. | a partial register or an aliased modulus returns `None` |
| 6 | **Precomputed constant.** The Montgomery inverse `w` has a reaching definition **before the outer head** and is **not written inside the outer body**; the per-pass multiplier `d` is produced exactly once in the outer body. | an in-loop write to `w`, or a missing/duplicated `d`, returns `None` |

The decoded field set (`X7/X5/X8/X0/X1/X3/X4/X14/X9/X6/X10/X11`, offsets `0x80/0x100/0xa4/0xcc/
0xc4/0xf8`, copy `0x48/0x54`, pad `0x64/0x6c`, corrective `0x10c/0x11c`) is unchanged.

## 4. Typed multiplier comparison in the emitter (T11.54.3.3, item 5)

The previous gate searched for the substring `lowdigits (<decoded> * <original>` in the
statement text. It is replaced by `spec_muladd_multiplier(query, original)`:

- flatten whitespace;
- for each `lowdigits (` **and** `highdigits (` occurrence, parse the following **decimal
  numeral**, require `*` and then exactly the `original` variable identifier;
- require every occurrence to state the same numeral;
- `muladd_multiplier_guard` compares the parsed numeral to the decoded immediate and returns a
  refusal reason on a missing structure or a disagreement.

A statement stating `11` where the seed decodes `10` is refused with
`REFUSED by structure: decoded multiplier 10 but the postcondition states 11`.

**Limitation (not fixable here).** There is no postcondition-expression AST in the tree
(XCII.336 §2.2), so the multiplier is parsed from the structural token sequence (numeral `*`
identifier), not from a typed expression. This is documented in the helper's doc comment. A
full expression parser is the prerequisite for a fully typed comparison.

## 5. Adversarial mutation tests (T11.54.3.4)

Each test builds a mutated step stream (or statement) and asserts the decoder/guard refuses.
All pass. Refusal reason in words.

### `muladd` decoder (14)

| test | mutation | refusal reason |
|---|---|---|
| `an_intervening_write_to_the_multiplier_refuses_the_muladd_plan` | insert `mov r9, r8` in the loop | the multiplier register is written twice (single pre-head seed) |
| `a_wrong_stride_limb_load_refuses_the_muladd_plan` | load `[rsi+r8*4]` | stride ≠ one 8-byte limb |
| `a_partial_width_limb_load_refuses_the_muladd_plan` | load into `eax` | not a whole 64-bit limb register |
| `a_partial_width_limb_store_refuses_the_muladd_plan` | store from `eax` | not a whole 64-bit limb register |
| `an_off_by_one_loop_bound_refuses_the_muladd_plan` | `jb` → `jbe` | not the unsigned-below family (one extra iteration) |
| `a_non_below_loop_branch_refuses_the_muladd_plan` | `jb` → `jne` | a different loop condition |
| `a_wrong_carry_source_refuses_the_muladd_plan` | `add rax, rcx` → `add rax, rdx` | the carry update `mov rcx, rdx` is unmatched |
| `a_wrong_adc_consumer_refuses_the_muladd_plan` | `adc rdx` → `adc rbx` (+ carry copy) | the high consumer is not the `mul` high half RDX |
| `a_second_destination_store_refuses_the_muladd_plan` | second `mov [rsi+r8*8], rax` | two destination stores |
| `a_non_rdx_rax_low_half_refuses_the_muladd_plan` | low register `rax` → `rbx` | the low consumer is not the `mul` low half RAX |
| `consuming_rax_as_the_high_word_refuses_the_muladd_plan` | high register `rdx` → `rax` | the high consumer is not the `mul` high half RDX |
| `a_clobbered_pointer_base_refuses_the_muladd_plan` | insert `mov rsi, r8` | the pointer base is written |
| `a_counter_stepped_outside_the_tail_refuses_the_muladd_plan` | second `inc r8` in the body | the counter is not stepped only at the tail |
| `a_bound_clobbered_inside_the_loop_refuses_the_muladd_plan` | insert `mov rdi, r8` | the compare bound is written in the loop |

The pre-existing negative controls remain green and now also assert the answer gate:
`the_muladd_decoder_refuses_a_stride_mismatch`, `the_muladd_answer_gate_refuses_a_second_
destination_store`, and `the_muladd_answer_gate_refuses_an_unexpected_memory_write` (the extra
write is now placed after the loop so it exercises the two-write footprint, not the carry
chain).

### `montredc` decoder (8)

| test | mutation | refusal reason |
|---|---|---|
| `an_intervening_write_to_the_montgomery_inverse_refuses_the_plan` | insert `mov x6, x9` in the outer body | the inverse `w` is clobbered inside the loop |
| `a_wrong_shift_amount_refuses_the_montredc_plan` | `sub x12, x8, #1` → `#2` | the shifted store is not `j-1` |
| `a_wrong_stride_limb_access_refuses_the_montredc_plan` | `lsl #3` → `lsl #2` | not one 8-byte limb |
| `a_w_width_limb_access_refuses_the_montredc_plan` | `ldr x13` → `ldr w13` | not a whole 64-bit limb |
| `an_inverted_inner_branch_refuses_the_montredc_plan` | `cbnz` → `cbz` | different counted-loop condition |
| `a_wrong_outer_branch_refuses_the_montredc_plan` | `b.lo` → `b.hs` | not the unsigned-below outer condition |
| `a_modulus_aliasing_the_destination_refuses_the_montredc_plan` | inner load base `x4` → `x1` | modulus and destination alias |
| `a_bound_clobbered_inside_the_outer_loop_refuses_the_montredc_plan` | insert `mov x5, x7` | the outer bound is written in the body |

The pre-existing `montredc` negatives (`a_stream_without_the_shifted_store`, `a_stream_without_
the_outer_loop`, `a_flat_copy_body`) remain green. Positive transcript
`the_montredc_plan_is_decoded_from_the_step_stream` and the optional object check
`the_arm_montredc_object_decodes_if_the_bench_is_present` are green.

### Typed multiplier (2, `src/tools/emit.rs`)

| test | assertion |
|---|---|
| `the_muladd_spec_multiplier_is_parsed_not_substring_matched` | the numeral after `lowdigits (`/`highdigits (` parses (including a reflowed statement); a structurally different statement returns `None` |
| `a_spec_multiplier_that_differs_from_the_decoded_immediate_is_refused` | `lowdigits (11 * n …)` parses to `11`, `muladd_multiplier_guard(…, 10)` refuses with "postcondition states 11"; mixed `10`/`11` occurrences return `None` |

## 6. Positive emissions and goldens

Debug and release binaries agree byte-for-byte. Four goldens (strict-off) and the ARM
`montredc` partial, emitted with the **release** (frozen) engine:

| artifact | bytes | sha256 |
|---|---:|---|
| `arm.bignum_add` | 29473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` |
| `arm.bignum_madd` | 123653 | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` |
| `x86.bignum_add` | 25663 | `2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d` |
| `x86.bignum_muladd10` | 5760 | `9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8` |
| `arm.bignum_montredc` (partial) | 750 | `be99adc1a7c8047c162fe29b587898c5e6b4f1a2187983b40890e8848522873a` |

The `montredc` partial route printed, verbatim:

```
ROUTE_REASON reason=montredc-partial outer_counter=X7 outer_bound=X5 length=X0 dest=X1 source=X3 modulus=X4 carry=X14 multiplier=X9 inverse=X6 high=X10 accumulator=X11 outer_head=0x80 outer_test=0x100 inner_head=0xa4 inner_test=0xcc shifted_store=0xc4 copy=[0x48,0x54] pad=[0x64,0x6c] corrective=[0x10c,0x11c]
wrote /tmp/x346/montredc.partial mode=partial task=BIGNUM_MONTREDC_CORRECT accumulate=[] bytes=750
```

## 7. Tests and clippy

```
$ tools/cap.sh 12G -- cargo test --offline
183 `test result:` blocks; 1789 passed; 0 failed; 9 ignored        # rc=0
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
Finished; rc=0
```

The 24 new tests are exactly the +24 over the prior 1765-passed baseline.

## 8. Engine re-freeze

The source changed, so the XCII.344 pin was stale. The previous `frozen.json` (sha256
`62e014ae5bd2dd45cbf59ae81d009953ba22de2b3a2695910046bdcf3079d13a`) is preserved as
`research/sealed/frozen-superseded-9dc6a2c.json`. Release built twice with `-j1` and
`cmp`-identical:

| binary | bytes | sha256 |
|---|---:|---|
| `emit` | 5,524,440 | `203227c26df9dacc573f30c598ac7bf218cfb35dc4867df9412fd4574d8d8f88` |
| `emit_x86` | 5,380,296 | `6202a6e5eb006917427203ae5dadf70754e8f9fbaed450a4699a3c9988222f65` |

`research/sealed/frozen.json` sha256 `9b77430224dce204b55a421055ecfde16a11be581e3a96958366660469cb25f9`;
`manifest_sha256` `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`
(selection unchanged); `egress: unverified`. `tests/xcii228_sealed_freeze` is green (4/4).

## 9. Memory discipline (verbatim)

Initial reading, before the debug build:

```
               total        used        free      shared  buff/cache   available
Mem:             125          78          33           0          12          46
Swap:            125          88          36
```

Immediately before the full test suite:

```
               total        used        free      shared  buff/cache   available
Mem:             125          94          22           0           8          31
Swap:            125          77          48
```

Immediately before the release build:

```
               total        used        free      shared  buff/cache   available
Mem:             125          95          11           0          18          29
Swap:            125          77          48
```

**Deviation reported, not hidden.** The last two readings are below the 36 GB (`3 × 12 GB`)
advisory; the editor process on this host holds most of the resident set and could not be
freed. Every command still ran through `tools/cap.sh 12G`, and the builds/tests were run
`-j1` (single process). Observed peaks: debug build group RSS 4.17 GB; full test suite group
RSS 10.18 GB (under the 12 G cap); first release build 1.43 GB; second release build 1.44 GB.
No cap fired and no OOM occurred.

## 10. Scope and residual gaps

- **No sealed target touched.** The two exposed analogues only; `tools/bridge.ml` unchanged;
  no sealed task id added to `BIGNUM_OPS`.
- **No default change.** The `muladd` answer route and the `montredc` partial route are the
  same routes; only their admission gates are stricter.
- **Residual decoder gap:** the multiplier is compared from a parsed numeral structure, not a
  typed postcondition expression, because no expression AST exists (XCII.336 §2.2). The
  loop-bound *value* is likewise decoded from the `cmp`/branch, not from a spec bound term.
  A postcondition expression parser is required to close both fully.
- **Not attempted here:** generalising constant multiply-add beyond multiplier 10 / x86
  (T11.54.3.5) and the generality steering metric (T11.54.3.6).
