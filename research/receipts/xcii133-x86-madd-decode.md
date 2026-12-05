# XCII.133 — the x86 trimmed/entry/exit relationship for `bignum_madd` (T11.21.8)

**Task.** `x86.bignum_madd.BIGNUM_MADD_CORRECT` refused before composition: the
decoded `ret` was at `0x8e` while the statement's exit is `pc + 0x84`, and the
entry is `pc + 0xa`. The working x86 closes (add/sub, and their Windows slices)
compare a decoded `ret` to the stated exit directly, so the madd slice never
reached the mathematical path.

**Outcome.** The relationship is now derived structurally, not by a constant
offset: on x86 the statement's `read RIP s = word (pc + k)` names where
simulation **stops**. For a routine with a callee-saved prologue, the proof
simulates the body and stops at the **first epilogue instruction**; the trailing
`pop`s and the `ret` are run by `X86_PROMOTE_RETURN_STACK_TAC`. The new
`shape::resolve_x86_exit` walks back from the decoded `ret` over exactly the
`pop`s that restore the pre-entry pushes and requires them to start at `pc + k`.
For `bignum_madd` it reproduces `0x84 + 0xa = 0x8e` from the decoded bytes.

The madd task now **reaches the mathematical path** and reports precise
refusals (defect operator and outer contract); it does **not** close. All six
anchors are byte-identical, `cargo test --offline` is green, clippy is clean,
and the ledger is untouched at 253.

---

## 1. Environment

`free -g` before the runs (recorded, as required). `available = 92 G`, so the cap
is `min(12 G, 92/3) = 12 G`. Disk has 161 G free (≥ 3 GB required).

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33          53           0          39          92
Swap:            125          33          92

$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  161G  88% /mnt/1tb_kingston
```

Every command ran through `tools/cap.sh`; no proof was rebuilt; no network.

---

## 2. The exact mapping chain

The evidence is the raw object, not an assertion. `objdump -d -M intel` on
`x86/generic/bignum_madd.o` (raw object offsets; the `ENDBR64` prefix and the
trailing pops/`ret` are shown verbatim):

```
   0: f3 0f 1e fa          endbr64
   4: 53                   push   rbx
   5: 55                   push   rbp
   6: 41 54                push   r12
   8: 41 55                push   r13
   a: 41 56                push   r14
   c: 41 57                push   r15
   e: 48 89 d5             mov    rbp,rdx      <- entry (raw 0xe)
  ...
  85: 4c 89 e8             mov    rax,r13      <- last body instruction
  88: 41 5f                pop    r15          <- first epilogue instruction
  8a: 41 5e                pop    r14
  8c: 41 5d                pop    r13
  8e: 41 5c                pop    r12
  90: 5d                   pop    rbp
  91: 5b                   pop    rbx
  92: c3                   ret                <- raw 0x92
```

`bignum_madd_mc` is bound from this object and `bignum_madd_tmc` is
`define_trimmed` = `TRIM_LIST(4,0)` (verified: `trim_size = 4`,
`trim_tm = TRIM_LIST(4,0)` in the loaded `define_trimmed`). The chain:

| hop | operation | raw object | trimmed (`tmc`) | arithmetic / evidence |
|---|---|---|---|---|
| 0 | raw `.text` | bytes `0x00..0x92`, `ret` byte at `0x92` | — | object text length `0x93` = 147 bytes |
| 1 | strip `ENDBR64` (`f3 0f 1e fa`, 4 bytes) | `0x04..0x92` | `0x00..0x8e` | `0x93 − 4 = 0x8f`; the query's `nonoverlapping (word pc,0x8f)` is the tmc length |
| 2 | entry `read RIP = pc + 0xa` | `0x0e` (`mov rbp,rdx`) | `0x0a` | `0x0e − 4 = 0xa`; `ENDBR64` (4) + six pushes (`1+1+2+2+2+2 = 10 = 0xa`) |
| 3 | decoded instruction addresses | raw `− 4` | `disasm::trim_x86_prefix` subtracts `X86_TRIM_BYTES = 4` | `disasm.rs` |
| 4 | stated exit `pc + 0x84` | `0x88` (`pop r15`) | `0x84` | `0x84 + 4 = 0x88`; this is the **epilogue entry**, not the `ret` |
| 5 | decoded `ret` | `0x92` (`ret`) | `0x8e` | `0x8e + 4 = 0x92` |

The epilogue is six pops: `2+2+2+2+1+1 = 10 = 0xa` bytes. Therefore

```
pc + 0x84   (stated exit, epilogue entry)
      + 0xa (six pops, decoded)
      = pc + 0x8e   (decoded `ret`)
0x8e + 4 (ENDBR64 strip) = 0x92   (raw object `ret`)
```

`bytes_loaded ... (BUTLAST bignum_madd_tmc)` loads `0x8f − 1 = 0x8e` bytes,
i.e. everything up to (not including) the `ret` — which is exactly the region
the simulation runs before the epilogue.

The entry offset and the epilogue length are both `0xa` here. That coincidence
is why a blanket `+ 0xa` would appear to work on this task; it is **not** the
relation, and no such constant is encoded.

---

## 3. Why the old check refused

`build_short` found the decoded `ret` (trimmed `0x8e`) and compared it to the
parsed exit (`0x84`):

```
ROUTE_REASON reason=short-exit-mismatch decoded=0x8e stated=0x84
REFUSED by structure: "x86.bignum_madd.BIGNUM_MADD_CORRECT" returns at offset 0x8e
but the postcondition names pc + 0x84
```

The decoded `ret` was correct. The exit **means** the end of the simulated body
(epilogue entry), not the terminal `ret`.

The six working anchors hid this: `x86.bignum_add` / `x86.bignum_sub` are System
V without a prologue, so their stated exits **are** the `ret`s (epilogue length
0), and the Windows slices already go through `shape::verify_region`, which
derives the epilogue start. `bignum_madd` is the first slice with a System V
callee-saved prologue/epilogue that reaches the generic check.

---

## 4. The fix (structural, no blanket delta)

`src/tools/shape.rs` gains `ExitMapping` and `resolve_x86_exit(all_steps,
region_steps, ret_step, stated)`. It:

1. requires `region_steps[ret_step]` to be a `ret`/`retq`;
2. accepts `stated == ret.address` as the empty epilogue (the System V add/sub
   shape);
3. otherwise requires `stated` to be an instruction boundary, walks **backwards**
   from the `ret` over a run of `pop`s that ends exactly at `stated`, and
   requires those pops, in execution order, to restore exactly the registers the
   pre-entry prologue (`address < entry`) pushed, in reverse push order;
4. returns the epilogue addresses and length. Anything else fails closed.

`src/tools/emit.rs` (`build_short`) now calls this resolver at the two former
direct comparisons (the variable-arithmetic branch and the outer short branch).
For x86 it accepts the statement when the stated exit is the (possibly empty)
epilogue that terminates the decoded `ret`; for ARM the direct comparison is
unchanged. The add/sub path is untouched (`region_arithmetic` still skips the
generic check, and `verify_region` already derives its exits). This is the same
structural rule `derive_windows_region` applies to the Microsoft x64 epilogue;
the epilogue length is read from the decoded bytes, never assumed.

`git diff --stat`:

```
 src/tools/emit.rs  |  97 ++++++++++++++++++++++++++++++++++++++++++----------
 src/tools/shape.rs | 135 ++++++++++++++++++++++++++++++++++++++++++++++++++++++
 tests/xcii133_exit_mapping.rs (new)
```

---

## 5. The four existing x86 anchors still map correctly

Read from the objects and the proof statements (trimmed offsets):

| anchor | ABI | stated exits | decoded `ret`s | epilogue |
|---|---|---|---|---|
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | System V | `0x5c,0x9e,0xb4` | `0x5c,0x9e,0xb4` | none (length 0) |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | System V | `0x65,0xa5` | `0x65,0xa5` | none (length 0) |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | Microsoft x64 | `0x74,0xb8,0xd0` | `0x76,0xba,0xd2` | `pop rsi; pop rdi` (length 2) |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | Microsoft x64 | `0x7d,0xbf` | `0x7f,0xc1` | `pop rsi; pop rdi` (length 2) |

The Windows wrapper pushes `rdi`, `rsi` at trimmed `0x0,0x1` and pops them in
reverse (`rsi`, `rdi`) before the `ret`; the resolver accepts exactly that. The
unit tests (`tests/xcii133_exit_mapping.rs`) pin all four plus the madd mapping.

---

## 6. `bignum_madd` outcome — reaches the mathematical path, no close

After the fix the task passes the exit check (`exit=0x84 ret=0x8e len=0xa
steps=7`) and enters the `VarArith::Madd` arm. Actual output (`.bench/xcii133/madd/run.log`):

```
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=R10 direction=up carry=R14:adc(["R15", "R13", "R14"]) nested=[1:R15:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=R10 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=x86-exit-epilogue exit=0x84 ret=0x8e len=0xa steps=7
REFUSED at close: "x86.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd
(phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e); the typed product
channel is established (T11.21.6), but the composed mechanism still cannot express the
whole routine: ... the inner body (counter RBX) composes per iteration to
`2 EXP 64^2*r15@1 + r13@1 + 2 EXP 64*r14@1 + 2 EXP 64^3*c4 = rax@0*qword ptr [r12] +
r13@0 + 2 EXP 64*r14@0 + 2 EXP 64^2*r15@0 + 2 EXP 64^2*0x0` and sums over its decoded
bound to `... seq_sum (\k. (rax k * qword ptr [r12] k)) N ...`; the defect operator
refuses: the relation is not a covered accumulator window: the recurrence must have
exactly one negative contribution; the outer contract refuses: no destination store is
indexed by the outer counter r10; the positional weight is not derived. ...
```

The precise missing facts (reported, not claimed as a close):

1. **Inner body → accumulator window.** The inner recurrence composes and sums over
   its decoded bound (`RBX`, downward), but the defect operator refuses because the
   composed relation is not a covered accumulator window: it needs exactly one negative
   contribution. This is a relation-shape fact, not the `64x64→128` product.
2. **Outer composition.** `compose_outer` refuses because no destination store is
   indexed by the outer counter `R10`, so the schoolbook positional weight `B^(i+j)`
   is not derived. This is the same terminal instantiation gap seen on ARM.
3. **Terminal range/instantiation.** Even with (1) and (2), the composed relation must
   be instantiated against the stated postcondition with the top-overflow range
   condition set to zero — not yet emitted.

Because it does not close, the evaluator protocol was **not** run and no
answer/size/SHA is claimed for this task.

---

## 7. Non-regression

### 7.1 Six anchors, byte-identical

`emit`/`emit_x86` rebuilt, then all six anchors re-emitted to
`.bench/xcii133/anchors/`:

```
$ sha256sum .bench/xcii133/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt             (376129 B)
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt             (376644 B)
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt             (372319 B)
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt             (376452 B)
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt     (373177 B)
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt     (377206 B)
```

All six match the published identities and byte counts. No accepted emission
changed.

### 7.2 Tests

```
     Running tests/xcii133_exit_mapping.rs
running 5 tests
test madd_exit_names_the_epilogue_and_the_ret_is_ten_bytes_later ... ok
test the_madd_identity_would_fail_the_old_direct_comparison ... ok
test the_resolver_is_fail_closed_on_a_wrong_epilogue ... ok
test a_stated_exit_that_is_not_a_boundary_is_refused ... ok
test the_four_x86_anchors_map_correctly ... ok
test result: ok. 5 passed; 0 failed; ...
```

Full suite (`cargo test --offline`), tail:

```
     Running tests/xcii99_windows_region.rs
running 4 tests ... test result: ok. 4 passed; 0 failed
   Doc-tests tekmerion
test result: ok. 8 passed; 0 failed; 1 ignored
cap.sh: group=1819383 rc=0 ...
```

The ledger test (`tests/axis_a_ledger.rs`) asserts exactly **253**
`official_accepted` rows and passed; no ledger file was modified.

### 7.3 Clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.65s
cap.sh: group=1827616 rc=0 ...
```

---

## 8. What was not done

- No close was obtained for `x86.bignum_madd.BIGNUM_MADD_CORRECT`; the exact
  missing facts are §6 items 1–3. Target rows stay superseded (T11.7.1, T11.20.6).
- No evaluator run (it is conditional on a close).
