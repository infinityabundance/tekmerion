# XCII.99 — Windows x64 verification regions for generic add/sub (T9.3.2)

Date: 2026-12-05. Branch `staging`, base `8e75e4f`.

## 1. Result

Both Windows-ABI generic arithmetic tasks **close** through the existing shared
renderer, with the region supplied as a declared value rather than an offset
patch:

| task | judge | PROFILE | answer bytes | SHA-256 |
|---|---|---|---|---|
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | `OK` | `PROFILE x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT 4.394 OK` | 373177 | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | `OK` | `PROFILE x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT 3.482 OK` | 377206 | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` |

The judge files are literally `OK` (2 bytes, no newline) in
`eval-20261205_012016/x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT.judge.txt` and
`eval-20261205_012145/x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT.judge.txt`.

Each answer was emitted twice; the two emissions are byte-identical
(`cmp` clean), and the final source reproduces exactly the judged bytes:

```
9e5fe2d5…  add answer.txt / answer.det2.txt  (373177 bytes)
035e1634…  sub answer.txt / answer.det2.txt  (377206 bytes)
```

## 2. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          30           1           0          92          95
```

`free -g` after the proof runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          30           4           0          88          94
```

Caps used: 4G for each emission/combine/eval run, 12G for `cargo build`,
`cargo clippy`, `cargo test` (all through `tools/cap.sh`). Disk free 170G.

## 3. Corrections to the brief from the actual disassembly

The brief's statement of the region needed three factual corrections; the code
follows the tree, not the brief.

1. **`endbr64` is trimmed.** The declared constant is
   `bignum_*_windows_tmc = define_trimmed … bignum_*_windows_mc`, which drops the
   leading 4-byte `endbr64`. `disasm::disassemble` performs the same trim, so all
   offsets below are relative to the trimmed code. The statement's
   `read RIP s = word(pc + 0x18)` is the trimmed offset of `xor r10,r10`.
2. **The exits are the epilogue entries, not the `ret`s.** The Windows object
   has `pop rsi; pop rdi; ret` at each return path. The statement names the
   `pop rsi` PCs: add `0x74/0xb8/0xd0`, sub `0x7d/0xbf`. The raw `ret`s are two
   bytes later (`0x76/0xba/0xd2` and `0x7f/0xc1`); using `plan.exits` directly
   refused before this change (`multitail-exit-mismatch`).
3. **The template does not define `<THEOREM>_EXEC`.** `ml_files/x86/bignum_add.ml`
   defines `bignum_add_windows_tmc` but no `BIGNUM_ADD_WINDOWS_EXEC`, so the
   execution rule is built from the trimmed constant:
   `(X86_MK_EXEC_RULE bignum_add_windows_tmc)`. The System V siblings keep using
   the template's `BIGNUM_ADD_EXEC`.

The dispatch logic also needed the generic `ret`-address check relaxed for the
arithmetic forms: the check compared the `ret` address to the stated exit, which
is the epilogue entry on Windows. The region's own exit/epilogue verification
replaces that check for add/sub.

## 4. Derived argument map

The prologue (decoded, not assumed) is

```
push rdi
push rsi
mov  rdi, rcx
mov  rsi, rdx
mov  rdx, r8
mov  rcx, r9
mov  r8,  QWORD PTR [rsp+0x38]
mov  r9,  QWORD PTR [rsp+0x40]
```

Applying the Microsoft x64 incoming registers (`p→RCX, z→RDX, m→R8, x→R9`,
`n,y` on the stack) gives the core map

| C argument | incoming (Win64) | core register at entry |
|---|---|---|
| `p` | `RCX` | `RDI` |
| `z` | `RDX` | `RSI` |
| `m` | `R8` | `RDX` |
| `x` | `R9` | `RCX` |
| `n` | `[rsp0+0x28]` | `R8` |
| `y` | `[rsp0+0x30]` | `R9` |

where `rsp0` is the stack pointer on entry to the function (return address at
`[rsp0]`). Because the prologue pushes two registers before reading, the reads
appear in the decoded code as `[rsp+0x38]`/`[rsp+0x40]`; relative to the
region-entry `rsp` the slots are `+0x38`/`+0x40` (recorded as
`stack_arguments = [("n",56),("y",64)]`). `verify_region` derives this map from
the prologue and refuses unless it equals the System V roles the shared close
renders (`RDI,RSI,RDX,RCX,R8,R9`).

## 5. The six region facts, per task

The region is produced by `shape::verify_region` and printed by the emitter as
`ROUTE_REASON reason=verify-region …`. Verbatim (add, then sub):

```
ROUTE_REASON reason=verify-region convention=win64 entry=0x18 args={"m": "RDX", "n": "R8", "p": "RDI", "x": "RCX", "y": "R9", "z": "RSI"} stack=[("n", 56), ("y", 64)] preserved=["RDI", "RSI"] exits=0x74,0xb8,0xd0 span=0x18..0xd0 rsp_constant=true
ROUTE_REASON reason=multitail-exits form=add stated=0x74,0xb8,0xd0 decoded=0x74,0xb8,0xd0
ROUTE_REASON reason=arith-close form=add arch=x86 body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_x86
```

```
ROUTE_REASON reason=verify-region convention=win64 entry=0x18 args={"m": "RDX", "n": "R8", "p": "RDI", "x": "RCX", "y": "R9", "z": "RSI"} stack=[("n", 56), ("y", 64)] preserved=["RDI", "RSI"] exits=0x7d,0xbf span=0x18..0xbf rsp_constant=true
ROUTE_REASON reason=multitail-exits form=sub stated=0x7d,0xbf decoded=0x7d,0xbf
ROUTE_REASON reason=arith-close-sub form=sub arch=x86 body=plan-derived phases=6 fill=0x6e..0x78 mask=RAX exits=0x7d,0xbf
ROUTE_REASON reason=arith-close form=sub arch=x86 body=plan-derived phases=6 fill_merged=true branch=a|b shared=arith_close_x86_sub
```

### 5.1 `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT`

1. **Entry predicate.** `entry = 0x18` (trimmed); argument map
   `p=RDI, z=RSI, m=RDX, x=RCX, n=R8, y=R9`; stack slots `n=[entry_rsp+0x38]`,
   `y=[entry_rsp+0x40]`; `r10` is zeroed by the first region instruction
   (`xor r10,r10`). **Source:** query precondition `read RIP s = word(pc+0x18)`
   and `C_ARGUMENTS [p;z;m;x;n;y]`; prologue moves decoded from
   `x86/generic/bignum_add.obj`.
2. **Permitted exits.** `0x74`, `0xb8`, `0xd0` — the three `pop rsi` epilogue
   entries — each paired with its loop phase from `LoopPlan::exits` (which
   records the `ret`), and asserted equal to the statement's stated exit set.
   **Source:** query postcondition disjunction and `LoopPlan::exits`.
3. **Frame.** `rsp_constant = true`: no instruction in `[0x18, 0xd0)` writes
   `rsp`; there is no `sub rsp/add rsp` pair inside the region. The prologue
   pushes `RDI, RSI` before entry and every epilogue pops `RSI, RDI` then `ret`
   after the exit; the push/pop counts cancel. The region writes only
   `memory :> bignum(z,val p)`. **Source:** decoded prologue/epilogue; region
   scan of the span.
4. **ABI assumptions.** Microsoft x64: first four args in `RCX,RDX,R8,R9`, then
   `[rsp0+0x28]/[rsp0+0x30]` above the 32-byte shadow space. Callee-saved
   `RDI,RSI` are pushed by the prologue and restored by the epilogue (checked
   set-equality and reverse order); `RBX,RBP,R12–R15` and `XMM` are untouched.
   The statement's `MAYCHANGE [RIP; RAX; RDI; RDX; R8; R10] ,, SOME_FLAGS ,,
   events ,, bignum(z,val p)` is consistent: `RSI,RCX,R9` are read-only in the
   region. **Source:** decoded steps and the query's `MAYCHANGE` list.
5. **Exact instruction region.** `span = (0x18, 0xd0)`: every simulated
   instruction starts at an address in `[0x18, 0xd0)`; each path ends at its own
   exit (`0x74`, `0xb8`, or `0xd0`), and no instruction at or after an exit is
   executed by that path. The `ret`s (`0x76/0xba/0xd2`) and the pops are the
   epilogue, outside the region. The statement's `nonoverlapping (word pc,0xd3)`
   covers the trimmed code. **Source:** region exits and decoded steps.
6. **Compositional interface.** The region's pre/post pair is exactly the
   statement's `ensures`: pre = `bytes_loaded … tmc /\ RIP=pc+0x18 /\ C_ARGUMENTS
   [p;z;m;x;n;y] /\ bignum_from_memory(x,m)=a /\ bignum_from_memory(y,n)=b` plus
   the three nonoverlap side conditions; post = `(RIP=pc+0x74 \/ pc+0xb8 \/
   pc+0xd0) /\ bignum_from_memory(z,p) = (a+b) MOD 2^(64p) /\ carry equation`.
   A caller must run the prologue before the entry and the epilogue
   (`pop rsi; pop rdi; ret`) after the exit; the region assumes nothing outside
   `[0x18, 0xd0)`.

### 5.2 `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT`

1. **Entry predicate.** Identical to add: `entry=0x18`, same prologue and
   argument map, same stack slots. **Source:** same prologue in
   `x86/generic/bignum_sub.obj`; query precondition.
2. **Permitted exits.** `0x7d`, `0xbf` — the two `pop rsi` epilogue entries —
   equal to the stated set and paired with their phases. **Source:** query
   postcondition and `LoopPlan::exits`.
3. **Frame.** `rsp_constant = true` on `[0x18, 0xbf)`; prologue pushes `RDI,RSI`,
   epilogues pop `RSI,RDI`, then `ret`. The region writes only `bignum(z,val p)`.
   **Source:** decoded prologue/epilogue and span scan.
4. **ABI assumptions.** As add: `RDI,RSI` preserved by the push/pop pair; the
   statement's `MAYCHANGE [RIP; RAX; RDI; RDX; R8; R10] ,, SOME_FLAGS ,,
   events ,, bignum(z,val p)` matches the region's writes. **Source:** decoded
   steps and the query's `MAYCHANGE`.
5. **Exact instruction region.** `span = (0x18, 0xbf)`; each path ends at its own
   exit (`0x7d` or `0xbf`), and the `neg rax` that materialises the final borrow
   is *inside* the region (it precedes `pop rsi`). The `ret`s
   (`0x7f/0xc1`) and pops are outside. `nonoverlapping (word pc,0xc2)` covers the
   trimmed code. **Source:** region exits and decoded steps.
6. **Compositional interface.** The statement's `ensures`: pre as add; post =
   `(RIP=pc+0x7d \/ pc+0xbf) /\ &(bignum_from_memory(z,p)) = (&a-&b) rem
   &2^(64p) /\ 2^(64p)*val(C_RETURN) + lowdigits a p = bignum_from_memory(z,p) +
   lowdigits b p`. Caller composes prologue/epilogue as for add.

## 6. Evaluator protocol (exact commands)

From `.bench/s2n-bignum-bench`:

```
python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii99/<short>/wd --name <TASK_ID>
../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 --task <TASK_ID> --mode answer --out <wd>/<TASK_ID>/answer.txt
../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py <wd> 1
../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-<ts> 1
```

- add: syntactic check `PASSED`, eval `eval-20261205_012016`, judge `OK`,
  `PROFILE … 4.394 OK`.
- sub: syntactic check `PASSED`, eval `eval-20261205_012145`, judge `OK`,
  `PROFILE … 3.482 OK`.

The first add emission used `BIGNUM_ADD_WINDOWS_EXEC`, which the template does
not define; the syntactic check caught the unbound value. Building the rule from
`bignum_add_windows_tmc` fixed it. The judged add bytes are the final bytes
(`9e5fe2d5…`), not the refused intermediate.

## 7. Non-regression: the four anchors (re-emitted and compared)

| anchor | bytes | SHA-256 |
|---|---|---|
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` |
| `arm.bignum_sub.BIGNUM_SUB_CORRECT` | 376644 | `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9` |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | 376452 | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` |

All four are byte-identical to the recorded anchors. For the System V siblings
`verify_region` runs with `CallingConvention::SysV`, entry `0`, no preserved
registers, and exits equal to `LoopPlan::exits` (the `ret`s), so `exit_post` and
the execution-rule name are unchanged.

## 8. Added lines for the Windows family

`git diff --numstat`:

```
85   14   src/tools/emit.rs
380   0   src/tools/shape.rs
179   0   tests/xcii99_windows_region.rs   (new)
```

The **renderer** (`emit.rs`) grew by **85 added lines** (14 removed, net +71) —
0.115 of the 742 lines the addition renderer originally took. It is not a second
renderer: both Windows tasks go through the existing `arith_close_x86` /
`arith_close_x86_sub` bodies; the only changes are the region wiring and the
`exit_post`/exec-rule source. The 380 lines in `shape.rs` are the reusable
declaration/derivation (`CallingConvention`, `RegionExit`, `VerifyRegion`,
`verify_region`, `derive_windows_region`), shared by both routines and by any
future Windows slice; 179 lines are the integration test.

`the_classifier_source_names_no_routine_and_no_field_constant` still passes:
the added `shape.rs` text names no task, family or field literal.

## 9. Validation

`cargo clippy --offline --all-targets -- -D warnings`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.74s
cap.sh: group=514920 rc=0 sampled_group_peak_rss_kb=1470544 max_process_vmhwm_kb=720740
```

`cargo test --offline`:

```
rc=0
93 × "test result: ok"
0 × "test result: FAILED"
cap.sh: group=515666 rc=0 sampled_group_peak_rss_kb=7817304 max_process_vmhwm_kb=2356416
```

The new `tests/xcii99_windows_region.rs` (4 tests) asserts the derived argument
map, stack slots, exits, preserved registers, `rsp_constant`, span and epilogue
lengths for both Windows objects, and the System V degeneracy. It skips itself if
`.bench/s2n-bignum` is absent.

## 10. What did not close

Nothing in this task. Both `BIGNUM_ADD_WINDOWS_CORRECT` and
`BIGNUM_SUB_WINDOWS_CORRECT` are judge `OK`.

The two witnesses are still `plan.exits` (the decoded `ret`s) for the generic
`LoopPlan`; the region maps each to the epilogue entry rather than changing
`collect_exits`, so non-arithmetic consumers of `LoopPlan` are unaffected.

## 11. Files changed

- `src/tools/shape.rs` — `CallingConvention`, `RegionExit`, `VerifyRegion`,
  `verify_region`, `derive_windows_region`.
- `src/tools/emit.rs` — keep the pre-entry slice; derive and print the region;
  compare stated exits to region exits; skip the generic `ret` check for
  add/sub; build the exec rule from `<base>_tmc`; pass the region to the two
  closes; `exit_post` from `region.exits`.
- `tests/xcii99_windows_region.rs` — new.
- `TODO.md` — T9.3.2 updated (below).
- `CHANGELOG.md` — `[Unreleased]` entry.
