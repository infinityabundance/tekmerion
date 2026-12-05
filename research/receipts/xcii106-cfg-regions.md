# XCII.106 — CFG-derived regions, not interval heuristics (T11.4.1, T11.4.2, T11.4.3)

Branch: `staging`. Base commit: `9896754`. Tree is clean apart from the files named
in §2.

## 1. Environment and resource gate

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          39           5           1          79          85
Swap:            125           0         125
```

At the first build the same command reported `free = 3`, `available = 86`; the
cap is `min(12G, available/3) = 12G`. Every build/test/emit in this receipt ran
through `tools/cap.sh`, one at a time.

## 2. What changed

```
$ git --no-pager diff --stat
 src/tools/mod.rs   |   3 +-
 src/tools/shape.rs | 216 +++++++++++++++++++++++++++++++++++++++++++-----
 2 files changed, 134 insertions(+), 85 deletions(-)

$ git --no-optional-locks status --short
 M src/tools/mod.rs
 M src/tools/shape.rs
?? src/tools/cfg.rs
```

`src/tools/cfg.rs` (new, 588 lines including tests) is the control-flow graph.
`src/tools/shape.rs` loses the interval nesting/principal heuristic and gains the
CFG-derived calls; `src/tools/mod.rs` registers the module. No other source file
changed. `emit.rs`, `derive.rs`, the ledger, `REPORT.md`, the bench tree, the
evaluator and the tags were not touched.

## 3. The CFG design (`src/tools/cfg.rs`)

The graph is built only from `derive::Step` (mnemonic, operands, address); it
reads no statement identifier, routine name, ELF path, field constant, branch
order or environment value.

* **Leaders**: step 0; every resolved branch target; the step after every branch;
  the step after every return.
* **Basic blocks**: maximal runs between leaders, each with a single terminator.
* **Edges**: a conditional branch contributes its target (`Branch`) and its
  fallthrough; an unconditional `b`/`jmp` contributes only its target; `ret`
  contributes nothing; any other terminator falls through.
* **Reachability**: `reach[b]` (forward) and `back[b]` (reverse) are computed by
  traversal over the block graph.
* **Back edge**: an address-backward branch that lies on a cycle,
  `reach[target] ∋ source`. This is deliberately stronger than "target address is
  lower": a branch into a loop header from an arm the header cannot reach is a
  **`LoopEntry`**, not a latch.
* **Loop**: one entry per header. `latches` are the sources of its back edges; the
  body is the union over latches of the blocks that can reach the latch without
  passing through the header, restricted to the header's reachable set (so an
  external entry that reaches the loop's test but not its header is not absorbed).
  `exits` are body → outside; `entries` are outside → body.
* **Shared tail**: a block with more than one distinct predecessor is represented
  **once** (`Cfg::shared_tails`); a loop whose header has several `entries` is one
  region with several incoming contracts.

The address trim is the disassembler's: x86 branch operands keep their pre-trim
value, so `target = operand - disasm::X86_TRIM_BYTES`; ARM targets are used
directly.

### 3.1 Synthetic tests (committed, `tools::cfg`)

```
$ tools/cap.sh 12G -- cargo test --offline tools::cfg
test tools::cfg::tests::a_straight_line_slice_is_one_block ... ok
test tools::cfg::tests::a_conditional_branch_ends_its_block ... ok
test tools::cfg::tests::a_single_loop_has_one_latch_and_an_exit ... ok
test tools::cfg::tests::a_shared_tail_is_one_region_with_two_entries ... ok
test tools::cfg::tests::an_x86_branch_target_is_resolved_after_the_trim ... ok
test tools::cfg::tests::nested_loops_stay_separate_regions ... ok
test result: ok. 6 passed; 0 failed; 0 ignored
```

The shared-tail test is the x86-subtraction shape in miniature: the x arm falls
into the fill at `0x14`; the y arm branches **back** to `0x14`; the fill exits past
the y arm. It asserts one region, one latch/back edge, **two entries** (one
`LoopEntry`), a three-predecessor header, and that the y arm is not in the fill
body. The nested test asserts that the inner region is a strict subset of the
outer and that the exit is outside both.

### 3.2 Real decode of `bignum_sub` (diagnostic)

A temporary probe test (removed before the commit; the invariant is asserted by
the committed synthetic test above) decoded
`.bench/s2n-bignum/x86/generic/bignum_sub.o` and printed:

```
steps=55 blocks=14 edges=22 loops=5
loop head=0x24 latches=["0x36"] body_blocks=1 entries=["Fallthrough:0x16->0x24"] exits=["0x24->0x38"]
loop head=0x3a latches=["0x4c"] body_blocks=2 entries=["Branch:0x16->0x49", "Branch:0x38->0x49"] exits=["0x49->0x4e"]
loop head=0x56 latches=["0x60"] body_blocks=1 entries=["Fallthrough:0x4e->0x56", "LoopEntry:0x9a->0x56"] exits=["0x56->0x62"]
loop head=0x71 latches=["0x83"] body_blocks=1 entries=["Fallthrough:0x66->0x71"] exits=["0x71->0x85"]
loop head=0x85 latches=["0x98"] body_blocks=1 entries=["LoopEntry:0x66->0x85", "Fallthrough:0x71->0x85"] exits=["0x85->0x9a"]
shared_tails=["0x24(preds=2)", "0x49(preds=3)", "0x56(preds=3)", "0x62(preds=2)", "0x71(preds=2)", "0x85(preds=3)"]
backward_branches=[(54, 36), (76, 58), (96, 86), (131, 113), (152, 133), (160, 86)]
```

So the CFG finds **five loops** for x86 subtraction. The shared fill is the loop at
`0x56`: one latch (`0x60`), one back edge, and **two entries** — the x arm's
fallthrough `0x4e→0x56` and the y arm's `LoopEntry 0x9a→0x56`. `0x56` has three
predecessors and is represented once. The branch-order phase list still has six
entries because `0x9a→0x56` is also an address-backward branch (§4).

## 4. Deriving loops and phases from the CFG

* `collect_phases` now enumerates `cfg.backward_branches()` instead of scanning
  raw branch operands. Every address-backward branch still yields one *phase
  contract*, because the existing renderers consume a flat ordered list; the CFG
  decides which contracts are latches and which are shared entries.
* `phase_is_nested` and `detect_nested` now use **CFG region containment**
  (`loop.body ⊂ loop.body`), not interval overlap. For x86 subtraction the old
  interval test reported three bogus nested pairs `(5,2)`, `(5,3)`, `(5,4)`;
  `nested=[]` is now emitted.
* `select_principal` no longer prefers the final phase. Among the contracts that
  are neither a padding tail nor an inner region, it prefers the one whose body
  stores a register defined by an add/sub/carry step **in that body** (the
  arithmetic-chain anchor), then the widest source dataflow, then the longest
  span, then the latest latch.
* `analyze_loop` builds the graph once and threads it through phase collection,
  principal selection and nesting.

For x86 subtraction the selected principal remains **contract 5** (the y arm's
entry contract of the fill region). The CFG shows this is not a sixth loop: it is
the second entry of the region at `0x56`. The result is the same as before, but
now it follows from the anchor/dataflow/span of a CFG contract, not from branch
order; the CFG's five loops are the real cycles.

## 5. T11.4.2 — the six anchors are byte-identical

Emitted with the committed tree and the bench objects, each through
`tools/cap.sh --timeout 300 4G`:

```
$ target/debug/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out …
$ target/debug/emit     --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out …
$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out …
$ target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out …
$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT --mode answer --out …
$ target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT --mode answer --out …

$ sha256sum .bench/xcii106/final/*.answer
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.answer
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.answer
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  BIGNUM_ADD_CORRECT.answer
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  BIGNUM_ADD_WINDOWS_CORRECT.answer
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  BIGNUM_SUB_CORRECT.answer
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  BIGNUM_SUB_WINDOWS_CORRECT.answer
```

Sizes are unchanged from XCII.100/XCII.105: `376129`, `376644`, `372319`,
`376452`, `373177`, `377206` bytes. No identity event was required; nothing was
rebound.

Ten further accepted families were re-emitted before and after the change and are
byte-identical (`diff` of the two `sha256sum` lists is empty):

```
arm.bignum_shl_small, arm.bignum_shr_small, arm.bignum_copy,
arm.bignum_mul_4_8, arm.bignum_iszero, arm.word_bytereverse,
x86.bignum_copy, x86.bignum_iszero, x86.bignum_mul_4_8,
x86.bignum_montmul_p256
```

## 6. T11.4.3 — can `arith_close_x86_sub` be deleted? **No.**

The special case is **not** deleted. `arith_close_x86_sub` remains, at 688 lines
including its doc comment (`sed -n '12891,13578p' src/tools/emit.rs | wc -l` →
`688`). The line delta is therefore **0**.

Deletion through the shared path is blocked by facts the CFG now exposes but the
renderer interface cannot consume:

1. **The shared path is addition-only or positional.**
   `arith_close_x86` refuses before reading the plan:
   `if subtracts { return other("REFUSED by structure: the x86 subtraction close
   is not implemented"); }` (`emit.rs:12246`). `arith_close_arm` indexes
   `(&ph[0], &ph[1], &ph[2], &ph[3], &ph[4])` and requires that order to be
   `[main_a, tail_a, main_b, tail_b, pad]` (`emit.rs:11491`), and it keys the
   clamp on ARM `b.` mnemonics. x86 subtraction's real loops are
   `[xmain(0x24), xtop(0x3a), fill(0x56), ymain(0x71), ytop(0x85)]`—the fill sits
   **between** the arms—and one fill serves both.
2. **The fill is entry-dependent and value-dependent.** The same region at
   `0x56` is entered with base `m` (x arm) and base `n` (y arm); it writes the
   **live borrow mask** (`sbb rax,rax`, then `neg rax`), i.e. the surviving
   borrow `B-1`, not the zero of the shared padding recurrence.
3. **The flat plan guard.** `arith_close_x86_sub` requires
   `plan.phases.len() == 6` and `principal.head_step == fill.head_step &&
   principal.counter == R0` (`emit.rs:12963`). The CFG's honest model is five
   loops; exposing only those would make the guard refuse.

What the CFG still cannot express: it is a **control-flow** graph. It represents
the shared region once, with two entry edges, one back edge and three
predecessors — all of the control flow is there. It does **not** attach a *phase
contract* to an entry edge: the bound at that entry (`p - m` vs `p - n`), the
stored value (the borrow mask vs zero), the carry encoding (`MaskThenNegate` vs a
word carry), or the induction relation. Those are value-flow facts and belong to
the phase-contract/value layer (`T11.5`, `T11.6`), not to the CFG. Because no
shared renderer consumes a region with multiple entry contracts, and adding a
subtract-aware one is out of scope for this task, the merged-fill special case
cannot be deleted yet. `T11.5.3` therefore remains open, now with a precise
obstruction rather than an interval artifact.

## 7. Can `select_principal`'s heuristic be deleted outright? Partly.

* **Deleted:** the interval heuristic—`phase_contains`/`phase_is_nested` overlap
  testing and the "final phase when not padding and not nested" preference—is
  gone. `select_principal` is now CFG-region-based and anchor-driven (§4).
* **Retained:** the function and `LoopPlan::principal` cannot be removed. Three
  consumers still read the field: `arith_close_x86_sub` (the head/counter guard),
  `shift_ir` (`plan.principal` in the shift closes), and `lower_arith_close`
  (the chain body is `phases[plan.principal]`). `LoopPlan::principal_phase`
  also exposes it.

## 8. Non-regression

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.10s
cap.sh: group=801403 rc=0 sampled_group_peak_rss_kb=2390848 max_process_vmhwm_kb=668876

$ tools/cap.sh 12G -- cargo test --offline
… test result: ok. 4 passed; 0 failed; 1 ignored …
cap.sh: group=805174 rc=0 sampled_group_peak_rss_kb=7355476 max_process_vmhwm_kb=2444276
```

Summed over the 96 test binaries: **1088 passed, 0 failed** (the previous tree
had 1082; the six new `tools::cfg` tests account for the difference). One test is
ignored, as before.

Ledger untouched: `research/axis-a/coverage.csv` still contains `253`
`official_accepted`, `2` `superseded`, `643` `unsupported`. No ledger or
aggregate file is modified (`git status` above).

## 9. Commands run (verbatim, in order)

```
free -g
tools/cap.sh 12G -- cargo build --offline --bins
tools/cap.sh 12G -- cargo test --offline --no-run
tools/cap.sh 12G -- cargo test --offline tools::cfg
tools/cap.sh 12G -- cargo test --offline shape::
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/cap.sh 12G -- cargo test --offline
tools/cap.sh --timeout 300 4G -- target/debug/emit     --task <arm task> --mode answer --out …
tools/cap.sh --timeout 300 4G -- target/debug/emit_x86 --task <x86 task> --mode answer --out …
```

## 10. What is still not claimed

* The CFG is a control-flow model only; it does not derive the per-entry phase
  contract, the invariant, or the induction (T11.5/T11.6).
* The x86-subtraction special case remains a bespoke renderer; its deletion is
  not claimed and the shared path is not claimed to close subtraction.
* The ten extra families are a spot check, not a proof over all 253 accepted
  rows; the required six anchors and the full test suite are the gate that was
  actually run.
