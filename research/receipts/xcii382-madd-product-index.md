# XCII.382 / T11.65.6c — the `madd` product index is corrected, and demonstrated

Scope: `tools/x86_madd_exit.capture.ml` and this receipt. One capped HOL
process at a time (`tools/cap.sh`, `12G`); no sealed target run, no
adjudicator run. This receipt covers T11.65.6 continuation only.

Resource record taken immediately before the run:

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          28          77           0          20          97
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T  114G  92% /mnt/1tb_kingston
```

97 GB available >= 3 x 12 GiB; 114 GB free > 3 GB. Exactly one proof process
at a time; no cap was raised; no cap fired; no timeout fired.

## 1. The defect

The outer and inner `bignum_madd` loop invariants carried the `a` operand index
`(r - n) + k1` with the matching `b` index `(r - 1) - ((r - n) + k1)`. The
decoded inner transition starts `a` at `max(0, (r+1) - n)`, i.e. the correct
operands are

```
a[((r+1) - n) + k1] * b[r - (((r+1) - n) + k1)]
```

(nat subtraction truncates, which is exactly the `max(0, .)` the decode uses).
The old index is off by one. Counterexample `m = n = 2, p = 2` with limbs
`a = (1,2)`, `b = (3,4)`:

* diagonal `d_rhs`: `a0*b0 + 2^64*(a0*b1 + a1*b0) = 3 + 2^64*10`;
* old triangular: `r = 0` gives `b0*a0 = 3`; `r = 1` gives
  `b0*a0 + b0*a1 = 3 + 6 = 9`, weight `2^64`; total `3 + 2^64*9`.

This is a statement defect: the invariant's sum is not the decoded product
sum, so no tactic can transport it. The generated reference proof
`.bench/xcii34/gen/X245_t_000.ml` already uses the corrected index
(`(((x9 + 1) - n) + k1)` and `x9 - (((x9 + 1) - n) + k1)`, and the matching
inner form with `i`), which is independent confirmation of the shape.

## 2. The correction (statement, four sites)

The product index is corrected in the three invariant statements and the
`EXIT_OPEN_3` restatement. No hypothesis is added; the old index is not forced.

| site | old | corrected |
|---|---|---|
| outer invariant (`ENSURES_WHILE_UP_TAC`) | `bigdigit b (((r101 - 1) - ((r101 - n) + k1))) * bigdigit a (((r101 - n) + k1))` | `bigdigit b (r101 - (((r101 + 1) - n) + k1)) * bigdigit a (((r101 + 1) - n) + k1)` |
| inner invariant, pass sum | `bigdigit b (((r101 - 1) - ((r101 - n) + k))) * bigdigit a (((r101 - n) + k))` | `bigdigit b (r101 - (((r101 + 1) - n) + k)) * bigdigit a (((r101 + 1) - n) + k)` |
| inner invariant, inner sum | `bigdigit b (((i - 1) - ((i - n) + j))) * bigdigit a (((i - n) + j))` | `bigdigit b (i - (((i + 1) - n) + j)) * bigdigit a (((i + 1) - n) + j)` |
| `EXIT_OPEN_3` restatement | `bigdigit b (((r101 - 1) - ((r101 - n) + k))) * bigdigit a (((r101 - n) + k))` | `bigdigit b (r101 - (((r101 + 1) - n) + k)) * bigdigit a (((r101 + 1) - n) + k)` |

The body proof, the `s_named`/`s_inline` bridge and the generated-style
transport already used the corrected index (`(i + 1) - n + j`,
`(x9 + 1) - n + k1`), so the statement was the sole off-by-one carrier.

## 3. Numeric demonstration (in the harness)

`MADD_INDEX_2X2` is proved in the kernel before `capture_goal` is opened. It
evaluates the three concrete sums at `m = n = 2, p = 2` with limbs
`a = 1 + 2^64*2 = (1,2)`, `b = 3 + 2^64*4 = (3,4)`:

```
corrected triangular = 3 + 2^64*10
old triangular       = 3 + 2^64* 9
diagonal             = 3 + 2^64*10
```

so the corrected triangular sum and the diagonal now agree, and the old index
is the counterexample. Verbatim kernel marker from the run:

```
===MADD_INDEX_2X2_OK corrected=3+2^64*10 old=3+2^64*9 diag=3+2^64*10===
```

The proof expands the outer sum by the exact set equality `{k | k < 2} = {0,1}`
(a `NSUM_2` lemma is used so a universal `< 2` rewrite does not touch the inner
pair bounds), evaluates the two inner pair sets `{(0,0)}` and `{(0,1),(1,0)}`,
and closes with `NUM_REDUCE_CONV` on `bigdigit`'s `DIV`/`MOD` definition.

## 4. Measured effect on the proof state

The harness is fail-closed and reports every residual goal. The goal **count is
unchanged at 8** (the baseline of XCII.380/XCII.381 also leaves 8). The
conservation obligation, however, now carries the corrected index:

```
GOAL_6 TSIZE=294 HYPS=46 :
  c + nsum {r101 | r101 < p}
        (\r101. 2 EXP (64*r101) *
           nsum {k1 | k1 < MIN (r101+1) m - ((r101+1)-n)}
                (\k1. bigdigit b (r101 - ((r101+1)-n + k1)) *
                      bigdigit a ((r101+1)-n + k1)))
  =
  c + nsum {k | k < p}
        (\k. 2 EXP (64*k) *
           nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))
```

The inner-body, inner-initial, inner-back-edge and exit branches still leave
goals exactly as at `3af1641` (same count, larger term sizes because the
corrected index expression is longer), so the index fix does not by itself
close those pre-existing residuals.

## 5. The exact new residual

The index mismatch between the triangular sum and the decode is **gone**: the
`a`/`b` indices in GOAL_6 are now `(r101 + 1) - n + k1` and
`r101 - ((r101 + 1) - n + k1)`. What remains open is a **different** fact, which
the old index had masked:

* the invariant's right-hand sum is in `bigdigit a`/`bigdigit b` form;
* the closing chain (`s_named` via `REINDEX`, then `DIAG_TRUNC`) and `CONJ1`'s
  `d_rhs` are in `dA i = val(read x[i])` / `dB j = val(read y[j])` form;
* no hypothesis states `bigdigit a i = dA i` (grep of the 46 `CONJ1_PREMISE`
  hypotheses finds `bigdigit` in H6/H28 only, and no `bigdigit ... = val(read)`).

So the residual is the `bigdigit` <-> `dA/dB` bridge, not the index. It is
derivable from `BIGDIGIT_BIGNUM_FROM_MEMORY`
(`bigdigit (bignum_from_memory(a,k) s) i = if i<k then val(read ... ) else 0`)
together with `H27 : read (memory :> bytes (word x,8*m)) s3 = a`, applied under
the two `nsum`s by `NSUM_EQ`; the index bounds `a-index < m` and `b-index < n`
hold on every pass range. That bridge is a tactic/derivation addition and was
**not** attempted here (the statement fix was the task).

Verbatim typed refusal:

```
MANDATORY_CONSERVATION_UNCLOSED name=cons-exit HYPS=46 CONCL=
c + nsum {r101 | r101 < p} (\r101. 2 EXP (64 * r101) *
      nsum {k1 | k1 < MIN (r101 + 1) m - ((r101 + 1) - n)}
        (\k1. bigdigit b (r101 - ((r101 + 1) - n + k1)) *
              bigdigit a ((r101 + 1) - n + k1)))
= c + nsum {k | k < p} (\k. 2 EXP (64 * k) *
      nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))
```

## 6. Fail-closed behaviour preserved

```
===MANDATORY_CONSERVATION_REFUSED count=1===
===HARNESS_FAIL_CLOSED remaining_goals=8===
===END===
cap.sh: group=2887636 rc=2 sampled_group_peak_rss_kb=361764 max_process_vmhwm_kb=361764
```

`rc=2`; the refusal fires once at the exit conservation; the process exits
non-zero on the remaining goals. `grep -c seqapply` = 0. Peak ~ 353 MiB, well
under `12G`; no cap fired; no timeout. Build caps:
`cap.sh: group=2887427 rc=0 ...126276/128196` (compile) and
`cap.sh: group=2887569 rc=0 ...30280/23820` (link).

## 7. Adjudication

No `CheckedVerdict` and no dependency-closed replay: the object does not
close (8 residual goals, the conservation among them). The adjudicator path was
not run; no count is asserted from it. Coverage stays **255/898**; 256 is
claimable only from a `CheckedVerdict` with `hyp=0` and axiom mask `[1;2;3]` on
the closed object.

## 8. Files

- `tools/x86_madd_exit.capture.ml` — the corrected product index (four sites,
  §2), `MADD_INDEX_2X2` (§3), header update.
- `research/receipts/xcii382-madd-product-index.md` — this receipt.
- `TODO.md` — the T11.65.6 line.
- `.bench/xcii364/xcii382probe/`, `.bench/xcii364/xcii382run/`,
  `.bench/xcii364/xcii382run.log` — reproduction and logs (git-ignored).
