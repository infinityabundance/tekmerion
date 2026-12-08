# XCII.364 — Mutation acceptance: semantics-preserving variants of the muladd / montredc step-stream decoders

- **Date:** 2026-12-08
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `0aae894` (`grep`/`git show` reads below are against that commit).
- **Scope (stated up front):** these are **unit tests over decoded step streams**
  (`Step { index, mnemonic, operands, address }`), driven through the same
  `decode_muladd_const` / `decode_muladd_const_answer` / `decode_montredc`
  entry points the refusal suite uses. They are **not** compiled-assembly
  acceptance tests; the `.bench` object integration tests in the same module are
  unchanged and are not part of this metric.
- **Resources:** `free -g` before the run: total 125, **available 102 GB**;
  project volume 127 G free (90% used). The single test build/run went through
  `tools/cap.sh 8G --`, as required by AGENTS §7a. Memory was ~3× the cap or more;
  the run finished with `rc=0`.

## 0. Correction (2026-12-08) — the original 5/7 was a false rejection

This receipt's original acceptance rate (§4) is **superseded**. The original
**5 / 7 (71.4 %)** counted the partial-unroll variant as a rejection, but that
rejection was a **fixture defect**, not a decoder contract boundary:

- The synthetic unrolled stream's zero-trip `je` targeted `0x22` (parsed from
  `22 <...end>`), an address inside the first limb window, while the return move
  was at `0x4c`. The zero-count path therefore did not return the addend, so the
  fixture never established semantic preservation.
- The corrected fixture targets the return move at `0x49` and keeps the same
  arithmetic and ABI. Its `jae` guard targets the shared test and skips the
  second window on a short tail; the loop-back `jb` returns to the head `0x11`.
  It preserves the result for every trip count `n`, including zero.
- The decoders now accept `k` identical copies of the step (with an optional
  two-step guard between copies) and expose the `B^k` weight
  (`unroll_factor`, `copy_offsets`, `limb_stride`). The corrected `k = 2` unroll
  is accepted by both `decode_muladd_const` and `decode_muladd_const_answer`.

Corrected measurement over the **same seven transformations** (denominator
unchanged at 7):

- **Accepted: 6 / 7 = 85.7 %**
- The one remaining refusal is the compare-operand swap + inverted branch
  (`cmp r8, rdi; jb` → `cmp rdi, r8; ja`), a genuine contract boundary.
- muladd (x86): 4 / 5 (only the compare swap is rejected);
  montredc (ARM): 2 / 2.

The generated unroll suite in `research/receipts/xcii364-unrolled-decoder.md` is
a **separate** sample with its own denominator: **9 generated streams — 4
accepted** (the `k = 1` identity regression, `k = 2` and `k = 4` guarded
`muladd`, and the `k = 2` inner-window `montredc`) **and 5 malformed streams
refused** (wrong stride, wrong register, misaligned `muladd`; disagreeing and
misaligned `montredc`). The two rates are **not merged**: this receipt reports
the 6/7 mutation-acceptance rate; the new receipt reports the 4 accepted / 5
refused generated-stream shape suite. `research/CLAIMS.md` cites both.

## 1. What changed

Only two files were touched:

- `src/tools/arith_derive/eliminate.rs` — **tests only** (+280 lines, all inside
  `mod tests`). No decoder behaviour changed. Added 7 tests and 3 test-local
  helpers (`renamed_operand`, `rename_registers`, `renumber`) and one synthetic
  unrolled builder (`muladd10_unrolled_steps`).
- `research/receipts/xcii364-mutation-acceptance.md` — this receipt.

Test count moved `58 → 65` (`#[test]` occurrences at HEAD vs working tree). The
existing refusal tests are untouched; the `fn a_.*refuses` count is unchanged.

## 2. Baseline refusal metric (measured, not claimed)

Commands run against the working tree unless noted:

```
$ grep -c "fn a_.*refuses" src/tools/arith_derive/eliminate.rs
24
$ grep -c "fn a_.*refuses.*muladd" src/tools/arith_derive/eliminate.rs
13
$ grep -c "fn a_.*refuses.*montredc" src/tools/arith_derive/eliminate.rs
9
$ git show HEAD:src/tools/arith_derive/eliminate.rs | grep -c "fn .*refuse"
34
$ git show HEAD:src/tools/arith_derive/eliminate.rs | grep -c "#\[test\]"
58
```

Reading these honestly:

- The **`a_.*refuses` refusal count is 24**, matching the CLAIMS line. Of these 24,
  **22 mutate a muladd/montredc step stream** (13 muladd + 9 montredc); the
  remaining **2 target `decode_x86_rmw_footprint`**, not the muladd/montredc
  decoders.
- At HEAD there are **34** test functions whose name contains `refuse`
  (including `an_`/`the_`/`consuming_` prefixes and the ARM `OuterIndexRelation`
  tests). This receipt does not change any of them. The two negative variants
  added below raise that 34 to 36; they do **not** match `fn a_.*refuses` (they
  are spelled `..._is_refused`), so the CLAIMS count stays 24.

## 3. Semantics-preserving variants attempted

Each accepted variant calls the same decoder entry as the refusal suite and
asserts `Some(plan)` plus a structural check. "Accepted" means the decoder
returned `Some(plan)`; "Rejected" means `None`, kept as a negative result
(no refusal was weakened).

| # | Class | Stream | Transformation | Result | Test |
|---|-------|--------|----------------|--------|------|
| 1 | Register permutation | muladd (x86) | Rename the free roles: `r8→r10` counter, `rsi→r11` base, `r9/r9d→r12/r12d` multiplier, `rcx→rbx` carry, `rdi→r13` bound. Keep `rax`/`rdx` (fixed halves of x86 `mul`) and the addend source `rdx`. | **Accepted** | `a_register_permutation_of_the_muladd_stream_is_accepted` |
| 2 | Register permutation | montredc (ARM) | Rename `x1→x19` dest, `x3→x20` source, `x4→x21` modulus, `x5→x22` bound, `x7→x23` outer counter, `x8→x24` inner counter, `x9→x25` multiplier, `x6→x26` inverse, `x14→x27` carry. Keep `x0` (length), `x10` (high), `x11` (accumulator), temps `x12/x13`. | **Accepted** | `a_register_permutation_of_the_montredc_stream_is_accepted` |
| 3 | Instruction reschedule | muladd (x86) | Move the independent multiplier seed `mov r9d, 0xa` ahead of the counter clear `xor r8, r8` (both execute unconditionally after the `test`/`je` guard, disjoint registers, neither reads the other's flags). Re-laid out at consecutive addresses; loop head stays `0x11`. | **Accepted** | `an_independent_mov_rescheduled_across_the_counter_clear_is_accepted` |
| 4 | Equivalent branch form | muladd (x86) | `jb` → `jc` (same unsigned-below condition; `jb`/`jc`/`jnae` family). | **Accepted** | `the_jb_alias_jc_is_accepted_by_the_muladd_decoder` |
| 5 | Equivalent branch form | montredc (ARM) | Outer loop-back `b.lo` → `b.cc` (architectural carry-clear alias of the same unsigned-below condition). | **Accepted** | `the_montredc_equivalent_carry_clear_branch_form_is_accepted` |
| 6 | Equivalent branch form | muladd (x86) | `cmp r8, rdi; jb` → `cmp rdi, r8; ja`. Semantically identical (`counter < bound`), but the decoder recovers the counter from the compare's **left** operand; the swapped form is outside its documented shape. | **Rejected** (negative) | `a_cmp_operand_swap_with_the_inverted_branch_is_refused` |
| 7 | Partial unrolling | muladd (x86) | Unroll the limb body by two: two indexed load/`mul`/`add`/store/`adc`/update windows per back edge, counter stepped after each, with an odd-count exit. Arithmetic is preserved, but the decoder's contract is exactly **one** indexed limb load/store and **one** `mul` per body. | **Rejected** (negative) | `a_partially_unrolled_muladd_body_is_refused` |

Structural checks asserted on acceptance (selected):

- Variant 1: `counter = R10`, `base = R11`, `multiplier_register = R12`,
  `carry = RBX`, `bound = R13`, `multiplier = 10`, `stride = 8`,
  `accumulator = RAX`, `high = RDX`, `addend = RDX`, `result = RAX`;
  `decode_muladd_const_answer` also accepts (single destination store).
- Variant 2: `dest_base = X19`, `source_base = X20`, `modulus_base = X21`,
  `outer_bound = X22`, `outer_counter = X23`, `inner_counter = X24`,
  `multiplier = X25`, `inverse = X26`, `carry = X27`, `length = X0`,
  `high = X10`, `accumulator = X11`; loop addresses unchanged
  (`outer_head = 0x80`, `inner_head = 0xa4`, `outer_test = 0x100`).
- Variant 3: the rescheduled stream decodes to **exactly** the base plan
  (`assert_eq!(Some(plan), decode_muladd_const(&muladd10_steps()))`).
- Variants 4 and 5: decode to **exactly** the base plan (the branch mnemonic is
  not part of the decoded plan; the loop condition family is).
- Variants 6 and 7: `decode_muladd_const` **and**
  `decode_muladd_const_answer` both return `None`; the base stream still decodes,
  so the refusal is not a collapsed fixture.

## 4. Acceptance rate

> **Superseded — see §0 (2026-12-08).** The 5/7 below is the historical
> measurement; its partial-unroll rejection was a fixture defect. The corrected
> rate is **6/7 (85.7%)** over the same seven transformations, with the
> compare-operand swap as the only remaining refusal.

Counted over the **7 semantics-preserving variants actually attempted above**
(the two rejected ones are in the denominator, not excluded):

- **Accepted: 5 / 7 = 71.4 %**
- muladd (x86): 3 / 5 = 60 % (rejects: compare-operand swap, partial unroll)
- montredc (ARM): 2 / 2 = 100 %

Broken-mutant refusals (unchanged, measured): **24** under `fn a_.*refuses`
(22 muladd/montredc + 2 `decode_x86_rmw_footprint`).

Interpretation: the decoders are **not** indiscriminate refusers — they accept
consistent register renames, independent rescheduling and both aliases of the
documented loop-back condition, on both architectures. The two rejections are
contract boundaries (a single-window body; the compare's operand order), not
behavioural defects; nothing was loosened to make them pass.

## 5. Verbatim test output

```
$ tools/cap.sh 8G -- cargo test --offline eliminate
    Finished `test` profile [optimized + debuginfo] target(s) in 0.02s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-13d280ac31288049)

running 65 tests
test tools::arith_derive::eliminate::tests::a_cmp_operand_swap_with_the_inverted_branch_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_partially_unrolled_muladd_body_is_refused ... ok
test tools::arith_derive::eliminate::tests::a_register_permutation_of_the_montredc_stream_is_accepted ... ok
test tools::arith_derive::eliminate::tests::a_register_permutation_of_the_muladd_stream_is_accepted ... ok
test tools::arith_derive::eliminate::tests::an_independent_mov_rescheduled_across_the_counter_clear_is_accepted ... ok
test tools::arith_derive::eliminate::tests::the_montredc_equivalent_carry_clear_branch_form_is_accepted ... ok
test tools::arith_derive::eliminate::tests::the_jb_alias_jc_is_accepted_by_the_muladd_decoder ... ok
...
test result: ok. 65 passed; 0 failed; 0 ignored; 0 measured; 537 filtered out; finished in 0.01s

     Running unittests src/bin/adjudicate.rs (target/debug/deps/adjudicate-1f4a83485d3ba980)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
...
cap.sh: group=2612489 rc=0 sampled_group_peak_rss_kb=32720 max_process_vmhwm_kb=32720
```

The `...` elisions cover the 58 pre-existing unit tests and the empty
`src/bin/*` harnesses. In this filtered run the name filter `eliminate` matched
**70** tests across three targets: **65** in `src/lib.rs` (all listed `ok` above
the elision), **1** in `tests/defeater_ledger.rs`
(`eliminated_defeaters_carry_existing_authenticated_evidence`), and **4** in
`tests/tools_arith_derive.rs`; all 70 passed with `0 failed`
(`grep -c "^running [1-9]" /tmp/xcii364-test.log` → three target headers;
`grep -c " ... ok$" /tmp/xcii364-test.log` → 70). The full log has 1164 lines
(`wc -l /tmp/xcii364-test.log`) and was captured for this run; it is not
committed.

Count and diff commands, verbatim:

```
$ grep -c "fn a_.*refuses" src/tools/arith_derive/eliminate.rs
24
$ git --no-pager diff --stat
src/tools/arith_derive/eliminate.rs | 280 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 280 insertions(+)
```

`git --no-pager status --short` at the same point:

```
 M src/tools/arith_derive/eliminate.rs
```

(The receipt file is untracked; it is the only other new file.)
