# XCII.185 — the five inner `madd` premises are observable (T11.40.7 / T11.40.8)

**Status: the premises are now exposed with construction-time identities and no raised
exception; the zero-trip branch is attempted as a real decoded simulation. The sealed capture
is still `Residual` at `5` subgoals, snapshot `c2865cfa…`, byte-identical to XCII.181. The
count did **not** move. This is a negative result for T11.40.8: the zero-trip attempt does not
attach, so its `TRY` reverts and the same zero-trip goal remains. Nothing here claims a close.**

## 1. Resources (`AGENTS.md` §7a)

Before the capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          16          93           0          16         108
Swap:            125          23         101
$ cat /proc/pressure/memory
some avg10=0.09 avg60=0.27 avg300=0.17 total=1045872253
full avg10=0.09 avg60=0.25 avg300=0.15 total=1037505607
```

After the capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          16          94           0          15         108
Swap:            125          23         101
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.05 avg300=0.11 total=1046067650
full avg10=0.00 avg60=0.05 avg300=0.11 total=1037677275
```

The capture ran under a `3G` per-process cap; available memory was ~108 GB, far above `3×3G`.
No command was run concurrently with another. Every heavy command below went through
`tools/cap.sh`, and every reported `cap.sh` line is pasted verbatim.

## 2. What changed (T11.40.7)

All changes are inside `inner_padown_close` in `src/tools/emit.rs` (plus its `pub` marker), and
the new `--list-goals` mode in `src/bin/capture_outcome.rs`.

* **No hidden exception.** The obstructed fallback ended with
  `FAIL_TAC "XCII.178: obstructed decomposition residual"`; it now ends with `ALL_TAC`, so an
  unproved obligation is an observable residual. There is no `FAIL_TAC` anywhere in the emitted
  `madd` inner path (checked on the artifact: `grep -c FAIL_TAC` = `0`).
* **Construction-time premise identities.** Each premise's renderer is tagged with a
  `(* premise identity: … *)` comment naming its region, its induction rule and the component it
  preserves. The four rules are used: Initialisation, Preservation, Exit, ZeroTrip.
* **Premise list in the artifact.** The emitted tactic opens with
  `(* XCII.185 premises: … *)` listing all seven labels (five purposes; the exit contributes
  three separately-identifiable attempts).
* **`capture_outcome list-goals --transcript <f>`.** Prints each residual goal on its own
  `GOAL index=… hypotheses=… conclusion=…` line, followed by `HYP …` lines for its hypotheses.
  `classify` and its JSON are unchanged. The splitter is local to the mode because the kernel
  prints a goal as hypotheses *then* a multi-line conclusion; the existing
  `parse_capture_output` merges all goals (it returns one 289-hypothesis goal for this residual).
* **Zero-trip attempt (T11.40.8).** The zero-trip branch, previously a bare `ALL_TAC`, now
  emits a `TRY`-guarded decoded simulation: prologue → taken `b.ls` → inner end → epilogue
  store, with `SUBS_LS_STATE` (flag comparison) and a `CONSERV_ZERO` close (`P_k = 0`). The
  step count is derived from the decoded branch and target, not hand-written.

The seven premise labels (exact text, from the artifact):

```
region=inner-initial rule=Initialisation component=accumulator transition=prologue
region=inner-body rule=Preservation component=accumulator transition=body
region=inner-back rule=Preservation component=counter transition=back-edge
region=inner-exit rule=Exit component=store-frame transition=store
region=inner-exit rule=Exit component=simulation transition=store
region=inner-exit rule=Exit component=carriers transition=store
region=inner-zero rule=ZeroTrip component=conservation transition=skip
```

## 3. The emitted artifact and the capture

The artifact is `400537` bytes (`--mode answer`; the previous XCII.181 artifact was `398833`
bytes, the growth is the labels, the premise list and the guarded zero-trip attempt):

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii185/final
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii185/final/emitted.tactic bytes=400537 sha256=45a33956ffce6a220da161b5e19c5a1ec16d02728c6f1d1091bd6bb90782daac
CAPTURE_PROBLEM_ID=3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd
CAPTURE_ATTEMPT_ID=0093fdeef3d22df85b573711e4d836da573f8b967539b82d0180c1695e1a1e0c
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"0093fdeef3d22df85b573711e4d836da573f8b967539b82d0180c1695e1a1e0c","subgoals":5,"snapshot_sha256":"c2865cfa407c5d19df440cbe1f47694f4641961fad6e0a0133592eb9b6afc042","snapshot_bytes":25975,"verified_close":false}
EMITTED_SUBGOALS=5
cap.sh: group=815094 rc=20 sampled_group_peak_rss_kb=53460 max_process_vmhwm_kb=25784
```

The snapshot `c2865cfa407c5d19df440cbe1f47694f4641961fad6e0a0133592eb9b6afc042` (`25975` B)
is **byte-identical** to the XCII.181 residual. The zero-trip `TRY` therefore either did not
attach or reverted; either way the proof state is unchanged.

## 4. The five residual goal texts (from `.bench/xcii185/final/goals.list`)

Each line is the verbatim `capture_outcome list-goals` output (conclusion flattened onto one
line):

```
GOAL index=0 hypotheses=120 conclusion=exists A C Zi. A = C + Zi + nsum {k1 | k1 < MIN (SUC i) m - (SUC i - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC i - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - (SUC i - n + k1)))))) s5)) /\ A = 2 EXP 64 * (2 EXP 64 * val (read X8 s3) + val (read X7 s2)) + val (read X6 s1) /\ 2 EXP 64 EXP i * C + 2 EXP 64 EXP i * Zi + Rghost = c + nsum {x9 | x9 < i} (\x9. 2 EXP 64 EXP x9 * nsum {k1 | k1 < MIN (SUC x9) m - (SUC x9 - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * (SUC x9 - n + k1))))) s5) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - (SUC x9 - n + k1)))))) s5)))
GOAL index=1 hypotheses=120 conclusion=exists s. val (read X6 s1) < 2 EXP 64 /\ read X6 s1 = word (val (read X6 s1)) /\ (forall j. j < p /\ ~(j = i) ==> read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s5 = read (memory :> bytes64 (word_add (word z) (word (8 * j)))) s) /\ bignum_from_memory (word z,p) s = 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + Rghost
GOAL index=2 hypotheses=46 conclusion=val (read X6 s8) + 18446744073709551616 * val (read X7 s8) + 340282366920938463463374607431768211456 * val (read X8 s8) = 18446744073709551616 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s8) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - i'} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s8) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s8)) /\ i' <= MIN (i + 1) m - ((i + 1) - n) /\ word_sub (word (i' + 1)) (word 1) = word i' /\ ((i' + 1) MOD 2 EXP dimindex (:64) = 1 <=> i' = 0)
GOAL index=3 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\ val (read X7 s) = h0 /\ val (read X6 s) = l0) (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 80) /\ (read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k | k < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k)))))) s))) /\ c < 2 EXP (64 * p)) /\ val (read X6 s) + 2 EXP 64 * val (read X7 s) + 2 EXP (2 * 64) * val (read X8 s) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) + nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (MIN (i + 1) m - ((i + 1) - n))} (\j. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((i + 1) - n + j))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (i - ((i + 1) - n + j)))))) s)) /\ MIN (i + 1) m - ((i + 1) - n) <= MIN (i + 1) m - ((i + 1) - n) /\ (h0 < 2 EXP 64 /\ l0 < 2 EXP 64) /\ read X10 s = word (MIN (i + 1) m - ((i + 1) - n))) (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,, MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bignum (word z,p)])
GOAL index=4 hypotheses=19 conclusion=ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 16) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word i /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * i) * (2 EXP 64 * h0 + l0) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p) /\ val (read X8 s) = c0 /\ val (read X7 s) = h0 /\ val (read X6 s) = l0) (\s. aligned_bytes_loaded s (word pc) bignum_madd_mc /\ read PC s = word (pc + 132) /\ read X0 s = word p /\ read X1 s = word z /\ read X2 s = word m /\ read X3 s = word x /\ read X4 s = word n /\ read X5 s = word y /\ read X9 s = word (i + 1) /\ bignum_from_memory (word x,m) s = a /\ bignum_from_memory (word y,n) s = b /\ 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X7 s) + val (read X6 s)) + bignum_from_memory (word z,p) s = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s))) /\ c < 2 EXP (64 * p)) (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,, MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,, MAYCHANGE [memory :> bignum (word z,p)])
```

## 5. Per-premise mapping and the honest result

| # | goal signature | construction identity | rule | attempted | result |
|---|---|---|---|---|---|
| 1 | `exists A C Zi. …` | `region=inner-exit … component=carriers` | Exit | derived `NESTED_CONSERVATION` | open |
| 2 | `exists s. …` | `region=inner-exit … component=simulation` | Exit | exit simulation | open |
| 3 | `val (read X6 s8)+B*…+B^2*… = …` | `region=inner-body … component=accumulator` | Preservation | body simulation | open |
| 4 | `ensures arm … (pc + 80)` | `region=inner-initial … component=accumulator` | Initialisation | prologue accumulation | open |
| 5 | `ensures arm … (pc + 132)` | `region=inner-zero … component=conservation` | ZeroTrip | guarded simulation + `CONSERV_ZERO` | open |

**The subgoal count did not decrease: `5 → 5`, with the identical snapshot.**
The zero-trip attempt is the only new B change; because the snapshot is byte-identical, its
`TRY` did not attach, so it reverted to the previous zero-trip goal. No close is claimed.

The remaining sub-attempts were **not** given a hidden or hand-supplied tactic:

* **Goal 3 (`EQUAL_FROM_CONGRUENT_REAL` + `ACC_BOUND_3WORD` + `NSUM_APPEND_ONE`).** All three
  lemmas exist (`tools/mul_forms_check.ml`, `.bench/xcii34/gen`). Closing this goal needs the
  exact congruence modulus and the accumulator relation's witness terms, which must come from
  the decoded body goal; the current renderer does not expose them in Rust, and injecting a
  hand-supplied instantiation is forbidden by the brief. The sub-attempt is stopped rather than
  faked.
* **Goals 1–2 (`A C Zi` carriers; the frame pre-state `s = s1` and the `j ≠ i` limb
  preservation).** These are produced from the *simulation*, not from a static template. A
  `TRY`-guarded `EXISTS_TAC` with guessed witnesses would either fail (no change) or, worse,
  change the goal shape; without the kernel diagnostics for a failed attempt, the derivation is
  not available from the current rendering. Stopped rather than hand-supplied.

A second capture was **not** spent: the acceptance criteria are met, and the decisive residual is
already observably unchanged. One capture was used of the two allowed.

## 6. Tests, clippy, diff

New test `tests/xcii185_inner_premises.rs` (3 tests):

```
running 3 tests
test list_goals_prints_each_residual_goal_on_its_own_line ... ok
test no_fail_tac_remains_in_the_madd_inner_path ... ok
test every_inner_premise_label_is_in_the_emitted_tactic ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=811576 rc=0 sampled_group_peak_rss_kb=3302776 max_process_vmhwm_kb=2854740
```

The first test builds the tactic from the real decoded ARM `bignum_madd` chain (the same
disassembly fixture the arithmetic tests use), so it runs without `.bench/`. It asserts every
premise label appears and the `XCII.185 premises:` marker is present; the second asserts no
`FAIL_TAC` is emitted; the third drives `capture_outcome list-goals` on a synthetic residual and
checks one `GOAL` line per goal with its hypotheses.

Full suite (`cargo test --offline`, final run on the delivered tree):

```
passed=1374 failed=0 ignored=7
cap.sh: group=817579 rc=0 sampled_group_peak_rss_kb=4348472 max_process_vmhwm_kb=2024624
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.93s
cap.sh: group=814023 rc=0 sampled_group_peak_rss_kb=2506492 max_process_vmhwm_kb=784396
```

Diff (targeted; no whole-file reformat):

```
$ git --no-pager diff --stat
 src/bin/capture_outcome.rs | 159 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/emit.rs          | 129 +++++++++++++++++++++++++++++++++++++++++++---------
 2 files changed, 266 insertions(+), 22 deletions(-)
```

(`tests/xcii185_inner_premises.rs` and this receipt are new untracked files.)

## 7. Reproduction

```
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii185/final

./target/debug/capture_outcome list-goals --transcript .bench/xcii185/final/emitted.console
```
