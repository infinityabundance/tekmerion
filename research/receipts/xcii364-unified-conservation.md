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
