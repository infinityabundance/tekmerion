# XCII.341 — localise the x86 `madd` inner-simulation blow-up (T11.53.2, continued)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base `12a6360`, `XCII.340`).
- **Tasks:** T11.53.2.1/.2/.3, T11.54.8.2.
- **Scope:** diagnosis only. No change to `src/tools/emit.rs`,
  `src/tools/arith_derive/*`, `tools/bridge.ml`, `BIGNUM_OPS`, the sealed set, the sealed
  task ids, the kernel scripts, `research/sealed/frozen.json`, or any golden answer. This
  receipt and `TODO.md` are the only files written.
- **Result in one line:** the 12 GiB cap is **not** the whole invariant construction — it
  fires **inside the first inner-body step** (`X86_STEP_TAC` s0→s1), and it fires *because
  of the inline operand reads*: they appear `nsum`-nested in the invariant, and
  `ASSUMPTION_STATE_UPDATE_TAC`'s `COMPONENTS_READ_OVER_WRITE_ORTHOGONAL_CONV` on those
  reads runs away (proportional to the cap). Removing the reads lets the **whole** tactic
  run to completion at **3 GiB**; removing the unbound `c4` overflow term does **not**.
  The sound fix is the human-proof shape (`bigdigit a i * bigdigit b j` operands, not
  `val (read (memory :> bytes64 …)) s`), which is a restructuring of every closure, not a
  renderer tweak. A second, deeper blocker is the **unbound `c4`** overflow channel, which
  cannot close regardless of the cap. Coverage stays **255/898**; all four goldens are
  byte-identical.

## 0. Resource record

`free -g` before the diagnostic runs (available stayed ≥ 41 GB, i.e. ≥ 3 × 12 GiB):

```
               total        used        free      shared  buff/cache   available
Mem:             125          83          27           0          14          41
Swap:            125          83          42
```

Disk: `/dev/nvme1n1p1  1.3T  1.2T  127G  90%` (≥ 3 GB free throughout). No HOL Light build
was run; `.bench/hol-light-stamp3` was not rebuilt. The official `12G` capture is unchanged
from XCII.340 (same artifact `c41a40fd…`), so it is not re-run; the localisation runs below
used the **already-compiled** XCII.340 `capture.exe` and throwaway copies of `capture.ml`,
all through `tools/cap.sh`. No cap was raised; nothing ran above the default 12 GiB.

## 1. The step, not the rule, is where the cap fires

The XCII.340 answer tactic is fixed at sha256 `c41a40fd215e557fa6abf64d124ca2d24693f4327b096de74b20e2b02b606197`
(81 327 B). Re-running its compiled `capture.exe` under a **3 GiB** cap (the identical
artifact) reproduces the failure at the same point, at ~2.8 GiB instead of ~11.75 GiB:

```
$ tools/cap.sh --timeout 300 3G -- ./capture.exe
…
1 basis elements and 0 critical pairs
Generating HOL version of proof
Stepping to state s1
CPU time (user): 0.006943
Fatal error: allocation failure during minor GC
cap.sh: group=1738046 rc=134 sampled_group_peak_rss_kb=2878976 max_process_vmhwm_kb=2878976
```

Two facts follow from the pair of runs:

- The peak scales with the cap (2.8 GiB at 3 G, 11.75 GiB at 12 G), so the step is a
  **runaway allocation**, not a fixed-size term that happens to be > 12 GiB.
- The last line before the failure is `Stepping to state s1` and the CPU time is ~7 ms: the
  run reaches `s1` with the whole invariant in the goal, prints the step banner, and then
  the first `X86_STEP_TAC` (`X86_VACCSTEP_KEEP_TAC … "s1" …`) exhausts the cap. The loop
  rule (`ENSURES_WHILE_PADOWN_TAC`) and `REPEAT CONJ_TAC` succeeded; the blow-up is the
  **state update inside the stepper**.

## 2. The inline operand reads are the driver

A throwaway copy of `capture.ml` replaced every `val (read (memory :> bytes64 …)) s`
subterm (69 occurrences; the operand-product reads in the outer invariant, the inner
summary and the exit) with the constant `0`, then was recompiled and run under the same
3 GiB cap:

```
$ tools/cap.sh --timeout 300 3G -- ./capture.exe
…
===TACTIC EXCEPTION===
Failure("TAC_PROOF: Unsolved goals")
===RESIDUAL===
1 subgoal (1 total)
…
===END===
cap.sh: group=1747731 rc=0 sampled_group_peak_rss_kb=306632 max_process_vmhwm_kb=306632
```

With the reads removed the process does **not** blow up — it runs the whole tactic to the
end at **307 MiB** (the `Unsolved goals`/1-subgoal backup is because blanking the reads
breaks the accumulator arithmetic, i.e. the edit is deliberately unsound; it is a
localisation control, not a candidate). So the *size/nesting of the inline reads in the
goal the stepper updates* is what drives the cap, not the number of steps or the outer
rule.

## 3. The unbound `c4` overflow is **not** the driver (but is a separate blocker)

The x86 top `adc r15,0x0` writes the carry out, and the typed relation names it `B^3·c4`
(XCII.324). The invariant renders that overflow as a *double* diagonal sum with an
**unbound** `num->num` function `c4`:

```
… + 2 EXP (3 * 64)*nsum {r101 | r101 < k}
      (\r101. 2 EXP (64 * r101) *
              nsum {k1 | k1 < (MIN (r101 + 1) m) - ((r101 + 1) - n)} (\k1. c4 k1))
  = c + nsum {r101 | r101 < k} (… product …)
```

Replacing those four `nsum {…} (\k. c4 k)` subterms with `0` in a second throwaway copy and
running under 3 GiB still caps at `s1`:

```
Stepping to state s1
CPU time (user): 0.006723
Fatal error: allocation failure during minor GC
cap.sh: group=1742783 rc=134 sampled_group_peak_rss_kb=2879916 max_process_vmhwm_kb=2879916
```

So `c4` does not cause the cap. It is still a genuine non-closing blocker (see §5).

## 4. What the human x86 proof does (the sound fix)

`.bench/ix89/human/x86/proofs/bignum_madd.ml` closes the same object with the standard
machine. Its inner/outer invariants state the operand product through the *operand bignum
values*, never through inline memory reads:

```
135:  ENSURES_WHILE_UP_TAC `p:num` `pc + 0x1e` `pc + 0x7c`
136:   `\k s. … bignum_from_memory (x,m) s = a /\ bignum_from_memory (y,n) s = b /\
…
149:          nsum {i,j | i < m /\ j < n /\ i + j < k}
150:               (\(i,j). 2 EXP (64 * (i + j)) * bigdigit a i * bigdigit b j) + …
…
394:  ENSURES_WHILE_PAUP_TAC `(k + 1) - n` `MIN (k + 1) m` `pc + 0x4c` `pc + 0x65`
…
478:  X86_ACCSTEPS_TAC BIGNUM_MADD_EXEC [2;4;5;6] (1--7) THEN
```

Two consequences:

1. `bigdigit a i * bigdigit b j` carries **no state variable**, so the stepper's
   `ASSUMPTION_STATE_UPDATE_TAC` does not touch it and
   `COMPONENTS_READ_OVER_WRITE_ORTHOGONAL_CONV` never sees a `:>`-composed read under an
   `nsum` binder. This is the cheap shape; it is why the human proof closes quickly.
2. The renderer here emits the inline read
   `val (read (memory :> bytes64 (word_add (word x) (word (8 * idx))))) s` instead, and
   every close (`accumulator_template`, `final_arith`, the `NSUM_BOUND` window, the
   carrier `factor`) is keyed to that inline-read shape. A renderer-only substitution of
   `bigdigit a idx` therefore breaks those closures unless they are re-derived against the
   `BIGDIGIT_BIGNUM_FROM_MEMORY` bridge (`bigdigit (bignum_from_memory(a,k) s) i =
    if i < k then val (read …) else 0`) and the `i < N_k <= m` bounds — exactly the
   re-derivation the human proof performs. That is the required change, and it is a
   restructuring of the `madd` close, not a one-line renderer flag. See §8.

## 5. The `c4` overflow channel is a genuine non-closing blocker

The inner summary uses `c4` on the LHS of the accumulator equation, while the accumulator
closure proves the *per-step* relation with the **simulation's** top carry `carry_s7`:

```
… + 2 EXP (3 * 64)*nsum {j | j < ((MIN (i + 1) m) - ((i + 1) - n)) - (p1)} (\j. c4 j)
  = 2 EXP 64*h0 + l0 + … + nsum {j | …} (\j. product)
…
let final_arith = REAL_ARITH `… &2 pow 192 * &c7 … ==> … - (… + &ZI + &SH …) = --(&2 pow 192 * &c7)`
```

`c4` is a free `num->num` and never unifies with `carry_s7`/`c7`. The preservation step
extends `Σ_j<k c4 j` by one `c4 (…)` term that the simulation cannot supply, so the summary
conjunct cannot be preserved. This is independent of the cap: even with the blow-up gone,
the x86 `madd` answer would leave a residual in `c4` unless the overflow is range-eliminated
(the XCII.324 `-B^3·q` defect) or rendered as a bound carry. **This must be resolved for any
`===CLOSED===` claim.**

## 6. Goldens — byte-identical (engine unchanged)

No emitter source changed, so the release binaries are still the XCII.340 freeze
(`emit ca19339a4e0d…`, `emit_x86 74c4119ba1d4…`). Re-emitted `--mode answer` from
`target/release/{emit,emit_x86}` and compared to `.bench/xcii340/goldens/`:

```
IDENTICAL arm.bignum_add        29473  8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
IDENTICAL arm.bignum_madd      123653  f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
IDENTICAL x86.bignum_add        25663  2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d
IDENTICAL x86.bignum_muladd10    5760  9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8
```

These are the XCII.323/XCII.338/XCII.339/XCII.340 acceptance set. No re-freeze is required
(engine unchanged).

## 7. Cap decision

The default `tools/cap.sh 12G` was used for every capture. The localisation runs used the
same compiled artifact under a **lower** (3 GiB) cap to show the peak scales with the cap;
that is a diagnostic, not a raise. **No run used 12 G or 20 G to obtain a result.** Per
XCII.340 and AGENTS.md §7a the 12 G cap is a result: it fired at `s1`
(`max_process_vmhwm_kb=12317252`), and is recorded as `capped`.

## 8. The exact next step (a decision record for the next subagent)

The blow-up is removed only by giving the inner/outer invariants the human-proof shape:

1. Render source-array element reads (only for an opt-in x86 `madd` flag, so ARM stays
   byte-identical) as `bigdigit <source_value> <index>` instead of
   `val (read (memory :> bytes64 (word_add <ptr> (word (8*<index>))))) s`.
2. Re-derive each `madd` close against `BIGDIGIT_BIGNUM_FROM_MEMORY`
   (`bigdigit (bignum_from_memory(a,k) s) i = if i<k then val(read …) else 0`) with the
   `i < N_k <= m` bounds — i.e. add the `BIGDIGITSUM_WORKS`-style bridge the human proof
   uses before `X86_ACCSTEPS_TAC`, then let `ACCUMULATE_MUL`/`ACCUMULATE_ADC` close as now.
3. Resolve the unbound `c4`: either range-eliminate the `-B^3·q` overflow (XCII.324) so the
   term vanishes, or render it as a bound carry consistent with `carry_s*`. Until then the
   answer cannot be `===CLOSED===` even past the cap.

Only then is a fresh 12 G `--mode answer` capture meaningful; the target states are "past
`s1`" and either a small `c4`-residual or `===CLOSED===`. This receipt does **not** claim a
closing x86 `madd` answer, a judge `OK`, a replay, or coverage 256.

## 9. Files

- `research/receipts/xcii341-x86-madd-blowup.md` — this receipt.
- `TODO.md` — progress note under T11.53.2 (checkboxes unchanged; not closed).
- No source, sealed, freeze or golden file changed.
