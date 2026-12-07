# XCII.320 — discharge the final `muladd_const` residual with a memory-frame bridge

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `38bd357` at start).
- **Target:** the development-exposed analogue `x86.bignum_muladd10` only. **No sealed
  target was run** (binding no-probe rule, `research/protocols/tekmerion-sealed.md` §13).
- **Status:** the last residual of the `--mode partial` route is discharged. The official capture
  reports `EMITTED_SUBGOALS=0` / `===CLOSED===` with `outcome:Residual` and
  `verified_close:false` (no structured adjudication is attached to an applied tactic; the
  kernel goalstack is empty). The opt-in answer is judge-`OK`.
- **Result in one line:** the forward per-limb step is closed by ghosting the incoming carry and
  the prefix, splitting the high tail at `i`/`i+1`, reading both memory regions as byte
  components (so the store is orthogonal to them and the state-update machinery carries the
  frames across the body), and folding the stored digit and outgoing carry with the decoded
  multiplier — the same per-limb division identity the upstream proof uses.

## 1. Purpose and scope

XCII.319 reduced the exposed `x86.bignum_muladd10` partial route from 5 residuals to **1**: the
forward `i -> i+1` step

```
`2 EXP (64 * (i + 1)) * val (read RCX s7) +
 read (memory :> bytes (z,8 * i)) s7 +
 2 EXP (64 * i) * val (read (memory :> bytes64 (word_add z (word (8 * i)))) s7) =
 10 * lowdigits n (i + 1) + d /\
 read (memory :> bytes (word_add z (word (8 * (i + 1))),8 * (k - (i + 1)))) s7 =
 highdigits n (i + 1)`
```

The body was symbolically executed (`s0 -> s7`) but the invariant at `i` was discarded at the
end of stepping, and the stored limb's 64x64->128 product chain was not retained. This receipt
records the follow-up that closes it. The work is confined to
`muladd_const_partial_tactic` in `src/tools/emit.rs`; the default `muladd_const` branch is
untouched and still refuses.

## 2. The memory-frame bridge (no new lemma)

No new kernel lemma was needed. The bridge is assembled from existing s2n-bignum library
theorems plus the standard `ensures` ghost/state-update machinery, all already in the capture
prelude (`.bench/xcii34/gen/x25_prelude_x86.ml` inlines the full `s2n-bignum` base):

| role | existing lemma / tactic | source |
|---|---|---|
| ghost the incoming carry | `GHOST_INTRO_TAC` (`\s. val(read RCX s)`) | `common/relational.ml` |
| ghost the prefix value | `GHOST_INTRO_TAC` (`\s. bignum_from_memory(z,i) s`) | `common/relational.ml` |
| split the high tail at `i` / `i+1` | `BIGNUM_FROM_MEMORY_OFFSET_EQ_HIGHDIGITS` | `common/bignum.ml` |
| expand `bignum_from_memory(z,i+1)` | `BIGNUM_FROM_MEMORY_STEP` | `common/bignum.ml` |
| prefix/tail as byte components | `BIGNUM_FROM_MEMORY_BYTES` | `common/bignum.ml` |
| carry a read across a write | `ASSUMPTION_STATE_UPDATE_TAC` / `STATE_UPDATE_RULE` / `ORTHOGONAL_COMPONENTS_TAC` | `common/components.ml` |
| forced smallness (`8*k + 50 <= 2^64`) | `NONOVERLAPPING_IMP_SMALL_2` | `common/overlap.ml` |
| per-limb digit/carry congruence | `CONG_IMP_EQ`, `NUMBER_RULE`, `DESUM_RULE`, `REAL_INTEGER_TAC`, `VAL_WORD_BIGDIGIT` | library |

The bridge, stated precisely as the emitted tactic establishes it. After the split and
`BIGNUM_FROM_MEMORY_BYTES`, the precondition carries the ghosted facts

```
2 EXP (64 * i) * c + l = 10 * lowdigits n i + d
read (memory :> bytes (z,8*i)) s                                   = l
read (memory :> bytes (word_add z (word (8*(i+1))),8*(k-(i+1)))) s = t
t = highdigits n (i + 1)
```

The only memory write in the body is the store at `memory :> bytes64 (word_add z (word (8*i)))`.
The prefix `bytes(z,8*i)` and the tail `bytes(z+8(i+1), 8*(k-(i+1)))` are orthogonal to that
component, so the state-update rule carries both reads to `s7` unchanged (the store instead
rewrites the current-limb read, which is what supplies the stored digit). `NONOVERLAPPING_IMP_SMALL_2`
is needed so the orthogonal-components tactic can prove the regions do not wrap; without it the
frames are dropped (see §3, stage A).

The kernel-checked fold `MULADD_FOLD_N` (`tools/muladd_check.ml`, XCII.317) is **not** used by
this closure: the forward step is proved by the per-limb congruence instead. The helper block
that the emitter still emits is a comment, so the emitted tactic is self-contained. Because no
new lemma is introduced, there is no new `hyps`/`stamp` to report; the capture loads
`tools/muladd_check.ml` only because the brief's command names it, and its five lemmas are
re-checked with `hyps=0` / `stamp=[1; 2; 3]` inside the capture.

## 3. Staged residual measurement

Each stage was measured with the same sealed capture flow. The baseline is the receipted
XCII.319 measurement (1 subgoal).

| stage | body simulation | `EMITTED_SUBGOALS` | first residual |
|---|---|---:|---|
| XCII.319 baseline | `X86_STEPS_TAC` (1--7) | 1 | forward post-body fold + memory frame |
| A: ghost carry/prefix/tail + smallness | `X86_STEPS_TAC` (1--7) | 1 | forward arithmetic: stored limb unknown after the store |
| B: accumulate at mul/add/adc | `X86_ACCSIM_TAC CORE [2;3;5] (1--7)` | **0** | — (`===CLOSED===`) |

**Stage A** is the memory-frame bridge itself. Ghosting `val(read RCX s)` and
`bignum_from_memory(z,i) s`, splitting the high tail, reading both regions as byte components,
and adding the `NONOVERLAPPING_IMP_SMALL_2` bound makes the prefix and tail frames survive to
`s7` (they are present in the goalstack as
`read (memory :> bytes (z,8*i)) s7 = l` and
`read (memory :> bytes (word_add z (word (8*(i+1))),8*(k-(i+1)))) s7 = t`), and the second
conjunct `read ... s7 = highdigits n (i+1)` is discharged by `t = highdigits n (i+1)`. What is
left is the first conjunct, whose `val (read (memory :> bytes64 ... ) s7)` (the stored digit) is
no longer available after `X86_STEPS_TAC` discards the old-state load/mul/add facts.

**Stage B** switches the body to `X86_ACCSIM_TAC` accumulating at the `mul` (body step 2), the
`add` that consumes the carry (step 3) and the `adc <high>,0` (step 5), which are read off the
decoded plan (`mul_rel`, `add_rel = mul_rel+1`, `adc_rel = store_rel+1`). That retains the
64x64->128 product and the carry chain; `CONG_IMP_EQ` at `2 EXP (64*(i+2))` plus `NUMBER_RULE`
and the accumulated facts close the digit/carry identity, and the tactic closes with no residual.
This is the same per-limb argument as the upstream `bignum_muladd10.ml` forward block, rebuilt
from the decoded registers and multiplier.

## 4. Final capture (`--mode partial`)

Command (exactly the brief's invocation, fresh workdir):

```
tools/capture_emitted.sh --task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT --arch x86 \
  --mode partial --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
  --query /tmp/muladd10.query --lemmas tools/muladd_check.ml --emit-bin target/debug/emit_x86 \
  --workdir /tmp/muladd10-capture320b
```

Emitted tactic: **5597 bytes**, sha256
`de4b9bd5979cc1407ec188e4fb49f8392ef792969c7adec257d04e5f57aeb837`.

Verbatim classifier lines:

```
(CAPTURE_OUTCOME) {"outcome":"Residual","problem":"6a17c23d13da84cedb25d9790177dcca95cbaa01f18ec797f87e181abce910f4","attempt":"1d50c329a0e7332d4bcd3ffa697b9e351402bd7c47e1ee94fed4a13476e510e8","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
```

The goalstack after the tactic is empty:

```
===RESIDUAL===
===CLOSED===
===END===
```

`verified_close:false` is expected: the capture applies the raw tactic and there is no attached
structured verdict, so the classifier reports `Residual`; the kernel goal count is `0` and the
tactic is closed. It is not claimed as an adjudicated `OK` by this capture.

## 5. Opt-in answer and official judge (one task)

Because the partial route now closes, the opt-in answer was assembled and judged. The default
`--mode answer` is unchanged and still refuses; the answer is produced only under the existing
`TEKMERION_PARTIAL` opt-in flag:

```
# default answer: unchanged, refuses, writes nothing
$ target/debug/emit_x86 --object .bench/.../bignum_muladd10.o --query /tmp/muladd10.query \
    --theorem BIGNUM_MULADD10_CORRECT --op muladd10 --mode answer --out /tmp/muladd10.default2
REFUSED at close: "BIGNUM_MULADD10_CORRECT" parses as variable-length muladd_const (...)
-no structural close is registered ...   # rc=1; no output file

# opt-in answer (same opt-in flag the partial route uses)
$ TEKMERION_PARTIAL=1 target/debug/emit_x86 --object .bench/.../bignum_muladd10.o \
    --query /tmp/muladd10.query --theorem BIGNUM_MULADD10_CORRECT --op muladd10 \
    --mode answer --out /tmp/muladd10.answer2
# 5760 bytes, sha256 9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8
```

Official evaluator, scoped to this one problem (`combine-answer-and-setup.py` reads
`<dir>/x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT/answer.txt`):

```
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/xcii320-judge2 1)
x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT: syntactic check PASSED
eval-20261207_181301
$ (cd .bench && ../tools/cap.sh --timeout 1800 12G -- bash run-answers.sh eval-20261207_181301 1)
…/eval-20261207_181301/ml_files_x86_bignum_muladd10.ml: Compiling
…/eval-20261207_181301/ml_files_x86_bignum_muladd10.ml: Running
$ (cd .bench && python3 collect-verdicts.py eval-20261207_181301 /tmp/xcii320-verdicts2.csv)
Problem,Verdict
x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT,OK
--,SUMMARY,
OK,1
```

`judge.txt` is exactly `OK`; the run log prints
`PROFILE x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT 0.426 OK`.

## 6. Default path and goldens

The default `muladd_const` path still refuses (`rc=1`, no output file written; see §5). The
partial and opt-in-answer constructions are gated on `partial_requested()` / `--mode partial`,
so every ordinary emission is byte-identical. `git status --short` shows only
`src/tools/emit.rs`; no golden, `.bench`, coverage, evaluator or sealed artifact was modified.
The full test suite (including the golden comparisons) is green (§7).

## 7. Acceptance commands

```
tools/cap.sh 12G -- cargo build --offline                                   # rc=0
tools/cap.sh 12G -- cargo test --offline                                    # rc=0; 183 blocks; 1742 passed; 0 failed; 0 FAILED
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings     # rc=0
```

Cap lines (from the wrapper's stderr):

```
build:  cap.sh: group=609471 rc=0 sampled_group_peak_rss_kb=6640104 max_process_vmhwm_kb=1556024
test:   cap.sh: group=616691 rc=0 sampled_group_peak_rss_kb=10042076 max_process_vmhwm_kb=2918504
clippy: cap.sh: group=676639 rc=0 sampled_group_peak_rss_kb=1710408 max_process_vmhwm_kb=842844
```

`free -g` readings: at session start `available 38`; the first build observed `available 35`
(one GB under the 3x12 GB advisory) and ran with peak group RSS 5.2 GB; the decisive test run
observed `available 36`, peak 10.0 GB; clippy observed `available 37`. No OOM occurred and every
capped run returned `rc=0`. The partial capture and the judge each ran under `tools/cap.sh 12G`
with peak group RSS 0.31 GB and 0.81 GB respectively.

## 8. Scope

- **Exposed analogue only.** `x86.bignum_muladd10`; no sealed target was run (no ARM
  `muladd10`, no sealed manifest, no evaluator on a sealed row).
- **No default change.** `muladd_const` still refuses; the partial tactic and the assembled
  answer are opt-in (`--mode partial` / `TEKMERION_PARTIAL=1`).
- **No coverage change.** Coverage stays **254/898** (dependency-closed 254/254); `coverage.csv`
  and historical receipts are untouched.
- **The final residual is 0.** The `--mode partial` capture is `EMITTED_SUBGOALS=0` with an empty
  goalstack; the opt-in answer is judge-`OK`.
