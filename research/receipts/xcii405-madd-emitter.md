# XCII.405 — the live x86 `madd` emitter: refusal removed, wrong-offset defects fixed, exact residual named

**Status.** **Partial.** The blanket x86 refusal in `assemble_madd_candidate()` is gone and the
normal route emits a candidate with **no target-specific branch**. Three wrong-offset defects are
fixed at their cause. The sealed path returns **no `CheckedVerdict`**: the candidate raises
`Failure("seqapply: Length mismatch")` in the terminal exit stitch. The frozen statement's canonical
conclusion digest is `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f` — the
conclusion **matches**. The answer digest differs from the harness answer (`28dadd58…`), which is
acceptable (a different proof script). The reported 12G `allocation failure during minor GC` was
**not reproduced** at this HEAD; the measured peaks are far below it (see §4).

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          46          50           0          29          78
$ df -h .
/dev/nvme1n1p1  1.3T  1.2T  110G  92% /mnt/1tb_kingston
```

One HOL process at a time; stamped kernel `.bench/hol-light-stamp3` reused (no rebuild); prelude
`.bench/xcii34/gen`; every allocating command through `tools/cap.sh` (`8G` cargo, `12G` HOL). No cap
fired. Available memory stayed above 3× the 12G cap.

## 2. The blanket refusal, removed and replaced by a bounded guard

`src/tools/emit.rs::assemble_madd_candidate` had an unconditional

```rust
if arch == "x86" { return Err("… it does not close …"); }
```

It is removed. The refusal guarded a **proof-run** resource event (the earlier candidate's first
inner `X86_VACCSTEP_KEEP_TAC` step exhausted the 12G address-space cap), not an emitter allocation.
That hazard is bounded where it occurs — the sealed capture runs under `tools/cap.sh 12G`, and a cap
fire is a recorded result. The emitter's own bound is now a typed render budget:

```rust
const MADD_CANDIDATE_BYTE_BUDGET: usize = 4 * 1024 * 1024;
```

A candidate over the budget is refused with its size and the budget named; nothing is keyed to a
routine, register, task id or step count.

## 3. Defect (a): the wrong-offset class — three instances, all fixed at the computation

The decoded return/epilogue mapping is already correct at this HEAD: the trimmed `ret` is `0x8e`,
the statement names the end label `pc + 0x84`, and `exit_len = 3` (`cmp; jb; mov rax,r13`).
The literal `0x90` does not appear. The **measured** wrong offsets were elsewhere and are the same
class (using an address that is not the one the simulation must reach):

1. **Entry offset read as the last offset (`0x84`) instead of the entry (`0xa`).**
   `assemble_madd_candidate` parsed the preamble length with
   `text.rsplit("0x").next()`, which takes the *last* `0x` in the rest of the query. The query
   names `pc + 0xa` (entry) and `pc + 0x84` (exit), so the entry was read as `0x84`, the step filter
   was empty, and the preamble collapsed to `(1--1)` with head state `s1` (observed in the first
   generated candidate). Fixed to read the hex immediately after the **first** `0x`. The emitted
   candidate now prints `(1--7)` and `(s7:x86state)`.
2. **Code span `146` instead of the trimmed `143`.** `code_len` was
   `max(address) + 4`. x86 instructions are variable length and the terminating `ret` is one byte,
   so the old computation overcounted the trimmed `.text` (`0x8f` = 143). Fixed by reading the
   statement's declared non-overlap span through the existing parser
   (`parse_nonoverlapping(query).code_bytes`); ARM keeps its prior decoded extent, so the ARM
   answer is byte-identical. Emitted `(word pc):int64,146` → `(word pc):int64,143`.
3. **Preamble state hardcoded to `s4`.** `PositionalRelation::outer_initial_obligation_typed`
   wrote `format!("{}4", plan.state)` — the fixed ARM four-step prologue. Fixed to
   `s{sim_len}`; the x86 preamble is seven steps, so the addend-bound subgoal now names `s7`
   (ARM passes `sim_len = 4`, unchanged).

A fourth, parse-level defect surfaced once the refusal was removed: the x86 helper constant
`X86_PADOWN_BRANCH_HELPERS` ended with `;;`, but it is spliced *inside* a tactic expression where
that terminates an OCaml phrase (`Parse error: [and_let_binding] expected …`). It now ends with
`in`, like the ARM helper constants.

## 4. Defect (b): the internal allocation during minor GC — not reproduced; stated as measured

I could **not** reproduce the reported `allocation failure during minor GC` at this HEAD. The
measurements are:

| command | peak |
|---|---|
| `emit_x86 --mode answer` (this HEAD) | `max_process_vmhwm_kb=136568` (≈ 137 MB) |
| `capture_emitted.sh` kernel run | `sampled_group_peak_rss_kb=145320`, `max_process_vmhwm_kb=141304` |
| sealed candidate run | `sampled_group_peak_rss_kb=367064` |

No cap fired. The only 12G event in the record (`max_process_vmhwm_kb=12317252`) belongs to the
**proof run** of the older candidate inside `X86_VACCSTEP_KEEP_TAC`; it is a term blow-up in the
kernel, not an emitter list/string. The corrected candidate now stops earlier, at the structural
`Length mismatch` in §7, so the old allocation is not reachable from this candidate. The emitter
does build the answer by cloning each inlined phrase into a new `String` (`inlined_answer_from`);
the emitted answer is **86 503 bytes** with 64 retained `let` bindings (the reduced selection, not
the full 312 610-byte `tools/bridge.ml`). That allocation is bounded by
`MADD_CANDIDATE_BYTE_BUDGET` (4 MiB). I did not find a non-sharing allocation reaching the reported
size, and I do not claim one is fixed.

## 5. The emitted candidate (command and identity)

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out .bench/t1166/now3.tactic
RC=0  bytes=86503
sha256 = 203595c464387ab03b9595168078e64b4cb760adf7da450acc28dd3d3ab12ac1
```

The answer contains `(word pc):int64,143`, `(1--7)`, `(s7:x86state)`, `X86_MK_CORE_EXEC_RULE`,
and `bigdigit a (` / `bigdigit b (`; it contains **no** `qword ptr [`, `@0` or `@1`, and no
contiguous madd task token in `emit.rs`. The change is general: a corrected hex reader, the
statement's declared code span, the decoded preamble state, the helper terminator and the render
budget. No branch is keyed to the routine name, a register list, the task id or a step count.

## 6. The sealed path (object, frozen statement, adjudicator)

Inputs (unchanged):

```
statement .bench/xcii339/x86madd/query.txt  sha256 2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
object    .bench/s2n-bignum/x86/generic/bignum_madd.o  sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
```

The sealed `--derive-expected` path prints

```
===EXPECTED=== 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
```

so the **conclusion matches** the required `00dd0e49…`.

Running the candidate (`tools/sealed_capture.sh … --answer .bench/t1166/now3.tactic
--exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G`):

```
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Failed after … : Failure("X86_CONV: can't find `read RIP .. = ..` from ths")
ANSWER_EXCEPTION: Failure("seqapply: Length mismatch")
===TACTIC EXCEPTION===
Failure("seqapply: Length mismatch")
===RESIDUAL===
Rejection: TacticException
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

No `CheckedVerdict`, no `hyp`, no `axiom_mask`. The answer digest `203595c4…` differs from the
harness answer `28dadd58…`; the conclusion does not.

## 7. The exact remaining failure (the missing general rule)

A marker-instrumented copy of the candidate (one `THEN`-applied marker before each of the 219
`THENL` combinators) reaches marker **203** and then fails:

```
MARK_203
ANSWER_EXCEPTION: Failure("seqapply: Length mismatch")
```

Occurrence 203 is the **terminal exit stitch** (`terminal_exit_stitch` /
`render_discovered_invariant_exit`), the chain

```
SUBGOAL_THEN (mk_eq (sA, `a:num`)) ASSUME_TAC THENL
 [MATCH_MP_TAC (ISPECL [… "s3:x86state"] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
SUBGOAL_THEN (mk_eq (sB, `b:num`)) ASSUME_TAC THENL [ … ; ALL_TAC] THEN
SUBGOAL_THEN bridge_tm ASSUME_TAC THENL [REWRITE_TAC[BRIDGE_POS] …; ALL_TAC] THEN …
```

It assumes each helper subgoal is **closed** by its arm. On the x86 goal the helper
(`SUM_RECOVER`/`BRIDGE_POS`/`CONJ1`/`EXIT_CARRY_S`, applied at `s3:x86state`) leaves the subgoal
open (the preceding `X86_CONV: can't find read RIP .. = ..` shows the exit state does not yet carry
the shape those ARM-era lemmas expect). The next `THEN` then replicates the chain over the extra
goal, so the following `THENL` sees more goals than it has arms and raises
`Length mismatch` (in HOL Light, `THEN` applies to all goals while `THENL` requires an exact arm
count).

**The missing general rule:** there is no architecture-neutral terminal-conservation close. The
stitch is an ARM-shaped arithmetic chain; x86 needs the store/carry conservation
(`MADD_EXIT_STORE_CONSERVATION`, `CONSERV_ZERO`, the two `adc` carries) that the capture harness
builds by hand. `assemble_madd_candidate` itself documents the terminal arithmetic as the residual.
This is a proof-construction gap, not a constant to change; fixing it generically is the x86
conservation close, not a target-specific branch.

## 8. Tests and clippy

New/updated tests:

* `emit::backend_tests::the_x86_padown_helper_is_an_inline_let_binding` — the helper ends with
  `in`, no top-level `;;`.
* `emit::backend_tests::the_madd_render_budget_is_bounded` — the render budget is 4 MiB.
* `emit::backend_tests::the_madd_query_declares_the_trimmed_code_span` — the statement declares
  `code_bytes = 143`.
* `tests/tools_arith_derive.rs::the_outer_initial_obligation_selects_the_x86_simulation_vocabulary`
  — the head state is the decoded `s7`, not `s4`.
* `tests/tools_arith_derive.rs::the_live_x86_madd_route_moves_past_the_positional_offset_refusal`
  — the route now **succeeds**, writes the answer, and the answer carries `(1--7)`, `s7` and
  `(word pc):int64,143`.
* `tests/tools_derive.rs::the_x86_madd_invariant_is_lowered_and_the_arm_answer_is_unchanged`
  — the emitted x86 answer is lowered (no `qword ptr [`/`@0`) and the ARM answer is byte-identical
  (`123653` bytes, `f6397ed4…`).

`cargo test --offline --no-fail-fast`: **185** test binaries pass. The 9 remaining failures are
pre-existing ledger/portability failures in files this brief may not touch:

* `admissibility_guard` (1) and `axis_a_ledger` (5) — `research/axis-a/coverage.csv` now marks
  `x86.bignum_madd` `official_accepted` while `evidence-dimensions.csv` has no row for it;
* `readme_release_identity` (1) — the README count vs `coverage.csv`;
* `xcii218_sealed_targets` (1) — “the retrospective official set is 255 rows” vs 256;
* `portability_scan` (1) — `/mnt/` in `tools/arm_montredc_pass.capture.ml` and
  `tools/x86_madd_exit.capture.ml` (files this brief must not touch).

These are independent of the emitter change (they read `research/axis-a/` and the committed
harnesses). `cargo clippy --offline --all-targets` is clean.

## 9. What is claimed

* **Claimed:** the blanket x86 refusal is gone; the normal route emits a candidate with no
  target-specific branch; the entry offset, the code span and the preamble state are computed, not
  constant; the ARM answer is byte-identical; the conclusion digest matches `00dd0e49…`.
* **Not claimed:** a `CheckedVerdict`, `hyp=0`, `axiom_mask=[1,2,3]`, emitter provenance for the
  256th row, or that the 12G minor-GC allocation was reproduced and fixed. The row keeps its
  capture-harness provenance.
* No count was hand-edited.

**Commit:** the `staging` commit that carries this receipt (see `git log`).
