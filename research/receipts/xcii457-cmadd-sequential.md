# XCII.457 / T11.77.22 — general sequential-phase assembly for `cmadd`

Date: 2026-12-10
Repo: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` (HEAD `2613427`)
Target: `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`
Query: `.bench/xcii449/cmadd.query`, sha256 `080b3d2ebe19d1dae836d92e506ebead50be7f4b01a49271852a90907aafde25`
Object: `.bench/s2n-bignum/x86/generic/bignum_cmadd.o`, sha256 `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`

**Outcome: `sequential-assembly-established` (no answer emitted; strictly
smaller, named post-composition residual).** The madd route previously reported
`nested=[]` and built no answer because the candidate path iterates
`plan.nested`. A new general module, `src/tools/arith_derive/sequential.rs`,
orders disjoint phases from the decoded control flow and checks the handoff
interface between them. For `cmadd` it derives order `0 -> 1` (principal then
tail), binds `accumulator r11 -> r11@0`, `carry c3 -> c0`, and
`stored-limb mem[rsi + r10*8] -> mem[rsi + r10*8]`, all at 64 bits. `nested` is
no longer required for the assembly. No `cmadd` answer was written, so no sealed
adjudication was run and **no kernel verdict is claimed** (HOL budget used: 0).
The remaining gap is now the kernel instantiation of each phase recurrence over
its own decoded bound plus the terminal bridge — not the phase assembly.

---

## 1. What changed

* **`src/tools/arith_derive/sequential.rs`** (new) — a general sequential
  assembler over decoded `Step`s and a caller-supplied list of phases.
  * `order_phases(steps, arch, phases)` builds the decoded CFG
    (`crate::tools::cfg::build`) and orders phase `a` before phase `b` exactly
    when `b`'s head block is reachable from `a`'s latch block along non-back-edge
    successors (the loop-exit path). It refuses `OrderingNotEstablished` when the
    CFG does not order a pair, and `OverlappingPhases` when two windows overlap.
    No phase index, register list, task id or routine name is consulted.
  * `PhaseBoundary` / `PhaseEntry` / `check_interface` — the handoff interface.
    Every value the later phase reads at entry (`r11@0`), its carry-in (`c0`) and
    every stored limb it read-modify-writes must be produced by the earlier
    phase. Refusals: `EmptyInterface`, `ArityMismatch`, `WidthMismatch`,
    `MissingAccumulatorHandoff`, `UnconstrainedCarry`, `StoredLimbHandoff`.
  * `assemble_sequential(arch, steps, phases)` — lifts and composes every phase
    with the existing typed lift (`lift_body_events` + `compose_body`), derives
    the boundary/entry quantities from the lifted SSA equations, and checks each
    adjacent pair. `PhaseLift` / `PhaseComposition` carry the typed refusal.
* **`src/tools/arith_derive/mod.rs`** — registers and re-exports the module.
* **`src/tools/emit.rs`** — the madd route now runs the sequential assembly over
  the phases that are not part of a `nested` pair. The block runs when there are
  at least two such phases and is deliberately *not* gated on `plan.nested`. It
  prints the phase relations, the checked handoff bindings and the derived
  order, and replaces the old "the nested-loop path does not express this"
  residual with the smaller post-composition residual. It branches on no
  routine name and emits no proof text.
* **`tests/tools_arith_derive.rs`** — six focused tests (ordering from the CFG,
  ordering refusal, positive composition/handoff, and three interface refusal
  groups: missing accumulator, unconstrained carry, width/arity/stored).

No edit to `pass_close.rs`, no routine-specific proof text, no hand-authored
proof text. The principal and tail relations are unchanged; the only computed
facts are the ordering and the interface bindings.

## 2. Reproduction and verbatim output

`free -g` (61 GB available, more than 3 × the 8G cap, so the 3× rule did not
block the runs):

```
              total        used        free      shared  buff/cache   available
Mem:             125          63          40           0          20          61
Swap:            125          36          89
```

Build (needed after the change; the emitted binaries are the ones exercised):

```
tools/cap.sh --timeout 1800 8G -- cargo build --offline --bin emit --bin emit_x86
...
Compiling tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
 Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.84s
cap.sh: group=2462278 rc=0 sampled_group_peak_rss_kb=1511396 max_process_vmhwm_kb=1540872
```

### 2.1 Library tests

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --lib
...
test result: ok. 869 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s

cap.sh: group=2464335 rc=0 sampled_group_peak_rss_kb=2803280 max_process_vmhwm_kb=2889216
```

### 2.2 `arith_derive` integration tests

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 163 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s

cap.sh: group=2464257 rc=0 sampled_group_peak_rss_kb=8972120 max_process_vmhwm_kb=2865608
```

The six new tests (all pass):

* `the_sequential_order_is_derived_from_the_control_flow_not_the_index`
* `a_sequential_order_the_control_flow_does_not_establish_is_refused`
* `a_sequential_two_phase_handoff_is_composed_and_bound`
* `a_sequential_handoff_refuses_a_missing_accumulator`
* `a_sequential_handoff_refuses_an_unconstrained_carry`
* `a_sequential_handoff_refuses_width_arity_and_stored_mismatches`

The order test feeds the phases in reverse and still recovers `principal ->
tail`, so the order comes from the branch structure, not the phase list order.

### 2.3 `cmadd` emitter (route lines and the new residual)

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --query .bench/xcii449/cmadd.query \
    --theorem BIGNUM_CMADD_CORRECT --op cmadd --mode answer \
    --out .bench/xcii457/cmadd.answer
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f
ROUTE_REASON reason=principal-loop principal=0 head=0x2d tail=0x4e test=0x4e counter=RCX direction=down carry=RDX:sub(["R11", "RBX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x2d tail=0x4e test=0x4e counter=RCX dir=down loads=2 base=Some(1)
ROUTE_REASON reason=phase-detail idx=1 head=0x6b tail=0x75 test=0x75 counter=RDI dir=down loads=0 base=Some(1)
ROUTE_REASON reason=multitail-exits form=madd stated=0x7e decoded=0x7f
ROUTE_REASON reason=x86-exit-epilogue exit=0x7e ret=0x7f len=0x1 steps=2
ROUTE_REASON reason=sequential-phase index=0 counter=RCX relation=2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3 = 2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0 + 2 EXP 64*qword ptr [rsi+r10*8] + 2 EXP 64*c0
ROUTE_REASON reason=sequential-phase index=1 counter=RDI relation=mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0
ROUTE_REASON reason=sequential-handoff from=0 to=1 bindings=[accumulator:r11->r11@0 (64 bits); carry:c3->c0 (64 bits); stored-limb:mem[rsi + r10*8]->mem[rsi + r10*8] (64 bits)]
ROUTE_REASON reason=sequential-assembly order=[0,1] handoffs=1
REFUSED at close: "BIGNUM_CMADD_CORRECT" parses as variable-length madd (phases=2 direction=down counter=RCX head=0x2d test=0x4e ret=0x7f); the typed product channel is established (T11.21.6), but the composed mechanism still cannot express the whole routine: the principal body composes to `2 EXP 64*rax@2 + 2 EXP 64^2*rdx@2 + 2 EXP 64^3*c2 + 2 EXP 64^2*c3 = 2 EXP 64*rax@0*r9@0 + 2 EXP 64*r11@0 + 2 EXP 64*qword ptr [rsi+r10*8] + 2 EXP 64*c0`; the sequential phase (counter RDI) composes per iteration to `mem[rsi@0+r10@0*8]@1 + 2 EXP 64*c1 = mem[rsi@0+r10@0*8]@0 + r11@0 + c0`. the disjoint phases are ordered by the decoded control flow (`0 -> 1`), and every crossing quantity is checked and bound by name (`0 -> 1: accumulator r11 -> r11@0, carry c3 -> c0, stored-limb mem[rsi + r10*8] -> mem[rsi + r10*8]`); the sequential assembly path is therefore established and no longer requires the nested-loop gate. What remains is the kernel instantiation of each phase's recurrence over its own decoded bound and the terminal stored-limb/accumulator bridge, not the phase assembly itself. The 64x64->128 product is not the blocker. Target rows stay superseded (T11.7.1, T11.20.6).
cap.sh: group=2474011 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
EXIT=1
NO_ANSWER
```

`.bench/xcii457/cmadd.answer` is **not** created. Because no answer exists, the
sealed adjudication command was not run; there is no `===VERDICT===`, `sealed:`
or HOL `cap.sh:` line to report, and none is fabricated.

### 2.4 ARM and x86 madd goldens (byte-identical)

```
$ tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii457/arm_madd.answer
...
wrote .bench/xcii457/arm_madd.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
cap.sh: group=2474113 rc=0 sampled_group_peak_rss_kb=65284 max_process_vmhwm_kb=70572
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii457/arm_madd.answer
123568 .bench/xcii457/arm_madd.answer

$ tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii457/x86_madd.answer
...
wrote .bench/xcii457/x86_madd.answer mode=answer task=x86.bignum_madd.BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2474176 rc=0 sampled_group_peak_rss_kb=64332 max_process_vmhwm_kb=69536
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii457/x86_madd.answer
169177 .bench/xcii457/x86_madd.answer
```

Byte-identical to `123568 B / 3bee1769…` (ARM) and `169177 B / ac6c4c0e…`
(x86). The nested madd routes have their phases covered by `nested`, so the
sequential block does not run for them and their answers are untouched.

### 2.5 Working tree

```
$ git status --short
 M src/tools/arith_derive/mod.rs
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
?? src/tools/arith_derive/sequential.rs
```

```
 src/tools/arith_derive/mod.rs |   2 +
 src/tools/emit.rs             |  50 +++++++++++-
 tests/tools_arith_derive.rs   | 272 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 3 files changed, 323 insertions(+), 1 deletion(-)
```

(`sequential.rs` is the new untracked file.) Nothing was committed, pushed or
tagged.

## 3. Honest boundary

* **Established:** a general, routine-independent sequential-phase assembly.
  The disjoint `cmadd` phases are ordered from the decoded CFG, both per-iteration
  relations are composed by the existing typed lift, and the handoff interface is
  checked and bound by quantity identity at 64 bits. `nested=[]` no longer
  prevents the assembly.
* **Not established / residual:** no answer is emitted, so no HOL run and no
  kernel verdict. What remains is strictly smaller than before: the two
  recurrence relations must still be summed over their own decoded bounds and
  instantiated against the stated `lowdigits` postcondition, and the terminal
  stored-limb/accumulator bridge discharged. That kernel work is not the phase
  assembly and is not claimed here.
* **No faked verdict:** no answer file, no `===VERDICT===`, no `sealed:` line.
  HOL budget used: 0.
* **Scope:** the ordering uses the existing decoded CFG; the interface uses the
  existing typed lift and stored-limb address structure. The carry producer is
  named by its decoded carry label (`c3`), the accumulator by its architectural
  register (`r11`); these are the quantities the tail reads (`c0`, `r11@0`).

## 4. Files changed

```
 M src/tools/arith_derive/mod.rs
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
?? src/tools/arith_derive/sequential.rs
```

Not touched: `pass_close.rs`, the query, the object, either golden, any frozen
file, `README.md`, `TODO.md`, `CLAIMS.md`, any `proofs/<base>.ml`,
`.bench/ml_files/**`, and the blind `math/big mulAddVWW` target.

## 5. Reproduction

```
tools/cap.sh --timeout 1800 8G -- cargo build --offline --bin emit --bin emit_x86
tools/cap.sh --timeout 1800 8G -- cargo test --offline --lib
tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
tools/cap.sh 8G -- ./target/debug/emit_x86 \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --query .bench/xcii449/cmadd.query \
  --theorem BIGNUM_CMADD_CORRECT --op cmadd --mode answer \
  --out .bench/xcii457/cmadd.answer
# exit 1, no answer file, the sequential-assembly route lines above
tools/cap.sh 8G -- ./target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii457/arm_madd.answer
tools/cap.sh 8G -- ./target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii457/x86_madd.answer
```
