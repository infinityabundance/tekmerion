# XCII.319 — discharge the `muladd_const` residuals on the exposed x86 analogue

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `d5e6dda` at start).
- **Target:** the development-exposed analogue `x86.bignum_muladd10` only. **No sealed
  target was run** (binding no-probe rule, `research/protocols/tekmerion-sealed.md` §13).
- **Status:** 4 of the 5 XCII.318 residuals are discharged in the emitted `--mode partial`
  tactic; the capture is still a **Residual** (`verified_close:false`) with **1 subgoal**.
- **Result in one line:** the emitted partial tactic (4125 B) now closes the zero-trip, entry,
  backward and exit obligations; the per-limb forward step is symbolically executed but its
  post-body fold/memory-frame arithmetic remains the single named residual. The default
  path still refuses (`rc=1`, no output); no golden, coverage, evaluator, freeze or sealed
  artifact was changed.

## 1. Purpose and scope

XCII.318 gave `VarArith::MulAddConst` a typed partial route on the exposed
`x86.bignum_muladd10` and measured a `Residual` of 5 subgoals. This receipt records the
follow-up work that renders the four non-forward obligations in the emitted tactic and
measures the residual after each stage. It is **not** a closure and never claims an `OK`.

The work is confined to `muladd_const_partial_tactic` in `src/tools/emit.rs`. That function
is reached only under `TEKMERION_PARTIAL` / `--mode partial`; the default `muladd_const`
branch below it is untouched.

## 2. What changed

Two mechanics were needed, both discovered against the stamped kernel and the harness:

1. **Trimmed exec rule.** The harness binds `<THEOREM>_EXEC = X86_MK_EXEC_RULE <base>_tmc`
   (the untrimmed rule), but the specification's code assumption is
   `bytes_loaded s (word pc) (BUTLAST <base>_tmc)`. Simulation with the untrimmed rule fails
   with `X86_CONV: can't find "bytes_loaded .. .. <base>_tmc"`. The emitted tactic therefore
   binds `let CORE = X86_MK_CORE_EXEC_RULE <base>_tmc in ...`, which trims the exec rule to
   match the `BUTLAST` assumption. The trimmed constant is derived from the statement with
   `word_object_basename(query)`; no task id or routine name is used.
2. **`simulation_precanon_thms` canonicalisation.** Each branch runs
   `REWRITE_TAC(!simulation_precanon_thms)` before `ENSURES_INIT_TAC`, as `sim_plain` does;
   without it the bignum/register reads are not tracked through the state updates and the
   backward step cannot be closed.

The five branches are derived from the decoded plan, not hard-coded:

| branch | steps | source |
|---|---|---|
| zero-trip | 4 | preamble up to the decoded `je`, then the return `mov` |
| entry | 5 | `plan.head_step` |
| forward | 7 | `plan.test_step - plan.head_step` |
| backward | 2 | `plan.tail_step - plan.test_step + 1` |
| exit | 3 | `plan.ret_step - plan.test_step` |

The exit branch runs the first two exit instructions with `X86_STEPS_TAC` and the final
`mov rax,rcx` with `X86_VERBOSE_STEP_TAC`, which retains the fact
`read RAX s3 = read RCX s2` (the ordinary stepper discards it as an old-state assumption).
The low split and the carry split are then derived from the invariant at `s3` and `s2`
respectively with `MOD_MULT_ADD`/`DIV_MULT_ADD`, `MOD_LT`/`DIV_LT`, `LOWDIGITS_SELF` and
`WORD_VAL`.

## 3. Staged residual measurement

Each stage was measured with the same capture flow; the baseline is the receipted XCII.318
measurement, and the final count is independently receipted by the official capture in §4.
The intermediate counts are development measurements from the harness
(`.bench/try_muladd.sh`, uncommitted) and are labelled as such.

| stage | `EMITTED_SUBGOALS` | first residual |
|---|---|---|
| XCII.318 baseline | 5 | exit / `lowdigits`–`highdigits` split |
| + zero-trip branch | 4 | exit split (unchanged) |
| + entry and backward branches | 2 | exit split (unchanged) |
| + exit split | 1 | forward post-body fold + memory frame |
| + forward body simulation (final) | **1** | forward post-body fold + memory frame (verbatim in §5) |

The first residual at the baseline was the exit split (quoted verbatim in
`research/receipts/xcii318-muladd-partial.md` §5). Once the exit split closes, the first
residual becomes the forward post-body goal; the final capture is §4–§5.

## 4. Final capture

Command (exactly the brief's invocation):

```
tools/capture_emitted.sh --task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT --arch x86 \
  --mode partial --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
  --query /tmp/muladd10.query --lemmas tools/muladd_check.ml --emit-bin target/debug/emit_x86 \
  --workdir /tmp/muladd10-capture2
```

Emitted tactic: **4125 bytes**, sha256
`a40761dd93fc25e6134711b6ca2a0e6c1a5d9690c4af232f58e3faacfe7b00bb`.

Verbatim classifier line:

```
CAPTURE_OUTCOME={"outcome":"Residual","problem":"6a17c23d13da84cedb25d9790177dcca95cbaa01f18ec797f87e181abce910f4","attempt":"057fb672c48cc01696d2d8cd86a2db47375ccdd463326e43aaacc6204bb39d90","subgoals":1,"snapshot_sha256":"e6ff8a2f5e012038cf9c1d50b7aed9c874cf08b678d27688b3430461aea9123c","snapshot_bytes":1634,"verified_close":false}
EMITTED_SUBGOALS=1
```

Because the outcome is `Residual` (not `Closed`), the exposed-analogue path was **not**
switched to `--mode answer` and no evaluator/judge run was performed.

## 5. The remaining goal

Verbatim first residual from `/tmp/muladd10-capture2/emitted.console` (assumptions `0..23`, then
the goal):

```
`2 EXP (64 * (i + 1)) * val (read RCX s7) +
 read (memory :> bytes (z,8 * i)) s7 +
 2 EXP (64 * i) *
 val (read (memory :> bytes64 (word_add z (word (8 * i)))) s7) =
 10 * lowdigits n (i + 1) + d /\
 read (memory :> bytes (word_add z (word (8 * (i + 1))),8 * (k - (i + 1))))
 s7 =
 highdigits n (i + 1)`
```

This is the forward step after the decoded body has been executed (`s0 -> s7`). The
simulation establishes, among others, `read RAX s3 = ...`, `read RCX s7 = ...`,
`read (memory :> bytes64 (word_add z (word (8*i)))) s7 = ...` and
`MAYCHANGE ... [memory :> bytes64 (word_add z (word (8*i)))] ... s0 s7`, but the
pre-invariant's prefix/high-tail facts are discarded during the store because they mix a
register read with a memory read across seven steps.

**Missing lemma / obligation.** What is required to close this goal is a per-limb
memory-frame bridge: after the store at `z[i]`,

```
i < k ==>
  bignum_from_memory (z,i)  (write (memory :> bytes64 (word_add z (word (8*i)))) v s)
    = bignum_from_memory (z,i) s
/\
  bignum_from_memory (word_add z (word (8*(i+1))), k-(i+1))
      (write (memory :> bytes64 (word_add z (word (8*i)))) v s)
    = bignum_from_memory (word_add z (word (8*(i+1))), k-(i+1)) s
```

together with the ghost-introduced pre-invariant `2^(64i)*c0 + Z_i = 10*lowdigits n i + d`
and the body's digit/carry identity `s_i + B*c' = 10*h + c` (`MULADD_DIVMOD`/`MULADD_STEP`).
With those, `MULADD_FOLD_N`'s per-limb step gives the first conjunct and the frame gives the
second. This bridge is not in `tools/muladd_check.ml` today and was not added in this pass;
the emitted tactic leaves the obligation explicitly and does not claim to close it.

## 6. Default path and goldens

The default `muladd_const` path still refuses:

```
$ target/debug/emit_x86 --object .bench/.../bignum_muladd10.o --query /tmp/muladd10.query \
    --theorem BIGNUM_MULADD10_CORRECT --op muladd10 --out /tmp/muladd10.default
REFUSED at close: "BIGNUM_MULADD10_CORRECT" parses as variable-length muladd_const (...)
-no structural close is registered ... - needs a per-limb multiply-by-small-constant plus addend with a high-digits carry return
# rc=1; no output file written
```

`git status --short` shows only `src/tools/emit.rs`; no golden or `.bench` artifact is
modified or committed. The partial branch is gated on `partial_requested()` only, so every
ordinary emission is byte-identical; the full test suite (including the golden comparisons)
is green in §7.

## 7. Acceptance commands

```
tools/cap.sh 12G -- cargo build  --offline     # rc=0
tools/cap.sh 12G -- cargo test   --offline     # rc=0; 183 blocks; 1742 passed; 0 failed; 0 FAILED
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings   # rc=0
```

Cap lines (from the wrapper's stderr):

```
build:  cap.sh: group=452850 rc=0 sampled_group_peak_rss_kb=6850196 max_process_vmhwm_kb=1605508
test:   cap.sh: group=457496 rc=0 sampled_group_peak_rss_kb=9766392 max_process_vmhwm_kb=3010028
clippy: cap.sh: group=506537 rc=0 sampled_group_peak_rss_kb=2091708 max_process_vmhwm_kb=890004
```

`free -g` at the start of the session: total 125, used 56, free 26, shared 0,
buff/cache 42, **available 68**. `free -g` before the final test run: total 125, used 87,
free 18, shared 0, buff/cache 19, **available 37** (rule §7a: both readings are ≥ 3 × 12 GB
= 36 GB, so the 12 G cap was admissible).

## 8. Scope

- **Exposed analogue only.** `x86.bignum_muladd10`; no sealed target was run (no ARM
  `muladd10`, no sealed manifest, no evaluator on a sealed row).
- **No default change.** `muladd_const` still refuses; the partial tactic is opt-in.
- **No coverage change.** Coverage stays **254/898** (dependency-closed 254/254); `coverage.csv`
  and historical receipts are untouched.
- **Residual, not a closure.** The capture outcome is `Residual` with `verified_close:false`
  and 1 subgoal; it is never judged `OK`. The single remaining obligation is named in §5.
