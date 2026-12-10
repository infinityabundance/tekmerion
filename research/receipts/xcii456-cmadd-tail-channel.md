# XCII.456 / T11.77.21 — a stored-limb channel and the `cmadd` tail recurrence

Date: 2026-12-10
Repo: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` (HEAD `425d62c`; not committed)
Target: `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`
Query: `.bench/xcii449/cmadd.query`, sha256 `080b3d2ebe19d1dae836d92e506ebead50be7f4b01a49271852a90907aafde25`
Object: `.bench/s2n-bignum/x86/generic/bignum_cmadd.o`, sha256 `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`

**Outcome: `tail-composed`.** The versioned lift now has a general stored-limb
channel keyed by a typed `base + index*stride` address and an SSA phase. The
second `bignum_cmadd` phase

```
adc qword ptr [rsi+r10*8], r11
inc r10
dec rdi
jne ...
```

now lifts and composes, at the Rust/certificate level, to the exact typed
recurrence

```
mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0
```

i.e. `z' + B*c_out = z + r + c_in`. The principal phase still composes with its
previous exact relation. No `cmadd` answer was emitted, so no kernel/HOL run was
made and no `PASS_CLOSE_TACTIC` was reached. The remaining named gap is the
**sequential assembly** of the two disjoint loops (principal transition → tail
entry, and linking the stored-limb phases across the loops), which is explicitly
T11.77.22 and was not started. There is no routine-name branch and no
hand-authored proof text.

---

## 1. What changed

All calculations are in the existing typed lift; no target proof file, frozen
file, `pass_close.rs`, query, object, golden answer, `README.md`, `TODO.md`, or
`CLAIMS.md` was touched.

1. **`src/tools/arith_derive/lift.rs`** — a memory destination is no longer
   blanket-refused. `stored_limb_address` parses an x86 operand into a
   `StoredLimbAddress { base, index, stride }` (a general base, a distinct general
   index, and an 8-byte stride; the size prefix is optional, but a non-`qword`
   prefix is a width refusal). `stored_limb_read`/`stored_limb_write` give the
   location per-address SSA phases, the memory counterpart of
   `register_version`. The read-modify-write `adc [addr], r` becomes one
   `StepEquation` whose left side is the old stored limb, whose result is the new
   stored limb, and whose carry-in/carry-out are the same typed `CarryTerm`s the
   register path uses. Three named refusals were added:
   `StoredLimbAddress { operand }`, `StoredLimbWidth { operand }`,
   `StoredLimbAlias { operand }`.
2. **`src/tools/arith_derive/eliminate.rs`** — `compose_chain` now composes a
   single carry-threading equation (`compose_single`) into a replayable
   certificate with unit multiplier and no eliminated quantity. This is the
   general one-step case of a carry recurrence; a stored-limb tail is one
   `adc` per pass, so this is what it composes to. Zero equations still refuse
   with `NotAChain { equations: 0 }`.
3. **`src/tools/emit.rs`** — after the principal-phase detail, the madd route now
   also reports every phase that is neither principal nor part of a nested pair
   (i.e. a sequential phase) and what it composes to. This is general over
   `plan.phases`; it does not branch on the routine name. The refusal's
   `remaining` sentence names the sequential assembly when a sequential phase
   composed.
4. **`tests/tools_arith_derive.rs`** — the old named-gap test was replaced by a
   positive exact-relation regression, plus three named-refusal tests.

The `sbb r,r` false-conflict fix and the principal-phase composition are
untouched.

## 2. The tail relation

From the emitter's own output (below), the tail phase is typed as

```
mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0
```

`mem[...]@1` is the value stored by the pass, `mem[...]@0` the value it replaced,
`c0` the carry entering the pass, `c1` the carry leaving it, and `B = 2^64`. This
is exactly `z' + B*c_out = z + r + c_in`. The address key is the SSA-versioned
base and index plus the stride, not a register name or a task name.

The composition certificate replays from its own single equation
(`composed.certificate.check()`): one equation, unit multiplier, no eliminated
quantity, `InitialCarry { c0, established: false }` retained.

## 3. Refusals

Each is a named `LiftRefusal`, not a generic `UnsupportedShape`:

* **non-general address** — `adc qword ptr [rsi], r11` has no index:
  `StoredLimbAddress { operand: "qword ptr [rsi]" }`;
* **mismatched width** — a `dword ptr` access or a stride other than 8
  (`qword ptr [rsi+r10*4]`) is `StoredLimbWidth`;
* **aliasing** — a value register that is also the base or index
  (`adc qword ptr [rsi+r10*8], rsi`), or a memory value operand, is
  `StoredLimbAlias`.

## 4. Commands and verbatim output

All allocating commands ran through `tools/cap.sh 8G --`, one at a time, with no
network. `free -g` at the start of the item:

```
              total        used        free      shared  buff/cache   available
Mem:             125          78           5           0          39          47
Swap:            125          14         110
```

(47 GB available is more than 3× the 8G cap, so the 3× rule did not block the
runs.)

### 4.1 Library tests

```
$ tools/cap.sh 8G -- cargo test --offline --lib
...
test result: ok. 869 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s

cap.sh: group=2388374 rc=0 sampled_group_peak_rss_kb=3010348 max_process_vmhwm_kb=2988032
```

### 4.2 `arith_derive` integration tests

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 157 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s

cap.sh: group=2389918 rc=0 sampled_group_peak_rss_kb=7250592 max_process_vmhwm_kb=3467368
```

The four new/replaced tests are:

* `a_stored_limb_carry_propagation_composes_to_its_recurrence` — asserts the
  exact relation above and replays the certificate;
* `a_stored_limb_channel_refuses_a_non_general_address`;
* `a_stored_limb_channel_refuses_a_mismatched_width`;
* `a_stored_limb_channel_refuses_an_aliasing_value`.

The prior `a_memory_destination_carry_propagation_is_the_named_two_phase_gap`
test is superseded: the gap it asserted no longer exists.

### 4.3 `cmadd` emitter (route lines and the new relation)

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --query .bench/xcii449/cmadd.query \
    --theorem BIGNUM_CMADD_CORRECT --op cmadd --mode answer \
    --out .bench/xcii456/cmadd.answer
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f
ROUTE_REASON reason=principal-loop principal=0 head=0x2d tail=0x4e test=0x4e counter=RCX direction=down carry=RDX:sub(["R11", "RBX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x2d tail=0x4e test=0x4e counter=RCX dir=down loads=2 base=Some(1)
ROUTE_REASON reason=phase-detail idx=1 head=0x6b tail=0x75 test=0x75 counter=RDI dir=down loads=0 base=Some(1)
ROUTE_REASON reason=multitail-exits form=madd stated=0x7e decoded=0x7f
ROUTE_REASON reason=x86-exit-epilogue exit=0x7e ret=0x7f len=0x1 steps=2
REFUSED at close: "BIGNUM_CMADD_CORRECT" parses as variable-length madd (phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the principal body composes to `2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3 = 2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0 + 2 EXP 64*qword ptr [rsi+r10*8] + 2 EXP 64*c0`; the sequential phase (counter RDI) composes per iteration to `mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0`. The stored-limb tail composes as its own typed recurrence; what remains is the sequential assembly of the principal transition with that tail (channelling the principal's terminal accumulator and carry into the tail entry, and linking the stored-limb phases across the two loops), which the nested-loop composition path does not express (T11.77.22). The 64x64->128 product is not the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
cap.sh: group=2388169 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Exit code `1`; `.bench/xcii456/cmadd.answer` is not created.

### 4.4 ARM madd golden

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii456/arm_madd.answer
...
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=88405 outer_composed=true summed=["X10"]
wrote .bench/xcii456/arm_madd.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
cap.sh: group=2388224 rc=0 sampled_group_peak_rss_kb=141064 max_process_vmhwm_kb=142356

$ sha256sum .bench/xcii456/arm_madd.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii456/arm_madd.answer
$ wc -c .bench/xcii456/arm_madd.answer
123568 .bench/xcii456/arm_madd.answer
```

Byte-identical to the expected `123568 B / 3bee1769…`.

### 4.5 x86 madd golden

The evidence bundle records the x86 golden as the `emit_x86` answer
(`research/evidence/x86.bignum_madd/README.md`), so it is run through the same
binary as the target:

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii456/x86_madd.answer
...
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["RBX"]
wrote .bench/xcii456/x86_madd.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2388299 rc=0 sampled_group_peak_rss_kb=139768 max_process_vmhwm_kb=140932

$ sha256sum .bench/xcii456/x86_madd.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii456/x86_madd.answer
$ wc -c .bench/xcii456/x86_madd.answer
169177 .bench/xcii456/x86_madd.answer
```

Byte-identical to the expected `169177 B / ac6c4c0e…`.

### 4.6 Downstream composition tests

```
$ tools/cap.sh 8G -- cargo test --offline --test xcii210_body --test xcii213_body_conjuncts --test xcii222_accumulator_algebra
test result: ok. 3 passed; 0 failed; ...
test result: ok. 4 passed; 0 failed; ...
test result: ok. 4 passed; 0 failed; ...
```

### 4.7 Working tree

```
$ git status --short
 M src/tools/arith_derive/eliminate.rs
 M src/tools/arith_derive/lift.rs
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
```

Nothing was committed, pushed, or tagged.

## 5. Honest boundary

* **What is established:** the tail phase lifts and composes at the typed/
  certificate level. The relation is exact, its certificate replays, and the
  principal phase is unchanged and still composes.
* **What is not established:** the two phases are not assembled into the whole
  routine. `analyze_loop` still reports `nested=[]` (they are disjoint CFG
  regions), and the nested-loop answer path has no sequential assembly. This is
  the named residual, T11.77.22, and was not started.
* **No kernel claim:** no answer was emitted for `cmadd`, so no HOL proof was
  run and no kernel theorem or `hyp=0` verdict is claimed. HOL budget used: 0.
* **Scope:** the stored-limb channel is keyed by a typed address and phase. It
  does not model displacements, base-only accesses, two-register aliasing, or
  non-64-bit limbs; those refuse by name.

## 6. Reproduction

```
tools/cap.sh 8G -- cargo build --offline --bin emit --bin emit_x86
tools/cap.sh 8G -- cargo test --offline --lib
tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
tools/cap.sh 8G -- ./target/debug/emit_x86 \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --query .bench/xcii449/cmadd.query \
  --theorem BIGNUM_CMADD_CORRECT --op cmadd --mode answer \
  --out .bench/xcii456/cmadd.answer
tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii456/arm_madd.answer
tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii456/x86_madd.answer
```
