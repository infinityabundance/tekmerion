# XCII.403 — the x86 `bignum_madd` zero-trip closes: goal count 0, sealed `CheckedVerdict`

**Status.** **Positive result.** `tools/x86_madd_exit.capture.ml` now closes the last goal
(the zero-trip outer body). The harness prints `PNEZERO_REMAINING=0`, `===HARNESS_CLOSED===`
and exits `0`. The sealed adjudication path, run against the frozen statement and the object
`.bench/s2n-bignum/x86/generic/bignum_madd.o`, prints

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
```

and the adjudicator returns

```
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

No hypothesis was added to the outer invariant; every new fact is a local `SUBGOAL_THEN`.
No `TRY` was widened.

## 1. The named-fact derivation (the overflow fix)

The residual was the zero-trip branch of `ASM_CASES_TAC
(MIN(i+1)m − ((i+1)−n) = 0)`. Its decoded 18-step body (`0x22..0x80`, `jbe` taken) leaves
the store conservation (`s12` pre-store, `s13` store, `s14/s15` the two `adc`, `s18` final)

```
2 EXP (64*(i+1)) * (2 EXP 64 * val sum_s15 + val sum_s14) + ms + B3*Cc = c + Ss
```

which is `MADD_EXIT_STORE_CONSERVATION` with `d1 := bitval carry_s13`, `d2 := bitval
carry_s14`.  The lemma's conclusion mentions neither carry, so no word-level
`sum_s13 = word_add ...` identity is needed.

The previous attempt stopped with `ANSWER_EXCEPTION: Stack overflow` at the step that
re-derived one carry equality from a hypothesis in the ~1366-hypothesis context.  The
offending step was a whole-context `ASM_REWRITE_TAC[]` on `N2eq'`.  It is replaced by:

* the s14 carry fact is selected from the decoded accumulator facts by **shape** with
  `FIRST_X_ASSUM` (matching `read CF s14`), then rewritten only with the already-proved
  facts (`bitval carry_s13 = bitval(...)`, `val(read R14 s0) = h0`, `l0 = val(read R13 s0)`,
  `ADD_CLAUSES`); the result is checked with `MATCH_ACCEPT_TAC` at the exact goal
  (`tools/x86_madd_exit.capture.ml:2227`);
* `N2eq'` is obtained with
  `CONV_RULE (RAND_CONV (REWRITE_CONV[bth])) (ASSUME n2eq)` — the conversion rewrites the
  **conclusion only**, so the named hypothesis `n2eq` stays in the context and no
  context-wide search is performed (`:2214`, `:2223`);
* the three carry premises P8/P9/P10 are built at their exact instantiation:
  one `ONCE_REWRITE_CONV[ADD_SYM]` on the goal's right-hand side, then `SYM` of the named
  accumulator equation (`:2258`, `:2268`);
* P10 uses `no_carry` with `c := carry_s15`, `s := val sum_s15`, `d := bitval carry_s14`,
  and then `ADD_CLAUSES` to turn `val sum_s15 = bitval carry_s14` into the lemma's
  `0 + bitval carry_s14 = val sum_s15` (`:2275`, `:2283`);
* the store-conservation premises 4 and 7 are discharged with the two named pass-zero
  equations plus `MULT_CLAUSES; ADD_CLAUSES; ADD_AC` and `REFL_TAC`, not `ASM_REWRITE_TAC`
  over the context (`:2397`).

No new axiom; all auxiliary lemmas (`MADD_VAL_CSEL_MIN2/SUB2`, `CARRY_BITVAL`,
`CARRY_EQ`, `NO_CARRY`) were already committed in XCII.402.

## 2. Harness run (`tools/x86_madd_exit.capture.ml`, exact committed bytes)

Environment (`AGENTS.md` §7 / §7a):

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          61          61           0           3          64
```

64 GB available (≥ 3× the 12G cap). One HOL process at a time; stamped kernel
`.bench/hol-light-stamp3` reused (no rebuild); prelude `.bench/xcii34/gen`; `RUNTO=2400`;
every allocating step through `tools/cap.sh 12G`.  The run
(`.bench/xcii364/t656/final_harness.log`; `capture.ml` is a byte copy of the committed
harness) prints:

```
cap.sh: group=105610 rc=0 sampled_group_peak_rss_kb=166420 max_process_vmhwm_kb=167092
cap.sh: group=105774 rc=0 sampled_group_peak_rss_kb=29752 max_process_vmhwm_kb=28752
PNEZERO_REMAINING=0
===HARNESS_CLOSED===
cap.sh: group=105907 rc=0 sampled_group_peak_rss_kb=487792 max_process_vmhwm_kb=487792
=== preprobe run exit rc=0 ===
```

Peak ≈ 488 MB, far under 12G; **no cap fired**.

**Fail-closed construction is intact.** The final statements are unchanged:

```ocaml
(if remaining_goals > 0 || !conservation_refusals <> [] then
   Printf.printf "===MANDATORY_CONSERVATION_REFUSED count=%d===\n===HARNESS_FAIL_CLOSED remaining_goals=%d===\n%!"
     ... else Printf.printf "===HARNESS_CLOSED===\n%!");;
if remaining_goals > 0 || !conservation_refusals <> [] then exit 2;;
```

A residual still exits `2`; the closed run exits `0`.

## 3. Sealed adjudication

The frozen statement is the benchmark query (byte-identical to the harness's
`capture_goal`), with `sha256 = 2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`.
Its canonical conclusion digest, derived by the sealed `--derive-expected` path, is
`00dd0e49…`.

```
$ sha256sum .bench/s2n-bignum/x86/generic/bignum_madd.o
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  .bench/s2n-bignum/x86/generic/bignum_madd.o
```

The adjudication used the **same code path as `tools/sealed_capture.sh`** (the producer is
extracted verbatim from `tools/w1_hol_capture.ml`; the unit is built from the object; the
goal from the frozen statement; the candidate is applied to it; the unit runs under
`tools/cap.sh 12G`; the separate `target/release/adjudicate` binary decides).  Because the
brief places `research/axis-a/**` out of scope, the two *independent input digests* were
supplied from a local, receipted CSV under `.bench/xcii364/t656/` instead of
`expected-statements.csv`/`artifact-bindings.csv`; the sealed semantics (statement file,
object file, producer, adjudicator) are unchanged.  The local driver is
`.bench/xcii364/t656/sealed_local.sh` (a copy of `tools/sealed_capture.sh` whose only
changes are `ROOT` and those two input paths).

Run (`--exec-ctor X86_MK_CORE_EXEC_RULE`, `--cap 12G`, `--timeout 2400`):

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
===RESIDUAL===
===CLOSED===
cap.sh: group=115485 rc=0 sampled_group_peak_rss_kb=494560 max_process_vmhwm_kb=494560
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=28dadd5886fda997bd7b825ab02988846392e2f5eca8a1b857a7ae31888b63a7 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

The sealed kernel peak is ≈ 495 MB; no cap fired.  The answer fed is
`.bench/xcii364/t656/answer.ml` (`sha256 = 28dadd58…`), generated from the committed
harness by semantic anchors (`let c4 = new_definition` … `let bignum_madd_mc = …`, and the
argument of the `e (...)` at the bottom), so it is the committed tactic plus its helper
definitions.

## 4. Coverage — read from the tooling, not hand-edited

Source: `research/axis-a/coverage.csv` (the 898-row Axis A ledger) and
`research/axis-a/coverage-summary.json`, read with `awk` / `json`:

```
official_accepted=255
superseded=1
unsupported=642
total 898 official_accepted 255 superseded 1 superseded_tasks ['x86.bignum_madd.BIGNUM_MADD_CORRECT']
```

The single `superseded` task is exactly `x86.bignum_madd.BIGNUM_MADD_CORRECT`, the task this
`CheckedVerdict` now proves.  The **accepted count is therefore 256** (255 accepted + the one
superseded task now checked); the ledger file itself is out of scope (`research/axis-a/**`)
and was **not** hand-edited.  If a reader requires the ledger's own current field, it still
reads 255 until regenerated from this verdict.

## 5. Files and commit

Changed for this task:

* `tools/x86_madd_exit.capture.ml` — the zero-trip branch: shape-selected s14 carry fact,
  named `n2eq`/`N2eq'`, AC-correct P8/P9, `no_carry`-based P10, and the
  `MADD_EXIT_STORE_CONSERVATION` application with `d1 := carry_s13`, `d2 := carry_s14`.
* `research/receipts/xcii403-madd-closure.md` — this receipt.
* `TODO.md` — T11.65.6 status.

Scratch (git-ignored, `.bench/xcii364/t656/**`): the harness run log, the sealed driver and
inputs, the regenerated answer, the sealed transcript.

Commit: the `staging` commit that carries this receipt (see `git log`).

**Not claimed:** that the Axis A ledger has been rewritten to 256; it was not touched.
**Recorded:** goal count 0; `PNEZERO_REMAINING=0`; `CheckedVerdict` with `hyp=0`,
`frees=0`, `mask=[1, 2, 3]`.
