# XCII.364 (T11.59.7.1 / .2) — Unrolled step-stream decoders: `k` copies, weight `B^k`

- **Date:** 2026-12-08
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `f281dce`.
- **Status:** working tree only; no commit, no push.
- **Scope (stated up front):** these are **decoder and unit tests over decoded step
  streams** (`Step { index, mnemonic, operands, address }`), driven through
  `decode_muladd_const`, `decode_muladd_const_answer`, `decode_montredc` and their
  new `*_detailed` entry points. They are **not** compiled-binary equivalence
  tests and not a proof that the transformed machine code is accepted by HOL.

## 1. What changed

Only the allowed files were touched; `TODO.md`, `research/axis-a/**`, sealed
targets and `research/receipts/xcii364-mutation-acceptance.md` were **not**
edited.

- `src/tools/arith_derive/eliminate.rs` — decoders and their in-module tests.
- `tests/tools_arith_derive.rs` — generated unrolled x86 stream tests (+193 lines).
- `tests/xcii364_mont_discovery.rs` — generated unrolled ARM inner-window tests
  (+156 lines).
- `research/receipts/xcii364-unrolled-decoder.md` — this receipt (new).

`$ git --no-pager diff --stat`

```
src/tools/arith_derive/eliminate.rs | 1149 ++++++++++++++++++++++++++++++++++++++++---------------
 tests/tools_arith_derive.rs         |  193 ++++++++++
 tests/xcii364_mont_discovery.rs     |  156 ++++++++
 3 files changed, 1187 insertions(+), 311 deletions(-)
```

`$ git --no-optional-locks status --short`

```
 M src/tools/arith_derive/eliminate.rs
 M tests/tools_arith_derive.rs
 M tests/xcii364_mont_discovery.rs
```

## 2. Decoder contract

### 2.1 `muladd_const` (x86)

The decoder locates the unsigned-below loop-back branch (`jb`/`jc`/`jnae`) whose
target is an indexed limb load, and the last `cmp` before it (the shared loop
test). It then splits the body `[head, test)` into `k` copies:

- A **copy** is anchored by an indexed limb load
  `mov <acc>, qword ptr [<base> + <index>*8]` (whole 64-bit registers,
  `stride == 8`) and is the contiguous block
  `load, mul, add, store, adc, mov <carry>,<high>, inc <counter>`.
- Between adjacent copies the gap is either **empty** (clean unroll) or exactly a
  two-step **guard** `cmp <counter>, <bound>; jae/jnb/jnc <shared test>` (guarded
  partial unroll). Any other gap is refused as `partial or misaligned copy`.
- Every copy's instruction signature (mnemonic + operands) must agree with copy
  0. A disagreement is refused as
  `unrolled copy <i> differs from copy 0 at relative step <r> (...)`.
- The copy's own role checks are unchanged from the single-window decoder: one
  store, one seeded `mul`, one carry `add`, one `adc <high>,0`, one
  `mov <carry>,<high>`, one trailing `inc`, `RDX:RAX` halves, no flag writer
  between the carry `add` and the `adc`, distinct roles, and the reaching
  definitions (single pre-loop multiplier seed, one pre-loop counter init, one
  per-copy counter write, base never written, bound/carry not clobbered except by
  the per-copy carry update).
- The counter is written exactly `k` times in the loop, once at each copy's
  trailing `inc`; the bound/carry clobber check permits exactly the `k` per-copy
  carry updates.

Plan fields (new):

| field | meaning |
| --- | --- |
| `unroll_factor: usize` | `k`, the number of identical copies in one body |
| `copy_offsets: Vec<usize>` | step-index offset of each copy from the loop head (`0`, unit, ...) |
| `copy_load_steps: Vec<usize>` | decoded `step.index` of each copy's limb load |
| `copy_store_steps: Vec<usize>` | decoded `step.index` of each copy's indexed store |
| `limb_stride: usize` | `k`; the shared invariant advances the limb index by `k`, so its positional weight is **`B^k`**, not `B` |

`decode_muladd_const_answer` was extended from "exactly one memory write at the
decoded store" to "exactly `unroll_factor` memory writes, each at one of the
`copy_store_steps`". For `k = 1` this is exactly the old gate.

### 2.2 `montredc` (ARM)

The inner Montgomery loop is recognised as before (indexed modulus load at the
head, `umulh`, shifted `j-1` store, count test
`sub <tmp>, <inner_counter>, <length>`, tail `cbnz`/`b.ne`/`b.nz`), then the body
`[head, test)` is split into `k` copies anchored by the modulus load
`ldr <whole>, [<modulus>, <inner_counter>, lsl #3]`:

- Copies are contiguous (`gap == 0`); a non-zero gap is refused as
  `partial or misaligned copy`, an overlap as `overlaps ...`.
- Each copy must be signature-identical to copy 0; otherwise the refusal names
  `inner window <i> differs from window 0 at relative step <r>`.
- The copy must end with `add <counter>, <counter>, #1`; the counter is written
  exactly `k` times in the body, once at each copy's trailing `add`.
- The pre-loop counter initialisation, the unclobbered length bound, the outer
  nesting and all existing outer/preamble/corrective roles are unchanged.

Plan fields (new): `unroll_factor`, `copy_offsets`, `copy_load_steps`, and
`limb_stride = unroll_factor` (the inner invariant's weight is `B^k`).

### 2.3 Refusal reasons

`decode_muladd_const_detailed` and `decode_montredc_detailed` are new public
`Result<Plan, String>` entry points; the existing `Option` functions are thin
`.ok()` wrappers, so every existing caller is unchanged. The detailed paths name
the offending copy, relative step, stride, guard target or truncation rather than
returning an anonymous `None`.

## 3. k-factor tests

Generated streams are built in the tests, not keyed on task or register names.

| # | Stream | Assertion | Result |
| --- | --- | --- | --- |
| 1 | `muladd`, `k = 1` generated | roles, `unroll_factor == 1`, `limb_stride == 1`, `copy_offsets == [0]`, answer gate accepts | accepted (regression) |
| 2 | `muladd`, `k = 2` guarded | `unroll_factor == 2`, `limb_stride == 2`, `copy_offsets == [0, 9]`, two load/store steps, answer gate accepts | accepted |
| 3 | `muladd`, `k = 4` guarded | `unroll_factor == 4`, `limb_stride == 4`, `copy_offsets == [0, 9, 18, 27]`, four load/store steps, answer gate accepts | accepted |
| 4 | `montredc`, `k = 2` inner window | `unroll_factor == 2`, `limb_stride == 2`, `copy_offsets == [0, 10]`, shifted test address | accepted |
| 5 | `muladd`, second copy stride `*4` | detailed decoder names `unrolled copy 1 differs from copy 0 at relative step 0`; `Option` decoder refuses | refused |
| 6 | `muladd`, second copy load register `rbx` | detailed decoder names the copy/step; `Option` decoder refuses | refused |
| 7 | `muladd`, extra step in the guard gap | detailed decoder says `partial or misaligned copy`; `Option` decoder refuses | refused |
| 8 | `montredc`, second window `add ... #2` | detailed decoder names `inner window 1 differs from window 0 at relative step 9`; `Option` decoder refuses | refused |
| 9 | `montredc`, `nop` inserted between windows | detailed decoder says `partial or misaligned copy`; `Option` decoder refuses | refused |

The weight assertion is explicit in tests 2–4: `plan.limb_stride == k`, with the
message that the invariant steps by `B^k`, not `B`. Test 1 pins the `k = 1`
behaviour (`limb_stride == 1`).

Tests added:

- `src/tools/arith_derive/eliminate.rs`:
  `a_partially_unrolled_muladd_body_is_accepted`,
  `a_malformed_unrolled_copy_is_refused`.
- `tests/tools_arith_derive.rs`:
  `a_generated_single_copy_muladd_stream_still_decodes_as_k_one`,
  `a_generated_two_and_four_copy_muladd_stream_decodes_with_the_right_weight`,
  `a_generated_unrolled_copy_with_a_wrong_stride_is_refused`,
  `a_generated_unrolled_copy_with_a_wrong_register_is_refused`,
  `a_generated_misaligned_unrolled_copy_is_refused`.
- `tests/xcii364_mont_discovery.rs`:
  `the_unrolled_inner_montredc_window_decodes_with_k_two`,
  `a_disagreeing_unrolled_montredc_window_is_refused`,
  `a_misaligned_unrolled_montredc_window_is_refused`.

## 4. Corrected partial-unroll fixture

The old fixture had `astep(3, 0x6, "je", &["22 <...end>"])` while the return was
at `0x4c`. `branch_target("22 <...>")` parses `0x22 = 34`, an address inside the
first window, so the zero-trip path jumped into the loop body: the fixture did
**not** establish semantic preservation and must not be counted as a refusal of
a valid implementation. The corrected fixture
(`muladd10_unrolled_steps` in the in-module tests) now has:

- `je 0x49 <lbignum_muladd10_return>` at `0x6`, i.e. the **return move**
  `mov rax, rcx`, not an interior address;
- `jae 0x44` after the first window, targeting the **shared test** `cmp r8, rdi`
  at `0x44`;
- `jb 0x11` at the back edge, targeting the **loop head** at `0x11`;
- the same arithmetic and ABI: `rsi`/`rdi`/`rdx` in, `rax` out; `r8` counter,
  `r9` multiplier, `rcx` carry; x86 `mul` still produces `RDX:RAX`.

Semantics for every trip count `n` (the addend is in `rcx` from the preamble):

- `n = 0`: zero-test jumps to `mov rax, rcx`, returning the addend.
- `n` even: copy 0 and copy 1 each process one limb; the guard is not taken
  until the shared test sees `r8 == n`.
- `n` odd: the guard after copy 0 takes `jae` to the shared test once
  `r8 == n`, skipping copy 1; the shared test then exits.
- No path reads a limb at index `>= n`; the counter is stepped once per copy;
  copy 1 is executed only when `r8 < n`.

`a_partially_unrolled_muladd_body_is_accepted` asserts the `je` target is
`0x49`, `unroll_factor == 2`, `limb_stride == 2`, the copy offsets
`[0, 9]`, the load/store step lists, and that both the plan decoder and the
answer gate accept. A separate `a_malformed_unrolled_copy_is_refused` adds the
negative (disagreeing `mul` register and a three-step gap).

## 5. Mutation-acceptance count (honest correction)

The prior receipt `research/receipts/xcii364-mutation-acceptance.md` reports
**5 / 7**. It was not edited (out of the allowed file set), so this receipt
records the correction and the reason.

- Variant 7 (partial unrolling) was a **false rejection**: the fixture's
  zero-trip target was inconsistent and the decoder's contract was exactly one
  window per back edge.
- With the fixture corrected (zero-trip target = return move) and the decoder
  extended to `k` guarded copies, the transformation is established as
  semantics-preserving for every trip count, and it is **accepted**.
- Keeping the **same seven transformations** (no variants removed, none added
  to that sample), the corrected count is **6 / 7 = 85.7 %**. The denominator is
  unchanged at 7; the numerator rises by one because a previously miscounted
  false rejection is now a valid acceptance. This is a correction, not
  inflation: the same seven streams are counted, and the one rejection that
  remains is variant 6 (compare-operand swap + inverted branch), still a
  contract boundary.

The new generated-stream suite is reported **separately** and is **not** folded
into the mutation-acceptance rate (it is a decoder-shape suite, and the
`montredc` stream models complete windows):

- 9 generated streams: 4 accepted (the `k = 1` identity regression, `k = 2` and
  `k = 4` guarded `muladd`, and `k = 2` inner-window `montredc`), 5 malformed
  streams refused (wrong stride, wrong register, misaligned `muladd`; disagreeing
  and misaligned `montredc`).
- Of the valid unrolls, the `muladd` `k = 2` and `k = 4` guarded streams are
  claimed **semantics-preserving for all trip counts**; the `montredc` `k = 2`
  stream is a **complete-window shape analogue** (no guard/remainder), not a
  claimed arbitrary-trip-count transform.

Broken-mutant refusals are unchanged: the in-module refusal suite still passes
in full (the run below includes all of it), and the five new malformed generated
streams are additional negative evidence, not part of the acceptance numerator.

## 6. Task 4 — pinned Go ARM64 / `math/big` `loop4`

The pinned sources were inspected under the git-ignored `.bench/` tree:

- `.bench/goasm-arm64/nat_arm64.s` (`addMulVVWx`, lines 30–65) is a **4-word
  block loop**, but its step uses a **register multiplier** (`MUL R6, R3, R14`)
  and pair loads/stores (`LDP`/`STP`), not the immediate-seeded `mul` plus
  indexed `qword ptr` limb load/store that `decode_muladd_const` recognises.
  The decoded form is also visible in `.bench/goasm-arm64/dis_all.txt` (e.g.
  `MUL R6, R3, R14`, `ADCS R14, R10, R10`, `STP.P`).
- `.bench/goasm/nat_amd64.s` is a fully unrolled ADX `addMulVVW` with
  `MULQ SI` (register multiplier) and no back edge, again a different primitive.

Transcribing either stream would test a different arithmetic shape, not a
semantics-preserving variant of these two decoders. Therefore no pinned Go
stream is added as an acceptance test; the **synthetic guarded `muladd` stream is
the analogue** used here. Teaching the decoder the register-multiplier / LDP-STP
/ Go-ABI shapes is the next item (T11.59.7.1's “then Go `math/big` `loop4`, ARM64
four-word windows and SLOTHY output”), not this one.

## 7. Commands run (verbatim results)

All runs went through `tools/cap.sh 8G --` (AGENTS §7a). `free -g` at receipt
time: total 125, **available 111 GB**; project volume **120 G free** (91 % used).
The cap did not fire; the largest `max_process_vmhwm_kb` on a run (the initial
test build, `cargo test --no-run`) was `3171636` (~3.0 GiB), under 8 G.

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 143 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s
cap.sh: group=4108501 rc=0 sampled_group_peak_rss_kb=25112 max_process_vmhwm_kb=26728
```

```
$ tools/cap.sh 8G -- cargo test --offline --lib arith_derive
...
test result: ok. 125 passed; 0 failed; 0 ignored; 0 measured; 537 filtered out; finished in 0.02s
cap.sh: group=4108697 rc=0 sampled_group_peak_rss_kb=46232 max_process_vmhwm_kb=25988
```

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii364_mont_discovery
running 13 tests
test a_symbolic_weighted_atom_is_not_a_ghost_product ... ok
test a_misaligned_unrolled_montredc_window_is_refused ... ok
test a_disagreeing_unrolled_montredc_window_is_refused ... ok
test the_outer_pass_is_not_part_of_the_inner_fold ... ok
test the_weighted_sum_introduction_would_close_the_constructed_residual ... ok
test the_unrolled_inner_montredc_window_decodes_with_k_two ... ok
test the_composed_inner_relation_is_not_a_unit_ratio_front ... ok
test the_decoded_montredc_fold_uses_only_the_ratio_b_carry_rule ... ok
test the_decoded_montredc_inner_recurrence_folds_positionally ... ok
test the_factoring_and_ratio_b_outer_sum_yield_the_candidate ... ok
test the_fold_consuming_outer_composition_forms_and_a_candidate_is_sought ... ok
test the_weighted_sum_ghost_applies_to_the_real_decoded_madd_chain ... ok
test the_montredc_plan_decodes_and_names_the_weighted_structure ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=4108880 rc=0 sampled_group_peak_rss_kb=273600 max_process_vmhwm_kb=251136
```

```
$ git --no-pager diff --stat
src/tools/arith_derive/eliminate.rs | 1149 ++++++++++++++++++++++++++++++++++++++++---------------
 tests/tools_arith_derive.rs         |  193 ++++++++++
 tests/xcii364_mont_discovery.rs     |  156 ++++++++
 3 files changed, 1187 insertions(+), 311 deletions(-)
```

`cargo fmt --check` reports no diff in the three touched files (the tree has
pre-existing formatting diffs in unrelated `src/bin/*` files, which were not
touched).

Test counts: `eliminate.rs` **66** `#[test]`; `tests/tools_arith_derive.rs`
**143**; `tests/xcii364_mont_discovery.rs` **13**.

## 8. Honest scope and follow-ups

- **Recognition only.** The plan exposes `unroll_factor`, `copy_offsets`,
  `copy_load_steps` / `copy_store_steps` and `limb_stride`, but the downstream
  emitter (`src/tools/emit.rs`) still renders the `k = 1` invariant and tactic;
  no sealed target was rebuilt or changed. Emitting a `B^k` invariant is a
  separate, proof-bearing change.
- **Step streams, not compiled binaries.** Acceptance means the decoder recovered
  the documented roles from a decoded `Step` slice. It is not a claim that a
  particular object's machine code is equivalent to another object, nor that HOL
  accepted a transformed binary.
- **`montredc` `k = 2` is a complete-window analogue.** The generated stream
  duplicates the inner window without a guard/remainder; it demonstrates the
  decoder's `k` and `B^k` contract, not arbitrary-trip-count semantic
  preservation. The guarded `muladd` fixture is the one claimed
  semantics-preserving for all `n`.
- **Old count left in place.** `research/receipts/xcii364-mutation-acceptance.md`
  and `research/CLAIMS.md` still say `5 / 7`; they are outside this task's allowed
  edits. This receipt supersedes that line with `6 / 7` and the reason above.
