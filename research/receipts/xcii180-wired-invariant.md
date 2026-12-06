# XCII.180 — the discovered invariant reaches the emitted exit (T11.39.6(b)/(c), T11.39.7)

**Status: the `madd` exit now consumes the discovered invariant.** XCII.179 produced
`DiscoveryOutcome::Candidate { branch: ResidualMonomial, potential: I = Z + W*C − S }` with
`D_T I = 0`, but `emit.rs` did not read it, so the artifact and snapshot were unchanged.
This run wires the correction into the emitted exit: the exit states `I` in **register**
terms (`W = 2 EXP (64 * val X9)`, `C = val X6 + B*val X7`, `Z = bignum_from_memory(z,p)`,
`S =` the running weighted sum) and emits the four T11.39.7 obligations as real kernel
subgoals.

The artifact moves from `03c98200…` (397090 B) to **`497a24ca…` (398626 B)**; the capture
moves from 5 subgoals at snapshot `c2865cfa…` to **7 subgoals at snapshot `ce619266…`**.
The kernel discharges the ghost **init** (`W = 1`) and the **back-edge weight step**
(`W' = B*W`); it leaves the **exactness** bound and the **exit conservation** open. So
T11.39.6(a) holds, (c) now holds (the snapshot changes), and (b) is **partial**: the
certificate is emitted and two of its four obligations are accepted, but `D_T I = W*(pass)`
is not discharged end to end. The capture does not reach 0 subgoals, so the evaluator is
not run; both `madd` rows stay `superseded`, the ledger is untouched at 253, and the six
anchors are byte-identical.

Branch `staging`, one commit. Files: `src/tools/arith_derive/positional.rs`
(`StateRoleMap::lower_conservation`, a refactor that extracts the conservation conjunct so
the emitter can render the discovered invariant directly), `src/tools/emit.rs`
(`render_discovered_invariant_exit` and its call site in `assemble_madd_candidate`),
`tests/xcii180_wired_invariant.rs` (new, 4 tests), this receipt, `TODO.md`, `CHANGELOG.md`.
No branch is created. `ledger/`, aggregates, `REPORT.md`, `.bench/**`,
evaluator/setup/objects, `xcii58-madd-shifts.md`, README and tags are untouched. No `.o` is
committed. No target template and no `CHEAT_TAC`: the exit text is generated from
`discover_madd_correction` on the real decoded chain.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before the first run (available **109 GB**; `cap = min(32G, available/3)` sized to
the task: 12G for build/test/clippy, 3G for each capture):

```
              total        used        free      shared  buff/cache   available
Mem:             125          16          96           0          13         109
Swap:            125          19         106
```

`/proc/pressure/memory` before the first run:

```
some avg10=0.00 avg60=0.05 avg300=0.28 total=1029413222
full avg10=0.00 avg60=0.05 avg300=0.27 total=1021895981
```

`free -g` after the last run (available **107 GB**):

```
              total        used        free      shared  buff/cache   available
Mem:             125          17          97           0          11         107
Swap:            125          17         107
```

`/proc/pressure/memory` after the last run:

```
some avg10=0.00 avg60=0.44 avg300=0.55 total=1032597303
full avg10=0.00 avg60=0.40 avg300=0.50 total=1024858883
```

Every build/test/clippy/capture command ran through `tools/cap.sh`, one process at a time
(`--test-threads=1`, one capture at a time). No cap fired. Cap lines, verbatim:

```
cap.sh: group=547511 rc=0  sampled_group_peak_rss_kb=2661708 max_process_vmhwm_kb=1440436  # cargo build --offline --bins (12G)
cap.sh: group=550814 rc=20 sampled_group_peak_rss_kb=134116  max_process_vmhwm_kb=129380   # final madd capture (3G); rc=20 is Residual, not a cap
cap.sh: group=553370 rc=0  sampled_group_peak_rss_kb=2117456 max_process_vmhwm_kb=776584   # clippy -D warnings (12G)
cap.sh: group=554237 rc=0  sampled_group_peak_rss_kb=3013436 max_process_vmhwm_kb=3004876  # xcii180 tests (12G)
cap.sh: group=556593 rc=0  sampled_group_peak_rss_kb=212868  max_process_vmhwm_kb=193688   # six anchors (12G)
cap.sh: group=556772 rc=0  sampled_group_peak_rss_kb=5606912 max_process_vmhwm_kb=2004304  # full suite (12G)
```

The baseline capture (before the change) reproduced the XCII.179 state, `3G` cap:

```
cap.sh: group=487529 rc=20 sampled_group_peak_rss_kb=66672 max_process_vmhwm_kb=66056
CAPTURE_OUTCOME={"outcome":"Residual",…,"subgoals":5,"snapshot_sha256":"c2865cfa407c5d19df440cbe1f47694f4641961fad6e0a0133592eb9b6afc042","snapshot_bytes":25975,"verified_close":false}
EMITTED_SUBGOALS=5
```

Three intermediate captures (also 3G, groups `506612`, `514532`, `522117`) measured the
wiring as it was tightened; the final tree is the `550814` run above.

## 2. The wiring

### 2.1 The conservation conjunct is now separable (`positional.rs`)

`lower_invariant_at` previously built the whole invariant string (conservation + addend
bounds) in one body. It now calls a new `StateRoleMap::lower_conservation` for the
conservation conjunct and appends the bounds. The rendered text is byte-identical (the six
anchors confirm it); the extraction exists so the emitter can render the **discovered**
expression directly rather than appending it to a hand-built string.

### 2.2 The exit consumes `discover_madd_correction` (`emit.rs`)

`assemble_madd_candidate` now recomputes the XCII.179 frame run and, when it is a
`Candidate`, renders the exit with `render_discovered_invariant_exit`. The invariant is the
discovered object, in register terms — **not** a `madd` literal:

```
SUBGOAL_THEN `2 EXP (64 * 0) = 1` ASSUME_TAC THENL
[ (TRY (REWRITE_TAC[EXP; MULT_CLAUSES]) THEN ALL_TAC) ;
  SUBGOAL_THEN `!v:num. 2 EXP (64 * (v + 1)) = 2 EXP 64 * 2 EXP (64 * v)` ASSUME_TAC THENL
  [ (TRY (GEN_TAC THEN SUBGOAL_THEN `64 * (v + 1) = 64 * v + 64` SUBST1_TAC THENL [ARITH_TAC; REWRITE_TAC[EXP_ADD; MULT_AC]]) THEN ALL_TAC) ;
    SUBGOAL_THEN `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128` ASSUME_TAC THENL
    [ (TRY ( … VAL_BOUND … THEN ARITH_TAC) THEN ALL_TAC) ;
      SUBGOAL_THEN `2 EXP (64 * val (read X9 s3)) * (2 EXP 64*val (read X7 s3) + val (read X6 s3)) + bignum_from_memory(word z,p) s3 = c + nsum {x9 | x9 < val (read X9 s3)} (\x9. 2 EXP (64 * x9) * nsum {k | k < (MIN (x9 + 1) m) - ((x9 + 1) - n)} (\k. …))` ASSUME_TAC THENL
      [ (TRY (ASM_REWRITE_TAC[]) THEN ALL_TAC) ;
        (* XCII.178 terminal arithmetic: terminal_exit_stitch *) ] ] ] ]
```

The four obligations are exactly T11.39.7:

| obligation | emitted term | source |
|---|---|---|
| **init** | `2 EXP (64 * 0) = 1` | `ExponentialGhost::initial_value` (`f = 0`) |
| **back edge** | `2 EXP (64*(v+1)) = 2 EXP 64 * 2 EXP (64*v)` | ghost step `W' = B*W` (degree-2 factor) |
| **exactness** | `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128` | `C < B^2`, so `C + z_old + P < B^3` with each limb `< B` |
| **exit** | `2 EXP (64*val X9) * C + Z = c + S` | discovered `I = Z + W*C − S`, conserved with initial value `Z_orig = c` |

`W` is read from the outer **counter register** (`RegisterRole::Counter` → `X9`), not the
loop-rule binder, so `W = 2 EXP (64 * val X9 s3)` is a function of the real register read,
and `C` is `val X6 + B*val X7` (low + `2 EXP 64`·high). Every obligation is a real
`SUBGOAL_THEN`, and its attempt is guarded (`TRY (…) THEN ALL_TAC`) so a refusal is an
observable residual, never a raised exception and never a silently dropped step. The
XCII.178 `terminal_exit_stitch` still runs after the obligations, so the wiring cannot
remove arithmetic that already closes.

## 3. The emitted artifact and the per-goal result

The final emitted answer (`--mode answer`) is `497a24ca…`, 398626 bytes:

```
$ tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
    --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --cap 3G --timeout 1800 --workdir .bench/xcii180/final
emitted tactic: …/emitted.tactic bytes=398626 sha256=497a24ca77bff759a568e15bec951320d83137952212d06197a57399934b28c9
CAPTURE_OUTCOME={"outcome":"Residual",…,"subgoals":7,"snapshot_sha256":"ce61926671fa262001bf42a58b3cc9ef89330b419dcefd89d01ddec303c89352","snapshot_bytes":30435,"verified_close":false}
EMITTED_SUBGOALS=7
cap.sh: group=550814 rc=20 sampled_group_peak_rss_kb=134116 max_process_vmhwm_kb=129380
```

The seven residual goals, by their printed terms (goal 1–2 are the newly emitted
obligations, 3–7 are the pre-existing inner/outer residuals):

| # | goal (abbreviated) | origin |
|---|---|---|
| 1 | `2 EXP (64*p) * (2 EXP 64*val (read X7 s3) + val cout) + bignum_from_memory(z,p) s3 = c + nsum …` | **exit conservation** — open |
| 2 | `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128` | **exactness** — open |
| 3 | `exists A C Zi. A = C + Zi + nsum …` | inner-exit conservation (XCII.178 residual) |
| 4 | `exists s. … bignum_from_memory(z,p) s = 2 EXP (64*i)*val(…) + Rghost` | inner pointwise frame (XCII.178 residual) |
| 5 | `val (read X6 s8) + 2 EXP 64*… + 2 EXP 128*… = …` | inner body accumulator (XCII.178 residual) |
| 6 | `ensures arm (…)` (inner `P*` zero-trip / initial) | XCII.178 residual |
| 7 | `ensures arm (…)` (outer exit) | XCII.178 residual |

The **init** and **back-edge** obligations are *not* in this list: they were discharged by
the kernel and appear as hypotheses `[33] 2 EXP (64 * 0) = 1` and
`[34] forall v. 2 EXP (64 * (v + 1)) = 2 EXP 64 * 2 EXP (64 * v)`. So of T11.39.7, 2 of 4
are kernel-accepted and 2 remain. The artifact is `Residual` (rc=20), not `TacticFailed`
(rc=21): the guarded obligations never raise.

## 4. The three T11.39.6 acceptance criteria

| criterion | status |
|---|---|
| (a) the `madd` outer back edge returns `Candidate` with the **discovery** branch | **holds** — `discover_madd_correction` returns `Candidate { branch: ResidualMonomial }` (test `the_wired_correction_is_a_residual_monomial_candidate`) and the emitter consumes it |
| (b) the stamped kernel accepts `D_T I = W*(pass)` | **partial / not in full** — the emitted exit states `I` and the four obligations. The kernel closes **init** (`W=1`) and the **back edge** (`W'=B*W`), but leaves **exactness** (`C < B^2`) and the **exit conservation** (`Z + B^p*C = Z_orig + S`) open. `D_T I = W*(pass)` is therefore not discharged end to end |
| (c) the residual snapshot changes from `e79ec552…` | **now holds** — the snapshot moves from XCII.179's `c2865cfa…` (5 subgoals) to `ce619266…` (7 subgoals); the artifact moves from `03c98200…` (397090 B) to `497a24ca…` (398626 B). It was already different from `e79ec552…` since XCII.178 |

Because the capture does not reach 0 subgoals, the evaluator (`run-answers.sh`) is **not**
run; both `madd` rows stay `superseded`.

## 5. The six anchors byte-identical

Live identity guard (`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii180/anchors-final`):

```
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 2.21s
cap.sh: group=556593 rc=0 sampled_group_peak_rss_kb=212868 max_process_vmhwm_kb=193688
```

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  .bench/xcii180/anchors-final/arm_bignum_add_BIGNUM_ADD_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  .bench/xcii180/anchors-final/arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  .bench/xcii180/anchors-final/x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  .bench/xcii180/anchors-final/x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  .bench/xcii180/anchors-final/x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  .bench/xcii180/anchors-final/x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
```

All six match the published digests exactly.

## 6. Tests, clippy, full suite, ledger

The four new tests (`tests/xcii180_wired_invariant.rs`):

```
running 4 tests
test the_wired_correction_is_a_residual_monomial_candidate ... ok
test the_wired_derivative_is_zero_with_the_w_certificate ... ok
test the_wired_invariant_is_z_plus_w_times_c_minus_s ... ok
test the_wired_weight_is_built_from_the_outer_counter_register ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=554237 rc=0 sampled_group_peak_rss_kb=3013436 max_process_vmhwm_kb=3004876
```

Full suite:

```
$ tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
rc=0; 113 `test result:` blocks; 0 `FAILED`/`panicked at`/`^error` lines
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.45s
cap.sh: group=556772 rc=0 sampled_group_peak_rss_kb=5606912 max_process_vmhwm_kb=2004304
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.31s
cap.sh: group=553370 rc=0 sampled_group_peak_rss_kb=2117456 max_process_vmhwm_kb=776584
```

`research/axis-a/evidence-keys.csv` has **253** data rows (`tail -n +2 … | wc -l` → `253`)
and is not modified; no ledger or aggregate file is touched.

## 7. What remains uncertified

* **The certificate is not discharged end to end.** Two of the four T11.39.7 obligations
  (exactness, exit conservation) are open. The exit conservation is the invariant at the
  post-simulation state; it is stated and rewritten (`val (read X9 s3) = p`,
  `val (read X6 s3) = cout`) but not closed because the loop invariant is about the
  pre-exit state and must be transported through the three exit steps.
* **The exactness bound uses `VAL_BOUND` from the prelude.** The attempt is `REWRITE_RULE`-
  and `ARITH_TAC`-guarded; it did not close here (the emitted statement is a genuine
  residual, not a hidden rewrite). The library-only `VAL_BOUND_64` is not on the capture's
  load path.
* **Still open:** T11.39.4 (Bareiss provenance and the separating functional certificate),
  T11.39.8 (one ghost per memory-index expression), T11.39.9 (validation order), T11.39.10
  (contamination note), T11.34.1 (the exit still does not close) and T11.26.1 (the `madd`
  rows remain `superseded`).

## 8. Reproduction

```
free -g && cat /proc/pressure/memory          # require available >= 3 * cap
tools/cap.sh --timeout 1200 12G -- cargo build --offline --bins
tools/cap.sh --timeout 900 12G -- cargo test --offline --test xcii180_wired_invariant -- --test-threads=1
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/cap.sh --timeout 2400 3G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 3G --timeout 1800 --workdir .bench/xcii180/final    # EMITTED_SUBGOALS=7, snapshot ce619266
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii180/anchors-final \
  tools/cap.sh --timeout 1800 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
sha256sum .bench/xcii180/anchors-final/*.txt | sort -k2
tools/cap.sh --timeout 5400 12G -- cargo test --offline -- --test-threads=1
```

The capture artefacts and anchor dumps live under `.bench/xcii180/**` and are git-ignored.
