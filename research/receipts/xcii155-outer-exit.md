# XCII.155 — the outer-exit model-to-goal attachment (T11.27.6 / T11.26.1)

**Status: the attachment is fixed in the shared emitter and demonstrated on the real
exit subgoal. `BRIDGE_POS` and `CARRY_TERM` are stated over value functions
`dA dB`; the loop invariant carries inline reads
`val(read(memory :> bytes64 (word_add (word x) (word (8*…))))) s`, whose applied
index is a compound term, so the higher-order matcher cannot abstract it and the
lemma never fired. The emitter now names the operand reads as value functions over
the exit state (`dA = \u. …`, `dB = \u. …`), restates the relation over them, and
carries the inlined `MEM2BIG` fact and the returned-carry register linkage. In the
sealed capture `REINDEX` and `BRIDGE_POS` now fire with no tactic exception. The
outer exits is **not fully closed**: conjunct 1 is reduced to the `BRIDGE_POS`
right-hand side (the operand sums are now recoverable with the proved
`SUM_RECOVER`/`mod_relax`), and conjunct 2 cannot be discharged from the residual
hypotheses because the exit simulation discards the decoded `mov x0,x6` value, so
`read X0 s3` is unconstrained. Six anchors byte-identical, `cargo test --offline`
green (104 suites, ledger untouched at 253), clippy `-D warnings` clean. No
`answer.txt`, no evaluator run, no judge `OK`; both `madd` rows stay `superseded`.**

---

## 1. Environment (`AGENTS.md` §7 / §7a)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          89          26           0           8          36
Swap:            125          92          32

$ free -g                     # during the capture runs (host under pressure)
               total        used        free      shared  buff/cache   available
Mem:             125         117           5           0           2           7

$ free -g                     # before the test/clippy/anchor runs (recovered)
               total        used        free      shared  buff/cache   available
Mem:             125          93          22           0          10          31
```

Cap = `min(12G, available/3)`, checked with `free -g` before each family of runs:
**2–3G** for the captures and single-task emissions while the host was at 7–15G
available (the capture process peaks at ~160–190 MB RSS), and **8G** for the full
`cargo test`/clippy runs once available recovered to ≥24G (group peak 2.0–2.8 GB,
max process ≤1.1 GB). Every command ran through `tools/cap.sh`; one proof at a time;
no network; the stamped kernel `.bench/hol-light-stamp3` and the approved genuine
prelude `.bench/xcii34/gen` were reused with no rebuild. `.bench/` is git-ignored.
`/usr/bin/time -v` is absent; the wrapper's `sampled_group_peak_rss_kb` /
`max_process_vmhwm_kb` lines are the memory record.

---

## 2. The defect (why the match failed)

`BRIDGE_POS` (T11.27.5) is

```
(nsum {k<p} B^k * nsum {i,j | i<m /\ j<n /\ i+j=k} (\(i,j). dA i * dB j) + c) MOD B^p
  = lowdigits ((nsum {i<m} B^i dA i) * (nsum {j<n} B^j dB j) + c) p
```

The captured exit invariant (residual hypothesis 15) is

```
2 EXP(64*p) * (2 EXP 64 * val(read X7 s3) + val(read X6 s3))
  + read(memory :> bytes(word z,8*p)) s3
  = c + nsum {x9 | x9 < p} (\x9. 2 EXP(64*x9) *
        nsum {k1 | k1 < MIN(x9+1) m - ((x9+1)-n)}
          (\k1. val(read(memory :> bytes64(word_add (word x) (word (8*((x9+1)-n+k1)))) s3)
              * val(read(memory :> bytes64(word_add (word y) (word (8*(x9-((x9+1)-n+k1)))) s3)))
```

The lemma's `dA ((x9+1)-n+k1)` is matched against the applied compound read
`val(read(memory :> bytes64(word_add (word x) (word (8*((x9+1)-n+k1)))))) s3`.
The term is not syntactically `dA (index)`: the read is inline and its argument is a
compound term, so HOL's higher-order matcher (a Miller pattern needs the argument to
be a variable) cannot abstract the index function. This is model-to-goal attachment,
not arithmetic. (`REINDEX`, XCII.151, failed for the same reason.)

---

## 3. The naming scheme (`src/tools/arith_derive/positional.rs`)

`StateRoleMap` gains `operand_functions: BTreeMap<String,String>` (array token →
value-function name). When set, `element_read` at the **current** point emits
`dA (index)` instead of the inline read; the entry point is never named (a loop
invariant cannot name the entry state through a value function). Two methods drive
it:

- `operand_function_names()` assigns `dA`, `dB`, `dC`, `dD` to the **source** arrays
  (those with `source_value`), in register order. A destination array is never an
  operand, so it is never named. This is the lemma's own metavariable spelling.
- `operand_function_abbrevs(state)` emits, per source array, exactly

  ```
  ABBREV_TAC `dA = \u:num. val (read (memory :> bytes64 (word_add (word x) (word (8 * (u))))) s3)`
  ```

  with the body being the inline element read at the bound variable `u`, so
  `dA e` beta-reduces to the inline read at `e`.

`PositionalRelation::outer_exit_attachment(plan, roles, exit_state)` clones the role
map at `exit_state`, registers the operand functions, lowers the exit relation over
them, and emits: the `ABBREV_TAC` lines, the restated relation, the inlined
`MEM2BIG` fact (`dA i = bigdigit a i`, from `BIGDIGIT_BIGNUM_FROM_MEMORY`, inlined
because its standalone `ISPECL` fails on the polymorphic state type), the
returned-carry register linkage (`read X0 s3 = read X6 s3`, `val X6/X7 < 2 EXP 64`,
`mem < 2 EXP(64*p)` from `BIGNUM_FROM_MEMORY_BOUND`), and the `BRIDGE_POS`/
`CARRY_TERM` terminal bridge. The exit state is `s3` — the three decoded
instructions from the loop test `pc+0x84` (`cmp`, `b.lo`, `mov x0,x6`).

Sample emitted text (from the `madd` refusal report):

```
(* T11.27.6: name the operand reads as value functions over the exit state so the *)
(*   higher-order matcher of BRIDGE_POS can abstract the index function; ... *)
ABBREV_TAC `dA = \u:num. val (read (memory :> bytes64 (word_add (word x) (word (8 * (u))))) s3)` THEN
ABBREV_TAC `dB = \u:num. val (read (memory :> bytes64 (word_add (word y) (word (8 * (u))))) s3)` THEN
(* the exit relation, restated over the named operands (beta-equal to the invariant): *)
(*   2 EXP (64 * p) * (2 EXP 64*val (read X7 s3) + val (read X6 s3)) + bignum_from_memory(word z,p) s3
     = c + nsum {x9 | x9 < p} (\x9. 2 EXP (64 * x9) * nsum {k | k < (MIN (x9 + 1) m) - ((x9 + 1) - n)}
         (\k. (dA ((((x9 + 1) - n) + k)) * dB ((x9 - (((x9 + 1) - n) + k)))))) *)
(* MEM2BIG (inlined; the standalone ISPECL fails on the polymorphic state type): *)
(*   dA i = bigdigit a i  for  dA i = val(read(memory :> bytes64 (word_add (word x) (word (8*i))))) s3 *)
(* register linkage the returned carry needs: `read X0 s3 = read X6 s3` (the decoded *)
(*   `mov x0,x6`), `val (read X6 s3) < 2 EXP 64`, `val (read X7 s3) < 2 EXP 64`, ... *)
```

The test `the_outer_exit_names_the_operand_reads_for_bridge_pos` pins the naming,
the linkage, `MEM2BIG` and both citations to the outer-exit section.

---

## 4. The tactic sequence that now fires (sealed capture)

The capture is `.bench/xcii155/probe.sh` (stamp3 kernel + genuine prelude + the
XCII.153 library lemmas, upstream `bignum_madd.ml` absent from the load path). It
applies the main candidate, then steps the **first** residual subgoal (the outer
exit, state `s3`). Verbatim status from the probe log:

```
===LEMMA mod_relax OK===
===LEMMA SUM_RECOVER OK===
===STEP abbrev_dA OK===
===STEP abbrev_dB OK===
===STEP rw_eq OK===                       (* s_inline = s_named *)
===STEP rw_eq_prove OK===                 (* GSYM(abbrev)+BETA — inline -> named *)
===STEP rw_re OK===
===STEP rw_re_prove OK===                 (* REINDEX fires on the named operands *)
===STEP rw_diag OK===
===STEP rw_diag_prove OK===               (* GSYM DIAG_TRUNC — pair form *)
===STEP Zbound OK===
===STEP Zbound_prove OK===
===STEP sumA OK===
===STEP sumA_prove OK===                  (* SUM_RECOVER: nsum dA = a *)
===STEP sumB OK===
===STEP sumB_prove OK===                  (* SUM_RECOVER: nsum dB = b *)
===STEP bridge OK===
===STEP bridge_prove OK===                (* BRIDGE_POS fires to its RHS *)
```

The sequence on the exit goal:

```
ABBREV_TAC `dA = \u. val(read(memory :> bytes64 (word_add (word x) (word (8*u))))) s3` THEN
ABBREV_TAC `dB = \u. val(read(memory :> bytes64 (word_add (word y) (word (8*u))))) s3` THEN
(* s_inline = s_named by GSYM abbreviation + BETA, then rewrite the invariant *)
SUBGOAL_THEN `s_inline = s_named` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
  [REWRITE_TAC[GSYM eqA; GSYM eqB; BETA_THM]; ALL_TAC] THEN
(* REINDEX: the diagonal k1-form -> the truncated pair form *)
SUBGOAL_THEN `s_named = t_rhs` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
  [REWRITE_TAC[REINDEX]; ALL_TAC] THEN
(* GSYM DIAG_TRUNC: the truncated pair form -> the k-grouped pair form *)
SUBGOAL_THEN `t_rhs = d_rhs` (fun th -> RULE_ASSUM_TAC(REWRITE_RULE[th])) THENL
  [REWRITE_TAC[GSYM DIAG_TRUNC]; ALL_TAC] THEN
(* MEM2BIG inlined: each operand sum recovers its preserved array value *)
SUBGOAL_THEN `nsum{i<m}(2 EXP(64*i)*dA i) = a` ASSUME_TAC THENL
  [MATCH_MP_TAC (ISPECL [`word x`;`dA`;`m`;`a`;`s3`] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
SUBGOAL_THEN `nsum{j<n}(2 EXP(64*j)*dB j) = b` ASSUME_TAC THENL
  [MATCH_MP_TAC (ISPECL [`word y`;`dB`;`n`;`b`;`s3`] SUM_RECOVER) THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
(* the two library lemmas at the exact goal *)
SUBGOAL_THEN `(d_rhs + c) MOD 2 EXP(64*p) = lowdigits (a*b+c) p` ASSUME_TAC THENL
  [REWRITE_TAC[BRIDGE_POS] THEN ASM_REWRITE_TAC[]; ALL_TAC] THEN
...
```

`REINDEX` and `BRIDGE_POS` firing is the decisive result: **the attachment is no
longer the blocker.** The goal after `BRIDGE_POS` is its right-hand side, verbatim:

```
`lowdigits
 (nsum {i | i < m} (\i. 2 EXP (64 * i) * dA i) *
  nsum {j | j < n} (\j. 2 EXP (64 * j) * dB j) +
  c)
 p =
 lowdigits (a * b + c) p`
```

Two closed helper lemmas are proved in the probe and used above:

- `SUM_RECOVER` — `(d = \u. val(read(memory :> bytes64(word_add ptr (word(8*u))))) s)
  /\ read(memory :> bytes(ptr,8*k)) s = v ==> nsum{i<k}(B^i*d i) = v`. This is
  `MEM2BIG` inlined: `BIGNUM_FROM_MEMORY` + `GSYM BIGNUM_FROM_MEMORY_BYTES`, no
  standalone `ISPECL` of the polymorphic `BIGDIGIT_BIGNUM_FROM_MEMORY`.
- `mod_relax` — `Z < B ==> Z = (B*V + Z) MOD B` (from `MOD_MULT_ADD` + `MOD_LT`).

---

## 5. The outcome, honestly

### 5.1 The outer exit is not fully closed

**Conjunct 2 (`m+n<=p ==> 2 EXP(64*p)*val(read X0 s3) + mem = a*b+c`) cannot be
discharged from the residual hypotheses.** The captured exit has **no equation for
`read X0 s3`**: hypothesis 28 only frames it (`MAYCHANGE [PC; NF; ZF; CF; VF; events;
X0] s0 s3`), and there is no `read X0 s3 = read X6 s3`. The candidate's exit branch
runs `ARM_SIM_TAC BIGNUM_MADD_EXEC (1--3)` (cmp, `b.lo`, `mov x0,x6`); `ARM_STEPS_TAC`
calls `DISCARD_OLDSTATE_TAC` after each step, and the `mov` result
`read X0 s3 = read X6 s2` mentions the old state `s2`, so it is discarded before the
goal is closed. The returned-carry conjunct therefore still needs the linkage the
ticket names — `read X0 = read X6`, `val X6/X7 < B`, `mem < N` — to be *captured*
in the candidate (e.g. ghost-capture `X6` between the `b.lo` and the `mov`), not just
emitted as text.

**Conjunct 1** is reduced to `lowdigits(nsum dA * nsum dB + c) p = lowdigits(a*b+c) p`
(§4). The pieces are now available (`BRIDGE_POS`, `SUM_RECOVER`, `mod_relax`,
`Zbound`), but the probe's subgoal bookkeeping did not yet assemble them into a
single closing `THEN`-chain: after the early `SUBGOAL_THEN … ASSUME_TAC` steps the
capture's focus drifts between the exit and the inner-bundle subgoal, so `sumB`/the
`BRIDGE_POS` RHS were proved on a goal whose hypotheses did not carry both operand
sums. This is tactic scheduling, not mathematics.

### 5.2 What this run establishes

- The **naming fix works**: with `dA`/`dB` named over `s3`, `REINDEX` and
  `BRIDGE_POS` match and fire on the real exit subgoal (`rw_re_prove`,
  `bridge_prove` above). The XCII.151/154 "lemma mismatch" is gone.
- The **emitter restates the relation over named operands**, carries the inlined
  `MEM2BIG`, and carries the returned-carry linkage, all pinned by a test.
- `SUM_RECOVER` and `mod_relax` are proved; the operand-sum reduction
  `nsum dA = a`, `nsum dB = b` succeeds when it lands on a goal carrying the
  abbreviation and the two array facts.

### 5.3 Why nothing was weakened

`BRIDGE_POS`, `CARRY_TERM`, `DIAG_TRUNC`, `REINDEX`, `SUM_RECOVER` and `mod_relax`
are used as stated. The relation is only *renamed* (beta-equal), never altered. No
premise was dropped and no lemma statement changed.

---

## 6. Six anchors byte-identical

Re-emitted from this tree with `target/debug/emit` / `emit_x86` (capped, one process
at a time):

```
$ sha256sum /tmp/anchors155/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt
```

All six match the published identities exactly. (The change is confined to the
`madd` outer-exit emission; the add/sub anchors never enter it, and the operand
naming only activates when `operand_functions` is populated.)

---

## 7. Tests, clippy, ledger

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
cap.sh: group=3020589 rc=0 sampled_group_peak_rss_kb=2046788 max_process_vmhwm_kb=1060864
```

`test result: ok` appears for **104** test binaries/suites; no failure. The new test
`the_outer_exit_names_the_operand_reads_for_bridge_pos` passes; the ledger suite is
green (ledger untouched at **253**).

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.22s
cap.sh: group=3019856 rc=0 sampled_group_peak_rss_kb=2137900 max_process_vmhwm_kb=632968

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 600 8G -- \
    cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Final diff:

```
$ git --no-pager diff --stat
 src/tools/arith_derive/positional.rs | 188 +++++++++++++++++++++++++++++++++++++-----
 tests/tools_arith_derive.rs          |  71 +++++++++++++++++++++++++++++++++++
 2 files changed, 242 insertions(+), 17 deletions(-)
```

---

## 8. What this does **not** prove

- **The `madd` close is still open.** `emit --mode answer` refuses (`rc=1`, no
  `answer.txt`); no evaluator run, no judge `OK`. Both `madd` rows stay `superseded`;
  the ledger is untouched at 253.
- **Conjunct 2 of the outer exit needs the returned-carry linkage captured by the
  exit simulation**, not only emitted. The exact present goal (verbatim from the
  residual) is:

  ```
  `read (memory :> bytes (word z,8 * p)) s3 = lowdigits (a * b + c) p /\
   (m + n <= p
    ==> 2 EXP (64 * p) * val (read X0 s3) +
        read (memory :> bytes (word z,8 * p)) s3 =
        a * b + c)`
  ```

  with no `read X0 s3` value among its hypotheses.
- **Conjunct 1** is reduced, not closed: the residual is the `BRIDGE_POS` RHS
  (§4), and assembling it is tactic scheduling.
- **Scope.** ARM `madd`, base `B = 2^64`. The x86 transfer (T11.26.2) and the family
  reuse (T11.27.7) are untouched.

---

## 9. Reproduce

```
$ free -g
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 8G -- cargo build --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 8G -- \
    cargo test --offline --test tools_arith_derive \
    the_outer_exit_names_the_operand_reads_for_bridge_pos -- --exact
$ LEMMAS=$PWD/.bench/xcii155/madd_lemmas.ml MEMCAP=3G \
    tools/cap.sh --timeout 1400 3G -- \
    .bench/xcii155/probe.sh .bench/xcii151/cand_reindex.txt pb   # STEP … OK / exact goal
$ sha256sum /tmp/anchors155/*.txt
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 2400 8G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 8G -- \
    cargo clippy --offline --all-targets -- -D warnings
```

The capture artefacts (`.bench/xcii155/**`, `.bench/xcii151/**`) are git-ignored;
`tools/mul_forms_check.ml` already carries the `BRIDGE_POS`/`CARRY_TERM`/`DIAG_TRUNC`
statements the probe re-loads.
