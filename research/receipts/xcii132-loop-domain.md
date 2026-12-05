# XCII.132 — a certified loop domain, not a caller-supplied extent (T11.22.6)

**Outcome in one line.** `LoopDomainCertificate` establishes the loop domain from the
decoded CFG region and the decoded steps: the counter's entry value, a single monotone
unit transition on every path, a conditional exit that tests the counter (or a copy)
against a bound, the absence of a provable wraparound, and the iteration relation as the
distance from the initial value to the exit value. The four mandated defects are refused,
the five conditions are recorded as pending `SummationObligation`s (no discharge is
minted), the full suite is green (1208/0/7), clippy is clean, the ledger is untouched at
253, and all six anchors are byte-identical. No HOL build and no evaluator ran.

---

## 1. Environment and limits

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          42          35           0          48          83
Swap:            125          20         104
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          32          55           0          38          93
Swap:            125          33          92
```

Cap = `min(12 GiB, available/3)` = `min(12, 27)` = **12 GiB** before and
`min(12, 31)` = **12 GiB** after. Every build/test/clippy run went through
`tools/cap.sh 12G --`, one process at a time. Each anchor emit went through
`tools/cap.sh --timeout 300 4G --`. Disk:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  161G  88% /mnt/1tb_kingston
```

No network, no HOL build, no proof ran, no evaluator ran. `.bench/` artefacts are not
committed.

---

## 2. What the certificate establishes (T11.22.6)

The old `LoopBound::from_decoded` took `extent` from its caller and only checked that a
unit-stride update lay on a CFG cycle. That accepts `sub x10,x10,#1; b loop` (a cycle
with no conditional exit) and accepts two opposing unit updates because it keeps the
first. `LoopDomainCertificate::from_decoded(steps, arch, counter)` replaces the caller's
claim with five derived facts:

1. **Initial value.** The last constant assignment to the counter before the loop header
   establishes a concrete entry value (`mov x9, xzr` → `Concrete(0)`). A preamble load or
   arithmetic leaves it `Symbolic("N")`; it is never assumed.
2. **Transition on every path.** Exactly one unit update of the counter may occur in the
   decoded slice, and its block must dominate the latch *within the loop region*
   (`Cfg::dominates_in`). A non-unit step, a second update, or an update that is not on
   every path is refused.
3. **Exit predicate.** The latch's conditional branch must return to the header (so the
   fallthrough is the exit). The predicate must read the counter or a `mov`-copy of it,
   and compare it with zero, an immediate, or another register.
4. **No wraparound.** The direction must agree with the exit relation (an increasing
   counter cannot be kept above its bound; a decreasing counter cannot be kept below it),
   an increasing counter cannot exit at zero, and a concrete initial value on the wrong
   side of a concrete bound is refused. A symbolic endpoint is not refused; its relation
   is recorded as an obligation.
5. **Termination.** The iteration count is the distance from the initial value to the exit
   value. It is symbolic (`N`) only when an endpoint is symbolic, and the relation is
   stored in `iterations`.

### 2.1 Certificate fields

```rust
pub struct LoopDomainCertificate {
    pub counter: String,        // decoded register, caller casing
    pub direction: BoundDirection,
    pub initial: CounterInitial,     // Concrete(i64) | Symbolic("N")
    pub exit: ExitBound,             // Zero | Immediate(i64) | Register(String)
    pub exit_relation: String,       // "nonzero" | "below" | "at_most" | "above" |
                                     // "at_least" | "not_equal"
    pub test_register: String,       // counter or a mov-copy of it
    pub iterations: String,          // derived distance: "N", "5", "(X0 - N)", ...
    pub region_blocks: usize,        // CFG blocks on the cycle
    pub update_offset: i64,
    pub exit_offset: i64,
    pub width: u32,                  // 64 for x/r registers, 32 for w/e
    pub pending: Vec<SummationObligation>,       // the five conditions
    pub witnesses: Vec<DischargedObligation>,    // empty: nothing is discharged
}
```

`required_obligations()` derives `BoundMonotone`, `BoundBounded`, `CounterAdvanced`,
`NoWraparound` and `TerminationAtBound` from those fields through the same
`derived_bound_obligations` helper `SummationCertificate::required_obligations` now uses,
so the two views cannot drift. `pending_obligations()` returns all five because
`witnesses` is empty, and `is_fully_checked()` is therefore `false`. Only a kernel-checked
`DischargedObligation` in the certificate's semantic context could clear one; none is
minted.

---

## 3. Refusals with their counterexamples

Each counterexample is a decoded slice passed to `LoopDomainCertificate::from_decoded`.

### 3.1 `NoConditionalExit`

```
0x0  sub  x10, x10, #1
0x4  b    0x0
0x8  ret
```

A unit update lies on a self-loop (`sub`), but the only back edge is the unconditional
`b`. There is no predicate that can terminate the loop, so it is refused
`NoConditionalExit { counter: "X10", .. }` rather than given a bound.

### 3.2 `OpposingUpdates`

```
0x0  sub  x10, x10, #1
0x4  add  x10, x10, #1
0x8  cbnz x10, 0x0
0xc  ret
```

Both updates are unit stride, so the old code kept the first and reported a countdown.
The certificate sees one upward and one downward update of the same counter and refuses
`OpposingUpdates { counter: "X10", up: 1, down: 1 }`.

### 3.3 `ExitPredicateUnrelatedToCounter`

```
0x0  sub  x10, x10, #1
0x4  cmp  x5, x0
0x8  b.ne 0x0
0xc  ret
```

The update is on `X10`, but the exit predicate tests `X5`. The tested register is neither
the counter nor a copy of it, so it is refused
`ExitPredicateUnrelatedToCounter { counter: "X10", tested: "X5" }`.

### 3.4 `PossibleWraparound`

```
0x0  add  x10, x10, #1
0x4  cbnz x10, 0x0
0x8  ret
```

The counter increases but the exit is zero. An increasing 64-bit counter reaches zero
only by wrapping, so the termination is wraparound, not the bound. Refused
`PossibleWraparound { counter: "X10", .. }`.

### 3.5 The older refusals still hold

`NoLoop` (a straight-line slice), `CounterNotAdvanced` (no update of the counter) and
`NonMonotone` (a non-unit step, more than one update, multiple latches, or an update that
does not dominate the latch) were retained and are re-tested by the existing
`an_unbounded_or_non_monotone_counter_is_refused`.

---

## 4. The accepted countdown example

`decoded_inner_loop` (the s2n-bignum inner loop shape):

```
0x0  ldr  x12, [x3, x13, lsl#3]
0x4  mul  x14, x11, x12
0x8  adds x6, x6, x14
0xc  adcs x7, x7, xzr
0x10 adc  x8, x8, xzr
0x14 sub  x13, x13, #1
0x18 cbnz x13, 0x0
0x1c ret
```

`LoopDomainCertificate::from_decoded(&steps, "arm", "X13")` establishes:

| Field | Value | Why |
| --- | --- | --- |
| `counter` | `X13` | decoded induction register |
| `direction` | `Down` | `sub x13,x13,#1` |
| `initial` | `Symbolic("N")` | no preamble assignment; entry value is a parameter |
| `exit` | `Zero` | `cbnz x13` (continue while nonzero) |
| `exit_relation` | `nonzero` | branch returns to the header; fallthrough exits |
| `test_register` | `X13` | the predicate reads the counter itself |
| `iterations` | `N` | distance from the initial value `N` down to `0` |
| `region_blocks` | `1` | one CFG block on the cycle |
| `update_offset` | `0x14` | the `sub` |
| `exit_offset` | `0x18` | the `cbnz` |
| `width` | `64` | `x`-register |
| `pending` | 5 obligations | the five termination conditions |
| `witnesses` | empty | nothing is discharged |

`is_fully_checked()` is `false`: the domain is certified as a *conditional* statement, not
a proved one. The madd outer/inner composition tests also pass, so the register-bounded
outer loop (`add x9,x9,#1; cmp x9,x0; b.lo`) is accepted as well.

---

## 5. Six anchors byte-identical

Rebuilt `target/debug/emit` and `target/debug/emit_x86` from this tree, then re-emitted
one capped process at a time:

```
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/anchors132/arm_add.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit     --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out /tmp/anchors132/arm_sub.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/anchors132/x86_add.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out /tmp/anchors132/x86_sub.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT --mode answer --out /tmp/anchors132/x86_add_windows.txt
$ tools/cap.sh --timeout 300 4G -- ./target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT --mode answer --out /tmp/anchors132/x86_sub_windows.txt
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           376129  byte-identical
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           376644  byte-identical
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           372319  byte-identical
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           376452  byte-identical
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   373177  byte-identical
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   377206  byte-identical
```

Each is `cmp`-identical to the XCII.131 snapshot under `.bench/xcii131/anchors/`.
`src/tools/emit.rs`, the ledger, aggregates, `REPORT.md`, evaluator/setup/objects, README
and tags were not touched.

---

## 6. Validation (verbatim tails)

### 6.1 The six required tests

`cargo test --offline --test tools_arith_derive -- <the six names>`:

```
test a_loop_with_no_conditional_exit_is_refused ... ok
test a_wraparound_risk_is_refused ... ok
test an_exit_predicate_on_an_unrelated_register_is_refused ... ok
test a_terminating_countdown_loop_yields_a_certificate ... ok
test two_opposing_updates_are_refused ... ok
test the_bound_certificate_records_initial_exit_and_direction ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 83 filtered out; finished in 0.00s
```

### 6.2 Arithmetic suite (debug and release)

```
test result: ok. 89 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

(the same 89 pass under `--release`). This is the prior 83 plus the six new tests.

### 6.3 Full suite (debug)

`tools/cap.sh --timeout 2400 12G -- cargo test --offline` — **1208 passed / 0 failed /
7 ignored** across **101** suites. The previous receipt recorded 1202 / 0 / 7;
the six new tests account for the difference. Per-suite tail:

```
test result: ok. 89 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### 6.4 Clippy

`tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.56s
cap.sh: group=1792867 rc=0 sampled_group_peak_rss_kb=2070468 max_process_vmhwm_kb=1029756
```

No warning was emitted.

---

## 7. What remains

- **The five conditions are pending, not proved.** This change records them as
  `SummationObligation`s and mints no `DischargedObligation`. A kernel theorem that the
  decoded transition is the machine transition would be needed to discharge them.
- **The emit path still passes a symbolic label.** `src/tools/emit.rs` calls
  `LoopBound::from_decoded(..., "N"/"P")`; that label is now only a rendering name and
  cannot resurrect a loop the certificate refuses, but the path has not been migrated to
  `LoopDomainCertificate::derived_bound()`. `emit.rs` was out of scope for this task.
- **Predicate coverage.** `cbnz`/`b.ne` on the update flags and `cmp` + magnitude branch
  are recognised. `cbz`, `b.eq`, `tbz`/`tbnz`, `tst`/`test`/`cmn` have no single exit value
  and are refused `NoConditionalExit` rather than modeled. Multiple latches are refused
  `NonMonotone` rather than unioned.
- **Wraparound is structural.** A symbolic endpoint records the relation as an obligation;
  it is not a proof that the loop cannot wrap. A concrete initial value on the wrong side
  of a concrete bound is refused.
- **T11.22.11** (`LoopSummary { region, domain, entry, transition, invariant, exit,
  obligations }`) remains open. This certificate is the domain component, not the full
  certified abstraction.
