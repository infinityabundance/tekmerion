# XCII.95 — x86 generic addition closes through a plan-derived adapter (T9.3.1 partial)

- **Date:** 2026-12-05
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `737dfd8`
  (`git --no-pager log --oneline -1` at start:
  `737dfd8 (HEAD -> staging, origin/staging) XCII.94: structural provenance independence graph check (T10.7.3 partial)`).
- **Binary used for x86.** The ARM emitter is `target/debug/emit`; the x86 emitter is
  `target/debug/emit_x86` (separate `src/bin`). Every x86 command below invokes `emit_x86`;
  the brief's generic `emit` line maps to the architecture's binary.

## Result (honest)

- **`x86.bignum_add.BIGNUM_ADD_CORRECT` is accepted** by the unmodified official
  s2n-bignum-bench evaluator: judge `OK`, `PROFILE x86.bignum_add.BIGNUM_ADD_CORRECT 3.698 OK`.
- **`x86.bignum_sub.BIGNUM_SUB_CORRECT` does not close.** The emitter still refuses at
  `arith_b_coefficient` (see §6). No sub answer was produced, combined or judged.
- **Windows variants (`x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT`,
  `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT`) were not attempted** (T9.3.2 remains open).
- **Added lines: `692 insertions / 0 deletions` in `src/tools/emit.rs`** (`git diff --numstat`).
  This **exceeds the < 300 target** in the brief and is reported honestly in §7; it is not a
  byte-compatible reuse of the ARM renderer, because the x86 control flow differs structurally.

## 1. `free -g`

Start of the task:

```
               total        used        free      shared  buff/cache   available
Mem:             125          22           1           0         101         103
Swap:            125           0         125
```

After the runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          25           4           0          95         100
Swap:            125           0         125
```

Project volume: `/dev/nvme1n1p1` 1.3 T, 171 G available (87% used). No OOM. Every build,
emit, combine, kernel run and gate ran through `tools/cap.sh`, one at a time: `4G` for the
evaluator (the brief's cap), `6G` for `cargo test`/`clippy`; `cap = min(12G, available/3) ≈ 12G`
on this host, so all runs were under the cap.

## 2. `x86.bignum_add` — the evaluator protocol (actual)

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii95/x86.bignum_add/wd \
    --name x86.bignum_add.BIGNUM_ADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 \
    --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
    --out ../../.bench/xcii95/x86.bignum_add/wd/x86.bignum_add.BIGNUM_ADD_CORRECT/answer.txt
ROUTE_REASON reason=arith-close form=add arch=x86 body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_x86
wrote …/answer.txt mode=answer task=x86.bignum_add.BIGNUM_ADD_CORRECT entry=0 last=29 neg=false accumulate=[] bytes=372319
$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py ../../.bench/xcii95/x86.bignum_add/wd 1
x86.bignum_add.BIGNUM_ADD_CORRECT: syntactic check PASSED
eval-20261204_235908
cap.sh: group=288972 rc=0 sampled_group_peak_rss_kb=294868 max_process_vmhwm_kb=183200
$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261204_235908 1
cap.sh: group=289123 rc=0 sampled_group_peak_rss_kb=1013276 max_process_vmhwm_kb=996912
```

Judge file `eval-20261204_235908/x86.bignum_add.BIGNUM_ADD_CORRECT.judge.txt`:

```
OK
```

`eval-20261204_235908/ml_files_x86_bignum_add.run.outlog` (last line):

```
PROFILE x86.bignum_add.BIGNUM_ADD_CORRECT 3.698 OK
```

### Determinism

Two independent emissions are byte-identical:

```
$ cmp -s answer.txt /tmp/add_det2.txt && echo byte-identical
byte-identical
```

Answer size **372319 bytes**; SHA-256
`04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479`.

No `CHEAT_TAC`, no `*_CORE_CORRECT` premise, no `new_axiom` in the answer; the judge writes
`OK` only when `axioms_before = axioms_after`.

## 3. Decoded x86 addition slice (no hard-coded offsets)

`emit_x86` decodes the trim-relative slice from `.bench/s2n-bignum/x86/generic/bignum_add.o` and
prints:

```
ROUTE_REASON reason=variable-arith form=add phases=5 direction=down counter=RDX head=0x68 test=0x7a ret=0xb4
phase 0 head=0x24 tail=0x36 loads=2 counter=R8
phase 1 head=0x3a tail=0x4c loads=1 counter=RDX
phase 2 head=0x68 tail=0x7a loads=2 counter=RDX
phase 3 head=0x7c tail=0x8e loads=1 counter=R8
phase 4 head=0xa8 tail=0xb2 loads=0 counter=RDI
multitail-exits stated=0x5c,0x9e,0xb4 decoded=0x5c,0x9e,0xb4
```

Every offset, counter, phase and exit in the emitted tactic is derived from `shape::LoopPlan`
and the decoded steps: `split_clamp = steps[first_branch-1].address` (0x11);
`split_main1 = after_loop_landing(main_a.tail_step)` (0x49);
`split_tail1 = steps[tail_a.tail_step+3].address` (0x57, the carry-materialisation `test`);
`split_main2`/`split_tail2` (0x7c/0x99); `split_pad = steps[pad.head_step+1].address` (0xac).
Register roles come from the statement (`regs`: `p z m x n y` → `RDI RSI RDX RCX R8 R9`), the
index `ri` from `first_dest(main_a body, "inc")` (R10), the carry flag from
`derive::carried_flag_register("x86", principal)` (CF), and the return/carry register `ret`
from the materialisation step after the first tail (RAX). The x86-specific semantics are:
`adc` threads the CF boolean (so the loop carry encoding is `CarryEncoding::BooleanFlag`),
and the destination store is through the index register `[rsi+r10*8]` whose own `inc r10`
is the decoded `ri`.

## 4. Non-regression — ARM anchors unchanged

Re-emitted with the same binary after the edit:

```
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out add_anchor.txt
$ sha256sum add_anchor.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  add_anchor.txt   (376129 bytes)
$ target/debug/emit --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out sub_anchor.txt
$ sha256sum sub_anchor.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  sub_anchor.txt   (376644 bytes)
```

Both are the recorded XCII.88 anchors. The ARM code path is untouched (the x86 renderer is a
separate function; `arith_close_arm` was not modified).

## 5. Gates

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 3.47s
cap.sh: group=291589 rc=0 …
```

`cargo test --offline` (tail; every suite `ok`, 0 failed):

```
test result: ok. 14 passed; 0 failed; ...
test result: ok. 68 passed; 0 failed; ...
...
test result: ok. 9 passed; 0 failed; ...
test result: ok. 3 passed; 0 failed; ...
test result: ok. 4 passed; 0 failed; 1 ignored; ...
cap.sh: group=292296 rc=0 sampled_group_peak_rss_kb=2266280 max_process_vmhwm_kb=1310928
```

## 6. `x86.bignum_sub` — precise obstruction

`emit_x86 --task x86.bignum_sub.BIGNUM_SUB_CORRECT --mode answer` decodes a **six-phase** plan:

```
ROUTE_REASON reason=variable-arith form=sub phases=6 direction=down counter=RDI head=0x56 test=0x9d ret=0xa5
principal-loop principal=5 head=0x56 tail=0xa0 counter=RDI carry=RAX:neg(["RAX"]) nested=[5:-;5:-;5:RAX:sbb]
phase 0 head=0x24 tail=0x36 loads=2 counter=R8
phase 1 head=0x3a tail=0x4c loads=1 counter=RDX
phase 2 head=0x56 tail=0x60 loads=0 counter=RDI
phase 3 head=0x71 tail=0x83 loads=2 counter=RDX
phase 4 head=0x85 tail=0x98 loads=1 counter=R8
phase 5 head=0x56 tail=0xa0 loads=2 counter=RDI
multitail-exits stated=0x65,0xa5 decoded=0x65,0xa5
```

and then refuses:

```
ROUTE_REASON reason=arith-residual form=sub path=3/3 ...
arithmetic form disagrees with the decoded carry chain
```

The refusal is `arith_b_coefficient` in `lower_arith_close`. The precise, unfilled obligation is:

- **Obligation:** the borrow-chain close over the principal phase, at PC `0x56` (the pad loop
  `tailloop`, merged with the second branch's zero-fill so it decodes as `principal=5` with
  `source_loads=2`, not the operand walk).
- **Missing fact / representation:** x86 subtraction materialises the borrow as a **word mask**:
  `sbb rax,rax` at `0x52` and `0x9e` leaves `0` or `0xffff_ffff_ffff_ffff` in RAX
  (`CarryEncoding::WordMask { width: 64 }`, the brief's `-1`), and `neg rax` at `0x66`/`0xa6`
  converts it to the `0/1` return value for `C_RETURN`. The two branches then share the pad loop
  at `0x56..0xa0` (exit PCs `0x65`, `0xa5`). The addition close assumes five phases with the
  fixture's `loads 2,1,2,1,0` layout and a `BooleanFlag` carry threaded through the walks; it
  cannot accept the six-phase, mask-carry, shared-pad sub slice. Closing sub needs a mask-based
  borrow invariant and a shared pad, i.e. a genuinely different body, not a parameter tweak.

## 7. Added-lines figure, shared-vs-x86-specific split

- `src/tools/emit.rs`: **692 insertions, 0 deletions** (`arith_close_x86` = 682 lines;
  dispatch = 10 lines). The committed diff is exactly the new function plus its routing, because
  the working tree was restored from `HEAD` and the additions were re-inserted textually (the
  editor had reformatted unrelated code; that noise is not in the diff).
- **Shared:** the decoding and derivation are the existing helpers — `shape::LoopPlan`,
  `derive::Step`, `derive::carried_flag_register`, `derive::carry_encoding`,
  `branch_target_index`, `after_loop_landing`, `is_switch`, `is_unconditional`,
  `step_index_at`, `first_dest`, `hol_reg`, `generalise_short`, and the arithmetic lemma names
  (`ACCUMULATE_ADC`, `ACCUMULATE_ADC_0`, shared via `common/misc.ml`).
- **x86-specific:** the tactic body — the `X86_SIM_TAC`/`X86_STEPS_TAC` simulation, the
  `ENSURES_WHILE_PUP_TAC` loops with the `read ZF s <=> i = k` conjunct, the `RDX = m-n+1`
  pre-test counter, the `RAX` carry materialisation after each tail, and the pad loop. This is
  **~682 lines**, i.e. a second renderer adapted to x86 rather than an extraction of the ARM
  body. The ARM body cannot be reused byte-for-byte because the x86 loops terminate by
  `dec`+`jne` (PUP + ZF) where ARM uses `subs`+`b.ne` (UP), and because the x86 carry is
  materialised into `RAX` (`val(read RAX)`) where ARM keeps it in `CF` (`bitval(read CF)`).
  **This is the honest reason the < 300-line target was missed**; it is not disguised by
  compressing the source.

## 8. Files touched

- `src/tools/emit.rs` — new `arith_close_x86` (addition) and its routing in `build_short`;
  `arith_close_arm` unchanged.
- `research/receipts/xcii95-x86-arith-close.md` (this file).
- `TODO.md` — `T9.3.1` updated per task.
- `CHANGELOG.md` `[Unreleased]`.

No change to `research/axis-a/coverage.csv`, `REPORT.md`, `.bench/s2n-bignum-bench/**`,
problem statements, objects, README or tags.
