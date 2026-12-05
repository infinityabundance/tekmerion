# XCII.109 — make the derived recurrence a correct inference step (T11.17.1, T11.17.3, T11.17.4)

**Task.** The derivation layer (`src/tools/arith_derive.rs`) was a typed *constructor*,
not yet a correct *inference step*. Three concrete defects were fixed, each with a
failing test first:

1. `lift_step` silently reduced several carry-threading writers to the first one
   (T11.17.1).
2. `StepEquation::sum` dropped the initial carry, i.e. it assumed `c_0 = 0` without
   an initialisation obligation (T11.17.3).
3. A borrow-mask materialisation was recognised from mnemonic metadata alone, so
   `sbb rax,rbx` was mistaken for `sbb rax,rax` (T11.17.4).

**Outcome.** Two writers with distinct destinations are now a typed refusal; the
initial boundary term is retained in the IR and only omitted when established zero;
mask recognition requires destination/source operand equality after normalisation
and a reaching definition. The three new assertions fail on the committed slice and
pass after the change. All six anchors are **byte-identical**. `cargo test --offline`
is green and clippy is clean. The ledger is untouched at 253 accepted. T11.17.2 and
T11.17.5 remain open, with the reasons stated in §7.

---

## 1. Environment and memory

`free -g` before the runs (recorded, as required):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39           9           1          75          85
Swap:            125           0         125
```

Cap used: `12G` (available 85 G ≥ 3 × cap). Disk: 168 G available on the project
volume (≥ 3 GB required). Every build/test/clippy/emit command below ran through
`tools/cap.sh`; no proof was rebuilt; no network.

```
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  168G  87% /mnt/1tb_kingston
```

---

## 2. T11.17.1 — ambiguity must be refused

With `adcs x4,x4,x8; adcs x5,x5,x9` both instructions read and write the carry and
write a destination, so the old "first suitable instruction" scan returned the
first and silently discarded the second. The fix collects the carry-threading
writers, and if they write **more than one distinct destination register** it
returns `LiftRefusal::AmbiguousCarryWriter { candidates }`. Writers that share a
destination are a chain, and the last one is taken as the reaching definition.

Test `two_independent_carry_writers_are_not_reduced_to_one` — before the fix (actual
panic):

```
---- two_independent_carry_writers_are_not_reduced_to_one stdout ----
thread 'two_independent_carry_writers_are_not_reduced_to_one' panicked at tests/tools_arith_derive.rs:232:25:
two independent carry writers must be refused, not reduced to one: lifted StepEquation { arch: Arm, form: Add, result: "x4", left: "x4", right: "x8", carry_in: CarryTerm { register: "CF", encoding: BooleanFlag }, carry_out: CarryTerm { register: "CF", encoding: BooleanFlag }, word: None }
```

After the fix the same test passes (the refusal is `AmbiguousCarryWriter { candidates: 2 }`).

The conflicting-form case is still reported first: `adcs; sbcs` returns
`AmbiguousForm { candidates: 2 }` (the existing tests are unchanged).

---

## 3. T11.17.3 — keep the initial carry

The general telescoped relation is `Z_i + B^i c_i = A_i + D_i + c_0`
(`B^i b_i + A_i = Z_i + B_i + c_0` for subtraction). The new
`InitialCarry::{Zero, Unestablished}` is carried into
`StepEquation::sum_with_initial`; `Unestablished` appends `Atom::InitialCarry`,
rendered `c_0`, to the right side. `sum`, `sum_word` and `sum_with` delegate with
`InitialCarry::Zero`, so the call sites in `src/tools/emit.rs` are untouched and the
anchors' rendering is unchanged. The initial carry is a pre-state value, so it is
rendered symbolically rather than through the current state `s`.

To observe a *failing assertion* rather than a compile error, the `sum_with_initial`
signature was first added returning the old `c_0`-dropped term; the test then failed
against that placeholder, and the retained-term append was added.

Test `an_unproved_initial_carry_is_retained` — before the fix (actual panic):

```
---- an_unproved_initial_carry_is_retained stdout ----
thread 'an_unproved_initial_carry_is_retained' panicked at tests/tools_arith_derive.rs:253:5:
the unproved initial carry must be retained: 2 EXP (64 * (i)) * bitval(read CF s) + bignum_from_memory(z,i) s = lowdigits a (i) + lowdigits b (i)
```

Test `a_proved_zero_initial_carry_is_omitted` (the anchor-preserving path) passes in
both runs: `InitialCarry::Zero` renders exactly `equation.sum(...)`, with no `c_0`.

---

## 4. T11.17.4 — mask materialisation needs operand equality

`self_carry_materialisation` only says the *form* can copy the carry into its
destination; the decoded operands decide whether it does. The new
`mask_materialisation` requires every value source to be the same register as the
destination (after `hol_register` normalisation) **and** the instruction to be the
reaching definition of that register within the decoded body (no later modelled
write). `sbb rax,rax` is `-CF`, the all-ones mask; `sbb rax,rbx` is an ordinary
subtraction. If the two cannot be distinguished, the function returns `None`
(refusal), never a mask.

Test `sbb_r_other_is_a_subtraction_not_a_mask` — before the fix (actual panic):

```
---- sbb_r_other_is_a_subtraction_not_a_mask stdout ----
thread 'sbb_r_other_is_a_subtraction_not_a_mask' panicked at tests/tools_arith_derive.rs:307:5:
sbb rax,rbx computes a subtraction, not a borrow mask: Some(CarryTerm { register: "RAX", encoding: MaskThenNegate { width: 64 } })
```

Test `sbb_r_r_materialises_a_mask` passes in both runs: the mask is still
`MaskThenNegate { width: 64 }`.

---

## 5. Non-regression

### 5.1 Full test suite

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
...
test result: ok. 429 passed; 0 failed; 0 ignored; ...   (lib unit tests, incl. the module tests)
test result: ok. 10 passed; 0 failed; ...               (tests/tools_arith_derive.rs)
test result: ok. 1 passed; 0 failed; ...                (arm_answers_are_byte_identical)
test result: ok. 1 passed; 0 failed; ...                (x86_answers_are_byte_identical)
...
   Doc-tests tekmerion
test result: ok. 4 passed; 0 failed; 1 ignored; ...
cap.sh: group=913103 rc=0 sampled_group_peak_rss_kb=3862788 max_process_vmhwm_kb=1427888
```

Every test binary reports `ok`; no test failed. `accepted_count_matches_the_verdict_csvs`
(`tests/axis_a_ledger.rs`) still asserts exactly **253** `official_accepted` rows and
passed. The emitter fixture tests (`arm_answers_are_byte_identical`,
`x86_answers_are_byte_identical`) compare the 18 ARM + 9 x86 tracked answers byte for
byte and passed, so no accepted family changed.

### 5.2 Anchor emissions

`emit` and `emit_x86` rebuilt, then all six anchors re-emitted from `.bench` to
`.bench/xcii109/anchors/`:

```
$ sha256sum .bench/xcii109/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt                                        (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt                                        (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86.bignum_add.BIGNUM_ADD_CORRECT.txt              (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86.bignum_sub.BIGNUM_SUB_CORRECT.txt              (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT.txt      (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT.txt      (377206 B)
```

All six match the expected identities and byte counts (`fec6d538…` 376129,
`74f29f03…` 376644, `04a6a56e…` 372319, `674d3ed9…` 376452, `9e5fe2d5…` 373177,
`035e1634…` 377206). No accepted emission changed.

### 5.3 Clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.51s
cap.sh: group=925951 rc=0 sampled_group_peak_rss_kb=1264660 max_process_vmhwm_kb=615480
```

---

## 6. Diff

```
 src/tools/arith_derive.rs   | 181 +++++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 tests/tools_arith_derive.rs |  98 ++++++++++++++++++++++++++++++++++-
```

`src/tools/proof_ir.rs` and `src/tools/emit.rs` were **not** changed: the IR already
carried `CarryEncoding`, and the renderer's default path is `InitialCarry::Zero`, so
the anchor call sites need no new argument. Documentation-only edits landed in
`TODO.md` (T11.17.1/.3/.4 closed; .2/.5 left open with reasons) and `CHANGELOG.md`
(`[Unreleased]`).

---

## 7. What remains unverified

The recurrence still has **no independent derivation certificate** (T11.17.5): the
code shows that the decoded instructions imply the step equation, that the weighted
sum telescopes, and that the surviving boundary terms are as rendered, but nothing
independently *checks* (a) instruction ⇒ recurrence, (b) weighted sum, (c) interior
cancellation, (d) initialisation and range side conditions, and (e) final relation ⇒
specification. Only the final HOL proof is currently certified; the intermediate
construction is still an unchecked constructor. Separately, the operand-to-array link
(T11.17.2) remains **caller-supplied**: `sum_with`/`sum` receive an `Arrays { a, b, z }`
mapping and nothing establishes that the decoded registers came from those arrays
through the memory-load → versioned register → arithmetic transition → destination
store (SSA) chain, so a swapped `a`/`b` mapping is not yet refused. The new
`InitialCarry` flag is likewise supplied by the caller; the six anchors pass
`Zero` because their closes establish the zero initial carry, but the establishment
itself is not yet derived from the initialisation obligation inside this module.
