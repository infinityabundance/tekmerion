# XCII.211 — the `madd` inner operand pointers (T11.32.2 / T11.34.4)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `0037093` (`XCII.210: goal 0 is unprovable from its own invariant — the X14/X15 pointer components are missing`)
- Predecessor: `research/receipts/xcii210-body.md`
- Deliverable: extend the generated inner invariant with the decoded operand
  pointer components, derive them from the decoded `add`/`lsl`/`sub`/`ldr`
  address expressions (not from the reference proof), refuse an undecodable
  shape, and measure goal 0 with at most two 6 GB captures.
- **Result, in one line:** the shared renderer now emits both pointer facts
  (`read X14 s = word_add (word x) (…stop − progress…)` and the `X15`
  successor form) from decoded components, with a refusal for every shape it
  cannot decode; `cargo test --offline` (138 suites) and clippy are green. **One
  capture was run: the emitted artifact is byte-identical to the sealed
  XCII.209 artifact `5da4ab88…` (415391 B) and the residual is unchanged
  (`Residual`, 3 subgoals, snapshot `e9ac81a6…`). The pointer facts do not
  appear in the captured hypotheses because the runtime role map built by
  `src/tools/emit.rs` (outside this brief's write set) does not attach the
  decoded components; goal 0 did not close.** The exact one-place wiring and
  why it is out of scope are in §6.

## 1. Resources (`AGENTS.md` §7a)

At the start of the task:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          21          92           0          12         103
Swap:            125          31          93
$ cat /proc/pressure/memory
some avg10=0.41 avg60=1.66 avg300=1.07 total=1092055877
full avg10=0.41 avg60=1.63 avg300=1.04 total=1081735325
```

Immediately before the capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          18          83           0          23         106
Swap:            125          35          89
$ cat /proc/pressure/memory
some avg10=0.48 avg60=1.30 avg300=0.91 total=1096527620
full avg10=0.46 avg60=1.26 avg300=0.88 total=1086078971
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  152G  89% /mnt/1tb_kingston
$ tools/mem_guard.sh build
mem_guard: available_gb=106 full_avg10=0.46 class=build class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=106 full_avg10=0.46 class=custom class_cap_gb=6 recommended_gb=32 chosen_gb=6 verdict=allow reason=ok
```

Available memory (106 GB) is far above `3 × 6G`; disk had 152 GB free. One
capture ran under a 6 GB per-process cap, one at a time, no other proof build
running.

## 2. What was recognised from the decoded addresses

The decoded inner body (`tests/xcii211_pointers.rs::madd_slice`, the real
s2n-bignum `arm/generic/bignum_madd.S` slice) computes the two operand addresses
in the outer body before the inner head:

```
  20: add x11, x9, #0x1        ; x11 = k + 1
  24: cmp x11, x2              ; against m
  28: csel x12, x11, x2, lo    ; x12 = MIN (k + 1) m      (the diagonal stop)
  2c: subs x11, x11, x4        ; k + 1 - n
  30: csel x11, x11, xzr, hs   ; x11 = (k + 1) - n        (num-saturating: the diagonal start)
  34: subs x10, x12, x11       ; x10 = stop - start       (the inner count / extent)
  38: b.ls <innerend>
  3c: lsl x14, x11, #3         ; x14 = 8 * start
  40: add x14, x14, x3         ; x14 = x3 + 8 * start
  44: sub x15, x9, x12         ; x15 = k - stop
  48: lsl x15, x15, #3
  4c: add x15, x15, x5         ; x15 = x5 + 8 * (k - stop)
  50: ldr x11, [x14], #0x8     ; post-increment by one limb
  54: ldr x12, [x15, x10, lsl #3]   ; index by the inner counter
```

`derive_pointer_components(steps, plan, roles, inner_counter)` (in
`src/tools/arith_derive/positional.rs`) reads exactly this:

1. the setup region is the plan's decoded `[outer_head, inner_head)` and the
   loads are `[inner_head, inner_test]`; the head/test offsets come from
   `plan.outer_head`, `plan.inner_head`, `plan.inner_test`;
2. an affine tracker over the setup recognises `add Rd,Rs,#imm`,
   `sub(s) Rd,Rs,Rt`, `lsl`, `mov`, and the two selector idioms
   `csel Rd,Rsucc,Rm,lo` (the decoded stop, because `Rm` is the register whose
   `RegisterRole::Bound` value is `word m`) and `csel Rd,Rd,xzr,hs` after
   `subs Rd,Rsucc,Rn` (the decoded start, because `Rn` holds `word n`);
3. the outer counter token is the role map's `RegisterRole::Counter` token, the
   `m`/`n` bound tokens are the `Bound` roles, and the array tokens are the
   `ArrayRole` keys — no register number is spelled;
4. for a post-indexed `ldr [Rn], #imm` the component is
   `PointerOffset::StopMinusProgress` (the pointer advances one limb per pass
   from the decoded start, and `start + extent = stop`, so at remaining count
   `p` its limb is `stop - p`); `imm` must equal one element (8 B) and the
   scaled index must be the decoded start;
5. for an indexed `ldr [Rn, Ri, lsl #k]` the component is
   `PointerOffset::SuccessorMinusStop` with `adjust = -1` (`outer - stop` can be
   one limb below the base when the stop is the counter's successor, so the fact
   is stated in word arithmetic), `Ri` must be the decoded inner counter and
   `1 << k` must equal one element;
6. anything else — a lost stop, a stride that is not one limb, an unscaled or
   differently-indexed load, a load whose base no setup produced, not exactly
   two operand loads — returns
   `LoweringRefusal::UnderivablePointer { detail }`; no fact is invented.

The derived components for the decoded madd are
`X14 / base x3 / StopMinusProgress / adjust 0 / no load index` and
`X15 / base x5 / SuccessorMinusStop / adjust -1 / load index x10`
(`tests/xcii211_pointers.rs::the_pointer_components_are_derived_from_the_decoded_address_modes`,
which pins every field). The specification also pins derivation, not copying:
renaming `x14→x20`, `x15→x21` throughout the decoded slice yields `X20`/`X21`
and no reference name survives, and moving the decoded base `add x14,x14,x3` to
`x5` moves the fact to `word y`
(`the_pointer_derivation_follows_the_decoded_registers`).

## 3. The generated inner invariant (actual output)

Temporary `println!` added to
`the_pointer_components_are_derived_from_the_decoded_address_modes`, run, then
removed (the tree's test is green with the print gone, §7):

```
$ cargo test --offline --test xcii211_pointers the_pointer_components_are_derived -- --nocapture > .bench/xcii211/probe/invariant.txt
$ sed -n '/INVARIANT_TEXT/,/^test /p' .bench/xcii211/probe/invariant.txt
```

Verbatim (the added pointer components are the `(read X14 s = … /\ read X15 s =
…)` conjunct inside `P`):

```
INVARIANT_TEXT = (* inner accumulator recursion over the decoded diagonal b - a = (MIN (i + 1) m) - ((i + 1) - n); operands x[a+j], y[i-a-j] with a = (i + 1) - n summed below; the invariant is the pair `P /\ Q` the P* rule requires, with the counter carried in P; operand pointers X14, X15 (the counter-indexed load adds `X10`) derived from the decoded address modes *)
ENSURES_WHILE_PADOWN_TAC `(MIN (i + 1) m) - ((i + 1) - n):num` `0`
  `pc + 0x50` `pc + 0x70`
  `\p1:num s. ((read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory(word x,m) s = a /\ bignum_from_memory(word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64*h0 + l0) + bignum_from_memory(word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k | k < N} (\k. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((val (read X9 s) + 1) - n) + k)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((val (read X9 s) - (((val (read X9 s) + 1) - n) + k))))))) s)))) /\ c < 2 EXP (64 * p)) /\ (val (read X6 s) + 2 EXP 64*val (read X7 s) + 2 EXP (2 * 64)*val (read X8 s) = 2 EXP 64*h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * (i))))) s) + nsum {j | j < ((MIN (i + 1) m) - ((i + 1) - n)) - (p1)} (\j. (val (read (memory :> bytes64 (word_add (word x) (word (8 * ((((i + 1) - n) + j)))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * ((i - (((i + 1) - n) + j))))))) s)))) /\ ((p1 <= (MIN (i + 1) m) - ((i + 1) - n))) /\ ((h0 < 2 EXP 64) /\ (l0 < 2 EXP 64)) /\ (read X14 s = word_add (word x) (word (8 * ((MIN (i + 1) m) - (p1)))) /\ read X15 s = word_add (word y) (word (8 * (((i) + 1) - (MIN (i + 1) m)) + (2 EXP 64 - 8)))) /\ (read X10 s = word p1)) /\ ((read ZF s <=> p1 = 0))`
```

The `X15` shape coincides with the reference proof's
`.bench/s2n-bignum/arm/proofs/bignum_madd.ml:369` line; that line is cited here
only as a **confirmation after** the derivation above, which reads the decoded
`sub x15, x9, x12; lsl; add x15, x15, x5` and the `ldr [x15, x10, lsl #3]`
address mode. The `X14` fact is the derivation's own (`stop − progress` in the
rule's PADOWN binder, which is not the reference's PAUP `8 * i` form).

## 4. The capture (one run, verbatim)

```
$ tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 6G --timeout 1800 --workdir .bench/xcii211/final
=== emitter ===
$ emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/xcii211/final/emitted.tactic
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=33572 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=33572 outer_composed=true summed=["X10"]
wrote /mnt/1tb_kingston/Tekmerion/.bench/xcii211/final/emitted.tactic mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=415391
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii211/final/emitted.tactic bytes=415391 sha256=5da4ab8864626ad2a1f707e5596f6b2e50c72a4903b45cabc1afe38922297ce0
manifest=library closure=complete hashed=6 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_library=complete
manifest=kernel closure=complete hashed=4 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_kernel=complete
manifest=execution closure=open hashed=13 unhashed=3 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_execution=open
unhashed=findlib-stdlib-interfaces:/mnt/1tb_kingston/Tekmerion/.bench/hol-light/_opam/lib/ocaml
unhashed=system-linker:/usr/bin/ld
unhashed=system-libc
CAPTURE_PROBLEM_ID=3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd
CAPTURE_ATTEMPT_ID=d2eb55621d51180db2a0a18a16ab94559b23c1852d00494c775746a3747e790c
=== capture exit rc=0 ===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"d2eb55621d51180db2a0a18a16ab94559b23c1852d00494c775746a3747e790c","subgoals":3,"snapshot_sha256":"e9ac81a616c20f56e2da89a15aec4b3dc013f00b909088041425753423b8ca1a","snapshot_bytes":9762,"verified_close":false}
EMITTED_SUBGOALS=3
cap.sh: group=1940140 rc=20 sampled_group_peak_rss_kb=122920 max_process_vmhwm_kb=116856
```

One capture was run, not two: the artifact is byte-identical to the sealed
XCII.209 artifact (`5da4ab88…`, 415391 B) and the snapshot is byte-identical to
XCII.210's capture 1 (`e9ac81a6…`, 9762 B), so a second run could only repeat
this result. `rc=20` is the driver reporting `Residual`; the cap did not fire
(`max_process_vmhwm_kb=116856`).

## 5. Goal 0 after the change

Goal 0 did **not** close. The residual is exactly XCII.210's: `Residual` at 3
subgoals, snapshot `e9ac81a6…`, and the four body conjuncts recorded in
`tests/xcii210_body.rs` (`BODY_RESIDUAL_FRAGMENTS`). **The pointer facts do not
appear as hypotheses of goal 0**, because the emitted tactic's inner invariant
is unchanged: `grep -c "read X14 s" .bench/xcii211/final/emitted.tactic` returns
`0`.

## 6. Why the emitted invariant is unchanged (the remaining wiring)

`inner_recursion_lowered` renders a pointer fact **only** for a
`PointerComponent` in the `StateRoleMap` (`StateRoleMap::with_pointers`). The
runtime role map for `madd` is built inside `src/tools/emit.rs`
(`assemble_madd_candidate`'s caller): it registers the arrays, the outer
counter, the `m`/`n`/`p` bound registers, the accumulator words and the two
product-limb registers, and it then calls
`PositionalRelation::inner_recursion_lowered(kernel, roles)` directly. It never
attaches a decoded pointer component, and `positional.rs` cannot derive one:
the address registers are only in the decoded `Step`s, which that call does not
receive (`KernelPlan` is a struct literal in `emit.rs` and `BodyDecomposition`
carries ranges only; both are outside this brief's write set, and so is
`emit.rs`).

The wiring is one block, in the scope that already holds `steps`, `kernel` and
the built `roles`:

```rust
// after the Limb roles are registered and before assemble_madd_candidate:
match arith_derive::derive_pointer_components(&steps, &kernel, &roles, &phase.counter) {
    Ok(pointers) => roles = roles.with_pointers(pointers),
    Err(refusal) => message.push_str(&format!("; the operand pointers are not derived: {refusal}")),
}
```

With that block the emitted inner invariant is the text in §3 (the renderer is
already `pointer`-aware and the derivation is tested). Until it is made, the
capture's inner invariant is the XCII.209 one and goal 0 remains unprovable
from its own hypotheses for the reason XCII.210 established.

## 7. Validation (actual output)

```
$ cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
```

```
$ cargo test --offline > .bench/xcii211/probe/cargo-test3.log 2>&1
$ grep -c "test result: ok" .bench/xcii211/probe/cargo-test3.log
138
$ grep -c "test result: FAILED" .bench/xcii211/probe/cargo-test3.log
0
$ grep -cE "^error(\[|:)|panicked at" .bench/xcii211/probe/cargo-test3.log
0
$ tail -2 .bench/xcii211/probe/cargo-test3.log
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
```

The new and replaced tests:

```
$ cargo test --offline --test xcii211_pointers --test xcii210_body
running 3 tests
test capture_one_left_the_body_conjunction_and_the_snapshot_unchanged ... ok
test the_body_step_stays_guarded_with_the_xcii209_tail ... ok
test the_generated_inner_invariant_carries_the_derived_pointer_components ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 4 tests
test an_undecodable_pointer_setup_is_refused ... ok
test no_pointer_fact_is_emitted_without_a_decoded_component ... ok
test the_pointer_components_are_derived_from_the_decoded_address_modes ... ok
test the_pointer_derivation_follows_the_decoded_registers ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## 8. Files changed

- `src/tools/arith_derive/positional.rs` — `PointerComponent` /
  `PointerOffset`, `derive_pointer_components` (setup tracker + load address
  modes + refusal), `pointer_component_fact`, the
  `LoweringRefusal::UnderivablePointer` variant, `StateRoleMap::pointers` with
  `with_pointer`/`with_pointers`/`pointer_components`, and the pointer
  conjunction in `inner_recursion_lowered`.
- `tests/xcii211_pointers.rs` (new) — 4 tests: the derived component fields and
  the rendered facts, register-renaming and base-move derivation checks, four
  refusal shapes, and the no-component fallback.
- `tests/xcii210_body.rs` — only `the_generated_inner_invariant_omits_the_pointer_components`
  replaced by `the_generated_inner_invariant_carries_the_derived_pointer_components`
  (plus the `derive_pointer_components` import and the `Bound` roles the local
  map lacked). The other two tests are untouched.
- `research/receipts/xcii211-pointers.md` (this file).

No prelude file, `.bench/hol-light-stamp3`, `src/tools/emit.rs`, other
`arith_derive` modules, `src/bin/capture_outcome.rs`, `coverage.csv`, `TODO.md`,
HOL source, or `.bench/s2n-bignum-bench` was changed.

## 9. Stop condition

Stopped after the first capture (§4). The exact residual is the unchanged
XCII.210 body conjunction: `Residual`, 3 subgoals, snapshot `e9ac81a6…`,
artifact `5da4ab88…`. The pointer components are derived and the renderer emits
them; the emitter does not yet supply them (§6), so goal 0's hypotheses still
carry no `read X14`/`read X15`.
