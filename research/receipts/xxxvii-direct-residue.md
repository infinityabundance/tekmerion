# XXXVII — generic direct-residue close for `arm.bignum_sub_p25519`: 2,435,041 strict / 938,444 task-only (0.7313× human)

- **Date:** 2026-11-28
- **Branch:** `staging`, HEAD `9eddbf4` (working tree modified; not committed)
- **Status:** **deliverable.** The SUB.1b ceiling (938,432 task-only) is reproduced by a
  Tekmerion-owned tactic that *discovers* the constants and emits the arithmetic; no human-written
  arithmetic is spliced into the answer and no curve constant appears as a literal in the new code.
- **Verdict:** strict **2,435,041**, task-only **938,444**, ratio **0.731346×** human
  (1,283,174), i.e. **344,730 below** the release gate. `STATEMENT_OK`, `LEVER_REPORT_OK`. The
  ceiling is matched to **+12 inferences** (the shape-check proofs); the simulated route is
  inference-identical to SUB.1.

## 1. What was added

### 1.1 The tactic (`tools/bridge.ml`, ten appended top-level phrases)

`BRIDGE_SUB_RESIDUE_ALG_TAC expand pth : tactic`. It inspects the bridge goal

```
&(val sum_s11 + 2 EXP 64 * val sum_s12 + 2 EXP 128 * val sum_s13 +
   2 EXP 192 * val (word_and sum_s14 (word 9223372036854775807)))
  = (&m - &n) rem &p_25519
```

and **derives** everything it uses:

| quantity | derived from | p25519 value |
|---|---|---|
| limb base `B = 2^b` | exponent step between digit 0 and digit 1 of the goal's digit sum | `b = 64` |
| limb count | number of digits in that sum | 4 |
| congruence modulus `H = 2^k` | top digit weight `2 EXP e` plus the mask width `w` (`k = e + w`) | `k = 192 + 63 = 255` |
| mask | the numeral under `word` in `word_and`, checked to be `2^w - 1` | `2^63 - 1` |
| modulus `p` | the numeral in the definition theorem `pth` (and `p0` is the goal's constant) | 5789…9949 |
| correction `δ = 2^k − p` | `Num.sub_num (pow2 k) p` | 19 |
| borrow condition `b` | the substituted `bitval c` with `c` not a variable; must be `m < n` | `m < n` |
| correction word `C` | the `word C` under that condition in the accumulator equations; must equal `δ` | `word 19` |
| residue `r` | `if b then &m - &n + &p else &m - &n` | — |

Any failed derivation raises `Failure` and the tactic calls the **unchanged**
`bridge_sub_ref_core "BRIDGE_SUB_RESIDUE_ALG_TAC" BRIDGE_FINISH_KEEP_ALG_TAC expand pth` — the
body of `BRIDGE_SUB_REF_ALG_TAC`. The kernel proof itself is the direct-residue derivation:

1. `TRANS_TAC EQ_TRANS r` (the integer residue identity),
2. `EQUAL_FROM_CONGRUENT_REAL` at `H = 2^k` with `z = &0`, proving the written value equals `r`
   from the accumulator telescope (`ACCUMULATOR_POP_ASSUM_LIST … DESUM_RULE`) and the digit
   expansions; both bounds `0 ≤ v < H` and `0 ≤ r < H` are discharged (`BOUNDER_TAC`, `REAL_ARITH`),
3. `INT_REM_UNIQ` with `d = if b then --(&1) else &0`, proving
   `r = (&m - &n) rem &p` from `0 < p` and the range hypotheses,
4. the final `REAL_INTEGER_TAC` on the residue system.

`INT_ARITH_TAC`/`INT_RING` are used only on these small residue obligations, never on the 24-leaf
grid (which is not present).

There is **no `prove` in the appended text**: the only lemma the tactic needs is the goal's own
mask equality, obtained as `EQT_ELIM (NUM_REDUCE_CONV (mk_eq (2 EXP w - 1) mask_term))`, so the
curve-check statement count and report are unchanged.

### 1.2 The early-borrow split (`src/tools/emit.rs`)

For `op = sub` when the task is in `ALGEBRAIC_CLOSE_TASKS` and `TEKMERION_ALG_CLOSE` names it,
`sub_residue_shape` derives the split from the semantics table:

- the first instruction that conditionally consumes flags (`csel`/`cset`/`csinc`/… or `b.`) is step 10;
- the last carry written before it is step 8 (in the accumulate set);
- the first segment is exactly the limb subtraction: accumulate steps `[3;4;7;8]`, all `Sub` forms;
- the second segment is `[11;12;13;14]`;
- `width = |first| × spec.limb_bits = 4 × 64 = 256`.

The emitted tactic therefore splits as

```
TEKMERION_ARM_ACCSTEPS_TAC … [3;4;7;8] (1--8) THEN
SUBGOAL_THEN `carry_s8 <=> m < n` SUBST_ALL_TAC THENL
 [MATCH_MP_TAC FLAG_FROM_CARRY_LT THEN EXISTS_TAC `256` THEN … BOUNDER_TAC[]; ALL_TAC] THEN
TEKMERION_ARM_ACCSTEPS_TAC … [11;12;13;14] (9--17) THEN
… finalisation … THEN
BRIDGE_SUB_RESIDUE_ALG_TAC (CONV_TAC (ONCE_DEPTH_CONV BIGNUM_OF_WORDLIST_CONV)) p_25519
```

The flag name, the condition, the width and the two accumulate lists are all derived; none is a
per-task constant. If the shape is not recognised (no conditional consumer, split not accumulated,
first segment not a `Sub` chain) the emitter keeps the single-simulation reference route unchanged.

### 1.3 Instrumentation

- `tests/ix89/instr_gen.pl` splits every `ACCSTEPS_TAC … (a--b)` call, not just `(1--M)`, so the
  phase run keeps per-instruction `B:stepNN` markers across the two segments.
- `tests/ix89/lever_report.sh` recognises `TEKMERION_RESIDUE_CLOSE fired=1` and reports
  `aggregate cache`, `carry certificate` and `hoist` as `replaced-by-residue` instead of `absent`.
  With no such marker (the old route) the report is byte-identical to the previous script
  (verified below).

## 2. Measured

All builds: `tools/cap.sh 12G -- make -j1 -B`, one at a time, `-j1`; the cap never fired.
Scratch and logs under `.bench/xxxvii-residue/`.

### 2.1 Plain and phase (`tests/ix89/run_gen.sh`), three plain runs

| run | STAMP_INFERENCES | STATEMENT |
|---|---:|---|
| plain 1 | **2,435,041** | `GEN_RUN … rc=0 phase_marks=14 statement_rc=0` |
| plain 2 | **2,435,041** | rc=0 |
| plain 3 | **2,435,041** | rc=0 |
| phase | **2,435,041** | `STATEMENT_OK … aconv=1 hyps=0 axioms=3` |

The make logs are overwritten per run; the last plain and the phase `cap.sh` lines are
`rc=0 sampled_group_peak_rss_kb=1878724` and `rc=0 sampled_group_peak_rss_kb=1932108`
(`max_process_vmhwm_kb` 1737028 / 1736588). The cap did not fire.

`tests/ix89/matched_session.sh sub`: `MATCHED_RESULT … l7=1496597 task=938444 total=2435041
strict=938444`; `STATEMENT_OK task=arm.bignum_sub_p25519 aconv=1 hyps=0 axioms=3`; cap peak
1,817,476 kB.

- strict: **2,435,041**; task-only 2,435,041 − 1,496,597 = **938,444**;
- ratio to human 1,283,174: **938,444 / 1,283,174 = 0.731346** (344,730 below);
- ceiling (`xxxvi-sub1b-ceiling.md`) 938,432 → **+12**, the shape-check inferences.

The residue marker (phase artifact):

```
TEKMERION_RESIDUE_CLOSE fired=1 limbs=4 k=255 mask_bits=63 delta=19
```

### 2.2 Lever report (new route)

```
LEVER liveness fired=1 skipped=0 reasons=none
LEVER supersede fired=10 skipped=0 reasons=none
LEVER frame fired=17 skipped=0 reasons=none
LEVER aggregate cache fired=0 skipped=0 reasons=replaced-by-residue
LEVER carry certificate fired=0 skipped=0 reasons=replaced-by-residue
LEVER hoist fired=0 skipped=0 reasons=replaced-by-residue
LEVER selector fold fired=0 skipped=1 reasons=not-instrumented
LEVER_REPORT_OK
```

Old route unchanged: the updated and the pre-XXXVII `lever_report.sh` produce byte-identical
output on `.bench/xxxvi-sub1b/arm_sub_p25519.phase.correct` (aggregate cache 50/8 cache-miss,
certificate 4/192, hoist 4/1, `LEVER_REPORT_OK`).

### 2.3 Reconciliation (sum asserts to the strict count)

From `.bench/ix89/gen/arm_sub_p25519.phase.correct`:

| bucket | inferences |
|---|---:|
| library window / prove boundary (`STAMP_INF_BEFORE` → mark `00`) | 1,498,278 |
| setup / digitise (marks `00`–`05`) | 1,805 |
| simulation, steps 1–8 | 243,676 |
| early-borrow characterisation | 258,897 |
| simulation, steps 9–17 | 184,450 |
| post-simulation `ENSURES_FINAL_STATE_TAC` | 153,128 |
| `BIGNUM_EXPAND_CONV` | 333 |
| `DISCARD_STATE_TAC "s17"` | 68 |
| residue close + tail (mark `12 bridge` → `STAMP_INF_AFTER`) | 94,406 |
| **sum** | **2,435,041** |

Simulation + characterisation = 243,676 + 258,897 + 184,450 = **687,023**, exactly SUB.1's
simulation bucket. The residue close + tail is 94,406 against the ceiling's 91,861 (+2,545); the
strict total is +12 because the ceiling's bucket boundary at the library mark differs.

### 2.4 Controls

| task | plain STAMP_INFERENCES | expected | |
|---|---:|---:|---|
| `add_p25519` | **3,341,180** | 3,341,180 | unchanged |
| `neg_p25519` | **2,184,655** | 2,184,655 | unchanged |
| `sub_p25519` | **2,435,041** | < 1,283,174 task-only | new route |

## 3. Other sub tasks (probe, not shippable routes)

Each answer was post-processed to the split + characterisation + `BRIDGE_SUB_RESIDUE_ALG_TAC`
(scratch `.bench/xxxvii-residue/probe_others.py`), assembled and built capped. The recognition
result is the marker the tactic prints before any fallback:

| task | recognition | reason | then |
|---|---|---|---|
| `sub_p256` | rejected | top digit is not masked | ALG fallback fails `linear_ineqs: no contradiction`; shipped route is SAT (unchanged) |
| `sub_p256k1` | rejected | top digit is not masked (unmasked 256-bit result) | ALG fallback closes: STAMP 3,306,187 |
| `sub_p384` | rejected | top digit is not masked | ALG fallback aborts (core dumped; `cap.sh` rc=2, sampled group peak 12,327,380 kB, below the 12 GiB `RLIMIT_AS`; the cap is not recorded as fired). Shipped route is SAT, unchanged |
| `sub_p521` | rejected | mask is not a top-bit truncation (`511 ≠ 2^63 − 1` for a 64-bit word) | characterisation succeeded; ALG fallback stack-overflowed |
| `sub_sm2` | rejected | top digit is not masked | ALG fallback fails `INT_ARITH` |

No shape was forced. The probe's fallback is the ALG finish because that is the finish of the
`…_ALG_TAC` entry point; for four of these tasks the *shipped* route is the SAT
`BRIDGE_SUB_REF_TAC` and was not changed. The failures above are therefore probe artefacts, not
regressions. Generalising the recogniser to their mask layouts (multi-limb masks for p256/p384/sm2,
the unmasked 256-bit case for p256k1, a 9-bit top limb for p521) is future work; each needs its own
residue spelling, not this one forced.

## 4. Fixtures, pins and tests

- `TEKMERION_RECORD_ANSWERS=1 cargo test --offline --test tools_emit` re-recorded all 27 answer
  fixtures (the inlined `tools/bridge.ml` text grew; no emitted tactic outside the opt-in sub
  route moved).
- `BRIDGE_DIGEST = sha256sum tools/bridge.ml` → `b6f96d170542f43b3271e74cd1f9503be751c7dceb7652075c9d02fc8f49b90c`.
- instrument: phrase count **310 → 320**, output sha256
  `91936f1adb50a1bd9d895d914b91b3adfc549b0b7fc7e545396be79916144b5c`.
- inline answer: part count **354 → 364**; digests
  - add-ref `6427c95c86f806ae1abb115b44609bf94d25a289813a1c3b9f2bd2885d176e90`
  - sub `e4ff0fc060c5a814710223a786c600a460820a34a1ec3b928c6c4e1f7579d0e9`
  - neg `df584d77eea9f64f604b8731a9e042d3f8aa6192cca4fbdbcda289b18d0762a8`
  - add-p384 `952832837401e13df8bacd94c2baf42215976642b5d69b3c70bdda32b302cca6`.
- `tests/fixtures/curve_check_bridge.txt`: regenerated and **identical** (no `prove` added;
  `statements=100 hits=0`).
- `cargo test --offline --no-fail-fast` green; `cargo clippy --offline --all-targets -- -D warnings`
  green (`Finished dev profile`).
- `tests/ix89/framework_check.sh hashes` → `UPSTREAM_UNCHANGED 1`.

## 5. Integrity / scope

- No commit, push, tag or branch was created.
- `.bench/dropin/{common,arm}` and `.bench/human-baseline/**` were temporarily touched only by the
  standard `dropin assemble` + build procedure for a measurement; every replaced task proof was
  restored from `.bench/xxxvii-residue/dropin-backup/`.
- Scratch (`probe_others.py`, logs, probe answers) is under the git-ignored `.bench/xxxvii-residue/`.
- `git status --short` lists only tracked changes: `tools/bridge.ml`, `src/tools/emit.rs`,
  `tests/tools_receipt.rs`, `tests/ix89/instr_gen.pl`, `tests/ix89/lever_report.sh`, the 27 answer
  fixtures and this receipt.

## 6. One-line verdict

```
XXXVII generic direct-residue close: strict 2,435,041, task-only 938,444, 0.731346x human (344,730 below gate); +12 vs the SUB.1b ceiling; STATEMENT_OK, LEVER_REPORT_OK; add 3,341,180 / neg 2,184,655 unchanged; other sub shapes rejected with recorded reasons.
```
