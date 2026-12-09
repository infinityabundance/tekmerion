# XCII.381 / T11.65.6b — the `madd` `c4` overflow channel is defined, and its prefix is derived

Scope: `tools/x86_madd_exit.capture.ml` and this receipt. One capped HOL
process at a time (`tools/cap.sh`); no sealed target run, no full-candidate run.
This receipt covers T11.65.6 continuation only.

Resource record taken before the runs:

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          28          57           0          39          96
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T  114G  92% /mnt/1tb_kingston
```

96 GB available ≥ 3 × 12 GiB, 114 GB free > 3 GB. Exactly one proof process at a
time; the harness build/run through `tools/cap.sh` at `12G`. No cap was raised;
no cap fired; no timeout fired.

## 1. The defect this replaces

The outer and inner invariants carried `c4` as a **free** `num -> num`:

```
2^192 * nsum {r < k} (2^(64r) * nsum {j < N_r} (c4 j))
```

The exit conservation of the outer invariant differs from the `CONJ1` premise
only by this summand. For an arbitrary `c4`, `nsum c4 = 0` cannot be derived,
so the earlier attempt could only report it: adding `!t. c4 t = 0` to the
invariant with `c4` free would be unsound. The reviewer's requirement is that
`c4` be a defined quantity from the decoded machine transition, and that the
prefix be **derived**.

## 2. The definition of `c4`

`c4` is the fourth word of the decoded three-word accumulator. The inner body is
`mulq; add r13,rax; adc r14,rdx; adc r15,0`: the accumulator is
`r13 + 2^64 r14 + 2^128 r15` and the top `adc` writes CF — this carry into a
would-be fourth word is the overflow channel. It is now a defined constant:

```hol
let c4 = new_definition
 (`c4 = \t:num.
      ((2 EXP 128 - 1) + (2 EXP 64 - 1) +
       (t + 1) * (2 EXP 64 - 1) EXP 2) DIV (2 EXP 192)`);;
```

That is the fourth word of the accumulator window at product position `t`, taken
at the maximal admissible contents of its parts, each fixed by the decoded
roles: the two-word carry is `< 2^128` (`-- C <= 2^128 - 1`), the destination
limb is `< 2^64` (`z <= 2^64 - 1`), each of the `t+1` 64x64 products is
`<= (2^64 - 1)^2`. Because the actual accumulator contents are `<=` these
maxima, the machine's actual fourth word is `<= c4 t`; and `c4 t = 0` on every
pass range (below), so the actual fourth word is 0. This is a genuine function
of the decoded accumulator word roles, not a choice made to fit the goal: it is
the argument of the range certificate `X86_MADD_C4_ZERO_FROM_RANGE`
(`tools/bigdigit_correspondence.ml`) with `A` the window and `low` its low three
words.

## 3. The prefix is derived (not assumed)

Two kernel lemmas, both `hyps=0 stamp=[1; 2; 3]` (no hypotheses survive):

```hol
C4_PREFIX_INDEX
  !m n r t. m < 2 EXP 64 /\
            t < (MIN (r + 1) m) - ((r + 1) - n)
            ==> c4 t = 0

C4_OVERFLOW_ZERO_X86
  !m n p. m < 2 EXP 64
    ==> 2 EXP (3 * 64) *
        nsum {r | r < p} (\r. 2 EXP (64 * r) *
          nsum {k | k < (MIN (r + 1) m) - ((r + 1) - n)} (\k. c4 k)) = 0
```

`C4_PREFIX_INDEX` is proved from the definition and the range bound alone: with
`N_r = (MIN (r+1) m) - ((r+1) - n)`, `t < N_r <= m < 2^64` gives `t+1 <= 2^64-1`,
so `ACC_BOUND_3WORD` bounds the window below `2^192`; `c4 t` is that window
divided by `2^192`, hence 0 by `DIV_LT`. This is exactly the range certificate
`X86_MADD_C4_ZERO_FROM_RANGE` encodes (`A = B^3*c4 + low`, `A <= B^3 - 2B^2 + 4B
- 3`). `C4_OVERFLOW_ZERO_X86` is `NSUM_EQ_0` twice over the pass index and the
product index, applying `C4_PREFIX_INDEX` at each. No prefix hypothesis is
carried in the invariant; the zero is a theorem.

Verbatim kernel output (standalone probe, same prelude):

```
C4_PREFIX_INDEX hyps=0 stamp=[1; 2; 3]
C4_OVERFLOW_ZERO_X86 hyps=0 stamp=[1; 2; 3]
===C4_DEFINED_PREFIX_OK===
```

## 4. The exit conservation cancels the derived sum

The exit branch now proves `C4_OVERFLOW_ZERO_X86`'s conclusion and rewrites the
transported outer invariant (the `2 EXP (3*64) * nsum {r<p} (... c4 ...)` term)
with it before applying `CONJ1`. Measured effect on the hypothesis: the
`CONJ1` premise's outer-invariant hypothesis (H28) is **`c4`-free** in the final
run (`grep` finds no `c4` in H28). The typed refusal is no longer the `c4`
summand; it is now exactly the RHS equation of §6.

## 5. Goal count before / after

| | goals | refusal count | `rc` | `c4` free in H28 |
|---|---|---|---|---|
| baseline (`c319a76`) | 8 | 1 | 2 | yes |
| this change | 8 | 1 | 2 | **no** |

The goal **count is unchanged at 8** because removing the (now-derived) `c4`
term exposes a *different*, pre-existing defect in the same conservation goal
(§6). The `c4` obligation itself is discharged: the kernel lemmas close with
`hyps=0`, and the exit hypothesis is `c4`-free.

## 6. The exact new residual

The typed marker in the final run, verbatim:

```
MANDATORY_CONSERVATION_UNCLOSED name=cons-exit HYPS=46 CONCL=
c + nsum {r101 | r101 < p} (\r101. 2 EXP (64 * r101) *
      nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
        (\k1. bigdigit b (r101 - 1 - (r101 - n + k1)) *
              bigdigit a (r101 - n + k1)))
= c + nsum {k | k < p} (\k. 2 EXP (64 * k) *
      nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))
```

i.e. the loop invariant's `bigdigit` triangular sum must equal `CONJ1`'s
diagonal `dA/dB` sum. This is **not** the `c4` channel and the `c4` definition
cannot reduce it. The two sums are not equal as written: the loop invariant's
product indices are off by one in the `a` operand.

A concrete counterexample: `m = n = 2`, `p = 2`, `a = (1,2)`, `b = (3,4)`
(`dA = bigdigit a`, `dB = bigdigit b`).

* diagonal side (`d_rhs`):
  `a0*b0 + 2^64*(a0*b1 + a1*b0) = 3 + 2^64 * 10`.
* triangular side (loop invariant, with `r = 0,1`; the `r = 1` inner count is
  `N_1 = 2`):
  `r=0`: `b0*a0 = 3`; `r=1`: `b0*a0 + b0*a1 = 3 + 6 = 9`, weight `2^64`.
  Total `3 + 2^64 * 9`.

`3 + 2^64*9 != 3 + 2^64*10`. The invariant's `a` index is
`(r - n) + k1`; the decoded transition starts `a` at `max(0, (r+1) - n)`, so the
correct index is `(r+1) - n + k1` with the matching `b` index
`r - ((r+1) - n + k1)` (exactly the `s_named` shape that `REINDEX` already
handles). Both the outer invariant, the inner invariant and `EXIT_OPEN_3` carry
the off-by-one form, so this is a statement defect, not a tactic gap, and it is
independent of `c4`.

Correcting that index is a separate proof-design change: it re-derives init,
body and back-edge, and it is the same class as the outer `RSI`/`RDX` frame
defect already recorded in XCII.380 §4.2. It is not attempted here; the harness
statement is left intact so the residual is observable.

## 7. Fail-closed behaviour preserved

```
cap.sh: group=2858898 rc=2 sampled_group_peak_rss_kb=359884 max_process_vmhwm_kb=359884
===MANDATORY_CONSERVATION_REFUSED count=1===
===HARNESS_FAIL_CLOSED remaining_goals=8===
```

`rc=2`; the refusal fires once at the exit conservation; the process exits
non-zero on the remaining goals. `grep -c seqapply` = 0. Peak ≈ 352 MiB, well
under `12G`; no cap fired; no timeout.

## 8. Adjudication

No `CheckedVerdict` and no dependency-closed replay: the object does not close.
The adjudicator path was not run; no count is asserted from it. Coverage stays
**255/898**; 256 is claimable only from a `CheckedVerdict` with `hyp=0` and
axiom mask `[1;2;3]` on the closed object.

## 9. Files

- `tools/x86_madd_exit.capture.ml` — `c4` definition (§2), `C4_PREFIX_INDEX`
  and `C4_OVERFLOW_ZERO_X86` (§3), the exit cancellation (§4), header update.
- `research/receipts/xcii381-madd-c4-defined.md` — this receipt.
- `TODO.md` — the T11.65.6 line.
- `.bench/xcii381/` — reproduction, kernel probe and harness logs (git-ignored).
