# XCII.317 — a kernel-checked constant-multiply-accumulate fold

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created).
- **Status:** kernel-checked on the existing stamped image (`.bench/hol-light-stamp3`); no
  rebuild, no re-freeze, no emitter change.
- **Result in one line:** `MULADD_DIVMOD`, `MULADD_STEP`, `MULADD_CARRY_BOUND`,
  `MULADD_FOLD_N` and `MULADD_FOLD_ONE` all close with `hyps=0` and axiom stamp
  `[1; 2; 3]`; the check prints `===MULADD_FOLD_OK===`.

## 1. Purpose

The sealed `muladd10` shape (`z = lowdigits (10*n + d) k`, `C_RETURN = highdigits (...)`)
and the exposed analogue `x86.bignum_muladd10` are a per-limb carry chain with a small
constant multiplier `a`:

```
s k     = (a * h k + c k) MOD B          (truncated digit)
c (k+1) = (a * h k + c k) DIV B          (outgoing carry)
```

The existing `ACC_FOLD_N` (`tools/accum_closure_general_check.ml`) covers only the
*addition* case, `c (k+1) = bitval (B <= h k + c k)`. This receipt supplies the missing
constant-multiply-accumulate fold. It is a **reusable asset** for the planned
`muladd_const` route on the exposed analogues; it is **not wired into the emitter** and no
sealed artifact, coverage row or freeze is changed.

## 2. The script

`tools/muladd_check.ml` (new). It is self-contained: it loads only the standard
`Library/words.ml` and nothing from the project tree (not `tools/bridge.ml`, not
`csat_lib.ml`, not the s2n-bignum base). `NUM_RING` is part of the HOL Light core image.

It proves:

### D0 — `MULADD_DIVMOD`

```
|- !B x. x MOD B + B * (x DIV B) = x
```

The division identity in the digit-compatible sum order (from `DIVISION_SIMP`;
unconditional, valid even at `B = 0`).

### D1 — `MULADD_STEP`

```
|- !B a h c.
     0 < B /\ a <= B /\ h < B /\ c < B
     ==> (a * h + c) DIV B < B /\
         B * ((a * h + c) DIV B) + (a * h + c) MOD B = a * h + c
```

One carried step: `a <= B`, `h < B`, `c < B` give `a*h + c < B*B`, so the quotient by
`B` is below `B` (`RDIV_LT_EQ`); the reassembly is the unconditional `DIVISION_SIMP`.

### D2 — `MULADD_CARRY_BOUND`

```
|- !B a h c cin n.
     0 < B /\ cin < B /\ a <= B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B)
     ==> c n < B
```

Every carried state in the chain stays below the radix (the carried-state invariant). By
induction on `n`: the base is `c 0 = cin < B`; the step instantiates `MULADD_STEP`'s bound
at `(h n, c n)` using the induction hypothesis and `h n < B`.

### D3 — `MULADD_FOLD_N`

```
|- !B a n h s c cin.
     0 < B /\ cin < B /\ a <= B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (a * h k + c k) DIV B) /\
     (!k. k < n ==> s k = (a * h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * (a * h k)) + cin
```

(Printed by HOL as `B EXP k * a * h k`; multiplication is associative, so the printer
elides the grouping — the term is `B EXP k * (a * h k)` as written.)

Proved by induction on `n` (the auxiliary `MULADD_FOLD_N_AUX` fixes
`B, a, h, s, c, cin` and inducts on the limb count). The induction step uses the digit
identity at the new index,

```
s n + B * c (SUC n) = a * h n + c n
```

which follows from `MULADD_DIVMOD` and the two chain facts at `k = n`, applies the prefix
identity for `k < n`, and folds one limb with `MULADD_FOLD_STEP_ALG` (a pure ring identity
proved by `NUM_RING`):

```
|- !S H P a b d e z B.
     a + B * e = b + d /\ S + P * d = H + z
     ==> (S + P * a) + (B * P) * e = (H + P * b) + z
```

Note: the fold identity is unconditional in the quotient/remainder pair — `MOD`/`DIV` are
tied directly to `s`/`c`, so the bound hypotheses are not needed for the algebra. They are
kept in the statement because they are what a caller needs in order to know the carried
state is a genuine digit, and they back `MULADD_CARRY_BOUND`.

### D4 — `MULADD_FOLD_ONE`

```
|- !B n h s c cin.
     0 < B /\ cin < B /\
     (!k. k < n ==> h k < B) /\
     c 0 = cin /\
     (!k. k < n ==> c (k + 1) = (h k + c k) DIV B) /\
     (!k. k < n ==> s k = (h k + c k) MOD B)
     ==> nsum {k | k < n} (\k. B EXP k * s k) + B EXP n * c n
         = nsum {k | k < n} (\k. B EXP k * h k) + cin
```

The `a = 1` instance of `MULADD_FOLD_N` (the addition-shaped fold with `DIV` carries).
This is the multiply-accumulate analogue of `ACC_FOLD_N`; `ACC_FOLD_N` itself encodes the
carry as `bitval (B <= h k + c k)` rather than `(h k + c k) DIV B`, so it is not literally a
substitution instance — it is proved separately in `tools/accum_closure_general_check.ml`.

## 3. Verbatim kernel output

`free -g` recorded immediately before the run (AGENTS §7a):

```
               total        used        free      shared  buff/cache   available
Mem:             125          61          37           0          26          63
Swap:            125          69          55
```

Command (one capped process, `--timeout 1200`; the log redirect only captures the run):

```
tools/cap.sh --timeout 1200 12G -- bash -c \
  'cat tools/muladd_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh > .bench/xcii317-muladd.log 2>&1'
```

`LINE_EDITOR=env` is required because `ledit` is absent on this host. The cap line printed
on stderr:

```
cap.sh: group=171137 rc=0 sampled_group_peak_rss_kb=244460 max_process_vmhwm_kb=232700
```

`check_axioms ()` printed nothing (success). The decisive stdout (OCaml toplevel prompts
and colour escapes removed; the report lines and marker are byte-for-byte the program's
output):

```
MULADD_DIVMOD hyps=0 stamp=[1; 2; 3]
MULADD_STEP hyps=0 stamp=[1; 2; 3]
MULADD_CARRY_BOUND hyps=0 stamp=[1; 2; 3]
MULADD_FOLD_N hyps=0 stamp=[1; 2; 3]
MULADD_FOLD_ONE hyps=0 stamp=[1; 2; 3]
val it : unit = ()
#   val it : unit = ()
#   val standard_mask : thm -> bool = <fun>
#           ===MULADD_FOLD_OK===
val it : unit = ()
#
```

Exit status `0`. Every reported theorem carries no hypotheses and exactly the three
permitted axioms (`1 = ETA_AX`, `2 = SELECT_AX`, `3 = INFINITY_AX`).

| theorem | hyps | axiom stamp |
|---|---:|---|
| `MULADD_DIVMOD` | 0 | `[1; 2; 3]` |
| `MULADD_STEP` | 0 | `[1; 2; 3]` |
| `MULADD_CARRY_BOUND` | 0 | `[1; 2; 3]` |
| `MULADD_FOLD_N` | 0 | `[1; 2; 3]` |
| `MULADD_FOLD_ONE` | 0 | `[1; 2; 3]` |

`===MULADD_FOLD_OK===`

### 3a. Development iterations (reported, not hidden)

The kernel check did not pass on the first attempt. The failures were real and are recorded:

1. **`Exception: Failure "SPECL"`** while defining `MULADD_CARRY_BOUND` and the auxiliary
   `MULADD_FOLD_N_AUX`. Manual `SPECL` instantiation of `MULADD_STEP`/`MULADD_DIVMOD`
   with function-typed terms (`h n`, `c n`, where `h`/`c` are `num->num` but the lemma
   binders are named `h`/`c` of type `num`) trips HOL's `INST` and surfaces as `SPECL`.
   Fixed by using `MULADD_DIVMOD` as a rewrite rule (`REWRITE_TAC[MULADD_DIVMOD]`) for
   the digit identity, and by inlining the `a*h + c < B*B` product bound in
   `MULADD_CARRY_BOUND` instead of instantiating `MULADD_STEP`.
2. **`Exception: Failure "ACCEPT_TAC"`** in `MULADD_FOLD_N_AUX`. The specialisation of
   the carry recurrence used `REWRITE_TAC[GSYM ADD1]`, but `ADD1` is
   `SUC m = m + 1`, so the correct rewrite of `c (SUC n)` to `c (n + 1)` is `ADD1`,
   not its `GSYM`. Fixed by mirroring `ACC_FOLD_N_AUX`: store the step fact as
   `c (n + 1) = ...` and use `REWRITE_TAC[ADD1]` in the digit identity.

The run in §3 is the run after these fixes. Only the final successful run is claimed as the
kernel evidence.

## 4. Scope

- `src/tools/emit.rs`, `tools/bridge.ml`, the prelude, sealed artifacts and `.bench/`
  contents were **not** modified. The stamped image was not rebuilt. No answer was touched.
- **No new target is claimed.** No sealed artifact, coverage row or freeze was changed.
- The new asset is not referenced by the emitter; wiring it to the exposed
  `x86.bignum_muladd10` / `muladd10` analogues is follow-up work, not part of XCII.317.

## 5. Acceptance commands

```
tools/cap.sh --timeout 1200 12G -- bash -c \
  'cat tools/muladd_check.ml | LINE_EDITOR=env .bench/hol-light-stamp3/hol.sh'
# rc=0; every report line hyps=0 stamp=[1; 2; 3]; ===MULADD_FOLD_OK===

git --no-optional-locks status --short
# ?? tools/muladd_check.ml
# ?? research/receipts/xcii317-muladd-fold.md
```
