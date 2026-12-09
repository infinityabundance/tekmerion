# XCII.383 / T11.65.6d — the `madd` invariant `bigdigit` sums bridge to the operand reads

Scope: `tools/x86_madd_exit.capture.ml` (the bridge lemmas and the conservation
branch) and this receipt. One capped HOL process at a time (`tools/cap.sh`,
`12G`); no sealed target run, no adjudicator run. This receipt covers the
T11.65.6 continuation only.

Resource record taken immediately before the run:

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          28          81           0          16          96
$ df -h /mnt/1tb_kingston
/dev/nvme1n1p1  1.3T  1.2T  114G  92% /mnt/1tb_kingston
```

96 GB available >= 3 x 12 GiB; 114 GB free > 3 GB. Exactly one proof process
at a time; no cap was raised; no cap fired; no timeout fired (`RUNTO=2400`,
process returned on its own).

## 1. The residual being bridged

XCII.382 corrected the product index, leaving exactly one conservation residual
(old `GOAL_6`, `HYPS=46`): the transported outer invariant's right-hand side is

```
c + nsum {r101 | r101 < p}
      (\r101. 2 EXP (64*r101) *
         nsum {k1 | k1 < MIN (r101+1) m - ((r101+1)-n)}
              (\k1. bigdigit b (r101 - ((r101+1)-n + k1)) *
                    bigdigit a ((r101+1)-n + k1)))
```

while `CONJ1`'s `d_rhs` — the `REINDEX`/`DIAG_TRUNC` chain and the exit's
diagonal — is

```
c + nsum {k | k < p}
      (\k. 2 EXP (64*k) *
         nsum {i,j | i < m /\ j < n /\ i + j = k} (\(i,j). dA i * dB j))
```

with `dA i = val (read (memory :> bytes64 (word_add (word x) (word (8*i)))) s3)`
and `dB j = val (read (memory :> bytes64 (word_add (word y) (word (8*j)))) s3)`.
The two sums use different limb carriers (`bigdigit` vs `val` of a `bytes64`
read) and no hypothesis in the 46-goal premise related them.

## 2. The bridge (proved, not assumed)

Two kernel lemmas are added to the harness. Both are `hyps=0`,
`stamp=[1;2;3]`.

`BIGDIGIT_BYTES64_VAL` — the limb-level bridge, derived from the approved
library fact `BIGDIGIT_BIGNUM_FROM_MEMORY` (the stamped image's
`bigdigit (bignum_from_memory(a,k) s) i = if i < k then val(read ...) else 0`)
and `BIGNUM_FROM_MEMORY_BYTES`:

```
!base:int64 len (v:num) (s:x86state) u.
   read (memory :> bytes (base,8 * len)) s = v /\ u < len
   ==> bigdigit v u =
       val (read (memory :> bytes64 (word_add base (word (8 * u)))) s)
```

`MADD_BIGDIGIT_SUM_READ` — the same bridge under both `nsum`s, over the whole
triangular invariant, producing exactly the `val`-read sum that `s_named`
(`dA`/`dB`) uses:

```
!m n p (a:num) (b:num) (baseX:int64) (baseY:int64) (s:x86state).
   read (memory :> bytes (baseX,8 * m)) s = a /\
   read (memory :> bytes (baseY,8 * n)) s = b
   ==> nsum {r101 | r101 < p}
         (\r101. 2 EXP (64*r101) *
            nsum {k1 | k1 < MIN (r101+1) m - ((r101+1)-n)}
                 (\k1. bigdigit b (r101 - ((r101+1)-n + k1)) *
                       bigdigit a ((r101+1)-n + k1)))
     = nsum {x9 | x9 < p}
         (\x9. 2 EXP (64*x9) *
            nsum {k1 | k1 < MIN (x9+1) m - ((x9+1)-n)}
                 (\k1. val(read ... baseX ... ((x9+1)-n + k1)) s) *
                       val(read ... baseY ... (x9 - ((x9+1)-n + k1))) s))
```

Proof outline: nested `NSUM_EQ`; at each `(r,k)` the two index bounds
`(r+1)-n+k < m` and `r-((r+1)-n+k) < n` follow from
`k < MIN(r+1)m - ((r+1)-n)`; `BIGDIGIT_BYTES64_VAL` then replaces
`bigdigit b ...` and `bigdigit a ...` by the corresponding `val(read ...)`
terms; the product order is commuted by `CONV_TAC NUM_RING`.

No new axiom is introduced and no helper is lifted from a target proof. A
general `NSUM` congruence is **not** missing: `NSUM_EQ` (the stamped image's
pointwise `nsum` congruence) is used directly, and the index reindexing is the
already-proved `REINDEX` and `DIAG_TRUNC` from the harness. `tools/conservation_check.ml`
is therefore unchanged — there was no missing general lemma to add there.

## 3. Wiring in the conservation branch

In the `EXIT_OPEN_3` continuation (after `dA`/`dB` are abbreviated and
`bridge_tm` is proved), and before `CONJ_TAC`, the harness now proves

```
SUBGOAL_THEN (mk_eq (s_big, d_rhs)) (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th]))
```

where `s_big` is the verbatim invariant `bigdigit a/b` sum. The proof is the
`EQ_TRANS` chain

```
s_big = s_inline            (MADD_BIGDIGIT_SUM_READ, operand frames at s3)
s_inline = s_named          (eqA/eqB + BETA)
s_named = t_rhs             (REINDEX)
t_rhs = d_rhs               (GSYM DIAG_TRUNC)
```

`RULE_ASSUM_TAC` then rewrites the transported invariant hypothesis to the
`d_rhs` form, so the `CONJ1` premise `N*V + read z = c + d_rhs` matches. The
`c4` cancellation (`C4_OVERFLOW_ZERO_X86`), the typed refusal and the
fail-closed exit are unchanged.

## 4. Measured effect

The conservation goal closes. Goal count drops **8 → 7**, and the typed
refusal no longer fires:

```
PNEZERO_REMAINING=7
...
===MANDATORY_CONSERVATION_REFUSED count=0===
===HARNESS_FAIL_CLOSED remaining_goals=7===
===END===
cap.sh: group=2935865 rc=2 sampled_group_peak_rss_kb=363504 max_process_vmhwm_kb=363504
```

The closed goal was exactly old `GOAL_6` (`HYPS=46`, the `bigdigit`/`dA`/`dB`
conservation). The seven remaining goals are byte-for-byte the baseline goals
of XCII.382: new `GOAL_0`..`GOAL_5` are identical to old `GOAL_0`..`GOAL_5`,
and new `GOAL_6` is identical to old `GOAL_7`. None is a consequence of this
change.

The seven remaining goals, exactly as the harness reports them (conclusion and
hypothesis count):

| # | HYPS | conclusion (abbreviated) | nature |
|---|---|---|---|
| 0 | 38 | `c = read (memory :> bytes (word z,8*p)) s4` | pre-existing: the entry addend/state equality |
| 1 | 19 | `ensures x86` outer back-edge: invariant at loop counter `i` ⟹ invariant at `i+1` (the per-pass `c4`/`bigdigit` conservation transport) | pre-existing |
| 2 | 716 | large conjunction of word/accumulator equalities in the inner body (the inner `PASS` store-frame/simulation step) | pre-existing |
| 3 | 19 | `forall i'. … ==> ensures x86` inner-loop preservation (`PADOWN`) with the `j`-indexed accumulator invariant | pre-existing |
| 4 | 20 | `ALL (nonoverlapping (word z,8*p)) [word pc,146; word y,8*n; word x,8*m]` | pre-existing: a later `X86_SIM` non-overlap obligation |
| 5 | 23 | `ensures x86` inner exit (post-inner-loop continuation to the outer increment) | pre-existing |
| 6 | 52 | final conjunction: `read z = (a*b+c) MOD 2^(64p) /\ 2^(64p)*(2^64*val R14 + val cout) + read z = c + a*b` | pre-existing: the exit carry/`EXIT_CARRY_S` step |

These are the same init/body/back-edge/inner-exit/exit residuals recorded at
XCII.380–382; the bridge removes only the conservation residual that sat on
top of them.

## 5. Fail-closed behaviour preserved

`rc=2`; `MANDATORY_CONSERVATION_REFUSED count=0` (the refusal is not tripped
because the conservation now closes, not because it was disabled); the process
exits non-zero on the remaining seven goals. `grep -c seqapply` = 0. Peak
~355 MiB, well under `12G`; no cap fired; no timeout. Build caps:
`cap.sh: group=2935655 rc=0 ...130392/130648` (compile) and
`cap.sh: group=2935796 rc=0 ...30224/23760` (link).

## 6. Adjudication

The theorem does not close (7 pre-existing residual goals), so the sealed
adjudication path was **not** run: there is no `CheckedVerdict`, no `hyp=0`
dependency-closed object, and no axiom-mask assertion from the adjudicator.
Coverage stays **255/898**; 256 is claimable only from a closed object's
`CheckedVerdict` with `hyp=0` and axiom mask `[1;2;3]`.

## 7. Files

- `tools/x86_madd_exit.capture.ml` — `BIGDIGIT_BYTES64_VAL` and
  `MADD_BIGDIGIT_SUM_READ` (§2), and the `s_big = d_rhs` wiring in the
  conservation branch (§3); header note.
- `research/receipts/xcii383-madd-bigdigit-bridge.md` — this receipt.
- `TODO.md` — the T11.65.6 line.
- `.bench/xcii364/xcii383probe/`, `.bench/xcii364/xcii383run/`,
  `.bench/xcii364/xcii383run.log` — reproduction and logs (git-ignored).
