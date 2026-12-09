# XCII.400 — The Montgomery inner-loop one-limb recurrence (arithmetic core)

Task: **T11.65.12 (P0)**, the inner loop body. This receipt records the
kernel-checked one-limb recurrence of the decoded ARM `bignum_montredc` inner
loop, and states precisely the machine instantiation that is still open.

Files written: `tools/conservation_check.ml` (one new general lemma,
`MONT_BODY_STEP`), `tools/arm_montredc_pass.capture.ml` (header + fail-closed
marker updated, no new theorem), `TODO.md`, this receipt. `tools/montredc_check.ml`
was **not touched** (sealed `49e7cd90…`); no `research/sealed/**`,
`research/axis-a/**`, `research/CLAIMS.md`, `research/specs/go-*`,
`tools/x86_madd_exit.capture.ml`, or target `proofs/<base>.ml` was modified.

## 1. What is now kernel-checked

### 1.1 The general one-limb recurrence (`tools/conservation_check.ml`)

```
MONT_BODY_STEP
  !B zk mk q hi c s1 c1 lo hp sk c2:num.
    zk + hi + c = B * c1 + s1 /\
    q * mk      = B * hp + lo /\
    s1 + lo     = B * c2 + sk
    ==> sk + B * (c2 + (hp + c1)) = zk + q * mk + (hi + c)
```

`hyps=0`, mask `[1; 2; 3]`.  The LHS is `s_k + B·c_{k+1}` with
`c_{k+1} = c2 + hp + c1`; the RHS is `z_k + q·m_k + c_k` with the incoming carry
`c_k = h_k + c`.  This is exactly the per-limb conservation

```
s_k + B * c_{k+1} = z_k + q * m_k + c_k .
```

The three antecedent equations are the three `DIVISION` decompositions the
decoded loop produces (see §2): `z_k + c_k + h_k = B·c1 + s1`,
`q·m_k = B·hp + lo`, `s1 + lo = B·c2 + sk`.  The lemma is proved by reducing to
linear arithmetic (`ARITH_RULE` after the three decompositions); it names no
routine and no register.

`tools/conservation_check.ml` closes the whole library with
`===CONSERVATION_FOLD_OK===`; `MONT_BODY_STEP hyps=0 stamp=[1; 2; 3]`.

### 1.2 Unchanged, still checked (XCII.394)

`MONTREDC_PROLOGUE_SIM` and `MONT_ENTRY_DIV`/`BITVAL_DIV` remain proved at
`hyps=0`, mask `[1; 2; 3]` in the capture.

## 2. Decoded vs constructed

The mapping from the decoded instructions to `MONT_BODY_STEP`'s variables is:

| decoded step (`0xa4..0xc0`) | arithmetic role | lemma variable |
|---|---|---|
| `mul x12,x9,x13` | `low  = (q·m_k) MOD B` | `lo` |
| `umulh x10,x9,x13` | `high = (q·m_k) DIV B` | `hp` |
| `adcs x11,x11,x10` | `s1 = (z_k+c_k+h_k) MOD B`, `c1 = … DIV B` | `s1`, `c1` |
| `adc x10,x10,xzr` | `h_{k+1} = high + c1` | `hp + c1` |
| `adds x11,x11,x12` | `s_k = (s1+low) MOD B`, `c2 = (s1+low) DIV B` | `sk`, `c2` |

`MONT_BODY_STEP` is **constructed** arithmetic (a general lemma).  The
**decoded** machine transition that would feed its three decompositions is *not*
yet a theorem: instantiating the three equalities from the simulator's
`val`/`bitval` conclusions on the real object is the open conjunct (§3).  What
was measured (not yet a kernel theorem): the decoded `ensures` for the four
arithmetic steps `0xa8..0xc0` was driven with `ARM_VSTEPS_TAC`, and the residual
after `ENSURES_FINAL_STATE_TAC; ASM_REWRITE_TAC[]` is exactly

```
val(X11) + 2 EXP 64 * (bitval(CF) + val(X10)) = zk + q*mk + (bitval cin + hi)
```

i.e. the recurrence in the decoder's own `word_add`/`bitval` normal form, with
only the `val`/`bitval → MOD/DIV` rewrite and the `MONT_BODY_STEP` match left.
That is a true, reproducible residual (probe under `.bench/xii394/`), but it is
not claimed as closed.

## 3. The exact remaining conjunct

The capture prints (verbatim):

```
MONTREDC_REMAINING=the arithmetic one-limb recurrence is proved as
 MONT_BODY_STEP (conservation_check.ml, hyps=0); still open on the machine:
 (i) instantiate its three DIVISION decompositions from the decoded
 0xa4..0xc0 val/bitval outputs (s_k=(z_k+c_k+h_k), low/high of q*m_k,
 s_k/c2 of s1+low); (ii) the store/index/branch 0xc0..0xd0 and the
 induction over k=1..n-1; (iii) c_n < B, the outer source add R*a_j at
 0xec in 0xd4..0xf8, and the final conditional reduction 0x108..0x14c.
```

Formally the induction obligation still open is, with `s_k`, `c_k`, `h_k` the
loop-state projections and `c_1 = h_1 + carry0` the entry carry:

```
/\
  the loop body 0xa4..0xd0, for k = 1..n-1, executes the decoded
  ldr/mul/umulh/adcs/adc/adds steps and satisfies
      s_k + B*c_{k+1} = z_k + q*m_k + c_k
  (one step is MONT_BODY_STEP instantiated from the decoded word outputs;
   the induction is over k, with the index/store/branch as its step)
/\  c_n < B
/\  the outer fold 0xd4..0xf8 including the source term R*a_j at 0xec
/\  the final conditional reduction 0x108..0x14c
```

`MONT_BODY_STEP` is the per-step arithmetic; the machine simulation that proves
its hypotheses and the induction that composes the steps are the next work.

## 4. What is *not* claimed

- No `MachineSemanticCertified`, no benchmark row, no `CheckedVerdict`.  The
  full `B*T' = T + N*q + R*a` over real states is not closed.
- The route carries the cross-ISA transfer label (same operation as the sealed
  x86 Montgomery target); this is a transfer of the mechanism.
- The capture fails closed (`rc=2`) and names the remaining conjuncts; it does
  not assume them.

## 5. Measurements (verbatim)

Memory before the runs: `free -g` reported `Mem: 125 88 6 … available 36`
(= 3× the 12G cap).  One HOL process at a time; each run capped at 12G.

`tools/conservation_check.ml`:

```
MONT_BODY_STEP hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
cap.sh: group=3725018 rc=0 sampled_group_peak_rss_kb=249924 max_process_vmhwm_kb=238148
```

`tools/arm_montredc_pass.capture.ml` (`0xa4..0xd0` still refused, fail-closed):

```
MONTREDC_PROLOGUE_SIM hyps=0 stamp=[1; 2; 3]
MONT_ENTRY_DIV hyps=0 stamp=[1; 2; 3]
===MONTREDC_PASS_FIRST_HALF_OK===
MONTREDC_REMAINING=… (as quoted in §3)
Fatal error: exception Failure("MONTREDC_PASS_INCOMPLETE: prologue + entry + the arithmetic inner-loop recurrence are kernel-checked; the machine instantiation of the recurrence and the rest of the body are the remaining conjuncts")
=== run exit rc=2 ===
cap.sh: group=3726800 rc=2 sampled_group_peak_rss_kb=217732 max_process_vmhwm_kb=167352
```

## 6. Reproduction

```
# 1. the general recurrence lemma (closes the whole library)
tools/cap.sh --timeout 1500 12G -- sh -c 'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'

# 2. the capture (fail-closed)
mkdir -p .bench/xii394/caprun
cp tools/arm_montredc_pass.capture.ml .bench/xii394/caprun/capture.ml
: > .bench/xii394/caprun/capture.mli
RUNTO=600 CAPMEM=12G .bench/xcii394/build_run.sh .bench/xii394/caprun
```

base=25f2af1 branch=staging remote=origin/staging worktree=clean
