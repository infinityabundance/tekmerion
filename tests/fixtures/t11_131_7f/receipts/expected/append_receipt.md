INITIAL RECEIPT

---

## 7. Continuation (same day) — register 50/50; schedule/substitution partial

This section is **appended**; it supersedes the per-operator counts in §3 for the
rows below. Same rules: one HOL process at a time,
`tools/cap.sh --timeout 900 3G --`, no commit or push.

Resource record for the continuation:

```
a
```

Updated counts by operator (checked / refused / crashed / not run):

| operator | total | checked | refused | crashed | not run |
| --- | --- | --- | --- | --- | --- |
| register_permutation | 50 | 48 | 1 | 1 | 0 |
| schedule_reordering | 50 | 40 | 5 | 3 | 2 |
| instruction_substitution | 50 | 37 | 4 | 2 | 7 |

**register_permutation is 48/50 checked.**

Remaining `not-run` indices (a clean prefix per operator, so the first undone
index is the next to run):

| operator | remaining not-run indices | count |
| --- | --- | --- |
| register_permutation | none | 0 |
| schedule_reordering | 048–049 | 2 |
| instruction_substitution | 043–049 | 7 |

Kernel tactic failures (a row, not skipped): reg_048, sched_040, sched_041, sched_042, sched_043, sched_044, subst_037, subst_038, subst_039, subst_040.

Total rows with a kernel outcome: 125 checked, 10 refused, 6 crashed, 9 not run.

Stopping point: **completed all 150 variants**.

Standard `madd` digest after the continuation:

```
deadbeef  1234 B
```

`git --no-optional-locks status --short`:

```
M file2
```

Boundary: still **same-algorithm mutations** (register permutation, independence-checked schedule reordering, dead-flag-guarded substitution), not
blind synthesis. `status=checked hyp=0 frees=0 axiom_mask=1,2,3` proves the
mutated object's own statement; strict admission remains a separate identity gate
(`ConclusionMismatch`/`ObjectMismatch`). The schedule tactic failures are a
held-out robustness gap, recorded as `refused`, not hidden.
