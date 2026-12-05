# XCII.100 — independent verification and admission of the two Windows x64 arithmetic tasks

- **Date:** 2026-12-05
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Verified commit:** `dd566ab` "XCII.99 declare Windows x64 verification regions; close
  Windows add/sub (T9.3.2)" — the verifier's base HEAD at start, working tree clean and
  pushed (`## staging...origin/staging`).
- **Role:** independent verifier. The verified code (`src/tools/shape.rs::verify_region`,
  `derive_windows_region`; `src/tools/emit.rs` Windows wiring) was not written by this
  agent. `src/**`, the evaluator, setup and objects were not modified. No tag was touched.
- **Verdict: PASS.** Both `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` and
  `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` reproduce on the unmodified evaluator
  (judge `OK`), are deterministic, replay in the genuine x86 stamp3 session with mask
  `[1,2,3]`, zero hypotheses and zero frees, and the declared regions agree with a direct
  disassembly of the two Windows objects. The four byte anchors are unchanged. Both rows
  are admitted to the Axis A ledger at **253 / 898**.

## 1. Resources (`free -g`)

At start (before any build):

```
               total        used        free      shared  buff/cache   available
Mem:             125          30           4           0          88          94
Swap:            125           0         125
```

At end (after the full suite):

```
               total        used        free      shared  buff/cache   available
Mem:             125          31           4           0          88          94
Swap:            125           0         125
```

`cap = min(12 G, floor(available/3) G) = 12 G` throughout. Project volume
`/dev/nvme1n1p1` had **169 G** available (87 % used) at start and end. No OOM, no cap
fired. Every build, emit, evaluator step, replay and gate ran through `tools/cap.sh`, one
at a time (`CARGO_BUILD_JOBS=1`; one proof/replay module at a time).

## 2. Capped rebuild of `emit_x86` and `emit`

```
$ rm -f target/debug/emit_x86 target/debug/deps/emit_x86-*
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 tools/cap.sh --timeout 1200 12G -- \
    cargo build --offline --bin emit_x86
   Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 9.71s
cap.sh: group=533940 rc=0 sampled_group_peak_rss_kb=1184504 max_process_vmhwm_kb=1175652

$ rm -f target/debug/emit target/debug/deps/emit-*
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 tools/cap.sh --timeout 1200 12G -- \
    cargo build --offline --bin emit
   Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 0.07s
cap.sh: group=534509 rc=0 sampled_group_peak_rss_kb=186312 max_process_vmhwm_kb=190940
```

## 3. Evaluator protocol (unmodified s2n-bignum-bench), fresh `.bench/xcii100/{add,sub}/wd`

All commands were run from `.bench/s2n-bignum-bench`.

### 3.1 add

```
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii100/add/wd \
    --name x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT
rc=0   (query.txt, setup.ml)

$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 \
    --task x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT --mode answer \
    --out ../../.bench/xcii100/add/wd/x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=add phases=5 direction=down counter=RDX head=0x82 test=0x94 ret=0xd2
ROUTE_REASON reason=principal-loop principal=2 head=0x82 tail=0x94 test=0x94 counter=RDX direction=down carry=- nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x3c tail=0x4e test=0x4e counter=R8 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x52 tail=0x64 test=0x64 counter=RDX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=2 head=0x82 tail=0x94 test=0x94 counter=RDX dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=3 head=0x96 tail=0xa8 test=0xa8 counter=R8 dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=4 head=0xc4 tail=0xce test=0xce counter=RDI dir=down loads=0 base=None
ROUTE_REASON reason=verify-region convention=win64 entry=0x18 args={"m": "RDX", "n": "R8", "p": "RDI", "x": "RCX", "y": "R9", "z": "RSI"} stack=[("n", 56), ("y", 64)] preserved=["RDI", "RSI"] exits=0x74,0xb8,0xd0 span=0x18..0xd0 rsp_constant=true
ROUTE_REASON reason=multitail-exits form=add stated=0x74,0xb8,0xd0 decoded=0x74,0xb8,0xd0
ROUTE_REASON reason=arith-close form=add arch=x86 body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_x86
wrote .../answer.txt mode=answer task=x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT entry=0 last=31 neg=false accumulate=[] bytes=373177
cap.sh: group=534613 rc=0 sampled_group_peak_rss_kb=145448 max_process_vmhwm_kb=146604

$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py ../../.bench/xcii100/add/wd 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT: syntactic check PASSED
eval-20261205_012911
cap.sh: group=534659 rc=0 sampled_group_peak_rss_kb=299068 max_process_vmhwm_kb=184020

$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261205_012911 1
/mnt/.../eval-20261205_012911/ml_files_x86_bignum_add.ml: Compiling
    * HOL-Light syntax in effect *
/mnt/.../eval-20261205_012911/ml_files_x86_bignum_add.ml: Running
cap.sh: group=534807 rc=0 sampled_group_peak_rss_kb=1156508 max_process_vmhwm_kb=998412
```

Judge file `eval-20261205_012911/x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT.judge.txt`
(verbatim; `od -c` is exactly `O K`, no trailing newline):

```
OK
```

`eval-20261205_012911/ml_files_x86_bignum_add.run.outlog` (last line, verbatim):

```
PROFILE x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 4.434 OK
```

### 3.2 sub

```
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii100/sub/wd \
    --name x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT
rc=0

$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 \
    --task x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT --mode answer \
    --out ../../.bench/xcii100/sub/wd/x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=sub phases=6 direction=down counter=RDI head=0x6e test=0xb7 ret=0xc1
ROUTE_REASON reason=principal-loop principal=5 head=0x6e tail=0xba test=0xb7 counter=RDI direction=down carry=RAX:neg(["RAX"]) nested=[5:-;5:-;5:RAX:sbb]
ROUTE_REASON reason=phase-detail idx=0 head=0x3c tail=0x4e test=0x4e counter=R8 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x52 tail=0x64 test=0x64 counter=RDX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=2 head=0x6e tail=0x78 test=0x78 counter=RDI dir=down loads=0 base=None
ROUTE_REASON reason=phase-detail idx=3 head=0x8b tail=0x9d test=0x9d counter=RDX dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=4 head=0x9f tail=0xb2 test=0xb2 counter=R8 dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=5 head=0x6e tail=0xba test=0xb7 counter=RDI dir=down loads=2 base=None
ROUTE_REASON reason=verify-region convention=win64 entry=0x18 args={"m": "RDX", "n": "R8", "p": "RDI", "x": "RCX", "y": "R9", "z": "RSI"} stack=[("n", 56), ("y", 64)] preserved=["RDI", "RSI"] exits=0x7d,0xbf span=0x18..0xbf rsp_constant=true
ROUTE_REASON reason=multitail-exits form=sub stated=0x7d,0xbf decoded=0x7d,0xbf
ROUTE_REASON reason=arith-close-sub form=sub arch=x86 body=plan-derived phases=6 fill=0x6e..0x78 mask=RAX exits=0x7d,0xbf
ROUTE_REASON reason=arith-close form=sub arch=x86 body=plan-derived phases=6 fill_merged=true branch=a|b shared=arith_close_x86_sub
wrote .../answer.txt mode=answer task=x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT entry=0 last=35 neg=false accumulate=[] bytes=377206
cap.sh: group=537337 rc=0 sampled_group_peak_rss_kb=145768 max_process_vmhwm_kb=146964

$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py ../../.bench/xcii100/sub/wd 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT: syntactic check PASSED
eval-20261205_013037
cap.sh: group=537389 rc=0 sampled_group_peak_rss_kb=293860 max_process_vmhwm_kb=197080

$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261205_013037 1
/mnt/.../eval-20261205_013037/ml_files_x86_bignum_sub.ml: Compiling
    * HOL-Light syntax in effect *
/mnt/.../eval-20261205_013037/ml_files_x86_bignum_sub.ml: Running
cap.sh: group=537550 rc=0 sampled_group_peak_rss_kb=1063668 max_process_vmhwm_kb=1006472
```

Judge file `eval-20261205_013037/x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT.judge.txt`
(verbatim; `od -c` exactly `O K`):

```
OK
```

`eval-20261205_013037/ml_files_x86_bignum_sub.run.outlog` (last line, verbatim):

```
PROFILE x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 3.589 OK
```

The `PROFILE` wall times differ from the implementer's `4.394` / `3.482` (wall-clock
noise); the verdict token is `OK` in both.

## 4. Determinism

A second independent emission per task is byte-identical:

```
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 \
    --task x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT --mode answer \
    --out ../../.bench/xcii100/add/answer.det2.txt
cap.sh: group=539917 rc=0 ...
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 \
    --task x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT --mode answer \
    --out ../../.bench/xcii100/sub/answer.det2.txt
cap.sh: group=539958 rc=0 ...

ADD_byte_identical
SUB_byte_identical

373177  .bench/xcii100/add/wd/x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT/answer.txt
373177  .bench/xcii100/add/answer.det2.txt
377206  .bench/xcii100/sub/wd/x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT/answer.txt
377206  .bench/xcii100/sub/answer.det2.txt

9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  add answer.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  add answer.det2.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  sub answer.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  sub answer.det2.txt
```

These match the XCII.99 receipt exactly (373177 / `9e5fe2d5…`; 377206 / `035e1634…`).

## 5. Genuine dependency-closed replay (XCII.34 x86 stamp3 harness, one at a time)

The existing harness was reused unchanged. Because `gen_x86.py` hardcodes the XCII.85
workdir and pre-admission audit, the two modules were built with a path-adapted copy
(`.bench/xcii100/gen_x100.py`: only `WD`, the task list, the expected-hash source, the
module prefix `X100_t_`, and the module/gen split differ; the proof-construction logic is
the XCII.34 logic verbatim). The generated modules were placed in the harness's own
`.bench/xcii34/gen/` directory and run by `run_chunk86.sh` unchanged.

### 5.1 add (alone)

```
$ CAP=12G bash .bench/xcii34/run_chunk86.sh x100add x86 3000 X100_t_000
=== COMPILE X100_t_000 01:32:23 ===
=== COMPILE MAIN 01:32:32 ===
=== LINK 01:32:32 ===
=== RUN x100add 01:32:33 timeout=3000s ===
=== DONE x100add rc=0 01:33:36 ===
harness rc=0
```

Markers in `.bench/xcii34/work/x100add.out` (verbatim):

```
X86_TASK_START x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 1796434408.392105
X86_TASK x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT PASS 1,2,3
X86_NHYPS x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 0
X86_NFREES x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 0
X86_REGISTRY x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 3
X86_AXIOMS x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 3
X86_TASK_END x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 1796434416.684433
```

Task-local wall: `1796434416.684433 − 1796434408.392105 = 8.292328 s`.

Cap lines (`x100add.compile.log` + `x100add.err`):

```
compile X100_t_000: cap.sh: group=540088 rc=0 sampled_group_peak_rss_kb=345072 max_process_vmhwm_kb=345072
compile main:      cap.sh: group=540326 rc=0 sampled_group_peak_rss_kb=28700 max_process_vmhwm_kb=13408
link:              cap.sh: group=540371 rc=0 sampled_group_peak_rss_kb=30000 max_process_vmhwm_kb=23644
run:               cap.sh: group=540410 rc=0 sampled_group_peak_rss_kb=348400 max_process_vmhwm_kb=348400
```

### 5.2 sub (alone)

```
$ CAP=12G bash .bench/xcii34/run_chunk86.sh x100sub x86 3000 X100_t_001
=== COMPILE X100_t_001 01:33:42 ===
=== COMPILE MAIN 01:33:52 ===
=== LINK 01:33:52 ===
=== RUN x100sub 01:33:52 timeout=3000s ===
=== DONE x100sub rc=0 01:34:53 ===
harness rc=0
```

Markers in `.bench/xcii34/work/x100sub.out` (verbatim):

```
X86_TASK_START x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 1796434487.392331
X86_TASK x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT PASS 1,2,3
X86_NHYPS x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 0
X86_NFREES x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 0
X86_REGISTRY x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 3
X86_AXIOMS x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 3
X86_TASK_END x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 1796434493.881178
```

Task-local wall: `1796434493.881178 − 1796434487.392331 = 6.488847 s`.

Cap lines (`x100sub.compile.log` + `x100sub.err`):

```
compile X100_t_001: cap.sh: group=541913 rc=0 sampled_group_peak_rss_kb=371572 max_process_vmhwm_kb=374996
compile main:      cap.sh: group=542164 rc=0 sampled_group_peak_rss_kb=28912 max_process_vmhwm_kb=13684
link:              cap.sh: group=542199 rc=0 sampled_group_peak_rss_kb=30100 max_process_vmhwm_kb=23684
run:               cap.sh: group=542247 rc=0 sampled_group_peak_rss_kb=343600 max_process_vmhwm_kb=343824
```

Both replays produce all five required markers: `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`,
`REGISTRY 3`, `AXIOMS 3`. The benchmark's cheated `ml_files` corpus was never loaded.

## 6. Region claims checked against the disassembly (both tasks)

The Windows objects are the ones the upstream proof itself loads:

```
.bench/s2n-bignum/x86/proofs/bignum_add.ml:725-728
  let bignum_add_windows_mc = define_from_elf
     "bignum_add_windows_mc" "x86/generic/bignum_add.obj";;
  let bignum_add_windows_tmc = define_trimmed "bignum_add_windows_tmc" bignum_add_windows_mc;;
```

(the same pattern in `x86/proofs/bignum_sub.ml`). `objdump -d --no-show-raw-insn` on
`.bench/s2n-bignum/x86/generic/bignum_add.obj` and `…/bignum_sub.obj` (both ELF64
relocatable containers in this tree, symbols `bignum_add` / `bignum_sub`) gives raw
addresses; the emitter's `disasm::disassemble` trims the leading 4-byte `endbr64`, so a
declared trimmed offset `t` is raw address `t + 4`.

**Prologue (both objects, raw):**

```
0: endbr64
4: push   %rdi
5: push   %rsi
6: mov    %rcx,%rdi
9: mov    %rdx,%rsi
c: mov    %r8,%rdx
f: mov    %r9,%rcx
12: mov    0x38(%rsp),%r8
17: mov    0x40(%rsp),%r9
1c: xor    %r10,%r10      <- region entry, trimmed 0x18
```

**Exits (add, raw -> trimmed), each is the epilogue entry claimed:**

```
78: pop %rsi   -> trimmed 0x74
79: pop %rdi
7a: ret
bc: pop %rsi   -> trimmed 0xb8
bd: pop %rdi
be: ret
d4: pop %rsi   -> trimmed 0xd0
d5: pop %rdi
d6: ret
```

**Exits (sub, raw -> trimmed):**

```
81: pop %rsi   -> trimmed 0x7d
82: pop %rdi
83: ret
c3: pop %rsi   -> trimmed 0xbf
c4: pop %rdi
c5: ret
```

The sub `neg %rax` that materialises the final borrow is raw `0xc0` (trimmed `0xbc`),
**inside** `[0x18,0xbf)` — consistent with the claim.

**Independent checker** (`.bench/xcii100/check_region.py`) parses the objdump output and
asserts: (1) the prologue is exactly `push %rdi; push %rsi`; (2) every claimed exit is a
`pop %rsi` followed by `pop %rdi; ret`; (3) no region-executed instruction writes `rsp`
(implicit `push`/`pop`/`call`, or `%rsp` as the AT&T destination); (4) `%rsi` is never a
destination inside the region. Actual output:

```
== add ==
prologue: 0x4 push, 0x5 push -> push %rdi, push %rsi
exit trimmed 0x74 (raw 0x78): 0x74: pop    %rsi ; 0x75: pop    %rdi ; 0x76: ret
exit trimmed 0xb8 (raw 0xbc): 0xb8: pop    %rsi ; 0xb9: pop    %rdi ; 0xba: ret
exit trimmed 0xd0 (raw 0xd4): 0xd0: pop    %rsi ; 0xd1: pop    %rdi ; 0xd2: ret
region-executed instructions: 56; rsp writers in [raw 0x1c, 0xd4) excluding exits: []
RSI destinations in region: []
all rets (raw): ['0x76 trimmed', '0xba trimmed', '0xd2 trimmed']

== sub ==
prologue: 0x4 push, 0x5 push -> push %rdi, push %rsi
exit trimmed 0x7d (raw 0x81): 0x7d: pop    %rsi ; 0x7e: pop    %rdi ; 0x7f: ret
exit trimmed 0xbf (raw 0xc3): 0xbf: pop    %rsi ; 0xc0: pop    %rdi ; 0xc1: ret
region-executed instructions: 53; rsp writers in [raw 0x1c, 0xc3) excluding exits: []
RSI destinations in region: []
all rets (raw): ['0x7f trimmed', '0xc1 trimmed']

DISASM_REGION_CHECK PASS
```

**How `RDI,RSI` preservation was checked.** The prologue pushes the incoming `RDI` and
`RSI` (raw `4`,`5`) before overwriting them with the argument moves; every one of the
declared exits begins `pop %rsi; pop %rdi; ret`, restoring exactly that pushed pair in
reverse order. `RSI` is never written inside the region (it is only a store base). `RDI`
is written inside the region (`sub %rdx,%rdi` at raw `0x32`, `sub %r8,%rdi` at raw
`0x7b`), but each exit's `pop %rdi` restores the caller's value, so the callee-saved
contract holds on every return path.

**Nuance recorded honestly.** The XCII.99 receipt says "no instruction in `[0x18, 0xd0)`
writes `rsp`". Taken literally the half-open span contains the earlier exits' `pop %rsi`
(raw `0x78`, `0xbc`) and `pop %rdi` (raw `0x79`, `0xbd`), which do write `rsp`. The
receipt's own §5.1.5 classifies those pops as the epilogue outside the region, and the
region semantics stop *at* the exit PC. The accurate statement, which the checker
verifies, is: **no region-executed instruction writes `rsp`**; the `/`-span endpoints are
epilogue entries. This is a wording imprecision, not a semantic error: `rsp_constant`
holds for every instruction the region executes.

## 7. Non-regression — the four anchors are unchanged

Re-emitted from the committed tree and freshly rebuilt binaries (cap 4 G each):

```
$ tools/cap.sh --timeout 300 4G -- target/debug/emit --task <arm task> --mode answer --out ...
$ tools/cap.sh --timeout 300 4G -- target/debug/emit_x86 --task <x86 task> --mode answer --out ...

fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  376129  arm.bignum_add.BIGNUM_ADD_CORRECT
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  376644  arm.bignum_sub.BIGNUM_SUB_CORRECT
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  372319  x86.bignum_add.BIGNUM_ADD_CORRECT
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  376452  x86.bignum_sub.BIGNUM_SUB_CORRECT
```

All four match the recorded anchors exactly.

## 8. Provenance (`lcs_coverage`) and solver label

Measured with the existing `provenance_tokens` binary against each task's own upstream
proof (it re-emits the answer and re-checks the SHA):

```
$ tools/cap.sh --timeout 300 4G -- target/debug/provenance_tokens \
    --audit .bench/xcii100/mini-audit-windows.json --coverage research/axis-a/coverage.csv \
    --bench .bench/s2n-bignum --emit-dir .bench/xcii100/prov-emit \
    --extra .bench/xcii100/empty-extra.txt --out .bench/xcii100/windows-prov.csv
tasks=2
audit_entries=2
audit_sha_mismatches=0 []
cap.sh: group=544072 rc=0 sampled_group_peak_rss_kb=180964 max_process_vmhwm_kb=178096
```

```
task,arch,ledger,body_tokens,token_run,token_coverage,token_lcs,lcs_coverage,provenance,answer_sha256,audit_sha_match
x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT,x86,unledgered,3204,252,0.078652,3053,0.952871,mixed,9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc,match
x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT,x86,unledgered,3493,256,0.073289,3344,0.957343,mixed,035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc,match
```

Under the rule (`structural` = `lcs_coverage < 0.88`, `ported` ≥ 0.99, else `mixed`), both
are **`mixed`** (0.88 ≤ 0.952871 / 0.957343 < 0.99).

**Solver label — verified from the applied tactic, not the whole answer file.** The
answer inlines a support-library preamble that *defines* `CSAT_TAC`, `BRIDGE_*`, etc.
Extracting the applied tactic exactly as `provenance::applied_tactic` does (the final
`(fun g ->` body, `try ( … ) g` wrapper stripped) gives:

```
add: APPLIED_TACTIC_CHARS 26358, APPLIED_TOKENS 3204  (== body_tokens 3204)
     CSAT_TAC 0, CSAT_PROVE 0, CSAT_REFUTE 0, BRIDGE_FINISH_KEEP_TAC 0,
     BRIDGE_FINISH 0, SAT_TAC 0 -> SOLVER_FREE
     X86_SIM_TAC 29, ASM_SIMP_TAC 22, WORD_RULE 13, ARITH_RULE 51,
     SIMP_TAC 5, REWRITE_TAC 72
sub: APPLIED_TACTIC_CHARS 30331, APPLIED_TOKENS 3493  (== body_tokens 3493)
     CSAT_TAC 0, CSAT_PROVE 0, CSAT_REFUTE 0, BRIDGE_FINISH_KEEP_TAC 0,
     BRIDGE_FINISH 0, SAT_TAC 0 -> SOLVER_FREE
     ASM_SIMP_TAC 22, WORD_RULE 10, ARITH_RULE 54, SIMP_TAC 4, REWRITE_TAC 80
```

A wider token scan of the applied tactics found zero `METIS_TAC`, `MESON_TAC`,
`DECIDE`, `Z3`, `SAT`, `CHEAT_TAC`, `new_axiom`, `CSAT_TAC`, `BRIDGE_FINISH`,
`SAT_TAC`. The label is **`solver-free`**.

## 9. Ledger admission (before → after)

Before (HEAD `dd566ab`):

| item | value |
|---|---|
| `coverage.csv` | 898 rows: **251** accepted, 645 unsupported, 2 superseded |
| provenance (accepted) | structural 115 / ported 71 / **mixed 65** |
| construction (accepted) | generated 207 / transplanted 44 |
| solver (accepted) | solver-free 182 / solver-assisted 69 |
| `xcii22` audit | **253** tasks, counts mixed 65 / ported 71 / structural 115 |
| audit `inference_profiles` | accepted 251, 29 measured, 222 unmeasured |
| `xcii25` replay | **253** rows; `foundational_closure` 251/251; `re_run` 150 |
| `artifact-bindings.csv` | **251** rows |
| `evidence-dimensions.csv` | **251** data rows |

After:

| item | value |
|---|---|
| `coverage.csv` | 898 rows: **253** accepted, 643 unsupported, 2 superseded |
| provenance (accepted) | structural 115 / ported 71 / **mixed 67** |
| construction (accepted) | generated **209** / transplanted 44 |
| solver (accepted) | solver-free **184** / solver-assisted 69 |
| `xcii22` audit | **255** tasks, counts mixed **67** / ported 71 / structural 115 |
| audit `inference_profiles` | accepted **253**, 29 measured, **224** unmeasured |
| `xcii25` replay | **255** rows; `foundational_closure` **253/253**; `re_run` **152** |
| `artifact-bindings.csv` | **253** rows |
| `evidence-dimensions.csv` | **253** data rows, `artifact_bound` `yes` for all 253 |

Admitted rows (`coverage.csv`; `diff` against the snapshot shows exactly these two lines):

```
"x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT","x86","add","","official_accepted","solver-free","mixed","generated:research/receipts/xcii99-windows-regions.md"
"x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT","x86","sub","","official_accepted","solver-free","mixed","generated:research/receipts/xcii99-windows-regions.md"
```

- Audit entries: `answer_sha256 9e5f…` / `035e…`, `own_upstream x86/bignum_add.ml` /
  `x86/bignum_sub.ml`, provenance `mixed`, add body 3204 / run 252 / lcs 3053
  (coverage 0.078652 / 0.952871), sub body 3493 / run 256 / lcs 3344
  (0.073289 / 0.957343).
- Replay rows: PASS, mask `[1,2,3]`, nhyps 0, nfrees 0, registry 3, axioms 3,
  chunks `x100add` / `x100sub`, `identity re-run`, walls 8.292328 s / 6.488847 s,
  construction `generated:research/receipts/xcii99-windows-regions.md`.
- The audit's derived `inference_profiles` block was regenerated with
  `tools/provenance_profiles.sh --write` (29 measured / 224 unmeasured / 253 accepted;
  `--check` then reports `OK: inference_profiles is fresh`). This is derived data.
- Artifact bindings, appended with the real `sha256sum` of the two Windows objects (the
  `.obj` files the upstream proof loads; both are ELF64 relocatable containers in this
  tree):

```
x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT,.bench/s2n-bignum/x86/generic/bignum_add.obj,0ae09767874697493e8fad47433b9728f98459a54f900ea1ae0e94857e4ec1f7,sha256sum .bench/s2n-bignum/x86/generic/bignum_add.obj
x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT,.bench/s2n-bignum/x86/generic/bignum_sub.obj,dc381846051ea6c99bf6516dbc2c3434ffdbd065f8856337ca4861d2b7ed008d,sha256sum .bench/s2n-bignum/x86/generic/bignum_sub.obj
```

- Verdict receipt `research/receipts/xcii100-official-eval-windows.csv`:

```
Problem,Verdict
x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT,OK
x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT,OK
```

- `tools/evidence_dimensions.py` had the new verdict CSV added to `VERDICT_RECEIPTS`
  (kept in step with `tests/axis_a_ledger.rs`), so `historically_accepted` is truthfully
  `yes`. `evidence-dimensions.csv` output: 253 rows; `historically_accepted`,
  `currently_reproducible`, `dependency_closed`, `artifact_bound` and
  `currently_admissible` are `yes=253 no=0 unknown=0`; `independently_constructed` is
  `yes=209 no=44`.
- `coverage.csv` changed by exactly two rows. `artifact-bindings.csv` gained exactly two
  appended CRLF rows. `evidence-dimensions.csv` gained exactly two rows. All other
  aggregates (`coverage-summary.json`, `coverage-by-op.csv`, `coverage-by-family.csv`,
  `REPORT.md`) were regenerated from `coverage.csv`; none was hand-edited.

Derived diffs:

```
coverage-by-op.csv:      add 15,14,0,1 -> 15,15,0,0 ; sub 15,14,0,1 -> 15,15,0,0
coverage-by-family.csv:  (empty family) 122,60,2,60 -> 122,62,2,58
```

## 10. Guards (actual)

Named guards:

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 \
    tools/cap.sh --timeout 3600 12G -- cargo test --offline \
    --test axis_a_ledger --test xcii30_identity --test readme_release_identity --test provenance_span
axis_a_ledger:          test result: ok. 7 passed; 0 failed
provenance_span:        test result: ok. 11 passed; 0 failed
readme_release_identity:test result: ok. 2 passed; 0 failed
xcii30_identity:        test result: ok. 2 passed; 0 failed
cap.sh: group=544714 rc=0 sampled_group_peak_rss_kb=1247656 max_process_vmhwm_kb=1257788
```

The opt-in live identity guard, restricted to the two new tasks, also passes (it re-emits
via `inlined_answer` and compares to the audit hashes):

```
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=…/.bench/xcii100/live_only.txt \
    tools/cap.sh --timeout 900 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --nocapture
test live_answers_match_the_audit_identities ... ok
cap.sh: group=555833 rc=0 sampled_group_peak_rss_kb=39432 max_process_vmhwm_kb=27644
```

Full suite:

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 \
    tools/cap.sh --timeout 3600 12G -- cargo test --offline
rc=0; 93 "test result: ok" binaries, 0 "test result: FAILED"
cap.sh: group=547814 rc=0 sampled_group_peak_rss_kb=1204512 max_process_vmhwm_kb=1207628
```

`tests/xcii99_windows_region.rs` (the implementer's 4-test region guard) is included and
passes; `readme_release_identity` checks the updated README counts against
`coverage.csv`.

**Consistency changes required by the guards (reported honestly):**

- `tests/axis_a_ledger.rs`: new verdict CSV added to the scanned list, accepted
  251→253, `csv_ok` 253→255, solver-free set extended by the two tasks, 253 labelled
  rows, provenance mixed 65→67 and total 251→253, generated 207→209.
- `tools/evidence_dimensions.py`: the new verdict CSV added to `VERDICT_RECEIPTS`.

## 11. What was not verified / caveats

- The `PROFILE` wall time is not reproducible to the millisecond (4.434 / 3.589 s here vs
  `4.394` / `3.482` reported); only the `OK` verdicts and the answer bytes are exact.
- The region's **semantic** interface (the pre/post relation and its HOL composition) was
  not re-proved by this verifier. What was independently checked is the end-to-end
  evaluator `OK`, the exact-byte genuine replay, and the structural facts of §6
  (prologue, exit PCs, epilogue, `rsp`, `RDI`/`RSI`). The `verify_region` derivation
  itself is the implementer's code.
- The XCII.99 sentence "no instruction in `[0x18,0xd0)` writes `rsp`" is imprecise
  because the exit PCs (epilogue entries) lie inside the half-open span; §6 records the
  accurate statement and verifies it.
- The artifact paths are the `.obj` files named by the upstream proofs. Although they
  serve as the Windows-ABI machine code, `objdump` reports them as ELF64 relocatable
  containers in this tree; the binding records their real on-disk SHA-256.
- This verifies the **benchmark environment** outcome (`OK`) and genuine-session
  dependency closure for the exact 373177/377206-byte answers. It does not establish a
  closed dependency-free native theorem; `OK` is scoped to the benchmark's declared
  environment, as elsewhere in the ledger.
- `tools/single_limb_check.ml` was not re-run: the Windows tasks add no new kernel
  lemmas (the mask/negate lemmas were verified in XCII.98 and are already in the shipped
  answer). `TODO.md` T10.1.9's stale "14 single-limb lemmas" wording is pre-existing and
  untouched.
- The replay modules were placed in `.bench/xcii34/gen/` as ephemeral, git-ignored files
  because `run_chunk86.sh` reads that directory; the harness script itself was not
  modified. `.bench/**` is not committed.

## 12. Files touched

- `research/receipts/xcii100-verification-windows.md` (this file)
- `research/receipts/xcii100-official-eval-windows.csv` (new verdict receipt)
- `research/axis-a/{coverage.csv,coverage-summary.json,coverage-by-op.csv,coverage-by-family.csv,REPORT.md,evidence-dimensions.csv,artifact-bindings.csv}`
- `research/receipts/{xcii22-provenance-audit.json,xcii25-dependency-closed-replay.json}`
- `tests/axis_a_ledger.rs` (guard counts extended)
- `tools/evidence_dimensions.py` (new verdict CSV in the scanned list)
- `README.md`, `TODO.md`, `CHANGELOG.md` `[Unreleased]`

`.bench/**` is git-ignored; no `.o`, `.obj`, `.cmx` or benchmark artefact is committed.
`src/**`, the evaluator/setup/objects and tags were not modified.
