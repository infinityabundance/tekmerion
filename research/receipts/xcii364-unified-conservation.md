# XCII.364 — the unified radix-weighted conservation theorem (the master fold)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `99d5970` at start and at end).
- **Status:** the requested master theorem `RADIX_FOLD` and its three
  instantiations — **addition**, **constant multiply-add**, and **Montgomery
  reduction** — all close in the HOL Light kernel with **no hypotheses**
  (`hyps=0`) and the standard three-axiom stamp `[1; 2; 3]`. The script prints
  `===CONSERVATION_FOLD_OK===`.
- **One-line result:** one induction proves the weighted conservation fold; each
  of the three concrete carry chains is recovered by `SPECL` of the master plus
  rewriting, with **no added side condition** and **no axiom**, and the master is
  never re-proved per case.
- **Trusted base:** unchanged. The script is self-contained and loads only
  `Library/words.ml`, exactly like `tools/montredc_check.ml`. No new dependency,
  no new axiom, no `new_definition`.

## 1. What this is, and what it is not

This is a **kernel-checked algebraic fold**. It is the telescoping identity
shared by a radix-`B` carry chain — the same algebra that sits inside the
s2n-bignum addition, `muladd10`, and Montgomery-reduction loops — proved once
and instantiated three ways. It is **not** a live machine-code proof of any
routine: it says nothing about instruction encodings, memory frames, register
state, or the s2n-bignum simulation. Consuming it inside an `ensures`
simulation is a separate obligation (as recorded for `MONT_FOLD_N` in XCII.345
§5).

## 2. The master theorem

The algebra below is the shape of `MONT_FOLD_N` (`tools/montredc_check.ml`,
XCII.345) and `MULADD_FOLD_N` (`tools/muladd_check.ml`, XCII.317), stated with
the **minimal** hypothesis set. `c 0 = cin` is the incoming carry; per limb the
window is `z k + d * m k + c k`, the truncated digit is `s k = window MOD B`, and
the outgoing carry is `c (k+1) = window DIV B`.

```text
RADIX_FOLD
  !B d n (m z s c : num->num) cin.
    0 < B /\
    c 0 = cin /\
    (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
    (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
    ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
        = nsum {k | k < n} (\k. B EXP k * z k)
          + d * nsum {k | k < n} (\k. B EXP k * m k) + cin
```

**Why there are no `cin < B`, `d < B`, `m k < B`, `z k < B` antecedents.** The
identity is a consequence of `DIVISION_SIMP` alone
(`x MOD B + B * (x DIV B) = x`, here `RADIX_DIVMOD`). The digit-range bounds
certify that the stored limbs are proper radix digits and that carries stay below
`B`; the telescoping argument never consults them. This is the same observation
the header of `MULADD_FOLD_N` records ("the identity is unconditional in the
quotient/remainder pair"). Stating the master with the minimal hypotheses is a
**strengthening**, and it is what lets every instantiation below avoid a bound
side condition of its own. `RADIX_FOLD_BOUNDED` re-adds exactly the
`MONT_FOLD_N` hypothesis set as a corollary (§4).

The proof is by induction on `n` exactly once. The step uses the per-limb digit
identity `s n + B * c (SUC n) = z n + d * m n + c n` (from `RADIX_DIVMOD`) and a
chain of binder-free ring helpers `RADIX_FOLD_H1`–`H4`, so the proof never
depends on the binder names the goal's `nsum`/set abstractors receive after
rewriting (the failure mode noted for `MONT_FOLD_N` in XCII.345).

## 3. The three instantiations

Each is obtained from `RADIX_FOLD` by `SPECL` of the display parameters followed
by `REWRITE_RULE`, so the master is proved **once** and the three cases cost no
additional induction.

| theorem | `z` | `m` | `d` | `cin` | recovers |
|---|---|---|---|---|---|
| `ADD_CONSERVATION` | `x` | `y` | `1` | `0` | the addition conservation law |
| `MULADD_CONSERVATION` | `\k. 0` | `h` | `a` | `cin` | `MULADD_FOLD_N` |
| `MONT_CONSERVATION` | `buffer` | `modulus` | `d` | `cin` | `MONT_FOLD_N` |

Stated verbatim as the kernel printed them:

```text
ADD_CONSERVATION
  !B n (x y s c : num->num).
    0 < B /\ c 0 = 0 /\
    (!k. k < n ==> c (k + 1) = (x k + y k + c k) DIV B) /\
    (!k. k < n ==> s k = (x k + y k + c k) MOD B)
    ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
        = nsum {k | k < n} (\k. B EXP k * x k)
          + nsum {k | k < n} (\k. B EXP k * y k)

MULADD_CONSERVATION
  !B a n (h s c : num->num) cin.
    0 < B /\ cin < B /\ a <= B /\ (!k. k < n ==> h k < B) /\
    c 0 = cin /\
    (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B) /\
    (!k. k < n ==> s k = (a * h k + c k) MOD B)
    ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
        = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin

MONT_CONSERVATION
  !B d n (md buf s c : num->num) cin.
    0 < B /\ cin < B /\ d < B /\
    (!k. k < n ==> md k < B) /\ (!k. k < n ==> buf k < B) /\
    c 0 = cin /\
    (!k. k < n ==> c (k + 1) = (buf k + d * md k + c k) DIV B) /\
    (!k. k < n ==> s k = (buf k + d * md k + c k) MOD B)
    ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
        = nsum {k | k < n} (\k. B EXP k * buf k)
          + d * nsum {k | k < n} (\k. B EXP k * md k) + cin
```

Notes on the mappings:

- **Addition.** With `z = x`, `m = y`, `d = 1`, `cin = 0` the window is
  `x k + 1 * y k + c k`, which rewrites to `x k + y k + c k`; the conclusion is
  the conservation law *weighted digit sum of the sum + `B^n` × carry-out =
  weighted `x` sum + weighted `y` sum*. (The brief's `z = y, m = x` is the same
  symmetric law with the two addends exchanged; we take the orientation whose
  right-hand side reads `x + y`.) No bound is required: `d = 1 < B` would force
  `1 < B`, which the bound-free master does not need.
- **Multiply-add.** With `z = \k. 0`, `d = a`, `m = h`, the `z` digit sum
  vanishes (`NSUM_0`), and the master's `d * nsum ... m` is brought to the
  distributed form `nsum ... (a * h k)` by `NSUM_FACTOR`. The result is
  `MULADD_FOLD_N`'s conclusion verbatim. The bounds `cin < B`, `a <= B`,
  `h k < B` are carried (as in `MULADD_FOLD_N`) but never consulted.
- **Montgomery.** With `z = buffer`, `m = modulus`, `d` = the decoded Montgomery
  multiplier, the result is `MONT_FOLD_N`'s conclusion verbatim. The bounds are
  carried but never consulted.

The two supporting lemmas (`NSUM_FACTOR` the constant-factor law;
`RADIX_DIVMOD` the division identity) also close at `hyps=0`, mask
`[1; 2; 3]`. `NSUM_FACTOR` is the same law as `MONT_OUTER_FACTOR` in
`tools/montredc_check.ml`; it is reproved here only because this script is
self-contained, and nothing in `tools/montredc_check.ml` was touched.

## 4. `RADIX_FOLD_BOUNDED` — the literal `MONT_FOLD_N` hypothesis set

`RADIX_FOLD_BOUNDED` adds back the four digit-range bounds and keeps the same
conclusion. It is a **corollary** of `RADIX_FOLD` (the bounds are discarded), and
its hypothesis set is exactly that of `MONT_FOLD_N`:

```text
RADIX_FOLD_BOUNDED
  !B d n (m z s c : num->num) cin.
    0 < B /\ cin < B /\ d < B /\
    (!k. k < n ==> m k < B) /\ (!k. k < n ==> z k < B) /\
    c 0 = cin /\
    (!k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
    (!k. k < n ==> s k = (z k + d * m k + c k) MOD B)
    ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
        = nsum {k | k < n} (\k. B EXP k * z k)
          + d * nsum {k | k < n} (\k. B EXP k * m k) + cin
```

So the "digit/carry recurrences and bounds" master named in the brief is the
bounded corollary; the bound-free `RADIX_FOLD` is the working master and the
stronger statement.

## 5. Verbatim kernel output

`free -g` immediately before the decisive run (AGENTS §7a). `available = 98 GB`,
comfortably above `3 × 12 GB`.

```
               total        used        free      shared  buff/cache   available
Mem:             125          26          86           0          11          98
Swap:            125          20         105
```

Command — one capped process, sequential, `--timeout 1800` additive to the 12G
cap (inner redirect captures the toplevel; `LINE_EDITOR=env` because `ledit` is
absent):

```
tools/cap.sh --timeout 1800 12G -- bash -c \
  'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh > .bench/conservation.log 2>&1'
```

Cap line printed on stderr:

```
cap.sh: group=3068411 rc=0 sampled_group_peak_rss_kb=242996 max_process_vmhwm_kb=231164
```

No cap fired; `rc=0`. Sampled group peak **242,996 KB (~237 MB)**; max process
`VmHWM` **231,164 KB (~226 MB)**.

Decisive report lines, byte-for-byte the program's output:

```
RADIX_DIVMOD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD_BOUNDED hyps=0 stamp=[1; 2; 3]
NSUM_FACTOR hyps=0 stamp=[1; 2; 3]
ADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MULADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MONT_CONSERVATION hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
```

`check_axioms ()` printed nothing (success). Every theorem carries no
hypotheses and exactly the three permitted axioms (`1 = ETA_AX`,
`2 = SELECT_AX`, `3 = INFINITY_AX`).

| theorem | hyp count | axiom stamp |
|---|---:|---|
| `RADIX_DIVMOD` | 0 | `[1; 2; 3]` |
| `RADIX_FOLD` | 0 | `[1; 2; 3]` |
| `RADIX_FOLD_BOUNDED` | 0 | `[1; 2; 3]` |
| `NSUM_FACTOR` | 0 | `[1; 2; 3]` |
| `ADD_CONSERVATION` | 0 | `[1; 2; 3]` |
| `MULADD_CONSERVATION` | 0 | `[1; 2; 3]` |
| `MONT_CONSERVATION` | 0 | `[1; 2; 3]` |

Script `tools/conservation_check.ml`: 16,410 bytes, sha256
`377f222d16821cdad4e79b586bfd8db0635c6cc980a18acd86b21bebcb937604`.

## 6. Scope and honest limits

- **Algebraic fold only.** Kernel-checked arithmetic over natural-number digit
  sequences with `DIV`/`MOD` by the radix. It is not a live machine-code proof of
  `bignum_add`, `bignum_muladd10`, or `bignum_montredc`, and it does not close
  any simulation obligation.
- **No sealed target was read, constructed, or probed.** No `TODO.md`/axis-a
  edit. No branch, commit, or push.
- **Trusted base unchanged.** Loads only `Library/words.ml`; introduces no
  definition and no axiom beyond the three already in the image.
- **The bounds are not needed for conservation.** The master holds without them;
  they are supplied in the muladd/Montgomery statements only because that is the
  hypothesis set of the routines' folds, and they are discharged by the caller,
  not by this algebra.

## 7. T11.60.5.5 — the general weighted recurrence

A **standalone** telescoping identity, generic in `rho`, `w`, `c`, `f` and not
Montgomery- or radix-specific. The carried quantity is `w i * c i`; one step is

```text
w (i+1) * c (i+1) = (rho i * w i) * c (i+1)
                  = w i * (rho i * c (i+1))
                  = w i * (c i + f i)
                  = w i * c i + w i * f i,
```

so `w i * f i` telescopes. Stated over the naturals in the additive
(truncation-free) orientation, exactly as the kernel printed it:

```text
WEIGHTED_RECURRENCE
  |- forall n rho w c f.
         (forall i. i < n ==> w (i + 1) = rho i * w i) /\
         (forall i. i < n ==> rho i * c (i + 1) = c i + f i)
         ==> nsum {i | i < n} (\i. w i * f i) + w 0 * c 0 = w n * c n

WEIGHTED_RECURRENCE_SUB
  |- forall n rho w c f.
         (forall i. i < n ==> w (i + 1) = rho i * w i) /\
         (forall i. i < n ==> rho i * c (i + 1) = c i + f i)
         ==> nsum {i | i < n} (\i. w i * f i) = w n * c n - w 0 * c 0
```

The two supporting lemmas also close at `hyps=0`, mask `[1; 2; 3]`:

```text
WEIGHTED_RECURRENCE_STEP
  |- forall A Bc C D E. A + Bc = C /\ E = C + D ==> (A + D) + Bc = E
SUB_FROM_ADD
  |- forall a b c. a + b = c ==> a = c - b
```

Notes on the orientation and side conditions:

- **Additive form is the primary theorem.** The requested subtractive conclusion
  `nsum ... = w n * c n - w 0 * c 0` is `WEIGHTED_RECURRENCE_SUB`. The only
  condition it needs, `w 0 * c 0 <= w n * c n`, is **derived** from the additive
  identity (if `A + B = C` then `B <= C`) and used by `SUB_FROM_ADD`; it is not an
  unproved antecedent.
- **`0 < n` and `w 0 = 1` are not needed.** The identity holds for every `n` and
  every initial weight `w 0`; the brief's `w 0 = 1` is the specialization
  `w 0 * c 0 = c 0`. Stating it over arbitrary `w 0` is the stronger form.
- **The literal brief recurrence.** `rho i * c (i+1) - c i = f i` is equivalent
  to the additive `rho i * c (i+1) = c i + f i` only under the genuinely
  necessary side condition `c i <= rho i * c (i+1)`, because natural subtraction
  truncates at zero. Rather than add that as an unproved antecedent, the theorem
  is stated in the equivalent additive orientation, which needs no such
  condition. This is the brief's “or the exact orientation; state it” case.

## 8. The frozen folds re-derived by name

`MULADD_FOLD_N` (frozen in `tools/muladd_check.ml`, XCII.317) and `MONT_FOLD_N`
(frozen in `tools/montredc_check.ml`, XCII.345) are restated here **verbatim**
against their frozen definitions and re-derived as corollaries of `RADIX_FOLD`
inside `tools/conservation_check.ml`; the frozen files were not edited.

| theorem | `RADIX_FOLD` instance | extra laws |
|---|---|---|
| `MULADD_FOLD_N` | `z = (\k. 0)`, `m = h`, `d = a`, `cin = cin` | `NSUM_0`, `NSUM_FACTOR`, `MULT_CLAUSES`, `ADD_CLAUSES` |
| `MONT_FOLD_N` | `z = z`, `m = m`, `d = d`, `cin = cin` | — |

Read back from the kernel:

```text
MULADD_FOLD_N
  |- forall B a n h s c cin.
         0 < B /\ cin < B /\ a <= B /\
         (forall k. k < n ==> h k < B) /\
         c 0 = cin /\
         (forall k. k < n ==> c (k + 1) = (a * h k + c k) DIV B) /\
         (forall k. k < n ==> s k = (a * h k + c k) MOD B)
         ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n =
             nsum {k | k < n} (\k. B EXP k * a * h k) + cin

MONT_FOLD_N
  |- forall B d n m z s c cin.
         0 < B /\ cin < B /\ d < B /\
         (forall k. k < n ==> m k < B) /\ (forall k. k < n ==> z k < B) /\
         c 0 = cin /\
         (forall k. k < n ==> c (k + 1) = (z k + d * m k + c k) DIV B) /\
         (forall k. k < n ==> s k = (z k + d * m k + c k) MOD B)
         ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n =
             nsum {k | k < n} (\k. B EXP k * z k) +
             d * nsum {k | k < n} (\k. B EXP k * m k) +
             cin
```

(For `MULADD_FOLD_N` the printer writes `B EXP k * a * h k` for the parsed term
`B EXP k * (a * h k)`; the parsed source text is identical to the frozen one.)
The statements match the frozen theorems exactly; **there is no mismatch to
report**. `MULADD_CONSERVATION`/`MONT_CONSERVATION` from §3 remain the same
theorems up to bound-variable names and are kept alongside the frozen-named
restatements.

## 9. Verbatim kernel output and resource envelope

`free -g` immediately before the decisive run (AGENTS §7a); `available = 111 GB`,
far above `3 × 12 GB`:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          13         101           0          11         111
Swap:            125          23         101
```

Command — one capped process, sequential, `--timeout 1800` additive to the 12G
cap (the inner redirect captures the toplevel; `LINE_EDITOR=env` because `ledit`
is absent):

```text
tools/cap.sh --timeout 1800 12G -- bash -c \
  'cat tools/conservation_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh > .bench/recurrence.log 2>&1'
```

Cap line printed on stderr:

```text
cap.sh: group=281586 rc=0 sampled_group_peak_rss_kb=247060 max_process_vmhwm_kb=230112
```

No cap fired; `rc=0`. Sampled group peak **247,060 KB (~241 MB)**; max process
`VmHWM` **230,112 KB (~225 MB)**.

Report lines, the program's output (the `#` prompt marks are toplevel artefacts):

```text
RADIX_DIVMOD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD hyps=0 stamp=[1; 2; 3]
RADIX_FOLD_BOUNDED hyps=0 stamp=[1; 2; 3]
WEIGHTED_RECURRENCE_STEP hyps=0 stamp=[1; 2; 3]
WEIGHTED_RECURRENCE hyps=0 stamp=[1; 2; 3]
SUB_FROM_ADD hyps=0 stamp=[1; 2; 3]
WEIGHTED_RECURRENCE_SUB hyps=0 stamp=[1; 2; 3]
NSUM_FACTOR hyps=0 stamp=[1; 2; 3]
NSUM_LMUL_WEIGHTED hyps=0 stamp=[1; 2; 3]
MONT_FOLD_DISTRIBUTED hyps=0 stamp=[1; 2; 3]
MONT_FOLD_FACTOR hyps=0 stamp=[1; 2; 3]
MONT_OUTER_LINEAR hyps=0 stamp=[1; 2; 3]
OUTER_SHIFT_FOLD hyps=0 stamp=[1; 2; 3]
ADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MULADD_CONSERVATION hyps=0 stamp=[1; 2; 3]
MULADD_FOLD_N hyps=0 stamp=[1; 2; 3]
MONT_CONSERVATION hyps=0 stamp=[1; 2; 3]
MONT_FOLD_N hyps=0 stamp=[1; 2; 3]
===CONSERVATION_FOLD_OK===
===WEIGHTED_RECURRENCE_OK===
```

`check_axioms ()` printed nothing (success). Every theorem carries no
hypotheses and exactly the three permitted axioms (`1 = ETA_AX`,
`2 = SELECT_AX`, `3 = INFINITY_AX`). The new theorems specifically:

| theorem | hyp count | axiom stamp |
|---|---:|---|
| `WEIGHTED_RECURRENCE_STEP` | 0 | `[1; 2; 3]` |
| `WEIGHTED_RECURRENCE` | 0 | `[1; 2; 3]` |
| `SUB_FROM_ADD` | 0 | `[1; 2; 3]` |
| `WEIGHTED_RECURRENCE_SUB` | 0 | `[1; 2; 3]` |
| `MULADD_FOLD_N` | 0 | `[1; 2; 3]` |
| `MONT_FOLD_N` | 0 | `[1; 2; 3]` |

Script `tools/conservation_check.ml`: 34,022 bytes, sha256
`2156d5a143a96032e82b0ebbcf6220cbb1e2ea225a915005bc3ddff03890bdc0`.

`git --no-pager diff --stat`:

```text
 tools/conservation_check.ml | 199 ++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 199 insertions(+)
```

The frozen `tools/montredc_check.ml` blob is unchanged
(`7b2e05d1fcb4ca2359efabf0d64b35d6aa56e0da`, equal to `HEAD:tools/montredc_check.ml`).

## 10. Scope and honest limits (this increment)

- **Kernel-checked algebra only.** The weighted recurrence and both frozen
  folds are natural-number arithmetic identities telescoped with `DIV`/`MOD` and
  ring normalization. They are not a live machine-code proof of `bignum_add`,
  `bignum_muladd10`, or `bignum_montredc`, and they close no simulation
  obligation.
- **No sealed target, no `TODO.md`/axis-a edit.** No branch, commit, or push. The
  frozen `tools/montredc_check.ml` was not read into the proof and not modified.
- **Trusted base unchanged.** Loads only `Library/words.ml`; introduces no
  definition and no axiom beyond the three already in the image.
- **No cap fired and no retry of a capped run.** The reported run is `rc=0`
  under the 12G cap; earlier failed proof attempts are not reported as results.
