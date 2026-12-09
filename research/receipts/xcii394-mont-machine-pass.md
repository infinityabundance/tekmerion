# XCII.394 — The machine-level per-pass first half for decoded ARM `bignum_montredc`

Task: **T11.65.12 (P1)**, first step only. This receipt records the
kernel-checked first half of

```
!s s'. P_j(s) /\ ExecPass(s,s') ==> B * T_{j+1}(s') = T_j(s) + N * q_j + R * a_j
```

for the decoded `arm.bignum_montredc` region, and the exact conjunct that is
still open.

Files: `tools/conservation_check.ml` (two new general lemmas),
`tools/arm_montredc_pass.capture.ml` (new capture, the machine transition over
the real object), `TODO.md`.  `tools/montredc_check.ml` was **not touched**
(sealed `49e7cd90…`), no target `proofs/<base>.ml` was read or written, and no
sealed/axis-a/CLAIMS/spec file was modified.

## 1. What is now kernel-checked

### 1.1 The decoded machine transition (`tools/arm_montredc_pass.capture.ml`)

The object is defined from the ELF and executed by `ARM_MK_EXEC_RULE`:

```
define_from_elf "bignum_montredc_mc" ".bench/s2n-bignum/arm/generic/bignum_montredc.o"
ARM_MK_EXEC_RULE bignum_montredc_mc
```

The outer-pass prologue `pc+0x80 .. pc+0x9c` is the decoded instruction
sequence `ldr x11,[x1] / mul x9,x11,x6 / ldr x13,[x4] / mul x12,x9,x13 /
umulh x10,x9,x13 / adds x11,x11,x12 / mov x8,#1 / sub x13,x0,#1`.  The
theorem, verbatim from the capture:

```
MONTREDC_PROLOGUE_SIM
  !pc (z:int64) (m:int64) (k:num) s.
    ALL (nonoverlapping (z,8*k)) [(word pc,0x150); (m,8*k)] /\
    aligned_bytes_loaded s (word pc) bignum_montredc_mc /\
    read PC s = word (pc + 0x80) /\
    read X1 s = z /\ read X4 s = m /\ read X0 s = word k
    ==> ensures arm
          (\s. aligned_bytes_loaded s (word pc) bignum_montredc_mc /\
               read PC s = word (pc + 0x80) /\
               read X1 s = z /\ read X4 s = m /\ read X0 s = word k)
          (\s. read PC s = word (pc + 0xa0))
          (MAYCHANGE [PC] ,, MAYCHANGE [X11] ,, MAYCHANGE [events] ,,
           MAYCHANGE [X9] ,, MAYCHANGE [X13] ,, MAYCHANGE [X12] ,,
           MAYCHANGE [X10] ,, MAYCHANGE [NF] ,, MAYCHANGE [ZF] ,,
           MAYCHANGE [CF] ,, MAYCHANGE [VF] ,, MAYCHANGE [X8])
```

Checked in the kernel at `hyps=0`, mask `[1; 2; 3]`.

### 1.2 The decoded entry cancellation with the entry carry internal

`tools/conservation_check.ml` (and the capture) prove, `hyps=0`, mask
`[1; 2; 3]`:

```
BITVAL_DIV
  !B x:num. 0 < B /\ x < 2*B ==> bitval (B <= x) = x DIV B

MONT_ENTRY_DIV
  !B z0 q m0 low high:num.
    0 < B /\ z0 < B /\ low < B /\ m0 < B /\ q < B /\
    q*m0 = low + B*high /\
    (z0 + q*m0) MOD B = 0
    ==> z0 + q*m0 = B * (bitval (B <= z0 + low) + high)
```

`MONT_ENTRY_DIV` is the machine's own first-limb equation.  `q = (z0*w) DIV?`
is the `mul` low word; `low`/`high` are the low/high words of `q*m0`
(`mul`/`umulh`); the machine's `adds` produces zero, i.e.
`(z0 + q*m0) MOD B = 0`; then the entry carry is
`e = bitval (read CF) + val (read X10) = (z0+low) DIV B + high`, internal to
the pass.  That is exactly the `e` that `MONT_PROLOGUE_FOLD` cancels, so the
per-pass relation has no external entry term.

Run: `tools/conservation_check.ml` closes the full library plus the two new
lemmas with `===CONSERVATION_FOLD_OK===`.

## 2. Decoded vs constructed — the four first-limb equations

The four equations are **not typed in**.  They are produced by the existing
`EntryCancellation` / `PrologueFold` roles (T11.65.11, `xcii389`) and by the
decoded machine transition here:

| Origin | Where it comes from | Status |
|---|---|---|
| accumulator split `T = z0 + B*T_hi` | definition of the positional accumulator sum (the `ldr x11,[x1]` limb split) | structural definition, not an assumption |
| modulus split `q*N = q*n0 + B*(q*n_hi)` | definition of the positional modulus sum (the `ldr x13,[x4]` limb split) | structural definition |
| prologue limb `z0 + q*n0 = B*e` | **this receipt**: `MONTREDC_PROLOGUE_SIM` + `MONT_ENTRY_DIV` | decoded machine arithmetic, kernel-checked |
| shifted accumulator `T' = e + T_hi + q*n_hi` | definition of the shifted successor sum | structural definition |

So the only non-definitional origin — the entry carry — is derived from the
actual decoded instruction transition, and the entry carry is internal.

## 3. What is *not* claimed

- The full per-pass theorem over the real states is **not** closed.
  `MachineSemanticCertified` is not claimed, no benchmark row moved, and no
  `CheckedVerdict` was produced: the theorem is not over the sealed x86
  target and no adjudication was run.
- `arm.bignum_montredc` is the same operation as the sealed x86 Montgomery
  target, so the route carries the **cross-ISA transfer** label.  It is a
  transfer of the mechanism, not a certificate about the x86 object.
- The capture fails closed (`rc=2`) after printing
  `===MONTREDC_PASS_FIRST_HALF_OK===`; the remaining conjunct is named in
  §4, never assumed.

## 4. The exact remaining conjunct

Printed verbatim by the capture:

```
MONTREDC_REMAINING=loop body 0xa4..0xd0 must yield the per-limb recurrence
 s_k + B*c_{k+1} = z_k + q*m_k + c_k (k=1..n-1), then 0xd4..0xf8 the outer
 carry/source add and the shifted accumulator, with c_n < B, the source term
 R*a_j at 0xec, and the final conditional reduction 0x108..0x14c.
```

Concretely, the open obligation is

```
ExecPass(s,s')
  <=> the inner loop 0xa4..0xd0 executes the decoded adcs/umulh/adc/adds
      recurrence for k = 1..n-1, and 0xd4..0xf8 folds the outer carry and
      source into the shifted accumulator
  /\ c_n < B
  /\ the final conditional reduction 0x108..0x14c
```

with `T`, `T'`, `N`, `q`, `a` the positional state projections and `R` the
outer scoped power.  That is the loop simulation plus the top-carry range and
the correction; it is the next step, not this one.

## 5. Measurements (verbatim)

Memory before the runs: `free -g` reported `Mem: 125 66 22 …`, `available 59`
(≥ 3× the 12G cap), so the runs proceeded.  One HOL process at a time.

`tools/conservation_check.ml` (the stamped image, 12G cap):

```
$ tools/cap.sh 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
BITVAL_DIV hyps=0 stamp=[1; 2; 3]
MONT_ENTRY_DIV hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
cap.sh: group=3484585 rc=0 sampled_group_peak_rss_kb=250136 max_process_vmhwm_kb=238252
```

`tools/arm_montredc_pass.capture.ml` (ARM prelude precompiled in
`.bench/xcii34/gen`, 12G cap, one process):

```
MONTREDC_PROLOGUE_SIM hyps=0 stamp=[1; 2; 3]
MONT_ENTRY_DIV hyps=0 stamp=[1; 2; 3]
===MONTREDC_PASS_FIRST_HALF_OK===
MONTREDC_REMAINING=… (as quoted in §4)
Fatal error: exception Failure("MONTREDC_PASS_INCOMPLETE: first half kernel-checked; the loop-body per-pass relation is the remaining conjunct")
=== run exit rc=2 ===
cap.sh: group=3483945 rc=2 sampled_group_peak_rss_kb=218468 max_process_vmhwm_kb=218468
```

`rc=2` is the intended fail-closed exit: the first half is checked and the
loop-body per-pass relation is refused, not silently assumed.

## 6. No new axiom, no routine-specific rule

Both new lemmas are general (no `bignum_montredc`, no register): `BITVAL_DIV`
is about `bitval`, `MONT_ENTRY_DIV` about `z0,q,m0,low,high` numerals.  The
capture's only routine-specific object is the ELF-defined
`bignum_montredc_mc`, used through the stock `ARM_MK_EXEC_RULE`; no tactic
special-cases the routine.  `check_axioms ()` passes in both scripts; every
listed theorem has mask `[1; 2; 3]`.

## 7. Reproduction

```
# 1. the general lemmas
tools/cap.sh 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'

# 2. the machine transition + first half (build into a scratch dir)
D=$(mktemp -d); cp tools/arm_montredc_pass.capture.ml "$D/capture.ml"; : > "$D/capture.mli"
# build links .bench/xcii34/gen/x25_prelude_arm.cmx + x25_defs.cmx (see §5);
# run: .bench/xcii394/build_run.sh "$D"  (scratch, git-ignored)
```

base=238f954 branch=staging remote=origin/staging worktree=clean
