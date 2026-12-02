# XCII.6 — pre-registered held-out run: ARM `_alt` schoolbook classifier

Status: **pre-registration written before any classifier invocation.** Sections
0–3 below were written first; later sections are appended only after the runs.

- **Date:** 2026-12-02
- **Branch:** `staging`
- **HEAD:** `8e81df19ffe6f07874e2129570dd91dc03f64a08` (`git rev-parse HEAD`)
- **Working tree at freeze:** clean (`git status --short` empty)
- **Host at freeze:** `free -g` → total 125, used 31, free 81, available 93;
  `/mnt/1tb_kingston` 191 G available of 1.3 T. Disk floor (3 GB) satisfied.

## 0. Frozen inputs (SHA-256)

| file | SHA-256 |
|---|---|
| `src/tools/shape.rs` | `23ee53a75d10492c0b7fc79c6e11f097f33a09b95b0f45a5d380441dff54c08b` |
| `src/tools/emit.rs` | `29422532584539cd643297accf6b90039dd5ae57e9d63b351fb862dae14e1fc3` |

Held-out ARM objects (the bytes the classifier will read):

| task object | SHA-256 |
|---|---|
| `arm/secp256k1/bignum_mul_p256k1_alt.o` | `3d628d04b175f400e9e3b26c2be0554e41b67d723345d583d0a0dae22d22baee` |
| `arm/secp256k1/bignum_sqr_p256k1_alt.o` | `14bdfae7aa79c1e0b3745335ea57d77b19c74d37464f4f5583d1ca82b04db9a7` |
| `arm/p521/bignum_mul_p521_alt.o` | `6ec9f7354b91915f1a0f0c35b245324c862b19bed5b5f9360e85c3088d554072` |
| `arm/p521/bignum_sqr_p521_alt.o` | `2c90c29e65a6b4e6119cfb39c245a9f519927c23c8a03dfe33b7779272e86329` |

The classifier is **not** modified at any point in this experiment. If it is
believed wrong, that is reported, not patched.

## 1. Decision rule, quoted from the code

`src/tools/shape.rs`, lines 707–740, verbatim:

```rust
/// Classify a decoded slice as schoolbook-shaped, using only its instructions.
pub fn classify_mul(steps: &[Step]) -> MulClass {
    let mut saw_partial = false;
    for step in steps {
        match step.mnemonic.as_str() {
            "mul" | "umulh" => saw_partial = true,
            // Widening, fused or signed partial products: not the 64x64 lift.
            "umull" | "smull" | "smulh" | "umaddl" | "smaddl" | "umsubl" | "smsubl"
            | "madd" | "msub" | "umnegl" | "smnegl" => {
                return MulClass::Other("widen-multiply")
            }
            // Borrow-carried difference (Karatsuba middle term).
            "subs" | "sbcs" | "sbc" => return MulClass::Other("borrow-chain"),
            // Sign or conditional correction.
            "csetm" | "csel" | "csinc" | "csinv" | "csneg" => {
                return MulClass::Other("sign-or-select-correction")
            }
            // Sign extraction.
            "eor" => return MulClass::Other("sign-extraction"),
            // Permitted: accumulation, carry materialisation, memory access and
            // return.  Any other arithmetic is not schoolbook-shaped.
            "adds" | "adcs" | "adc" | "cset" | "ldp" | "ldnp" | "ldr" | "ldur" | "stp"
            | "stnp" | "str" | "stur" | "ret" | "nop" => {}
            _ => return MulClass::Other("non-schoolbook-instruction"),
        }
        if step.operands.iter().any(|op| operand_has_shift(op)) {
            return MulClass::Other("shifted-accumulate");
        }
    }
    if !saw_partial {
        return MulClass::Other("no-partial-product");
    }
    MulClass::Schoolbook
}
```

with `operand_has_shift` (lines 702–705), verbatim:

```rust
fn operand_has_shift(op: &str) -> bool {
    op.split_whitespace()
        .any(|w| matches!(w, "lsl" | "lsr" | "asr" | "ror"))
}
```

In prose, the rule is exactly this and nothing else:

1. At least one `mul` or `umulh` mnemonic must occur (`saw_partial`), else
   `Other("no-partial-product")`.
2. Any of `umull`, `smull`, `smulh`, `umaddl`, `smaddl`, `umsubl`, `smsubl`,
   `madd`, `msub`, `umnegl`, `smnegl` → `Other("widen-multiply")`.
3. Any of `subs`, `sbcs`, `sbc` → `Other("borrow-chain")`.
4. Any of `csetm`, `csel`, `csinc`, `csinv`, `csneg` →
   `Other("sign-or-select-correction")`.
5. Any `eor` → `Other("sign-extraction")`.
6. The only other permitted mnemonics are `adds`, `adcs`, `adc`, `cset`,
   `ldp`, `ldnp`, `ldr`, `ldur`, `stp`, `stnp`, `str`, `stur`, `ret`, `nop`;
   anything else → `Other("non-schoolbook-instruction")`.
7. Any operand token `lsl`/`lsr`/`asr`/`ror` → `Other("shifted-accumulate")`.
8. Otherwise `Schoolbook`.

**Disclosure — the brief's shorthand is narrower than the code.** The task brief
describes the rule as "only `adds/adcs/adc` accumulation" and lists "shifted-
register operand". The code additionally permits `cset` and memory/`ret`/`nop`
(relation 6) and rejects *any* shift mnemonic in an operand position, including
`lsl`/`lsr`/`asr`/`ror`. Relation 1 also accepts `umulh` as a partial product.
The code, not the shorthand, is the frozen rule; the discrepancy is recorded
rather than resolved by editing.

## 2. Pre-registered task list (ARM)

```
arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT
arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT
arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT
arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT
```

## 3. Prediction policy (binding, fixed in advance)

A task is **officially attempted if and only if** the unmodified
`shape::classify_mul` returns `MulClass::Schoolbook` for its decoded object
slice. If it returns `Other(reason)`, the task is **refused**: no answer is
emitted, no evaluator run is made, and `reason` is reported verbatim.

No task is added, dropped, renamed, or retried with a different classifier.
A refusal is the result. No code, test, receipt, ledger or evaluator is changed
to make a task pass. This is a generalisation test of one frozen classifier on
objects it has not been developed against.

## 4. Planned method (fixed in advance)

1. `free -g`; one build under `tools/cap.sh 12G -- cargo build --offline`.
2. Decode each object through `tekmerion::tools::disasm::disassemble` (the same
   decoder `emit::build_arm` uses, line 3221) and call the **unchanged**
   `tekmerion::tools::emit::shape::classify_mul`. Decoding and classification are
   delegated to a throwaway read-only probe under git-ignored `.bench/`, because
   `emit`'s default `develop` guard refuses the held-out marker `p256k1` before
   decoding; the guard is a policy layer, not the classifier, and the probe does
   not touch either. For non-held-out tasks the result is cross-checked against
   `target/debug/emit --mode answer`'s own `ROUTE_REASON` on stdout.
3. For every `Schoolbook` task: `target/debug/emit --mode answer`, then the
   unmodified official evaluator in a fresh work dir
   (`retrieve-problem.py`, `combine-answer-and-setup.py`, `run-answers.sh`,
   `collect-verdicts.py`), one proof at a time, every allocating step through
   `tools/cap.sh --timeout … 12G -- …`, evaluator timeout never raised.
4. Solver label by invocation: inspect the applied tactic tail for
   `CSAT_TAC` / `CSAT_PROVE` / `CSAT_REFUTE` / `BRIDGE_FINISH_KEEP_TAC` tokens
   that are *called*, not merely defined in the inlined preamble.
5. Diagnostic only (no routing, no emission, no evaluation): decode the six x86
   `_alt` objects and report relations observed.

---

*Everything below this line is appended after the runs.*

## 5. Build

`free -g` before the build: total 125, used 31, free 81, available 93. One build:

```
$ tools/cap.sh --timeout 1800 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
cap.sh: group=1266161 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

rc=0; the tree was already built at the frozen commit, so nothing was recompiled.

## 6. ARM classifier results (the pre-registered set)

Decoded with the same decoder `emit::build_arm` uses
(`tekmerion::tools::disasm::disassemble`, `emit.rs:3221`), then passed to the
unchanged `tekmerion::tools::emit::shape::classify_mul` (`emit.rs:3256`). The
probe is read-only and lives under git-ignored `.bench/xcii6-probe/`; it writes
only stdout. Two independent runs produced byte-identical output
(`ARM_DETERMINISTIC 1`, `diff -q` clean).

| task | steps | classifier | first offending step | other independent violations | emitted | official verdict | solver by invocation | wall |
|---|---:|---|---|---|---|---|---|---:|
| `arm.bignum_mul_p256k1_alt` | 101 | `non-schoolbook-instruction` (**not** `Schoolbook`) | `#68 mov x7,#0x3d1` | `#94 csel` (sign-or-select); `#95 subs`, `#96/#97 sbcs`, `#98 sbc` (borrow-chain); `#87 add x8,x16,#0x1` | **no** | n/a — not attempted | n/a — no tactic emitted, no solver invoked | 0.046 s (all four, decode+classify) |
| `arm.bignum_sqr_p256k1_alt` | 79 | `non-schoolbook-instruction` (**not** `Schoolbook`) | `#46 mov x3,#0x3d1` | `#72 csel`; `#73 subs`, `#74/#75 sbcs`, `#76 sbc`; `#65 add x2,x12,#0x1` | **no** | n/a — not attempted | n/a — no tactic emitted, no solver invoked | (same run) |
| `arm.bignum_mul_p521_alt` | 384 | `non-schoolbook-instruction` (**not** `Schoolbook`) | `#5 sub sp,sp,#0x40` | `#364–#372 sbcs`, `#372 sbc` (borrow-chain); `#342…#362 extr/lsr #9` (shift, also non-permitted); `#373 and`, `#361 orr`, `#340 cmp`, `#379 add sp` | **no** | n/a — not attempted | n/a — no tactic emitted, no solver invoked | (same run) |
| `arm.bignum_sqr_p521_alt` | 239 | `non-schoolbook-instruction` (**not** `Schoolbook`) | `#163 add x1,x1,x1` | `#220–#228 sbcs/sbc` (borrow-chain); `#180 lsr`, `#201…#218 extr #9`; `#217 orr`, `#229 and`, `#200 cmp` | **no** | n/a — not attempted | n/a — no tactic emitted, no solver invoked | (same run) |

Raw output of the decisive run (`CLASS` lines are the classifier's own token):

```
=== .bench/s2n-bignum/arm/secp256k1/bignum_mul_p256k1_alt.o
ARCH arm
STEPS 101
CLASS non-schoolbook-instruction
SCHOOLBOOK false
HIST adcs:25,mul:21,umulh:21,adds:10,adc:8,ldp:4,sbcs:2,stp:2,add:1,csel:1,cset:1,mov:1,orr:1,ret:1,sbc:1,subs:1
HAS_PARTIAL true
REL_WIDEN
REL_BORROW #95 subs x12,x12,x7 | #96 sbcs x13,x13,xzr | #97 sbcs x14,x14,xzr | #98 sbc x15,x15,xzr
REL_SIGNSEL #94 csel x7,x7,xzr,lo
REL_EOR
REL_SHIFT
REL_NOT_PERMITTED #68 mov x7,#0x3d1 | #69 orr x7,x7,#0x100000000 | #87 add x8,x16,#0x1 | #94 csel x7,x7,xzr,lo | #95 subs x12,x12,x7 | #96 sbcs x13,x13,xzr | #97 sbcs x14,x14,xzr | #98 sbc x15,x15,xzr
REL_SHIFTED_OPERAND
=== .bench/s2n-bignum/arm/secp256k1/bignum_sqr_p256k1_alt.o
STEPS 79
CLASS non-schoolbook-instruction
REL_BORROW #73 subs x8,x8,x3 | #74 sbcs x9,x9,xzr | #75 sbcs x10,x10,xzr | #76 sbc x11,x11,xzr
REL_SIGNSEL #72 csel x3,x3,xzr,lo
REL_NOT_PERMITTED #46 mov x3,#0x3d1 | #47 orr x3,x3,#0x100000000 | #65 add x2,x12,#0x1 | #72 csel x3,x3,xzr,lo | #73 subs ... | #74 sbcs ... | #75 sbcs ... | #76 sbc ...
=== .bench/s2n-bignum/arm/p521/bignum_mul_p521_alt.o
STEPS 384
CLASS non-schoolbook-instruction
REL_BORROW #364 sbcs x5,x5,xzr | ... | #372 sbc x13,x13,xzr
REL_SHIFT #342 extr x14,x25,x24,#0x9 | ... | #362 lsr x14,x21,#9
REL_NOT_PERMITTED #5 sub sp,sp,#0x40 | #340 cmp xzr,xzr | #342 extr ... | #361 orr x13,x24,#0xfffffffffffffe00 | #362 lsr x14,x21,#9 | #364.. sbcs ... | #373 and x13,x13,#0x1ff | #379 add sp,sp,#0x40
=== .bench/s2n-bignum/arm/p521/bignum_sqr_p521_alt.o
STEPS 239
CLASS non-schoolbook-instruction
REL_BORROW #220 sbcs x2,x2,xzr | ... | #228 sbc x19,x19,xzr
REL_SHIFT #180 lsr x4,x1,#1 | #201 extr ... | #218 lsr x10,x4,#9
REL_NOT_PERMITTED #163 add x1,x1,x1 | #180 lsr ... | #200 cmp xzr,xzr | #201.. extr ... | #217 orr x19,x19,#0xfffffffffffffe00 | #220.. sbcs ... | #229 and x19,x19,#0x1ff
```

(The `===`/`STEPS`/`CLASS` lines are verbatim; the long `REL_NOT_PERMITTED`
lines are elided with `...` only where the same instruction sequence is already
listed in the table above. Full raw files were scratch artefacts
`.bench/xcii6-arm-run1.txt`, `-run2.txt`.)

### 6.1 Why `emit` alone could not be the classifier probe

Running the unmodified emitter on the same tasks stops before classification for
two independent reasons, both recorded here as facts rather than workarounds:

```
$ target/debug/emit --task arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT --mode answer --out /tmp/xcii6-nope.txt
refused: held-out marker "p256k1" in task "arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT"
RC=1
$ target/debug/emit --task arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT --mode answer --out /tmp/xcii6-nope.txt
cannot find nonoverlapping shape in query
RC=1
$ target/debug/emit --task arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT --mode answer --out /tmp/xcii6-nope.txt
unrecognised postcondition equality shape
RC=1
```

No answer file was created (`/tmp/xcii6-nope.txt` absent). The `p256k1` refusal
is the protocol guard, not the classifier. The p521 refusals are in `parse_spec`,
before `classify_mul` is reached: both p521 queries carry a guard
(`a < p_521 /\ b < p_521 ==> …`) and a `MOD` postcondition that the current
`parse_spec` does not admit. So the p521 pair is refused twice over — by the spec
parser and, independently, by the classifier. The probe isolates the classifier
question and changes neither layer.

### 6.2 What the refused objects actually are

The four specifications (from `.bench/problems.json`, verbatim excerpts) ask for
a **reduced** result, not a raw product/square:

| task | required postcondition (excerpt) |
|---|---|
| `arm.bignum_mul_p256k1_alt` | `bignum_from_memory (z,4) s = (m * n) MOD p_256k1` |
| `arm.bignum_sqr_p256k1_alt` | `bignum_from_memory (z,4) s = (n EXP 2) MOD p_256k1` |
| `arm.bignum_mul_p521_alt` | `a < p_521 /\ b < p_521 ==> bignum_from_memory (z,9) s = (a * b) MOD p_521` (guard shown; conclusion continues) |
| `arm.bignum_sqr_p521_alt` | `(n < p_521 ==> bignum_from_memory (z,9) s = (n EXP 2) MOD p_521)` |

Correspondingly the slices contain an explicit modular-reduction sub-chain that
the classifier's relation set does not admit:

- **p256k1**: materialise `2^32 + 977` (`mov #0x3d1`, `orr #0x100000000`), select
  it with `csel … lo`, and subtract it with `subs/sbcs/sbcs/sbc` — the
  pseudo-Mersenne fold of `p_256k1`.
- **p521**: end-around fold with `extr …, #9` / `lsr …, #9`, mask with
  `orr #0xfffffffffffffe00` and `and #0x1ff`, then the `sbcs` borrow chain — the
  `2^521 − 1` fold, plus an ABI stack frame (`sub sp` / `add sp`).

So the refusals are not one incidental mnemonic: every object violates at least
three relations (a non-permitted instruction, a borrow chain, and either a
sign/select correction or a shift). Even if the first-offending-mnemonic rule
were relaxed, relations 3 and 4/7 would still refuse each object.

## 7. Solver label by invocation

No `Schoolbook` verdict was returned, therefore no answer was emitted and no
tactic tail exists. In particular the tokens `CSAT_TAC`, `CSAT_PROVE`,
`CSAT_REFUTE` and `BRIDGE_FINISH_KEEP_TAC` are **not invoked** for any of the four
tasks — not merely absent from a tail, but never reached, because there is no
emitted proof through which they could be called. Count of invocations: **0**.
No evaluator work directory was created and no official verdict exists.

## 8. Diagnostic only — the six x86 `_alt` objects

Decoded with the same decoder; **no routing decision, no emission, no
evaluation**. `CLASS` from the ARM classifier is shown by the probe but is not a
routing result and is not used here.

| object | steps | multiply form | halves used | carry idiom | `shld`/`shrd` | `sbb` | `cmov`/`setcc` | widened mul (`mulx`/`imul` 2-op) | zeroing `xor` |
|---|---:|---|---|---|---|---|---|---|---|
| `x86.bignum_mul_4_8_alt` | 93 | `mul qword ptr [rcx+k]` (legacy unsigned 64×64) | low `rax`, high `rdx`, both consumed | `adc` only | none | none | none | none | 7 |
| `x86.bignum_sqr_4_8_alt` | 81 | `mul` (legacy), with `add rax,rax` doubling of cross terms | low `rax`, high `rdx` | `adc` only | none | none | none | none | 7 |
| `x86.bignum_mul_6_12_alt` | 200 | `mul` (legacy) | low `rax`, high `rdx` | `adc` only | none | none | none | none | 10 |
| `x86.bignum_sqr_6_12_alt` | 162 | `mul` (legacy), `add rax,rax` doubling | low `rax`, high `rdx` | `adc` only | none | none | none | none | 10 |
| `x86.bignum_mul_8_16_alt` | 348 | `mul` (legacy) | low `rax`, high `rdx` | `adc` only | none | none | none | none | 14 |
| `x86.bignum_sqr_8_16_alt` | 265 | `mul` (legacy), `add rax,rax` doubling | low `rax`, high `rdx` | `adc` only | none | none | none | none | 14 |

Raw mnemonic histograms (verbatim):

```
bignum_mul_4_8_alt  HIST adc:28,mov:26,mul:16,add:15,xor:7,ret:1
bignum_sqr_4_8_alt  HIST adc:29,mov:19,add:15,mul:10,xor:7,ret:1
bignum_mul_6_12_alt HIST adc:68,mov:50,mul:36,add:35,xor:10,ret:1
bignum_sqr_6_12_alt HIST adc:57,mov:44,add:29,mul:21,xor:10,ret:1
bignum_mul_8_16_alt HIST adc:124,mov:82,mul:64,add:63,xor:14,ret:1
bignum_sqr_8_16_alt HIST adc:95,mov:71,add:48,mul:36,xor:14,ret:1
```

A token scan over all six histograms for `adcx|adox|sbb|shld|shrd|cmov*|set*|mulx`
returned **no matches**.

Representative body (`bignum_mul_4_8_alt`, first column, verbatim):

```
#1  mov rcx,rdx
#2  mov rax,qword ptr [rsi]
#3  mul qword ptr [rcx]
#4  mov qword ptr [rdi],rax     ; low half of a0*b0
#5  mov r8,rdx                  ; high half -> accumulator
#6  xor r9,r9                  ; carry register zeroed
#7  xor r10,r10
#8  mov rax,qword ptr [rsi]
#9  mul qword ptr [rcx+0x8]
#10 add r8,rax                 ; low half
#11 adc r9,rdx                 ; high half + carry
```

**Would an x86 relation classifier see these as schoolbook-equivalent?**
On the arithmetic relations, yes: 64×64 unsigned `mul` partial products whose
low and high halves are both consumed, `adc`-only accumulation, no ADX dual
carry, no `shld`/`shrd`, no `sbb`/borrow chain, no `cmov`/`setcc`, no widening
multiply. On the *literal* ARM mnemonic relations, **no**: the ARM list rejects
`xor` as sign extraction (`eor`) and rejects `mov` as non-schoolbook, whereas
here `xor rN,rN` is carry-register zero materialisation and `mov` is
load/store/immediate materialisation. An x86 classifier therefore needs its own
relation mapping — at minimum `xor r,r` → zero materialisation, `mov` →
move/load/store, and `mul`'s implicit `rdx` high half as a first-class relation —
before these six can be called schoolbook-equivalent by structure rather than by
inspection.

## 9. Outcome against the pre-registered rule

- Pre-registered set size: **4**. `Schoolbook` verdicts: **0**. Officially
  attempted: **0**. Refused: **4**. Evaluator runs: **0**. Solver invocations:
  **0**. Failures/timeouts: **none** (nothing was attempted, so none could fail).
- The rule was applied exactly as written. Nothing was re-run with a different
  classifier, and `shape.rs`/`emit.rs` are byte-identical to the frozen digests
  (§0), re-checked after the runs.
- **No result contradicts the pre-registered rule.** What the run does contradict
  is any expectation that the remaining ARM `_alt` multiplication/squaring
  objects are schoolbook-shaped. They are modular-reduction routines, and the
  frozen classifier refuses them on multiple independent relations. Whether that
  is a defect depends on the intended scope: as a *generalisation test of the
  column-sum route* it is a genuine negative result (0/4), not a classifier bug —
  the four specifications ask for `MOD p`, not for a raw product.
- Two scope limitations are worth recording for the next task, without changing
  anything here:
  1. The classifier runs over the **whole object** (`disassemble` → `classify_mul`
     before entry/end trimming), so an ABI stack frame (`sub sp`/`add sp`) or a
     constant materialisation (`mov`/`orr`) is enough to refuse a slice that is
     otherwise a schoolbook column sum. `bignum_mul_p521_alt` is refused at `#5`
     (`sub sp`) before any reduction instruction is seen.
  2. Even a `Schoolbook` verdict would not, by itself, license the current
     column-sum close for these tasks: that close proves a raw product/square,
     while the p256k1/p521 postconditions are reduced modulo a prime. This is an
     inference from the specification and the route, not a measurement.

## 10. Reproduction

```
cd /mnt/1tb_kingston/Tekmerion
sha256sum src/tools/shape.rs src/tools/emit.rs      # must equal §0
tools/cap.sh --timeout 1800 12G -- cargo build --offline
CARGO_TARGET_DIR=/mnt/1tb_kingston/Tekmerion/target \
  tools/cap.sh --timeout 900 12G -- cargo build --offline \
    --manifest-path .bench/xcii6-probe/Cargo.toml
./target/debug/xcii6-probe \
  .bench/s2n-bignum/arm/secp256k1/bignum_mul_p256k1_alt.o \
  .bench/s2n-bignum/arm/secp256k1/bignum_sqr_p256k1_alt.o \
  .bench/s2n-bignum/arm/p521/bignum_mul_p521_alt.o \
  .bench/s2n-bignum/arm/p521/bignum_sqr_p521_alt.o
./target/debug/xcii6-probe \
  .bench/s2n-bignum/x86/fastmul/bignum_{mul,sqr}_{4_8,6_12,8_16}_alt.o
```

No file under `src/`, `tests/`, `research/axis-a/`, or the evaluator tree was
modified. The only tracked change is this receipt.
