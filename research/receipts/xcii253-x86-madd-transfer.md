# XCII.253 — does the ARM `bignum_madd` store-conservation mechanism transfer to x86? (T11.46.4)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (HEAD `8d6e804`, clean at start; no commit, no push — the orchestrator commits)
- Deliverable: a decode investigation and receipt. No proof build, no evaluator, no close.
- **Result, in one line: xcii133 §6 is confirmed literally — x86 `bignum_madd` has no destination
  store indexed by the outer counter `r10` — but it is *not* storeless: the destination write is a
  base-only read-modify-write `addq %r13,(%rsi)` at raw `0x6b`, with the destination position
  carried by a separate pointer induction `addq $0x8,%rsi` (raw `0x7c`) and the counter `incq %r10`
  (raw `0x25`). Verdict: **(ii)** — the store-conservation relation has an x86 analogue, but only
  if the emitter gains a named decoded role X ("pointer-stride base-only RMW destination store").
  It does not transfer with no new role, and it is not structurally blocked by the absence of a
  destination store on the outer back-edge. No close, no theorem, no evaluator `OK`; target **255
  is NOT claimed.**

---

## 1. Objects and environment

The two committed objects (hashes taken for this receipt):

```
$ sha256sum .bench/s2n-bignum/x86/generic/bignum_madd.o \
            .bench/s2n-bignum/arm/generic/bignum_madd.o
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  .bench/s2n-bignum/x86/generic/bignum_madd.o
efbcd67b4041a2d4e909c13558ee06449f4f7b5342ddf151efcbd4ece817d32f  .bench/s2n-bignum/arm/generic/bignum_madd.o
```

Resources at start (`AGENTS.md` §7a):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          46          51           0          27          79
Swap:            125          54          71
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  144G  89% /mnt/1tb_kingston
```

Available memory (79 G) is far above 3× the 12 G cap. All commands ran through `tools/cap.sh`; no
network; no proof build.

Both disassemblies are `llvm-objdump -d --no-show-raw-insn` (the command in the brief). GNU
`objdump` on this host cannot decode AArch64, so `llvm-objdump` is used for both. The addresses are
**raw object offsets**. `disasm::disassemble` also prints Intel syntax (`-M intel`) for x86, and the
emitter's decoded steps are `raw − 4` after `ENDBR64` is stripped; that mapping is shown where it
matters. The Intel-syntax decode the Rust parser actually consumes is quoted in §2.1.

---

## 2. The x86 object — verbatim

### 2.1 `llvm-objdump -d --no-show-raw-insn` (AT&T, as commanded)

```
0000000000000000 <bignum_madd>:
       0:      	endbr64
       4:      	pushq	%rbx
       5:      	pushq	%rbp
       6:      	pushq	%r12
       8:      	pushq	%r13
       a:      	pushq	%r14
       c:      	pushq	%r15
       e:      	movq	%rdx, %rbp
      11:      	xorq	%rax, %rax
      14:      	testq	%rdi, %rdi
      17:      	je	0x88 <Lbignum_madd_end>
      19:      	xorq	%r14, %r14
      1c:      	xorq	%r13, %r13
      1f:      	xorq	%r10, %r10

0000000000000022 <Lbignum_madd_outerloop>:
      22:      	xorq	%r15, %r15
      25:      	incq	%r10
      28:      	movq	%r10, %rax
      2b:      	subq	%r8, %rax
      2e:      	cmovbq	%r15, %rax
      32:      	movq	%rbp, %rbx
      35:      	cmpq	%rbp, %r10
      38:      	cmovbq	%r10, %rbx
      3c:      	movq	%r10, %rdx
      3f:      	subq	%rbx, %rdx
      42:      	subq	%rax, %rbx
      45:      	jbe	0x6b <Lbignum_madd_innerend>
      47:      	leaq	(%rcx,%rax,8), %r12
      4b:      	leaq	-0x8(%r9,%rdx,8), %r11

0000000000000050 <Lbignum_madd_innerloop>:
      50:      	movq	(%r11,%rbx,8), %rax
      54:      	mulq	(%r12)
      58:      	addq	$0x8, %r12
      5c:      	addq	%rax, %r13
      5f:      	adcq	%rdx, %r14
      62:      	adcq	$0x0, %r15
      66:      	decq	%rbx
      69:      	jne	0x50 <Lbignum_madd_innerloop>

000000000000006b <Lbignum_madd_innerend>:
      6b:      	addq	%r13, (%rsi)
      6e:      	adcq	$0x0, %r14
      72:      	adcq	$0x0, %r15
      76:      	movq	%r14, %r13
      79:      	movq	%r15, %r14
      7c:      	addq	$0x8, %rsi
      80:      	cmpq	%rdi, %r10
      83:      	jb	0x22 <Lbignum_madd_outerloop>
      85:      	movq	%r13, %rax

0000000000000088 <Lbignum_madd_end>:
      88:      	popq	%r15
      8a:      	popq	%r14
      8c:      	popq	%r13
      8e:      	popq	%r12
      90:      	popq	%rbp
      91:      	popq	%rbx
      92:      	retq
```

### 2.1.1 The same region in the Intel syntax `disasm.rs` parses (`-M intel`)

```
000000000000001f:      	xor    r10, r10
...
0000000000000025:      	inc    r10
...
000000000000006b:      	add    qword ptr [rsi], r13
000000000000006e:      	adc    r14, 0x0
0000000000000072:      	adc    r15, 0x0
0000000000000076:      	mov    r13, r14
0000000000000079:      	mov    r14, r15
000000000000007c:      	add    rsi, 0x8
0000000000000080:      	cmp    r10, rdi
0000000000000083:      	jb     0x22 <Lbignum_madd_outerloop>
```

The decisive instruction is raw `0x6b`:

```
      6b:      	addq	%r13, (%rsi)          ! AT&T
      6b:      	add    qword ptr [rsi], r13   ! Intel
```

Its destination operand is the **base-only** memory operand `(%rsi)` / `qword ptr [rsi]`: base
`%rsi`, **no index**, scale 1, displacement 0. It is a **read-modify-write** add into memory, not a
plain overwrite store.

The outer counter `%r10` never appears inside a memory operand anywhere in the routine. It is
initialised at raw `0x1f` (`xorq %r10,%r10`), advanced by one at the loop header raw `0x25`
(`incq %r10`), and consumed by register-only address setup (`0x28`–`0x3f`), by the loop test raw
`0x80` (`cmpq %rdi,%r10`), and by the back-edge raw `0x83` (`jb 0x22`).

### 2.2 The x86 index expression at the store

`%rsi` is the destination pointer (second argument, the role ARM's `x1` plays). It is **not**
recomputed from `%r10`; it is carried by `addq $0x8,%rsi` at raw `0x7c`, which executes **after** the
store. `%r10` is incremented **before** the store. With `%r10` starting at 0 and `%rsi` at the
destination base `p`:

| pass | `r10` after `inc` | store address `(%rsi)` | then `rsi += 8` |
|---|---:|---|---|
| 1 | 1 | `p + 0` | `p + 8` |
| 2 | 2 | `p + 8` | `p + 16` |
| … | … | … | … |
| k | k | `p + 8*(k−1)` | `p + 8*k` |

So at the store the destination **limb index** is `r10 − 1`, i.e. the effective address is
`p + 8*(r10 − 1)`. The relation is real but it lives in the *pointer induction*, not in the store's
operand encoding.

---

## 3. The ARM object — verbatim, for comparison

```
0000000000000000 <bignum_madd>:
       0:      	cbz	x0, 0x90 <Lbignum_madd_end>
       4:      	mov	x6, xzr
       8:      	mov	x7, xzr
       c:      	mov	x9, xzr

0000000000000010 <Lbignum_madd_outerloop>:
      10:      	ldr	x8, [x1, x9, lsl #3]
      14:      	adds	x6, x6, x8
      18:      	adcs	x7, x7, xzr
      1c:      	adc	x8, xzr, xzr
      20:      	add	x11, x9, #0x1
      24:      	cmp	x11, x2
      28:      	csel	x12, x11, x2, lo
      2c:      	subs	x11, x11, x4
      30:      	csel	x11, x11, xzr, hs
      34:      	subs	x10, x12, x11
      38:      	b.ls	0x74 <Lbignum_madd_innerend>
      3c:      	lsl	x14, x11, #3
      40:      	add	x14, x14, x3
      44:      	sub	x15, x9, x12
      48:      	lsl	x15, x15, #3
      4c:      	add	x15, x15, x5

0000000000000050 <Lbignum_madd_innerloop>:
      50:      	ldr	x11, [x14], #0x8
      54:      	ldr	x12, [x15, x10, lsl #3]
      58:      	mul	x13, x11, x12
      5c:      	umulh	x11, x11, x12
      60:      	adds	x6, x6, x13
      64:      	adcs	x7, x7, x11
      68:      	adc	x8, x8, xzr
      6c:      	subs	x10, x10, #0x1
      70:      	b.ne	0x50 <Lbignum_madd_innerloop>

0000000000000074 <Lbignum_madd_innerend>:
      74:      	str	x6, [x1, x9, lsl #3]
      78:      	mov	x6, x7
      7c:      	mov	x7, x8
      80:      	add	x9, x9, #0x1
      84:      	cmp	x9, x0
      88:      	b.lo	0x10 <Lbignum_madd_outerloop>
      8c:      	mov	x0, x6

0000000000000090 <Lbignum_madd_end>:
      90:      	ret
```

The decisive instruction is `0x74: str x6, [x1, x9, lsl #3]` — a plain overwrite store whose memory
operand has base `x1`, **index `x9` (the outer counter), scaled `lsl #3` (×8)**. The outer counter is
`x9`, initialised `c: mov x9,xzr` and advanced `80: add x9,x9,#1` immediately before the loop test
`84: cmp x9,x0` and back-edge `88: b.lo`.

---

## 4. Side by side

| property | ARM `bignum_madd` | x86 `bignum_madd` |
|---|---|---|
| destination write at the outer back-edge | `74: str x6, [x1, x9, lsl #3]` | `6b: addq %r13, (%rsi)` / `add qword ptr [rsi], r13` |
| instruction class | plain store (overwrite) | **read-modify-write add** into memory |
| base register | `x1` | `rsi` (second argument, same role) |
| index register in the instruction | `x9` (outer counter), `lsl #3` | **none** — base only |
| scale | `×8` (`lsl #3`) | none (scale 1, no index) |
| outer counter | `x9`; `c: mov x9,xzr`, `80: add x9,x9,#1` | `r10`; `1f: xor r10,r10`, `25: inc r10` |
| destination position | recomputed from the index `x9` each pass | carried by the pointer `rsi`, advanced `7c: add rsi,0x8` |
| limb index at the write | `x9` | `r10 − 1` (counter inc before the store; pointer inc after) |
| **destination store indexed by the outer counter?** | **yes** | **no** |
| order around the back-edge | store `0x74`, counter `0x80`, test `0x84`, branch `0x88` | store `0x6b`, pointer `0x7c`, test `0x80`, branch `0x83` |
| value left for the caller additionally | low limb stored each pass; `8c: mov x0,x6` | each pass RMWs the destination; `85: mov rax,r13` returns the final carry word |

The last row rules out one candidate reading of "a different destination-write shape": x86 does write
the destination array on every pass; the register return `%rax` is only the final carried word, not
the whole result.

---

## 5. Where the current emitter refuses (the recorded obstruction, at the instruction)

`src/tools/arith_derive/eliminate.rs`, `OuterIndexRelation::derive` (L1281–1304), requires the outer
store to match **all** of:

```rust
if !step.mnemonic.starts_with("str") {
    return None;
}
let memory = parse_memory_operand(step.operands.get(1)?)?;
if memory.index.as_deref() == Some(outer_counter.as_str()) && memory.scaled {
    Some(memory)
} else {
    None
}
```

On the x86 object:

1. the destination write's mnemonic is `add`, so `starts_with("str")` is false — it is filtered at
   the first test;
2. even if the mnemonic matched, `parse_memory_operand` expects an ARM `[base, index, lsl #3]`
   operand; the x86 operand is `qword ptr [rsi]`, which has a size prefix and no comma, so the parser
   returns `None`;
3. the memory operand has no index, so `memory.index == Some("r10")` can never hold.

The function therefore returns `OuterCompositionRefusal::NoIndexedStore { counter: "r10" }`:

```
no destination store is indexed by the outer counter r10; the positional weight is not derived
```

That is exactly the xcii133 §6 refusal. It is a *role* absence, not a store absence.

Scope note: `derive` also recognises inner operand loads only by `starts_with("ldr")` (L1339). x86's
inner reads are `movq (%r11,%rbx,8),%rax` and `mulq (%r12)`, so the operand-index steps after the
store would need x86 load roles too. This receipt does not investigate those; it answers the store
question the brief asks.

---

## 6. Verdict

**(ii) The store-conservation relation transfers only if the emitter gains a named decoded role X.**

It is not (i): the current decoded role is specifically a `str` whose memory operand is indexed by
the outer counter, and neither half of that exists on x86.

It is not (iii) as defined in the brief ("no destination store on the outer back-edge"): a
destination write *is* present on the outer back-edge, at raw `0x6b`, between the inner loop's exit
(`69: jne`) and the outer back-edge (`83: jb`). The transfer is therefore not blocked by the absence
of a store; the store exists, but its position is carried by an induction rather than encoded as an
index.

### Role X, stated exactly — pointer-stride, base-only RMW destination store

1. **The instruction.** `add qword ptr [rsi], r13` (AT&T `addq %r13,(%rsi)`), raw object offset
   `0x6b` (trimmed `0x67`). Operands:
   - destination: memory `[rsi]` — base `rsi`, **no index**, scale 1, displacement 0, width 64 bits;
   - source: the low accumulator `r13`.
   It is an unsigned 64-bit read-modify-write: memory becomes `old_destination_limb + r13`, with a
   carry out into the following `adc`.
2. **The pointer induction.** `add rsi, 0x8` (AT&T `addq $0x8,%rsi`), raw `0x7c` (trimmed `0x78`),
   executed **after** the store. It advances the destination pointer by exactly one 8-byte limb per
   outer pass. The base `rsi` is the decoded destination pointer (second argument), initialised once
   and never recomputed from the counter.
3. **The outer counter induction.** `inc r10` (AT&T `incq %r10`), raw `0x25` (trimmed `0x21`),
   executed **before** the store at the loop header; initialised `xor r10,r10`, raw `0x1f` (trimmed
   `0x1b`); loop test `cmp r10,rdi`, raw `0x80` (trimmed `0x7c`).
4. **The index expression the role must yield.** Because the counter increments before the store and
   the pointer increments after it,
   ```
   destination limb at the store  =  r10 − 1
   effective address              =  rsi_entry + 8 * (r10 − 1)
   ```
   The emitter must recover the positional weight `B^(r10−1)` from this pointer induction, not from
   an index operand.
5. **RMW, not overwrite.** Because the write is an `add`, the pre-store destination limb is an
   *input* to the instruction. The ARM zero-trip wiring reads the destination limb at the pre-store
   state and writes the fully-formed limb `sum_s2` with a plain `str`; on x86 the same limb is read
   and rewritten by the `add`, so the frame/conservation step must consume the pre-store limb as
   part of the update rather than assume an overwrite. The whole-array decomposition
   `Z = B^i·z_i + Rghost` and `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` are shape-agnostic about this —
   they only require the pointwise change at limb `i` and preservation elsewhere, and the `add` is
   the only memory write in the outer body — but the accumulator fold's instantiation would have to
   be re-checked against the x86 register arrangement (old destination added by the store; carried
   words `r13`/`r14`; no prologue `add` of the old limb).

So the *store half* of the ARM mechanism has an x86 analogue with role X. The current
`OuterIndexRelation::derive` refuses it at three independent points (§5), and the exact fold
re-instantiation is not established here.

---

## 7. What this does and does not establish

**Establishes (decode only):**

- The exact x86 destination-write shape at the outer back-edge: a base-only RMW `addq %r13,(%rsi)`,
  raw `0x6b` / trimmed `0x67`.
- That `r10` never indexes any memory operand; the destination position is the pointer induction
  `r10 − 1`.
- That xcii133 §6 is literally correct ("no destination store is indexed by `r10`") but does **not**
  mean there is no destination store; the store exists and is on the outer back-edge.
- The precise point of refusal in `OuterIndexRelation::derive`, and the precise role X that would be
  needed.

**Does NOT establish:**

- No evaluator run, no judge `OK`, no `PROFILE` line. None is claimed.
- No theorem and no close. Target **255 is NOT claimed**; the ledger remains at **254/898**.
- That wiring role X closes x86 `bignum_madd`. The RMW fold re-instantiation and the x86 inner-load
  roles (the `ldr`-only filter at L1339) are not investigated or implemented here.
- Nothing about the x86 `.ml` proof file (not read, per the brief).

**Contrast — the ARM close actually obtained (XCII.245).** On ARM the mechanism closed: the emitted
tactic left `0` subgoals (`EMITTED_SUBGOALS=0`, `list-goals` = `GOALS 0`), the official evaluator
returned judge `OK` with `PROFILE arm.bignum_madd.BIGNUM_MADD_CORRECT 4.763 OK`, and the accepted
ledger is **254/898** (`research/receipts/xcii245-zero-trip.md`; `README.md`). That close relies on
`str x6,[x1,x9,lsl #3]` as the indexed destination store at `0x74`. The x86 object has the same
*event* — a destination write on the outer back-edge — at a different *address expression*.

---

## 8. Test

`tests/xcii253_x86_madd_decode.rs` (new) is a pure decode assertion over the committed objects. It
uses the existing `disasm` parser (`disasm::disassemble`, which already strips `ENDBR64` and shifts
x86 addresses by `−4`) and asserts:

- the x86 destination write at trimmed `0x67` is `add`, with a base-only `[rsi]` memory operand and
  `r13` as the added source;
- the pointer induction at trimmed `0x78` is `add rsi, 0x8`;
- the counter induction at trimmed `0x21` is `inc r10`;
- **no instruction's memory operand names `r10`** (the outer counter never indexes memory);
- the ARM store at `0x74` is `str` with a memory operand containing `x1`, `x9`, and `lsl #3`.

It skips cleanly (`eprintln!` + return) when the git-ignored `.bench` objects are absent, matching the
existing tests' pattern. Actual output:

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii253_x86_madd_decode
     Running tests/xcii253_x86_madd_decode.rs (target/debug/deps/xcii253_x86_madd_decode-991860e8909cc684)

running 2 tests
test x86_destination_store_is_base_only_and_the_outer_counter_never_indexes_memory ... ok
test arm_destination_store_is_scaled_by_the_outer_counter ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=1390029 rc=0 sampled_group_peak_rss_kb=27276 max_process_vmhwm_kb=100948
```

Only the x86 destination write is an `add`; it is the sole memory write in the outer body. The
assertion "no memory operand contains `r10`" holds for every instruction, not just stores, because
`r10` appears only in register-only setup, the counter increments, and the loop test.

---

## 9. Acceptance (actual output)

### 9.1 Full suite

```
$ tools/cap.sh 12G -- cargo test --offline
...
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
...
cap.sh: group=1390141 rc=0 sampled_group_peak_rss_kb=502740 max_process_vmhwm_kb=486940
```

Summary over the logged run (`/tmp/xcii253-cargo-test.log`):

```
test result: FAILED blocks : 0
test result: ok     blocks : 171
error lines               : 0
cap.sh rc                 : 0
```

(The previous recorded run in XCII.245 had 166 `ok` blocks; the suite has grown since. The new
`xcii253` target is one of the added `ok` blocks.)

### 9.2 Tree state

```
$ git --no-optional-locks status --short
?? tests/xcii253_x86_madd_decode.rs

$ git --no-pager diff --stat
```

`research/receipts/xcii253-x86-madd-transfer.md` (this file) is created after the status snapshot, so
the final status has both as untracked. `git diff --stat` is empty because both are new, untracked
files. No tracked file, `src/`, `emit.rs`, coverage, sealed artifact, HOL source, prelude, or
`.bench/` content was modified.

---

## 10. Resources and stop condition

Available memory stayed far above 3× the 12 G cap (78–79 G available), disk 144 G free (≥ 3 GB), and
no cap fired. One `cargo test` build and one full suite ran, each under `tools/cap.sh 12G`; the
decode test ran once on its own and once inside the full suite. No proof build, no evaluator, no
network. The verdict is **(ii)**: the ARM store-conservation relation has an x86 analogue only with a
new named decoded role X ("pointer-stride base-only RMW destination store": `add qword ptr [rsi],r13`
at raw `0x6b`, `add rsi,0x8` at `0x7c`, `inc r10` at `0x25`, yielding destination limb `r10 − 1`).
This is a decode result and a receipt, not a close; target 255 is not claimed.
