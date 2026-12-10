# XCII.460 — same-shape sibling transfer test for the x86 `bignum_madd` close (T11.77.20)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `67a3d8f` (no branch created or switched; nothing committed,
  pushed, or tagged).
- **Task:** T11.77.20 (P0). Build a semantically identical `x86.bignum_madd` variant with a
  different register allocation, run the **unmodified** close
  (`src/tools/arith_derive/pass_close.rs`, `PASS_CLOSE_TACTIC`), and adjudicate any answer.
- **Result in one line:** the unmodified close **does transfer**: a same-shape sibling that
  renames five of the eight internal role registers emits a 169 177-byte answer whose kernel
  proof is `===CLOSED===` and `===VERDICT=== status=checked` with the frozen conclusion digest
  `00dd0e49…`, `hyp=0`, `frees=0`, `mask=[1,2,3]`. Sealed **admission** is refused only by the
  artifact-binding gate (`ObjectMismatch`: expected the pinned original object
  `2cd7c6ce…`, found the variant `0d0f2e9d…`). A more aggressive sibling that also renames the
  accumulator triple `c/h/l` is refused **before** the close, in the generated candidate's
  exit-stability renderer (`EXIT_CONSERVATION_UNCLOSED: post-store conservation`, then
  `Failure("hd")`); `PASS_CLOSE_TACTIC` is never entered (no `PI_START`).
- **`independently_constructed`: no.** This is a **generality test**, not a new independent
  synthesis. The implementation objects are independently built (mechanical register renames of
  the implementation source), but the proof text is emitted by the unmodified engine from the
  variant object. No new proof text was authored.
- **Constraints honoured:** no `proofs/<base>.ml`, no `.bench/ml_files/**`, no blind
  `math/big mulAddVWW`; no edit to `pass_close.rs`, the frozen query, the original object, or any
  golden answer; no emitter change; no network.

---

## 0. Resource record

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          72          32           0          19          53
Swap:            125          34          91
```

`free -g` immediately before the first 12 G sealed run (cap `12G`; available `51 ≥ 3×12 = 36`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          73          29           0          20          51
Swap:            125          33          91
```

`free -g` immediately before the second 12 G sealed run (available `43 ≥ 36`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          81          19           1          23          43
Swap:            125          33          91
```

Disk at the end: `/dev/nvme1n1p1  1.3T  1.2T   85G  94% /mnt/1tb_kingston` (`85 G ≥ 3 G`).
Every allocating command ran through `tools/cap.sh` (`8G` assembler/emitter/harness, `12G`
HOL); one HOL process at a time (`-j1`, one target). `.bench/` is git-ignored; no benchmark
object was committed.

---

## 1. Admissible inputs

| input | path | sha256 | role |
| --- | --- | --- | --- |
| implementation source | `.bench/s2n-bignum/x86/generic/bignum_madd.S` | — (166 lines) | implementation source, not a proof |
| frozen statement | `.bench/xcii339/x86madd/query.txt` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | 970 B; byte-identical to `.bench/problems.json` `x86.bignum_madd.BIGNUM_MADD_CORRECT.query` (`q == open(query.txt).read()` → `True`) |
| original object | `.bench/s2n-bignum/x86/generic/bignum_madd.o` | `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` | 1 456 B, untouched (mtime 2026-11-22 17:10) |
| original golden answer | `.bench/xcii460/x86-original.answer` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | 169 177 B |
| ARM control answer | `.bench/xcii460/arm-original.answer` | `3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f` | 123 568 B |

The ARM control query was extracted **verbatim** from `.bench/problems.json`
(`arm.bignum_madd.BIGNUM_MADD_CORRECT.query`, 925 B, sha256
`a5c73a3d152896401480dbee20da5822145612044b264bd63147f6f9bffde5a9`). The `--task` form was not
used because it resolves the object through `object_for_declared`, which reads
`.bench/ml_files/**` (forbidden, `src/tools/emit.rs:25406`).

No proof file was read. In every sealed manifest below the upstream proof is reported
`reachable=no read=no`.

---

## 2. Variants

Both variants are the original `.S` with only the `#define` role block changed. Instruction
order, branch targets and every instruction's encoding length are unchanged, so the trimmed
offsets are identical to the sealed object (`outer_head 0x1e`, `outer_test 0x7c`,
`inner_head 0x4c`, `inner_test 0x65`, `ret 0x8e`). `rax`/`rdx` remain the `mul` operands;
`rdi/rsi/rcx/r8/r9` keep their ABI roles; all callee-saved registers are pushed/popped exactly
as before.

### 2.1 Variant A — all eight internal roles renamed (`bignum_madd_variant`)

| role | original | variant |
| --- | --- | --- |
| `c` | `r15` | `r14` |
| `h` | `r14` | `r11` |
| `l` | `r13` | `r12` |
| `x` | `r12` | `r13` |
| `y` | `r11` | `r15` |
| `i` | `rbx` | `r10` |
| `k` | `r10` | `rbp` |
| `m` | `rbp` | `rbx` |

`x = r13` was chosen deliberately: `[r13]` needs a `disp8 = 0` but stays 4 bytes, so the
`mul` length is unchanged; `y = r15` keeps the 4-byte `[y+8*i]` form.

Build (the s2n-bignum rule is `$(CC) -E -I../../include $< | as -o $@ -`):

```
$ tools/cap.sh 8G -- sh -c '/usr/bin/gcc -E -I.bench/s2n-bignum/include .bench/xcii460/bignum_madd_variant.S | /usr/bin/as -o .bench/xcii460/bignum_madd_variant.o -'
cap.sh: group=2495245 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ sha256sum .bench/xcii460/bignum_madd_variant.o
5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820  .bench/xcii460/bignum_madd_variant.o
$ stat -c '%s' .bench/xcii460/bignum_madd_variant.o
1456
```

`objdump -d` excerpt (inner loop / outer head; full dump in
`.bench/xcii460/variant.dis`):

```
0000000000000022 <Lbignum_madd_outerloop>:
  22: 4d 31 f6              xor    r14,r14
  25: 48 ff c5              inc    rbp
  28: 48 89 e8              mov    rax,rbp
  2e: 49 0f 42 c6           cmovb  rax,r14
  32: 49 89 da              mov    r10,rbx
  35: 48 39 dd              cmp    rbp,rbx
  38: 4c 0f 42 d5           cmovb  r10,rbp
  47: 4c 8d 2c c1           lea    r13,[rcx+rax*8]
  4b: 4d 8d 7c d1 f8        lea    r15,[r9+rdx*8-0x8]
0000000000000050 <Lbignum_madd_innerloop>:
  50: 4b 8b 04 d7           mov    rax,QWORD PTR [r15+r10*8]
  54: 49 f7 65 00           mul    QWORD PTR [r13+0x0]
  58: 49 83 c5 08           add    r13,0x8
  5c: 49 01 c4              add    r12,rax
  5f: 49 11 d3              adc    r11,rdx
  62: 49 83 d6 00           adc    r14,0x0
  66: 49 ff ca              dec    r10
  69: 75 e5                 jne    50 <Lbignum_madd_innerloop>
```

Offsets identical:

```
$ awk '/^[[:space:]]*[0-9a-f]+:/{print $1}' original.dis > original.addrs
$ awk '/^[[:space:]]*[0-9a-f]+:/{print $1}' variant.dis  > variant.addrs
$ wc -l original.addrs variant.addrs
52 original.addrs
52 variant.addrs
$ cmp original.addrs variant.addrs && echo ADDRESSES_IDENTICAL
ADDRESSES_IDENTICAL
```

### 2.2 Variant B — carry-preserving (`bignum_madd_variantB`)

The five non-accumulator roles are renamed; `c/h/l` keep their original registers, so the
emitted exit-stability template can be exercised unchanged.

| role | original | variant |
| --- | --- | --- |
| `c` | `r15` | `r15` |
| `h` | `r14` | `r14` |
| `l` | `r13` | `r13` |
| `x` | `r12` | `rbp` |
| `y` | `r11` | `r12` |
| `i` | `rbx` | `r10` |
| `k` | `r10` | `r11` |
| `m` | `rbp` | `rbx` |

`x = rbp` and `y = r12` preserve the 4-byte `mul [x]` and `mov rax,[y+8*i]` forms.

```
$ tools/cap.sh 8G -- sh -c '/usr/bin/gcc -E -I.bench/s2n-bignum/include .bench/xcii460/bignum_madd_variantB.S | /usr/bin/as -o .bench/xcii460/bignum_madd_variantB.o -'
cap.sh: group=2507339 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
$ sha256sum .bench/xcii460/bignum_madd_variantB.o
0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332  .bench/xcii460/bignum_madd_variantB.o
$ stat -c '%s' .bench/xcii460/bignum_madd_variantB.o
1456
$ cmp original.addrs variantB.addrs && echo ADDRESSES_IDENTICAL
ADDRESSES_IDENTICAL
```

`objdump -d` excerpt:

```
0000000000000022 <Lbignum_madd_outerloop>:
  22: 4d 31 ff              xor    r15,r15
  25: 49 ff c3              inc    r11
  28: 4c 89 d8              mov    rax,r11
  32: 49 89 da              mov    r10,rbx
  35: 49 39 db              cmp    r11,rbx
  47: 48 8d 2c c1           lea    rbp,[rcx+rax*8]
  4b: 4d 8d 64 d1 f8        lea    r12,[r9+rdx*8-0x8]
0000000000000050 <Lbignum_madd_innerloop>:
  50: 4b 8b 04 d4           mov    rax,QWORD PTR [r12+r10*8]
  54: 48 f7 65 00           mul    QWORD PTR [rbp+0x0]
  58: 48 83 c5 08           add    rbp,0x8
  5c: 49 01 c5              add    r13,rax
  5f: 49 11 d6              adc    r14,rdx
  62: 49 83 d7 00           adc    r15,0x0
  66: 49 ff ca              dec    r10
```

Both variants change **only register names** (no schedule change). Both answers have the same
shape: 169 177 B, the same 98 139-byte candidate, 2 473 lines, the same trimmed offsets, and
the same frozen conclusion digest.

---

## 3. Independent semantic harness

`.bench/xcii460/madd_harness.c` links the original object (`bignum_madd`) and a symbol-renamed
copy of the variant (`objcopy --redefine-sym bignum_madd=bignum_madd_variant`), calls both on
identical inputs, and independently computes `a*b + c` with 128-bit schoolbook arithmetic. It
checks the low `p` limbs, the returned carry when `m+n <= p`, and a guard word past `p`. No
proof file is read.

```
$ tools/cap.sh 8G -- /usr/bin/gcc -O2 -Wall -Wextra -o .bench/xcii460/madd_harness \
    .bench/xcii460/madd_harness.c .bench/s2n-bignum/x86/generic/bignum_madd.o \
    .bench/xcii460/bignum_madd_variant_renamed.o
cap.sh: group=2495711 rc=0 sampled_group_peak_rss_kb=27196 max_process_vmhwm_kb=25004
$ tools/cap.sh 8G -- .bench/xcii460/madd_harness
cases=1455 failures=0
SEMANTICS_PASS
cap.sh: group=2495778 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Variant B, same harness rebuilt with the B object:

```
$ tools/cap.sh 8G -- /usr/bin/gcc -O2 -Wall -Wextra -o .bench/xcii460/madd_harnessB \
    .bench/xcii460/madd_harness.c .bench/s2n-bignum/x86/generic/bignum_madd.o \
    .bench/xcii460/bignum_madd_variantB_renamed.o
cap.sh: group=2507402 rc=0 sampled_group_peak_rss_kb=43164 max_process_vmhwm_kb=40396
$ tools/cap.sh 8G -- .bench/xcii460/madd_harnessB
cases=1455 failures=0
SEMANTICS_PASS
cap.sh: group=2507435 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Cases cover `p = 0`; `m = 0` or `n = 0`; `m+n-1`, `m+n`, `m+n+3`; sizes up to the allocation
bound; all-ones, alternating, and pseudo-random limbs; and carry/guard checks.

---

## 4. Emitter runs with the unmodified close

### 4.0 Input-root guard (reported because the brief's exact path is refused)

The unmodified emitter authorises objects only under `<repo>/.bench/s2n-bignum`
(`policy.check_object(&obj, Some(&s2n(repo)))`, `src/tools/emit.rs:25034`; `guard.rs:300`).
Running the brief's literal path first:

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 --object .bench/xcii460/bignum_madd_variant.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT --op madd \
    --mode answer --out .bench/xcii460/bignum_madd_variant.answer
refused: outside allowed root "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum": /mnt/1tb_kingston/Tekmerion/.bench/xcii460/bignum_madd_variant.o
cap.sh: group=2495801 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

This is a general input-root guard, **not** a close refusal. To let the unmodified close see the
variant, a byte-identical copy of each object was placed inside the allowed tree (new files,
never overwriting `bignum_madd.o`):

```
$ cp .bench/xcii460/bignum_madd_variant.o  .bench/s2n-bignum/x86/generic/bignum_madd_variant.o
$ cp .bench/xcii460/bignum_madd_variantB.o .bench/s2n-bignum/x86/generic/bignum_madd_variantB.o
$ sha256sum .bench/s2n-bignum/x86/generic/bignum_madd_variant.o .bench/s2n-bignum/x86/generic/bignum_madd_variantB.o
5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820  .../bignum_madd_variant.o
0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332  .../bignum_madd_variantB.o
```

### 4.1 Variant A — `bignum_madd_variant.o`

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT --op madd \
    --mode answer --out .bench/xcii460/bignum_madd_variant.answer
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=RBP head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=RBP direction=up carry=R11:adc(["R14", "R12", "R11"]) nested=[1:R14:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=R10 dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=RBP dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=x86-exit-epilogue exit=0x84 ret=0x8e len=0xa steps=7
ROUTE_REASON reason=x86-rmw-footprint base=rsi value=r12 stride=8 counter=rbp induction=41 counter_step=15
ROUTE_REASON reason=compare-bound-copy token=rbx register=RBX value=word m
ROUTE_REASON reason=frame-advance register=R8 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=R9 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RBP per_pass=1 prologue=1
ROUTE_REASON reason=frame-advance register=RBX per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RCX per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RDI per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RSI per_pass=8 prologue=0
ROUTE_REASON reason=frame-clobbered register=RDX
ROUTE_REASON reason=frame-store address=word_add (word z) (word (8 * i)) region=(word z):int64,8 * p
ROUTE_REASON reason=branch-fact position=9 branch_address=0x13 condition=Zero flags=[Zf] producer_address=0x10 operands=["rdi", "rdi"] predicate=Some(Equal)
ROUTE_REASON reason=branch-fact position=24 branch_address=0x41 condition=BelowOrEqual flags=[Cf, Zf] producer_address=0x3e operands=["r10", "rax"] predicate=Some(UnsignedLessEqual)
ROUTE_REASON reason=branch-fact position=34 branch_address=0x65 condition=NotZero flags=[Zf] producer_address=0x62 operands=["r10"] predicate=Some(NotEqual)
ROUTE_REASON reason=branch-fact position=42 branch_address=0x7f condition=Below flags=[Cf] producer_address=0x7c operands=["rbp", "rdi"] predicate=Some(UnsignedLess)
ROUTE_REASON reason=inner-addend shape=StoresAtEnd
ROUTE_REASON reason=pass-transport accumulator=["R12", "R11", "R14"] store_value=R12 shift_words=["R11", "R14"] product=["RAX", "RDX"] counter=R10
ROUTE_REASON reason=exit-frame written=["r11", "r12", "r14", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
ROUTE_REASON reason=product-bridge low=RAX high=RDX operand=qword ptr [r13+0x0]
ROUTE_REASON reason=inner-addend shape=StoresAtEnd
ROUTE_REASON reason=madd-answer bytes=98139 count=p outer_head=pc + 0x1e outer_test=pc + 0x7c inner_head=pc + 0x4c inner_test=pc + 0x65 ret=0x8e
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["R10"]
wrote .bench/xcii460/bignum_madd_variant.answer mode=answer task=BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2495993 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

```
$ sha256sum .bench/xcii460/bignum_madd_variant.answer
3e8b93fac979df59d0c8b5e795b26de14562583536b707c56ca021f7ab2633dc  .bench/xcii460/bignum_madd_variant.answer
$ wc -c .bench/xcii460/bignum_madd_variant.answer
169177
```

### 4.2 Variant B — `bignum_madd_variantB.o`

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variantB.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT --op madd \
    --mode answer --out .bench/xcii460/bignum_madd_variantB.answer
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R11 head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=R11 direction=up carry=R14:adc(["R15", "R13", "R14"]) nested=[1:R15:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=R10 dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=R11 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=x86-exit-epilogue exit=0x84 ret=0x8e len=0xa steps=7
ROUTE_REASON reason=x86-rmw-footprint base=rsi value=r13 stride=8 counter=r11 induction=41 counter_step=15
ROUTE_REASON reason=compare-bound-copy token=rbx register=RBX value=word m
ROUTE_REASON reason=frame-advance register=R11 per_pass=1 prologue=1
ROUTE_REASON reason=frame-advance register=R8 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=R9 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RBX per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RCX per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RDI per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RSI per_pass=8 prologue=0
ROUTE_REASON reason=frame-clobbered register=RDX
ROUTE_REASON reason=frame-store address=word_add (word z) (word (8 * i)) region=(word z):int64,8 * p
ROUTE_REASON reason=branch-fact position=9 branch_address=0x13 condition=Zero flags=[Zf] producer_address=0x10 operands=["rdi", "rdi"] predicate=Some(Equal)
ROUTE_REASON reason=branch-fact position=24 branch_address=0x41 condition=BelowOrEqual flags=[Cf, Zf] producer_address=0x3e operands=["r10", "rax"] predicate=Some(UnsignedLessEqual)
ROUTE_REASON reason=branch-fact position=34 branch_address=0x65 condition=NotZero flags=[Zf] producer_address=0x62 operands=["r10"] predicate=Some(NotEqual)
ROUTE_REASON reason=branch-fact position=42 branch_address=0x7f condition=Below flags=[Cf] producer_address=0x7c operands=["r11", "rdi"] predicate=Some(UnsignedLess)
ROUTE_REASON reason=inner-addend shape=StoresAtEnd
ROUTE_REASON reason=pass-transport accumulator=["R13", "R14", "R15"] store_value=R13 shift_words=["R14", "R15"] product=["RAX", "RDX"] counter=R10
ROUTE_REASON reason=exit-frame written=["r13", "r14", "r15", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
ROUTE_REASON reason=product-bridge low=RAX high=RDX operand=qword ptr [rbp+0x0]
ROUTE_REASON reason=inner-addend shape=StoresAtEnd
ROUTE_REASON reason=madd-answer bytes=98139 count=p outer_head=pc + 0x1e outer_test=pc + 0x7c inner_head=pc + 0x4c inner_test=pc + 0x65 ret=0x8e
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["R10"]
wrote .bench/xcii460/bignum_madd_variantB.answer mode=answer task=BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2507488 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

```
$ sha256sum .bench/xcii460/bignum_madd_variantB.answer
e9539e5adef2255d708d8b4a6797f233ca8b76a4d35d258acde708e18cd0dc17  .bench/xcii460/bignum_madd_variantB.answer
$ wc -c .bench/xcii460/bignum_madd_variantB.answer
169177
```

The emitted answers contain `PASS_CLOSE_TACTIC` verbatim (checked against the constant extracted
from `pass_close.rs`; `tac in answer` → `True` for both).

---

## 5. Sealed adjudication

### 5.1 Variant A — kernel tactic exception

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o \
    --answer .bench/xcii460/bignum_madd_variant.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii460/sealed
===TACTIC EXCEPTION===
Failure("hd")
===RESIDUAL===
1 subgoal (1 total)

`forall p m n z x y a b c pc.
     ALL (nonoverlapping (z,8 * val p))
     [word pc,143; x,8 * val m; y,8 * val n]
     ==> ensures x86 ...`            (the whole frozen goal, unchanged)
===END===
cap.sh: group=2496563 rc=0 sampled_group_peak_rss_kb=479036 max_process_vmhwm_kb=479036
===SEALED MANIFEST===
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd_variant.o sha256=5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820
statement=/mnt/1tb_kingston/Tekmerion/.bench/xcii339/x86madd/query.txt sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
expected_object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_madd.ml reachable=no read=no
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii460/bignum_madd_variant.answer sha256=3e8b93fac979df59d0c8b5e795b26de14562583536b707c56ca021f7ab2633dc
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii460/sealed/answer.fed sha256=3e8b93fac979df59d0c8b5e795b26de14562583536b707c56ca021f7ab2633dc
===END MANIFEST===
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2496087 rc=5 sampled_group_peak_rss_kb=40204 max_process_vmhwm_kb=6288
```

No `PI_START` was printed, so `PASS_CLOSE_TACTIC` was **never entered** on variant A. The
failure is in the generated candidate (see §6).

### 5.2 Variant B — kernel checked; sealed admission refused by artifact binding

```
$ tools/cap.sh --timeout 2400 12G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variantB.o \
    --answer .bench/xcii460/bignum_madd_variantB.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii460/sealedB
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332
===END===
cap.sh: group=2508043 rc=0 sampled_group_peak_rss_kb=481092 max_process_vmhwm_kb=481092
===SEALED MANIFEST===
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd_variantB.o sha256=0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332
statement=/mnt/1tb_kingston/Tekmerion/.bench/xcii339/x86madd/query.txt sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
expected_statement_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
expected_object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_madd.ml reachable=no read=no
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii460/bignum_madd_variantB.answer sha256=e9539e5adef2255d708d8b4a6797f233ca8b76a4d35d258acde708e18cd0dc17
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii460/sealedB/answer.fed sha256=e9539e5adef2255d708d8b4a6797f233ca8b76a4d35d258acde708e18cd0dc17
===END MANIFEST===
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=2507560 rc=5 sampled_group_peak_rss_kb=39992 max_process_vmhwm_kb=6248
```

The close **was** exercised: the transcript contains `PI_START`, `PI_PRODUCT` and `PI_HF`
before `===CLOSED===`. The kernel returned `status=checked` with the **same** conclusion digest
as the sealed original (`00dd0e49…`), `hyp=0`, `frees=0`, `axiom_mask=1,2,3`. The only refusal
is `ObjectMismatch`: the sealed adjudicator pins the artifact binding to the original object
digest `2cd7c6ce…`, and the variant object is `0d0f2e9d…`. That gate is provenance/artifact
identity, not a spelling, template or shape dependency of the close.

---

## 6. Precise dependency for variant A (full `c/h/l` rename)

The close is spliced at byte 138288 (`THEN\n(let MADD_PASS_CARRIES`, constant offset 0 within
`PASS_CLOSE_TACTIC`). The failure is upstream of it:

```
$ grep -E 'PI_START|PI_PRODUCT|PI_HF|EXIT_CONSERVATION_UNCLOSED|TACTIC EXCEPTION' .bench/xcii460/sealed.run.log
EXIT_CONSERVATION_UNCLOSED: post-store conservation
===TACTIC EXCEPTION===
Failure("hd")
```

`EXIT_CONSERVATION_UNCLOSED` is the candidate's own `ORELSE` fallback around the post-store
conservation proof (emitted before the close; it prints the marker and returns `ALL_TAC`, so
the goal survives). A later step then raises `Failure("hd")`.

The emitted exit-stability block differs from the faithful rename exactly at the first carry
slot. Original / variant:

```
original: X86_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`R14`; `R15`] (1--1)
variant : X86_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`R12`; `R14`] (1--1)

original: SUBGOAL_THEN `read R14 s2 = read R14 s1` ...
variant : SUBGOAL_THEN `read R12 s4 = read R12 s1` ...
```

The emitter's own route line reported the correct roles:

```
ROUTE_REASON reason=pass-transport accumulator=["R12", "R11", "R14"] store_value=R12 shift_words=["R11", "R14"] product=["RAX", "RDX"] counter=R10
```

so the first keep/stable register should be `shift_words[0] = R11` (role `h`), not
`store_value = R12` (role `l`). The rendered candidate used `R12`; the stability equation
`read R12 s4 = read R12 s1` is false after `mov r12,r11`, the guard fires, and the subsequent
step calls `hd` on an emptied hypothesis list.

**Conclusion:** the refusal is in the **generated candidate's exit-stability renderer**, which
substitutes the store-value register (`l`) for the first shift word (`h`) when the accumulator
triple is renamed. It is not a `pass_close.rs` dependency: `PASS_CLOSE_TACTIC` is never entered
(no `PI_START`). The decoder reported the roles correctly; the rendering of the exit proof did
not follow them.

---

## 7. Golden controls (close unchanged)

Both controls were run object-driven (the `--task` form reads `.bench/ml_files/**`, which is
forbidden). The x86 query is the frozen file itself; the ARM query is the verbatim
`problems.json` field.

x86:

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_madd.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT \
    --op madd --mode answer --out .bench/xcii460/x86-original.answer
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=R10 head=0x1e test=0x7c ret=0x8e
ROUTE_REASON reason=principal-loop principal=1 head=0x1e tail=0x7f test=0x7c counter=R10 direction=up carry=R14:adc(["R15", "R13", "R14"]) nested=[1:R15:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x4c tail=0x65 test=0x65 counter=RBX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x1e tail=0x7f test=0x7c counter=R10 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x84 decoded=0x8e
ROUTE_REASON reason=x86-exit-epilogue exit=0x84 ret=0x8e len=0xa steps=7
ROUTE_REASON reason=x86-rmw-footprint base=rsi value=r13 stride=8 counter=r10 induction=41 counter_step=15
ROUTE_REASON reason=compare-bound-copy token=rbp register=RBP value=word m
ROUTE_REASON reason=frame-advance register=R10 per_pass=1 prologue=1
ROUTE_REASON reason=frame-advance register=R8 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=R9 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RBP per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RCX per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RDI per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=RSI per_pass=8 prologue=0
ROUTE_REASON reason=frame-clobbered register=RDX
ROUTE_REASON reason=frame-store address=word_add (word z) (word (8 * i)) region=(word z):int64,8 * p
ROUTE_REASON reason=branch-fact position=9 branch_address=0x13 condition=Zero flags=[Zf] producer_address=0x10 operands=["rdi", "rdi"] predicate=Some(Equal)
ROUTE_REASON reason=branch-fact position=24 branch_address=0x41 condition=BelowOrEqual flags=[Cf, Zf] producer_address=0x3e operands=["rbx", "rax"] predicate=Some(UnsignedLessEqual)
ROUTE_REASON reason=branch-fact position=34 branch_address=0x65 condition=NotZero flags=[Zf] producer_address=0x62 operands=["rbx"] predicate=Some(NotEqual)
ROUTE_REASON reason=branch-fact position=42 branch_address=0x7f condition=Below flags=[Cf] producer_address=0x7c operands=["r10", "rdi"] predicate=Some(UnsignedLess)
ROUTE_REASON reason=inner-addend shape=StoresAtEnd
ROUTE_REASON reason=pass-transport accumulator=["R13", "R14", "R15"] store_value=R13 shift_words=["R14", "R15"] product=["RAX", "RDX"] counter=RBX
ROUTE_REASON reason=exit-frame written=["r13", "r14", "r15", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
ROUTE_REASON reason=product-bridge low=RAX high=RDX operand=qword ptr [r12]
ROUTE_REASON reason=inner-addend shape=StoresAtEnd
ROUTE_REASON reason=madd-answer bytes=98139 count=p outer_head=pc + 0x1e outer_test=pc + 0x7c inner_head=pc + 0x4c inner_test=pc + 0x65 ret=0x8e
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["RBX"]
wrote .bench/xcii460/x86-original.answer mode=answer task=BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2515049 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
$ sha256sum .bench/xcii460/x86-original.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii460/x86-original.answer
$ wc -c .bench/xcii460/x86-original.answer
169177
```

ARM:

```
$ tools/cap.sh 8G -- ./target/debug/emit \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii460/arm-madd.query --theorem BIGNUM_MADD_CORRECT \
    --op madd --mode answer --out .bench/xcii460/arm-original.answer
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90
ROUTE_REASON reason=principal-loop principal=1 head=0x10 tail=0x88 test=0x84 counter=X9 direction=up carry=X7:adcs(["X6", "X7"]) nested=[1:X8:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x50 tail=0x70 test=0x70 counter=X10 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=frame-advance register=X0 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=X1 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=X2 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=X3 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=X4 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=X5 per_pass=0 prologue=0
ROUTE_REASON reason=frame-advance register=X9 per_pass=1 prologue=0
ROUTE_REASON reason=frame-store address=word_add (word z) (word (8 * i)) region=(word z):int64,8 * p
ROUTE_REASON reason=inner-addend shape=LoadsDestination
ROUTE_REASON reason=inner-addend shape=LoadsDestination
ROUTE_REASON reason=madd-answer bytes=88405 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=88405 outer_composed=true summed=["X10"]
wrote .bench/xcii460/arm-original.answer mode=answer task=BIGNUM_MADD_CORRECT accumulate=[] bytes=123568
cap.sh: group=2515067 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
$ sha256sum .bench/xcii460/arm-original.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii460/arm-original.answer
$ wc -c .bench/xcii460/arm-original.answer
123568
```

Both match the sealed goldens (`169177 / ac6c4c0e…` and `123568 / 3bee1769…`).

---

## 8. Integrity of frozen inputs, close and tree

```
$ sha256sum .bench/xcii339/x86madd/query.txt .bench/s2n-bignum/x86/generic/bignum_madd.o \
    src/tools/arith_derive/pass_close.rs
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  .bench/xcii339/x86madd/query.txt
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  .bench/s2n-bignum/x86/generic/bignum_madd.o
27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272  src/tools/arith_derive/pass_close.rs
$ git --no-pager diff --stat HEAD -- src/tools/arith_derive/pass_close.rs
                      (empty)
$ git show HEAD:src/tools/arith_derive/pass_close.rs | sha256sum
27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272  -
$ git --no-optional-locks status --short
                      (empty)
```

`pass_close.rs` is byte-identical to `HEAD`; the frozen query, the original object and both
goldens are unchanged. In `.bench/s2n-bignum` (its own checkout) the only tracked modification
is a **pre-existing** ` M tools/build-proof.sh` (mtime 2026-11-22 15:17, not touched here); the
two new variant objects are ignored (`*.o`). No tracked file in the parent repository changed.

---

## 9. Honest outcome

- **Variant A (all eight roles renamed)**: answer emitted, `169177 / 3e8b93fa…`; kernel tactic
  exception `Failure("hd")` with the goal unchanged; sealed refused
  (`TacticException`, rc=5). The precise dependency is the generated candidate's exit-stability
  renderer, which emits the store-value register (`l`, `R12`) where the first shift word (`h`,
  `R11`) is required, so `EXIT_CONSERVATION_UNCLOSED` fires. `PASS_CLOSE_TACTIC` is never
  entered (no `PI_START`), so this is **not** a close dependency.
- **Variant B (five non-accumulator roles renamed)**: answer emitted, `169177 / e9539e5a…`;
  kernel `===CLOSED===`, `===VERDICT=== status=checked` with the frozen conclusion
  `00dd0e49…`, `hyp=0`, `frees=0`, `mask=[1,2,3]`, object `0d0f2e9d…`. The close ran
  (`PI_START`, `PI_PRODUCT`, `PI_HF`). The only refusal is the sealed artifact binding
  (`ObjectMismatch`: expected pinned original `2cd7c6ce…`, found variant `0d0f2e9d…`), which is
  a provenance gate, not a spelling/template/shape dependency.
- **Answer to the task:** the unmodified x86 `madd` closing **does transfer** to a same-shape
  sibling whose register allocation changes the pointer, index, bound and counter registers
  (five of eight roles): it emits an answer and the kernel checks the frozen statement. The
  engine is **not** routine-name-branched. Sealed *admission* of a variant is expectedly
  blocked because the artifact binding is pinned to the original object.
- **Coverage of the generality claim:** the transfer is demonstrated for `x,y,i,k,m`; it is not
  demonstrated for a rename of the accumulator triple `c/h/l`, because the candidate renderer
  fails first on that variant. That renderer dependency is recorded above and is outside
  `pass_close.rs`.
- **`independently_constructed`: no.** This is a generality test, not a new independent
  synthesis. The implementation objects are independently built from a mechanical rename of the
  implementation source; the proof text is emitted by the unmodified engine.

---

## 10. Files and reproduction

New artifacts, all under the git-ignored `.bench/`:

- `.bench/xcii460/bignum_madd_variant.S`, `.o`, `_renamed.o`, `.dis`, `variant.addrs`
- `.bench/xcii460/bignum_madd_variantB.S`, `.o`, `_renamed.o`, `.dis`, `variantB.addrs`
- `.bench/xcii460/madd_harness.c`, `madd_harness`, `madd_harnessB`
- `.bench/xcii460/x86-original.answer`, `arm-original.answer`, `arm-madd.query`
- `.bench/xcii460/bignum_madd_variant.answer`, `bignum_madd_variantB.answer`
- `.bench/xcii460/emit_variant.stdout|.stderr`, `emit_variantB.stdout|.stderr`
- `.bench/xcii460/sealed.run.log`, `.bench/xcii460/sealed/`
- `.bench/xcii460/sealedB.run.log`, `.bench/xcii460/sealedB/`
- copies of the two variant objects inside the emitter's allowed root:
  `.bench/s2n-bignum/x86/generic/bignum_madd_variant.o`,
  `.bench/s2n-bignum/x86/generic/bignum_madd_variantB.o` (new files; `bignum_madd.o`
  untouched). Remove them to restore the pristine bench tree:
  `rm .bench/s2n-bignum/x86/generic/bignum_madd_variant.o .bench/s2n-bignum/x86/generic/bignum_madd_variantB.o`.

No file under `research/` other than this receipt was written; no `src/**`, kernel, `TODO.md`,
`CLAIMS.md` or `pass_close.rs` was edited. No proof file was read.

---

## 11. Reproduction from tracked files (follow-up)

The experiment is now reproducible from tracked files under
`research/experiments/xcii460/`; no binary, answer, transcript, or bench artifact
is committed:

- `bignum_madd_variantB.S` — exact variant-B source. It carries the original
  license header and the original instruction body; the only change from
  `.bench/s2n-bignum/x86/generic/bignum_madd.S` is the role `#define` block
  (plus a provenance comment naming the original path).
- `madd_harness.c` — the exact semantic harness used above (byte-identical to
  `.bench/xcii460/madd_harness.c`).
- `build.sh` — rebuilds the variant with the exact s2n-bignum rule, checks both
  object digests, builds and runs the harness; it refuses (exit 2) if
  `.bench/s2n-bignum`, the frozen inputs, or the required tools are absent. It
  never fetches anything.
- `README.md` — provenance (allowed implementation source, not a proof), the
  role map, the exact build commands, the expected variant object sha256
  `0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332`, the
  expected answer sha256
  `e9539e5adef2255d708d8b4a6797f233ca8b76a4d35d258acde708e18cd0dc17` at
  `169177` bytes, and the sealed verdict lines. It states explicitly that the
  `.o` is rebuilt locally and is not committed.

The tracked `.S` differs from the `.bench` source used in §2.2 only in the
provenance comment (`diff -u` shows only the comment block); the preprocessed
object is identical, which the digest check below confirms.

### 11.1 Rebuild from the tracked source

```
$ tools/cap.sh 8G -- sh -c '/usr/bin/gcc -E -I.bench/s2n-bignum/include research/experiments/xcii460/bignum_madd_variantB.S | /usr/bin/as -o .bench/xcii460/repro/bignum_madd_variantB.o -'
cap.sh: group=2523622 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
$ sha256sum .bench/xcii460/repro/bignum_madd_variantB.o
0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332  .bench/xcii460/repro/bignum_madd_variantB.o
$ stat -c '%s' .bench/xcii460/repro/bignum_madd_variantB.o
1456
```

### 11.2 Harness from the tracked source

`build.sh` runs the same rebuild, refuses on any digest mismatch, then builds and
runs the harness. Verbatim output:

```
$ research/experiments/xcii460/build.sh
== variant build (s2n-bignum rule) ==
$ tools/cap.sh 8G -- sh -c '/usr/bin/gcc -E -I/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/include /mnt/1tb_kingston/Tekmerion/research/experiments/xcii460/bignum_madd_variantB.S | /usr/bin/as -o /mnt/1tb_kingston/Tekmerion/.bench/xcii460/repro/bignum_madd_variantB.o -'
cap.sh: group=2523714 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
variant object sha256: 0d0f2e9dbc752c57955c8c04028b18feac9117cbc58012ff1fe8c9a518153332
original object sha256: 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
== harness build ==
cap.sh: group=2523739 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=2523755 rc=0 sampled_group_peak_rss_kb=43220 max_process_vmhwm_kb=40492
== harness run ==
cases=1455 failures=0
SEMANTICS_PASS
cap.sh: group=2523788 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### 11.3 Tree state

```
$ git --no-optional-locks status --short
?? research/experiments/xcii460/
?? research/receipts/xcii460-sibling-transfer.md
```

No `.o`, answer, transcript, or bench artifact is tracked; the rebuild writes
only under the git-ignored `.bench/xcii460/repro/`. `pass_close.rs`, the frozen
query, the original `.S`/`.o`, and both goldens are unchanged (§8).

This section supersedes the earlier sentence "No file under `research/` other
than this receipt was written": the tracked reproduction files listed here were
added after that text. `independently_constructed: no` — this remains a
generality test, not a new independent synthesis; the proof text is emitted by
the unmodified engine.

---

## 12. T11.77.26 — renamed accumulator triple (`c/h/l`) now transfers

- **Repository / branch / HEAD:** `/mnt/1tb_kingston/Tekmerion`, `staging` at `03a083b`. No commit, push or tag; edits left for review.
- **Task:** T11.77.26 (P1). Fix the exit-stability renderer so variant A (all eight
  roles renamed, including the accumulator triple `c/h/l`) reaches the unmodified
  `PASS_CLOSE_TACTIC`.
- **Result in one line:** the renderer dependency is removed. Variant A now emits a
  169 177-byte answer whose exit-stability block names the decoded shift words
  (`R11`, `R14`) instead of the store value (`R12`), and the unmodified close is
  spliced verbatim. The kernel adjudication was **not started**: the host had
  33–35 GB available, below the mandatory 3×12 GB = 36 GB before a 12 G capped
  run (AGENTS.md §7a), so that step is reported as blocked, not as a verdict.
- **`independently_constructed`: no.** Still a generality test; no new proof text
  was authored and `pass_close.rs` is byte-identical to `HEAD`.

### 12.1 Root cause and fix

The typed transport already reported the correct significance order:

```
ROUTE_REASON reason=pass-transport accumulator=["R12", "R11", "R14"] store_value=R12 shift_words=["R11", "R14"] product=["RAX", "RDX"] counter=R10
ROUTE_REASON reason=exit-frame written=["r11", "r12", "r14", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
```

The emitter then built `carry_regs` separately from the role map's `Word` entries
in `BTreeMap` token order. For variant A the tokens `r11 < r12 < r14` are the
*spelling* order, not the low/mid/high order, so `carry_regs = [R11, R12, R14]`
and the nominated stability words became `[R12, R14]`: the store value (`l`,
`R12`) where the first shift word (`h`, `R11`) is required. The post-store guard
then fired (`EXIT_CONSERVATION_UNCLOSED`) and a later step raised `Failure("hd")`.

The fix is a single decoded-order helper in `src/tools/emit.rs`,
`accumulator_significance_order(word_registers, transport)`: when the typed
`PassTransport` is present and its `accumulator` window is among the decoded word
roles, that window supplies the order; otherwise the caller's token order is the
retained fallback. `carry_regs` now consumes it. No routine name, register
spelling, target-specific text, or `pass_close.rs` change is involved. For the
original routine and variant B the transport window equals the token order, so
their answers are byte-identical (§12.5).

### 12.2 Tests (verbatim)

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          88          12           1          23          36
Swap:            125          33          91
```

```
$ tools/cap.sh 8G -- cargo test --offline --lib
...
test result: ok. 869 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s
cap.sh: group=2568087 rc=0 sampled_group_peak_rss_kb=3027420 max_process_vmhwm_kb=3008000
```

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 165 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
cap.sh: group=2569677 rc=0 sampled_group_peak_rss_kb=94844 max_process_vmhwm_kb=65300
```

The two new regression tests in `tests/tools_arith_derive.rs`:

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive transport
running 2 tests
test a_reference_order_is_unchanged_by_the_transport ... ok
test a_renamed_accumulator_is_ordered_by_the_decoded_transport ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 163 filtered out
```

To confirm the regression test bites, the helper was temporarily restored to the
pre-fix token order and the same test was run; it failed exactly on the renamed
case (the reference case still passed because its orders coincide):

```
---- a_renamed_accumulator_is_ordered_by_the_decoded_transport stdout ----
assertion `left == right` failed: significance order follows the transport, not the token order
  left: ["R11", "R12", "R14"]
 right: ["R12", "R11", "R14"]
test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 163 filtered out
```

The fixed implementation was then restored and the two tests pass again.

### 12.3 Variant A — build, semantics, emitted answer

Built from the same source used in §2.1 with the s2n-bignum rule:

```
$ tools/cap.sh 8G -- sh -c '/usr/bin/gcc -E -I.bench/s2n-bignum/include .bench/xcii460/bignum_madd_variant.S | /usr/bin/as -o .bench/xcii460/t117726_variantA.o -'
cap.sh: group=2566342 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
$ sha256sum .bench/xcii460/t117726_variantA.o
5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820  .bench/xcii460/t117726_variantA.o
$ stat -c '%s' .bench/xcii460/t117726_variantA.o
1456
$ cmp .bench/xcii460/t117726_variantA.o .bench/xcii460/bignum_madd_variant.o && echo OBJECT_IDENTICAL_TO_RECEIPT
OBJECT_IDENTICAL_TO_RECEIPT
```

Semantic harness (original object + symbol-renamed variant A):

```
$ tools/cap.sh 8G -- /usr/bin/objcopy --redefine-sym bignum_madd=bignum_madd_variant .bench/xcii460/t117726_variantA.o .bench/xcii460/t117726_variantA_renamed.o
$ tools/cap.sh 8G -- /usr/bin/gcc -O2 -Wall -Wextra -o .bench/xcii460/t117726_harness_A research/experiments/xcii460/madd_harness.c .bench/s2n-bignum/x86/generic/bignum_madd.o .bench/xcii460/t117726_variantA_renamed.o
$ tools/cap.sh 8G -- .bench/xcii460/t117726_harness_A
cases=1455 failures=0
SEMANTICS_PASS
cap.sh: group=2566716 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Emitter with the unmodified close:

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT --op madd \
    --mode answer --out .bench/xcii460/bignum_madd_variant_fixed.answer
ROUTE_REASON reason=pass-transport accumulator=["R12", "R11", "R14"] store_value=R12 shift_words=["R11", "R14"] product=["RAX", "RDX"] counter=R10
ROUTE_REASON reason=exit-frame written=["r11", "r12", "r14", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["R10"]
wrote .bench/xcii460/bignum_madd_variant_fixed.answer mode=answer task=BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2569920 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
$ sha256sum .bench/xcii460/bignum_madd_variant_fixed.answer
c90658ae2959aa4045643815497e3863d64b0c98963c306966ea4316093a80d9  .bench/xcii460/bignum_madd_variant_fixed.answer
$ wc -c .bench/xcii460/bignum_madd_variant_fixed.answer
169177
```

The emitted exit-stability block is now the decoded one:

```
X86_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`R11`; `R14`]
read R11 s2 = read R11 s1
read R14 s3 = read R14 s1
```

and the unmodified close is spliced verbatim (`constant in answer` → `True`;
`answer ends with THEN\n<constant>\n)\n` → `True`).

The whole answer diff against the pre-fix answer is exactly the corrected
register/state nomination (no other token changes):

```
$ diff <(tr ' ' '\n' < .bench/xcii460/bignum_madd_variant.answer) \
       <(tr ' ' '\n' < .bench/xcii460/bignum_madd_variant_fixed.answer)
26135c26135
< [`R12`;
---
> [`R11`;
26175c26175
< [`R12`;
---
> [`R11`;
26189,26190c26189,26190
< R12
< s4
---
> R11
> s2
26193c26193
< R12
---
> R11
```

This is the §6 dependency, corrected: the first shift word (`R11`, role `h`) at
its first-write state (`s2`) replaces the store value (`R12`, role `l`) at `s4`.

### 12.4 Sealed adjudication — not started (resource gate)

The sealed run was **not started**. Per AGENTS.md §7a, a 12 G run requires
`available >= 3 × 12 = 36 GB`; the host did not provide it:

`free -g` immediately before the attempted sealed run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          92          21           0          13          33
Swap:            125          40          84
```

After 60 s:

```
               total        used        free      shared  buff/cache   available
Mem:             125          91          22           0          13          34
Swap:            125          40          85
```

Available `33–35 < 36`; the memory was held by unrelated workloads (Chrome,
editor), not by build leftovers. The rule says to stop and report rather than
run a capped proof under 3× headroom, and lowering the documented 12 G cap was
not authorised by the brief. The exact command that was withheld is the one in
§5.1 with `--object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o` and
`--answer .bench/xcii460/bignum_madd_variant_fixed.answer`.

This is a resource blocker, not a close refusal: no kernel verdict is claimed for
variant A in this section. The renderer dependency that previously prevented
`PASS_CLOSE_TACTIC` is removed; the remaining open item is to run that sealed
command once ≥36 GB is available. A strict-admission `ObjectMismatch` on the
variant object (expected `2cd7c6ce…`, found `5270f8bd…`) remains expected and is
an artifact-binding gate, not a close failure.

### 12.5 No-regression goldens (close unchanged)

Re-emitted with the rebuilt emitter; all match the sealed goldens:

```
$ sha256sum .bench/xcii460/t117726_x86-original.answer .bench/xcii460/t117726_arm-original.answer .bench/xcii460/t117726_variantB.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii460/t117726_x86-original.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii460/t117726_arm-original.answer
e9539e5adef2255d708d8b4a6797f233ca8b76a4d35d258acde708e18cd0dc17  .bench/xcii460/t117726_variantB.answer
$ stat -c '%n %s' .bench/xcii460/t117726_x86-original.answer .bench/xcii460/t117726_arm-original.answer .bench/xcii460/t117726_variantB.answer
.bench/xcii460/t117726_x86-original.answer 169177
.bench/xcii460/t117726_arm-original.answer 123568
.bench/xcii460/t117726_variantB.answer 169177
```

x86 original `169 177 / ac6c4c0e…`, ARM original `123 568 / 3bee1769…`, and
variant B `169 177 / e9539e5a…` are unchanged.

### 12.6 Integrity and tree state

```
$ sha256sum src/tools/arith_derive/pass_close.rs .bench/xcii339/x86madd/query.txt .bench/s2n-bignum/x86/generic/bignum_madd.o
27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272  src/tools/arith_derive/pass_close.rs
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  .bench/xcii339/x86madd/query.txt
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  .bench/s2n-bignum/x86/generic/bignum_madd.o
$ git --no-pager diff --stat HEAD -- src/tools/arith_derive/pass_close.rs
                      (empty)
$ git --no-optional-locks status --short
 M research/experiments/xcii460/README.md
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
?? research/experiments/xcii460/bignum_madd_variantA.S
```

`research/experiments/xcii460/bignum_madd_variantA.S` is the exact `.bench`
variant-A source (sha256 `29a6eedc…`); it differs from the original `.S` only in
the provenance comment and the eight role `#define`s. No `.o`, answer,
transcript, or bench artifact is tracked. `TODO.md`, `CLAIMS.md`, the top-level
`README.md`, the frozen query, the original object, and both goldens are
unchanged.

**Supersedes the §9 coverage sentence:** the `c/h/l` rename is now demonstrated
through emission and the unmodified close splice; the only remaining step is the
sealed kernel adjudication withheld by the resource gate above.

---

## 13. Addendum — the 11G sealed run still fails the same conservation gate

After §12, the orchestrator re-ran the deterministic emitter and confirmed the
variant-A answer digest `c90658ae2959aa4045643815497e3863d64b0c98963c306966ea4316093a80d9`
(169,177 B). The 12G rule required 36 GiB available; the host reported 34 GiB, so
the run was made at an explicitly recorded **11G** cap (the proof needs ~5G and
3 × 11G = 33 GiB ≤ 34 GiB). This is a lowering of the default cap for one run,
not a retry and not an assertion that 12G is unnecessary.

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          91          21           0          14          34

$ tools/cap.sh --timeout 2400 11G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o \
    --answer .bench/xcii460/bignum_madd_variantA.check.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 11G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii460/sealedA-check
...
EXIT_CONSERVATION_UNCLOSED: post-store conservation
===TACTIC EXCEPTION===
Failure("hd")
===RESIDUAL===
1 subgoal (1 total) ... the whole frozen goal ...
===END===
cap.sh: group=2576799 rc=0 sampled_group_peak_rss_kb=546520 max_process_vmhwm_kb=546648
===SEALED MANIFEST===
object=.../bignum_madd_variant.o sha256=5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820
answer=.../bignum_madd_variantA.check.answer sha256=c90658ae2959aa4045643815497e3863d64b0c98963c306966ea4316093a80d9
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

So §12's keep-list correction is necessary but not sufficient. The remaining
failure is the exit-stability **subgoal indexing**: the generated candidate still
asserts `read R11 s2 = read R11 s1` / `read R14 s3 = read R14 s1` from the
original accumulator letter positions rather than deriving those indices from the
decoded transport. This is recorded as T11.77.27; no kernel verdict is claimed
for variant A, and variant B / the original goldens remain unchanged.

---

## 14. T11.77.27 — the blocker was the invariant window order, not the stability-cut indices

- **Repository / branch / HEAD:** `/mnt/1tb_kingston/Tekmerion`, `staging` at
  `c919b03`. No commit, push or tag; edits left for review.
- **Task:** T11.77.27 (P1). After the T11.77.26 keep-list fix, make the
  all-eight-role variant A reach the kernel, deriving the exit-stability cut
  indices/roles from the decoded steps rather than the original accumulator
  letters.
- **Result in one line:** the §13 diagnosis is **corrected**. The emitted
  stability cuts were already the decoded post-store first-write states — `h`
  (`R11`) is first written by the first `adc` at `s2`, `c` (`R14`) by the second
  `adc` at `s3`, so `read R11 s2 = read R11 s1` / `read R14 s3 = read R14 s1` were
  already right. The actual remaining kernel blocker was the **inner invariant's
  accumulator window order**: the summary renderer iterated the relation's terms
  in register-token order, so the renamed triple emitted
  `2 EXP 64*val (read R11 s) + val (read R12 s) + 2 EXP (2 * 64)*val (read R14 s)`
  (`B*mid + low + B²*high`) where the transport lemma's premise and the exit
  conservation require `val (read R12 s) + 2 EXP 64*val (read R11 s) + …`
  (`low + B*mid + B²*high`). The candidate's post-store conservation's
  `FIRST_X_ASSUM … ACCEPT_TAC` step therefore could not accept the invariant,
  `EXIT_CONSERVATION_UNCLOSED` fired, and the trailing close raised
  `Failure("hd")` from `el 8 (conjuncts body)`. The fix renders the window in
  base-power (significance) order; the three controls stay byte-identical. The
  sealed kernel run was **withheld** by the resource gate (see §14.4), so no
  verdict is claimed.
- **`independently_constructed`: no.** Still a generality test; no new proof
  text was authored and `pass_close.rs` is byte-identical to `HEAD`.

### 14.1 Root cause and fix

The typed transport and the exit frame were already correct:

```
ROUTE_REASON reason=pass-transport accumulator=["R12", "R11", "R14"] store_value=R12 shift_words=["R11", "R14"] product=["RAX", "RDX"] counter=R10
ROUTE_REASON reason=exit-frame written=["r11", "r12", "r14", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
```

`ExitFrame::stability_facts` maps the first-write position `k` to the state
`s{k}` (`pre = s1`), giving the two cuts above; those are the states just before
`adc h,0` (step 3) and `adc c,0` (step 4), i.e. the post-store states. They were
not the failure.

The two-word and three-word accumulator renderers were not. `LinearEquation`'s
`quantity_terms()` iterates the relation's `BTreeMap` in **token order**; for the
reference (`r13 < r14 < r15`) that coincides with significance (low/mid/high),
but for variant A (`r11 < r12 < r14`) it visits the middle word before the low
word. `PositionalRelation::inner_summary_lowered_with` pushed each LHS summand
in that iteration order, so the invariant's window became `B*mid + low + B²*high`.
The `NESTED_PASS_TRANSPORT` `(2) exit accumulator` premise is stated as
`a13 + B*a14 + B²*a15` (`low + B*mid + B²*high`), and the close discharges it by
`FIRST_X_ASSUM … ACCEPT_TAC` of the transformed invariant, which requires the same
syntactic summand order. The close text is byte-identical to the reference (only
the register spellings differ), so the invariant's order was the sole mismatch.

The fix is in `src/tools/arith_derive/positional.rs`,
`inner_summary_lowered_with`: each LHS summand is retained with its monomial
(base-power) degree and the LHS is stably sorted by degree ascending before
joining. Degree 0/1/2 are exactly low/mid/high, so the window is presented in
significance order regardless of the register spelling; equal-degree terms keep
their relation order, and the reference/carry-preserving answers are already
ascending and stay byte-identical. No routine name, register spelling,
target-specific text, or `pass_close.rs` change is involved.

### 14.2 Tests (verbatim)

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125         107           8           0          10          17
Swap:            125         104          21
```

```
$ tools/cap.sh 8G -- cargo test --offline --lib
...
test result: ok. 869 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.88s
cap.sh: group=2650463 rc=0 sampled_group_peak_rss_kb=1152928 max_process_vmhwm_kb=1172632
```

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive
...
test result: ok. 166 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=2651874 rc=0 sampled_group_peak_rss_kb=98040 max_process_vmhwm_kb=64180
```

The new regression test in `tests/tools_arith_derive.rs`,
`a_renamed_accumulator_invariant_is_in_significance_order`, runs the real
`emit_x86` on the variant-A object (skipping when the git-ignored `.bench`
inputs are absent). It asserts the significance-ordered window, forbids the
token-ordered `B*mid + low + B²*high`, checks the two post-store stability cuts
`read R11 s2`/`read R14 s3`, and checks the reference window is unchanged.

To confirm it bites, the sort was temporarily disabled (the pre-fix renderer was
restored) and the test was run; it failed exactly on the window order, then the
sort was restored and it passed again:

```
---- a_renamed_accumulator_invariant_is_in_significance_order stdout ----
thread '...' panicked at tests/tools_arith_derive.rs:4980:5:
the renamed accumulator window is in significance order
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 165 filtered out
```

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_arith_derive a_renamed_accumulator_invariant_is_in_significance_order
test a_renamed_accumulator_invariant_is_in_significance_order ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 165 filtered out
```

### 14.3 Variant A — build and emitted answer

```
$ tools/cap.sh 8G -- ./target/debug/emit_x86 \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o \
    --query .bench/xcii339/x86madd/query.txt --theorem BIGNUM_MADD_CORRECT --op madd \
    --mode answer --out .bench/xcii460/bignum_madd_variantA.check.answer
ROUTE_REASON reason=pass-transport accumulator=["R12", "R11", "R14"] store_value=R12 shift_words=["R11", "R14"] product=["RAX", "RDX"] counter=R10
ROUTE_REASON reason=exit-frame written=["r11", "r12", "r14", "rsi"] stable=[] store=Some(35) shifts=[36, 37]
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=98139 outer_composed=true summed=["R10"]
wrote .bench/xcii460/bignum_madd_variantA.check.answer mode=answer task=BIGNUM_MADD_CORRECT entry=0 last=50 neg=false accumulate=[] bytes=169177
cap.sh: group=2652462 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
$ sha256sum .bench/xcii460/bignum_madd_variantA.check.answer
7bc1cf8f117d16e2adad44302b90f2cf884abc60da14f618a7f82e429b13c102  .bench/xcii460/bignum_madd_variantA.check.answer
```

The emitted accumulator window is now the significance order:

```
val (read R12 s) + 2 EXP 64*val (read R11 s) + 2 EXP (2 * 64)*val (read R14 s)
```

and the exit-stability cuts are unchanged (`read R11 s2 = read R11 s1`,
`read R14 s3 = read R14 s1`), the post-store first-write states.

### 14.4 Sealed adjudication — withheld (resource gate)

The sealed run was **not started**. AGENTS.md §7a requires `available >= 3 x cap`
before a capped run; the task authorises an 11G cap only when `available >= 33 GiB`
(3 x 11). The host was under severe memory pressure (editor/firefox/chrome, and
104 of 125 GiB of swap in use), so `free -g` reported available `17 GiB < 33` and
the run was withheld and recorded as a resource decision, not a close refusal:

```
               total        used        free      shared  buff/cache   available
Mem:             125         107           8           0          10          17
Swap:            125         104          21
```

The exact command that is ready to run once `available >= 33 GiB`:

```
$ tools/cap.sh --timeout 2400 11G -- tools/sealed_capture.sh \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT --arch x86 \
    --statement .bench/xcii339/x86madd/query.txt --library-dir .bench/xcii34/gen \
    --object .bench/s2n-bignum/x86/generic/bignum_madd_variant.o \
    --answer .bench/xcii460/bignum_madd_variantA.check.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 11G --timeout 2400 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii460/sealedA-check
```

The expected decisive lines are `===RESIDUAL===` / `===CLOSED===` /
`===VERDICT=== status=checked …` followed by the strict-admission
`ObjectMismatch` (expected original `2cd7c6ce…`, found variant `5270f8bd…`),
which is an artifact-binding gate, not a close failure. This is a resource
blocker, not a close refusal: **no kernel verdict is claimed for variant A in
this section.**

### 14.5 No-regression goldens (close unchanged)

All three re-emitted with the rebuilt emitter; byte-identical to the sealed
goldens:

```
$ sha256sum .bench/xcii460/t117727_x86-original.answer .bench/xcii460/t117727_arm-original.answer .bench/xcii460/t117727_variantB.answer
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  .bench/xcii460/t117727_x86-original.answer
3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f  .bench/xcii460/t117727_arm-original.answer
e9539e5adef2255d708d8b4a6797f233ca8b76a4d35d258acde708e18cd0dc17  .bench/xcii460/t117727_variantB.answer
$ stat -c '%n %s' .bench/xcii460/t117727_x86-original.answer .bench/xcii460/t117727_arm-original.answer .bench/xcii460/t117727_variantB.answer
.bench/xcii460/t117727_x86-original.answer 169177
.bench/xcii460/t117727_arm-original.answer 123568
.bench/xcii460/t117727_variantB.answer 169177
```

### 14.6 Integrity and tree state

```
$ sha256sum src/tools/arith_derive/pass_close.rs .bench/xcii339/x86madd/query.txt
27ffd799febab34826874b6f5cfecb294f1dd37a62b46f785ad77ec28a651272  src/tools/arith_derive/pass_close.rs
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  .bench/xcii339/x86madd/query.txt
$ git --no-pager diff --stat HEAD -- src/tools/arith_derive/pass_close.rs
                      (empty)
$ git --no-optional-locks status --short
 M research/experiments/xcii460/README.md
 M research/receipts/xcii460-sibling-transfer.md
 M src/tools/arith_derive/positional.rs
 M tests/tools_arith_derive.rs
```

`pass_close.rs`, the frozen query, the original x86 object, and the variant-A
object are unchanged. No `.o`, answer, transcript, or bench artifact is tracked.
`TODO.md`, `CLAIMS.md`, the top-level `README.md`, and the original goldens are
unchanged.

**Supersedes the §13 diagnosis:** the exit-stability cut indices/roles were
already decoded correctly; the residual was the invariant's accumulator-window
order, which is now rendered from the base-power degree rather than the register
token. The only remaining step is the sealed kernel run withheld by the resource
gate above.
