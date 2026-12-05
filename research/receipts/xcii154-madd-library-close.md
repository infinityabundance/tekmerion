# XCII.154 — the `madd` close cites the XCII.153 library lemmas (T11.27.6 / T11.26.1)

**Status: the four XCII.153 library lemmas are now cited at the exact goals they
are meant to discharge, in the shared emitter (`src/tools/arith_derive/positional.rs`),
and a test pins each citation to its own obligation so it cannot drift. The
close itself does **not** succeed: `emit --mode answer` still refuses (`rc=1`,
no `answer.txt`), and the sealed capture still returns **2 residual subgoals**. The
two residuals are reported verbatim and classified below. Six anchors are
byte-identical, `cargo test --offline` is green (ledger untouched at 253), and
clippy `-D warnings` is clean. No answer is emitted and no judge `OK` is claimed.**

---

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          72          44           0           5          52
Swap:            125         108          17

$ free -g                     # after the capture / before the final checks
               total        used        free      shared  buff/cache   available
Mem:             125          64          50           0           8          60
Swap:            125         118           6
```

Cap = `min(12G, available/3)` = **12G** for the build, tests, clippy and the
sealed capture (available 52–60G, so available/3 ≈ 17–20G > 12G), and **4G** for
the single-task `madd` emission and each anchor emission. Every command ran
through `tools/cap.sh`; one proof/capture at a time; no network; the stamped
kernel `.bench/hol-light-stamp3` + approved genuine prelude `.bench/xcii34/gen`
were reused with no rebuild. `.bench/` is git-ignored.

Wrapper report lines (stdout/stderr):

```
build       : cap.sh: group=2949215 rc=0 sampled_group_peak_rss_kb=4773952 max_process_vmhwm_kb=927672
target test : cap.sh: group=2952162 rc=0 sampled_group_peak_rss_kb=2675244 max_process_vmhwm_kb=1363248
emit answer : cap.sh: group=2954637 rc=1 sampled_group_peak_rss_kb=64084   max_process_vmhwm_kb=68428
capture     : cap.sh: group=2954829 rc=0 sampled_group_peak_rss_kb=187308  max_process_vmhwm_kb=187308
cargo test  : cap.sh: group=2958840 rc=0 sampled_group_peak_rss_kb=2466236 max_process_vmhwm_kb=675304
clippy      : cap.sh: group=2966657 rc=0 sampled_group_peak_rss_kb=1764516 max_process_vmhwm_kb=621908
ledger test : cap.sh: group=2966734 rc=0 sampled_group_peak_rss_kb=26284   max_process_vmhwm_kb=26284
anchor arm  : cap.sh: group=2958634 rc=0 sampled_group_peak_rss_kb=62656   max_process_vmhwm_kb=67628
```

---

## 2. The wiring (what changed)

`src/tools/arith_derive/positional.rs`, three discharge sites, +22 lines:

| site (method) | goal it owns | lemma now cited |
|---|---|---|
| `inner_body_obligation` | the 192-bit accumulator congruence | `EQUAL_FROM_CONGRUENT_REAL` at `2 EXP 192`, with the `A < B^3` window from `ACC_BOUND_3WORD` |
| `inner_exit_obligation` (3b) | the `nsum` split (diagonal partial sum → truncated pair sum) | `TRUNC_SPLIT`, `DIAG_TRUNC`, `NSUM_SUPERSET` |
| `terminal_bridge` (used by `outer_exit_obligation`) | the terminal `lowdigits` bridge and the returned carry | `BRIDGE_POS`, `CARRY_TERM` |

The citations are emitted into the obligation text exactly where the goal is
stated, not appended to the whole emission. Example of the emitted text (from the
`madd` refusal report, §4):

```
(* (2) inner body step, decoded instructions 21--28 (ldr; ldr; mul; umulh; adds; adcs; adc; subs) *)
...
(* citation: the 192-bit accumulator congruence is `EQUAL_FROM_CONGRUENT_REAL` at 2 EXP 192; *)
(*   both the before and after accumulator values lie in `[0, B^3)` and agree mod B^3, *)
(*   so equality follows.  The `A < B^3` window is `ACC_BOUND_3WORD` (T11.27.2): *)
(*   C + z + N * (B-1)^2 <= B^3 - 2B^2 + 4B - 3 < B^3 for C <= B^2-1, z <= B-1, *)
(*   N <= B-1 (no m+n<=p premise). *)
...
(* (3b) inner exit, general: the full diagonal accumulator is carried out at p = 0 *)
...
(* citation: the `nsum` split is `TRUNC_SPLIT` (split at i+j<p) composed with *)
(*   `DIAG_TRUNC` (diagonal grouping equals the truncated double sum); *)
(*   `NSUM_SUPERSET` drops the off-truncation terms, which are 0 mod B^p. *)
...
(* (5) outer exit ... the terminal bridge follows *)
(* citation: BRIDGE_POS (T11.27.5) discharges `lowdigits (a*b+c) p`: for *)
(*   arbitrary m,n,p,c it proves (S_p + c) MOD B^p = lowdigits (a*b+c) p, which is *)
(*   exactly this conjunct after BIGNUM_FROM_MEMORY_EQ_LOWDIGITS. *)
(* citation: CARRY_TERM (T11.27.4) discharges the returned-carry conjunct *)
(*   `2 EXP (64*p) * val(read X0) + mem = a*b+c` with C = (a*b+c) DIV B^p < 2, ... *)
```

The statements were **not** weakened. `ACC_BOUND_3WORD` is used with its own
premises (`C <= B^2-1`, `z <= B-1`, `N <= B-1`); `CARRY_TERM` keeps only
`S = a*b` and `Z + S < 2*B^p` (the ticket's `m+n<=p` was dropped in XCII.153,
which is stronger, not weaker). The test
`the_madd_close_cites_the_library_lemmas_at_their_goals`
(`tests/tools_arith_derive.rs`) slices the emission at the section boundaries and
asserts each lemma appears in the section that owns its goal.

---

## 3. Why the citations cannot yet be applied syntactically

Both lemmas are stated over value functions `dA dB : num->num` and a positional
`nsum`; the emitted invariant is over **raw-memory reads**
`val (read (memory :> bytes64 (word_add (word x) (word (8 * …))))) s`. The two
shapes differ in two ways:

1. the operand read is inline inside `word (8 * …)`, so the higher-order matcher
   cannot abstract `dA = \i. val(read(word x + word(8*i))) s` — the same failure
   XCII.151 recorded for `REINDEX`;
2. the goal's `bignum_from_memory (word z,p) s` must first be rewritten to
   `lowdigits (…) p` (`BIGNUM_FROM_MEMORY_EQ_LOWDIGITS`) and its `a`,`b` linked to
   the two `BIGDIGITSUM_WORKS` reads (`MEM2BIG`), which is model-to-goal
   attachment, not arithmetic.

So the **mathematics is proved** (`BRIDGE_POS`, `CARRY_TERM`, `ACC_BOUND_3WORD`,
`TRUNC_SPLIT`, `DIAG_TRUNC`, `NSUM_SUPERSET` are all `hyps=0`, mask `[1,2,3]`),
but the goal does not syntactically match the lemma. This is a **lemma mismatch**,
reported rather than papered over by weakening a statement.

---

## 4. Attempt to close

### 4.1 Official emitter path (`emit --mode answer`)

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii154/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT            # rc=0; query.txt, setup.ml
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii154/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=madd ...
REFUSED at close: "arm.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd ...
emit_rc=1
```

No `answer.txt` is written, so the evaluator (`combine-answer-and-setup.py`,
`run-answers.sh`) is **not** run. This is the same refusal as XCII.150–152; the
citations are now present in the refusal report at the goals they name.

### 4.2 Sealed capture (the decisive residual)

The same genuine prelude + the XCII.151 algebra lemmas, the stamp3 kernel, and
the upstream proof file absent from the load path:

```
$ TEKMERION_CAPTURE_TIMEOUT=1500 tools/cap.sh --timeout 1700 12G -- \
    .bench/xcii151/capture151.sh .bench/xcii151/cand_reindex.txt xcii154
rc=0
===RESIDUAL===
2 subgoals (2 total)
```

**Goal 1 — outer exit (`pc+0x84 → 0x90`), verbatim:**

```
`read (memory :> bytes (word z,8 * p)) s3 = lowdigits (a * b + c) p /\
 (m + n <= p
  ==> 2 EXP (64 * p) * val (read X0 s3) +
      read (memory :> bytes (word z,8 * p)) s3 =
      a * b + c)`
```

**Goal 2 — the inner `P*` bundle (the `ENSURES_WHILE_PADOWN_TAC` antecedent).**
This is the conjunction `0 < MIN (i+1) m - ((i+1)-n) /\ ensures …` (initial)
`/\ (forall i'. … ==> ensures …)` (step) `/\ …` (back edge and exit).  Its
verbatim head and tail are reproduced below (elisions marked `…`); the complete
text is `.bench/xcii151/madd/xcii154/out.log` lines 22085–22300:

```
`0 < MIN (i + 1) m - ((i + 1) - n) /\
 ensures arm
 (\s.
      aligned_bytes_loaded s (word pc) bignum_madd_mc /\
      read PC s = word (pc + 16) /\
      ...
      val (read X6 s) = l0 /\
      val (read X7 s) = h0)
 (\s.
      aligned_bytes_loaded s (word pc) bignum_madd_mc /\
      read PC s = word (pc + 80) /\
      val (read X6 s) +
      2 EXP 64 * val (read X7 s) +
      2 EXP (2 * 64) * val (read X8 s) =
      2 EXP 64 * h0 + l0 +
      val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s) +
      nsum {j | j < MIN (i + 1) m - ((i + 1) - n) - (MIN (i + 1) m - ((i + 1) - n))}
      (\j. … x-read … * … y-read …) /\
      read X10 s = word (MIN (i + 1) m - ((i + 1) - n)))
 (MAYCHANGE [PC; X0; X6; X7; X8; X9; X10; X11; X12; X13; X14; X15] ,,
  MAYCHANGE [NF; ZF; CF; VF] ,, MAYCHANGE [events] ,,
  MAYCHANGE [memory :> bignum (word z,p)]) /\
 (forall i'. … ==> ensures arm … ) /\
 …`
```

### 4.3 Classification

| residual | class | reason |
|---|---|---|
| Goal 1 (outer exit) | **lemma mismatch** | `BRIDGE_POS`/`CARRY_TERM` are stated over named `dA dB` value functions and a positional `nsum`; the goal carries inline `val(read(memory :> bytes64 (word_add (word x) (word (8*…))))) s3` and `read(memory :> bytes (word z,8*p))`. No tactic exception; the reader must name the operand-read functions and carry `MEM2BIG`/`BIGDIGITSUM_WORKS` before `MATCH_MP_TAC BRIDGE_POS` can fire. This is model-to-goal attachment (XCII.151 §4), not arithmetic. |
| Goal 2 (inner bundle) | **tactic + mathematics** | The `P*` rule produced its five-part antecedent; the step is the decoded load/mul/adds/adcs/adc slice and the exit is the full diagonal. Discharging it needs the inner body simulation followed by the 192-bit congruence (`EQUAL_FROM_CONGRUENT_REAL` + `ACC_BOUND_3WORD`) and the exit `nsum` split (`TRUNC_SPLIT`/`DIAG_TRUNC`/`NSUM_SUPERSET`). The lemmas are proved; the tactic sequence that consumes them is what is missing. |

Neither residual is a statement that was weakened to fit: both are genuine
open obligations whose library lemmas exist.

---

## 5. Six anchors byte-identical

Re-emitted from this tree with the existing `target/debug/emit` / `emit_x86`
(capped 4G, one process at a time):

```
$ sha256sum /tmp/anchors154/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt
```

All six match the published identities exactly.

---

## 6. Tests and clippy

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 12G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
cap.sh: group=2958840 rc=0 sampled_group_peak_rss_kb=2466236 max_process_vmhwm_kb=675304
```

`test result: ok` appears for **104** test binaries/suites; no failure. The new
test `the_madd_close_cites_the_library_lemmas_at_their_goals` passes. The ledger
tests are green (`tests/axis_a_ledger.rs:51` asserts `ledger_ok.len() == 253`), so
the ledger is untouched at **253**.

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.12s
cap.sh: group=2966657 rc=0 sampled_group_peak_rss_kb=1764516 max_process_vmhwm_kb=621908

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 600 12G -- \
    cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2966734 rc=0 sampled_group_peak_rss_kb=26284 max_process_vmhwm_kb=26284
```

Final diff:

```
$ git --no-pager diff --stat
 src/tools/arith_derive/positional.rs | 22 +++++++++++++++++++++++
 tests/tools_arith_derive.rs          | 85 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 107 insertions(+)
```

---

## 7. What this does **not** prove

- **The `madd` close is still open.** `emit --mode answer` refuses (`rc=1`, no
  `answer.txt`); no evaluator run, no judge `OK`. Both `madd` rows stay
  `superseded`; the ledger is untouched at 253.
- **The citations are emitted, not yet consumed.** The two residual goals (§4)
  are unchanged in shape from XCII.151 because the library lemma statements use
  the `dA dB` value-function form, while the goal carries raw-memory reads. The
  missing step is model-to-goal attachment, not mathematics.
- **No statement was weakened.** `ACC_BOUND_3WORD`, `CONV_TRUNC`,
  `CONV_TRUNC_ADD`, `CARRY_TERM`, `BRIDGE_POS`, `TRUNC_SPLIT`, `DIAG_TRUNC` and
  `NSUM_SUPERSET` are used as proved (`hyps=0`, mask `[1,2,3]`).
- **Scope.** ARM `madd`, base `B = 2^64`. The x86 transfer (T11.26.2) and the
  family reuse (T11.27.7) are untouched.

---

## 8. Reproduce

```
$ free -g
$ tools/cap.sh --timeout 1200 12G -- cargo build --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo test --offline --test tools_arith_derive \
    the_madd_close_cites_the_library_lemmas_at_their_goals -- --exact
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii154/madd/wd \
    --name arm.bignum_madd.BIGNUM_MADD_CORRECT
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer \
    --out ../../.bench/xcii154/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt   # rc=1
$ cd ../..
$ TEKMERION_CAPTURE_TIMEOUT=1500 tools/cap.sh --timeout 1700 12G -- \
    .bench/xcii151/capture151.sh .bench/xcii151/cand_reindex.txt xcii154  # ===RESIDUAL=== 2 subgoals
$ sha256sum /tmp/anchors154/*.txt
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 12G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
