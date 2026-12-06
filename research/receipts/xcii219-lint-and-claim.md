# xcii.219 — the fail-open lint (T11.42.6) and the qualified solver claim (T11.42.8)

Date: 2026-12-06
Branch: `staging` (working tree only; no commit, no push)

## What this receipt covers

Two review items:

**A (T11.42.6)** — `TRY` is fail-open. P1's failure in the `madd` carrier was
hidden behind `TRY`; a reviewer counts it as the seventh masked failure. A new
textual lint (`src/tools/fail_open.rs`) puts `TRY` in the same class as
`with _ -> ()` and `|| true`. The emitter is **not** rewritten this cycle: the
lint reports, and the actual inventory is pinned below. Every unlabelled `TRY`
is listed as follow-up, not silently fixed.

**B (T11.42.8)** — the solver's completeness claim is qualified.
`src/tools/arith_derive/solve.rs` sets free variables to zero during
back-substitution, so it is an **exact solver with a stronger elimination
fallback and certified inconsistency detection**, not complete over arbitrary
`Z[B]` systems. The module docs and `solve_complete` say so, the existing
receipt `research/receipts/xcii183-solver-completeness.md` carries an
append-only dated note, and the `2x + y = 1` outcome is recorded.

## The lint and its rules

`src/tools/fail_open.rs`, exported from `src/tools/mod.rs`:

```rust
pub enum FailOpenKind { Try, FailTac, SilentCatch, ShellOrTrue }
pub struct FailOpen { pub kind: FailOpenKind, pub context: String, pub line: usize }
pub fn scan_hol(text: &str) -> Vec<FailOpen>;      // TRY, FAIL_TAC, "with _ -> ()"
pub fn scan_shell(text: &str) -> Vec<FailOpen>;    // "|| true", "with _ -> ()"
pub struct LintReport { pub occurrences: Vec<FailOpen>, pub allowed: Vec<FailOpen>, pub violations: Vec<FailOpen> }
pub fn lint_hol(text: &str) -> LintReport;
pub fn lint_shell(text: &str) -> LintReport;
```

Documented rules:

* `FAIL_TAC` and `with _ -> ()` are **always** violations.
* A `TRY` is a violation **unless** its context carries a recorded marker that
  the failure it would hide is an observable residual: a `premise identity:`
  comment, a `carrier construction:` comment, or a
  `lifted` / `construction = discovered` marker. The check reads the tactic the
  `TRY` guards (its balanced parenthesised argument) and the contiguous
  comment(s) immediately before it. If neither records a marker it is a
  violation. The reading is conservative: a `TRY` nested *inside* a labelled
  premise but not itself labelled is reported — that is exactly the defect the
  lint exists to surface.
* The scan is textual, not a parser. Words inside `(* ... *)` comments are prose
  and are ignored (so a comment that merely mentions `TRY` is not counted).

## The madd inventory (pinned, not zeroed)

`tests/xcii219_fail_open.rs::the_madd_emitted_tactic_is_linted_and_the_count_is_recorded`
renders `inner_padown_close` on the real decoded `madd` slice (the fixture from
`tests/xcii213_body_conjuncts.rs`) and lints it. Actual output:

```text
MADD_INVENTORY occurrences=19 allowed=8 violations=11
MADD_VIOLATION line=12 kind=Try context=…S_LS_STATE] THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[ADD_CLAUSES; SUB_REFL] THEN TRY (MATCH_MP_TAC CONSERV_ZERO) THEN ASM_REWRITE_TAC[]); (* non-empty diagonal: the rule's a < b premise holds.  The loo…
MADD_VIOLATION line=15 kind=Try context=…ead X10 s = word p1)) /\ ((read ZF s <=> p1 = 0))` THEN REPEAT CONJ_TAC THENL [ TRY (ASM_ARITH_TAC); TRY ((* premise identity: region=inner-initial rule=Initialisation component=accumulator transition…
MADD_VIOLATION line=15 kind=Try context=…SM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH] THEN REPEAT CONJ_TAC THENL [ TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD] THEN REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN MATCH_MP_TAC EQUAL_FRO…
MADD_VIOLATION line=18 kind=Try context=…NIT_TAC "s0" THEN ARM_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`X7`; `X8`] (1--1) THEN TRY (ABBREV_TAC `Rghost = nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (…
MADD_VIOLATION line=18 kind=Try context=…ITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; NSUM_DELETE] THEN ASM_REWRITE_TAC[] THEN TRY ((fun gl -> let v = fst (dest_exists (snd gl)) in EXISTS_TAC (mk_var ("s1", type_of v)) gl) THEN REPEAT CONJ_TAC THE…
MADD_VIOLATION line=18 kind=Try context=…gl)) in EXISTS_TAC (mk_var ("s1", type_of v)) gl) THEN REPEAT CONJ_TAC THENL [ TRY (MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X6 s1):int64` VAL_BOUND))); TRY (MATCH_ACCEPT_TAC (SYM (I…
MADD_VIOLATION line=18 kind=Try context=…ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X6 s1):int64` VAL_BOUND))); TRY (MATCH_ACCEPT_TAC (SYM (ISPEC `(read X6 s1):int64` WORD_VAL))); TRY (X_GEN_TAC `j:num` THEN STRIP_TAC THEN SUBGOAL_T…
MADD_VIOLATION line=18 kind=Try context=…L_BOUND))); TRY (MATCH_ACCEPT_TAC (SYM (ISPEC `(read X6 s1):int64` WORD_VAL))); TRY (X_GEN_TAC `j:num` THEN STRIP_TAC THEN SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL [ EVERY_ASSUM (fun th -> try…
MADD_VIOLATION line=18 kind=Try context=…e th with _ -> th) THEN ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC); TRY ((fun (asl,w) -> let tm = `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + n…
MADD_VIOLATION line=18 kind=Try context=…bytes64 (word_add (word z) (word (8 * i)))) s1)`] THEN REPEAT CONJ_TAC THENL [ TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0]) THEN REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES] THEN ASM_REWRITE_TAC[ADD_ASSOC…
MADD_VIOLATION line=18 kind=Try context=…TAC[] ; ALL_TAC ] THEN ASM_REWRITE_TAC[ADD_ASSOC]); ASM_REWRITE_TAC[ADD_ASSOC]; TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0]) THEN REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES] THEN ASM_REWRITE_TAC[ADD_ASSOC…
```

The eight allowed sites are the labelled top-level premise wrappers
(`inner-initial`, `inner-body`, `inner-back`, `inner-exit/store-frame`,
`inner-exit/simulation`, `inner-exit/carriers`, `inner-zero`) plus the carrier
construction `TRY` the `(* carrier construction: ... *)` marker precedes.

## Follow-up: the 11 unlabelled `TRY`s (listed, not fixed)

These are the `violations` the lint reports on the real madd tactic. They are
not removed this cycle (the brief says the emitter is out of scope); a future
change should either label each premise or replace the guard.

1. line 12 — `TRY (MATCH_MP_TAC CONSERV_ZERO)`: the zero-trip conservation
   attempt nested inside the labelled `inner-zero` premise.
2. line 15 — `TRY (ASM_ARITH_TAC)`: the bare arithmetic attempt in the PADOWN
   split; it is not a named premise.
3. line 15 — `TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD] ...)`: the body
   accumulator attempt inside the labelled `inner-body` premise. **This is the
   P1-style site T11.42.6 names.**
4. line 18 — `TRY (ABBREV_TAC \`Rghost = ...\`)`: the pointwise ghost remainder
   in the derived exit.
5. line 18 — `TRY ((fun gl -> ... EXISTS_TAC ...) THEN REPEAT CONJ_TAC ...)`:
   the pointwise `BIGNUM_FROM_MEMORY_POINTWISE_FRAME` split.
6. line 18 — `TRY (MATCH_ACCEPT_TAC (... VAL_BOUND))`: pointwise conjunct 1.
7. line 18 — `TRY (MATCH_ACCEPT_TAC (SYM ... WORD_VAL))`: pointwise conjunct 2.
8. line 18 — `TRY (X_GEN_TAC \`j:num\` ... rewind ...)`: the pointwise rewind /
   non-overlap attempt.
9. line 18 — `TRY ((fun (asl,w) -> ... prestore decomposition ...))`: the
   pointwise decomposition.
10. line 18 — `TRY (RULE_ASSUM_TAC(...) ... ASM_REWRITE_TAC[ADD_ASSOC])`: the
    carrier P1 attempt (`A = C + Zi + D`).
11. line 18 — `TRY (RULE_ASSUM_TAC(...) ... ASM_REWRITE_TAC[ADD_ASSOC])`: the
    carrier P3 attempt (the template chain).

The count is pinned in the test (`19 / 8 / 11`), so a change to the emitter that
adds or removes a `TRY` forces this receipt to be updated rather than silently
drifting.

## The solver claim (T11.42.8)

`src/tools/arith_derive/solve.rs` module docs and `solve_complete` now state:
the fraction-free path sets every free variable to zero, so an integral solution
may be missed; the solver is exact, complete on the admitted shape, with
certified inconsistency detection, **not complete over arbitrary `Z[B]`
systems**. The canonical example is `2x + y = 1`.

Actual outcome, from
`tests/xcii219_solver_claim.rs::the_free_variable_zeroing_misses_an_integral_solution`
(columns `2m` and `m`, target `m`, i.e. `2x + y = 1`):

```text
SOLVER_2X_PLUS_Y status=UnsupportedAlgebraicShape path=GreedyThenBareiss coefficients=[] steps=0
```

The test also verifies the integer solution `x = 0, y = 1` by exact replay
(`2*0 + 1*1 = 1`). The append-only note is at the end of
`research/receipts/xcii183-solver-completeness.md`.

## Files changed

`git --no-optional-locks diff --stat` (tracked files; new files are untracked):

```text
 research/receipts/xcii183-solver-completeness.md | 39 +++++++++++++++++++++++++++++++++++++++
 src/tools/arith_derive/solve.rs                  | 32 +++++++++++++++++++++++++++++++-
 src/tools/mod.rs                                 |  1 +
 3 files changed, 71 insertions(+), 1 deletion(-)
```

`git --no-optional-locks diff --numstat` confirms `xcii183-solver-completeness.md` is
append-only (`39  0`):

```text
39	0	research/receipts/xcii183-solver-completeness.md
31	1	src/tools/arith_derive/solve.rs
1	0	src/tools/mod.rs
```

New files:

```text
 src/tools/fail_open.rs
 tests/xcii219_fail_open.rs
 tests/xcii219_solver_claim.rs
 research/receipts/xcii219-lint-and-claim.md
```

`research/receipts/xcii183-solver-completeness.md` is appended to, not edited.

## Resource state

### Before any work

```text
               total        used        free      shared  buff/cache   available
Mem:             125          24          82           0          18         101
Swap:            125          36          88
```

```text
some avg10=0.00 avg60=0.00 avg300=0.00 total=1103614489
full avg10=0.00 avg60=0.00 avg300=0.00 total=1092739465
```

### Pre-flight

```text
mem_guard: available_gb=101 full_avg10=0.00 class=build class_cap_gb=12 recommended_gb=12 chosen_gb=12 verdict=allow reason=ok
```

### After all runs

```text
               total        used        free      shared  buff/cache   available
Mem:             125          22          92           0          11         102
Swap:            125          38          86
```

```text
some avg10=0.19 avg60=0.49 avg300=0.33 total=1105827919
full avg10=0.19 avg60=0.48 avg300=0.31 total=1094813990
```

```text
/dev/nvme1n1p1  1.3T  1.1T  150G  89% /mnt/1tb_kingston
```

## Commands and verbatim output

Every build/test command ran through `tools/cap.sh 12G`, one at a time. All
`cap.sh: group=...` lines are recorded below, including the two probe runs and
the doc-check run that failed before the documentation phrase was kept on one
line (for honesty).

### Probe 1 — madd inventory, before comment-awareness (measured, not guessed)

```text
 MADD_INVENTORY occurrences=20 allowed=8 violations=12
 ...
 test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.00s
cap.sh: group=2320788 rc=101 sampled_group_peak_rss_kb=3579828 max_process_vmhwm_kb=3152480
```

### Probe 2 — after ignoring `TRY` inside `(* ... *)` comments

```text
MADD_INVENTORY occurrences=19 allowed=8 violations=11
...
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
cap.sh: group=2323599 rc=101 sampled_group_peak_rss_kb=6944696 max_process_vmhwm_kb=2823732
```

### Solver claim test, before the doc phrase was unwrapped

```text
SOLVER_2X_PLUS_Y status=UnsupportedAlgebraicShape path=GreedyThenBareiss coefficients=[] steps=0
test the_free_variable_zeroing_misses_an_integral_solution ... ok
test the_documentation_carries_the_completeness_qualification ... FAILED
test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2329326 rc=101 sampled_group_peak_rss_kb=2589600 max_process_vmhwm_kb=2611644
```

### Both new integration tests (before the matcher hardening)

```text
tools/cap.sh 12G -- cargo test --offline --test xcii219_solver_claim --test xcii219_fail_open
    Finished `test` profile [optimized + debuginfo] target(s) in 13.64s

     Running tests/xcii219_fail_open.rs (target/debug/deps/xcii219_fail_open-4067ae6729982fbe)
running 5 tests
test a_bare_try_is_a_violation ... ok
test fail_tac_and_silent_catch_are_always_violations ... ok
test a_try_inside_a_labelled_premise_is_allowed_and_recorded ... ok
test shell_or_true_is_reported ... ok
test the_madd_emitted_tactic_is_linted_and_the_count_is_recorded ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/xcii219_solver_claim.rs (target/debug/deps/xcii219_solver_claim-e1702cd7913ffd5c)
running 2 tests
test the_documentation_carries_the_completeness_qualification ... ok
test the_free_variable_zeroing_misses_an_integral_solution ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=2331760 rc=0 sampled_group_peak_rss_kb=4131664 max_process_vmhwm_kb=1017352
```

### The madd inventory, captured verbosely (final)

```text
tools/cap.sh 12G -- cargo test --offline --test xcii219_fail_open -- --nocapture the_madd_emitted_tactic_is_linted_and_the_count_is_recorded
MADD_INVENTORY occurrences=19 allowed=8 violations=11
... (the 11 MADD_VIOLATION lines quoted in "The madd inventory" above) ...
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
cap.sh: group=2336669 rc=0 sampled_group_peak_rss_kb=26828 max_process_vmhwm_kb=26828
```

### Full suite: `cargo test --offline`

The full log is `.bench/xcii219-test.log` (git-ignored). Summary lines:

```text
test result: ok. 446 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.00s
```

```text
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.54s
```

Counts from the log:

```text
$ grep -c 'FAILED' .bench/xcii219-test.log
0
$ grep -c 'test result: ok' .bench/xcii219-test.log
146
```

The first full run's cap line:

```text
cap.sh: group=2336779 rc=0 sampled_group_peak_rss_kb=10167428 max_process_vmhwm_kb=1750612
```

### `cargo clippy --offline --all-targets -- -D warnings`

```text
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 13.97s
cap.sh: group=2360476 rc=0 sampled_group_peak_rss_kb=2243968 max_process_vmhwm_kb=1124112
```

### Re-validation after hardening the parenthesis matcher (final)

After making the balanced-argument matcher skip parentheses inside `(* ... *)`
comments, the new tests, the full suite and clippy were re-run. Counts are
unchanged.

```text
tools/cap.sh 12G -- cargo test --offline --test xcii219_fail_open --test xcii219_solver_claim
running 5 tests
... all ok ...
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 2 tests
... all ok ...
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2391926 rc=0 sampled_group_peak_rss_kb=24964 max_process_vmhwm_kb=24964
```

```text
tools/cap.sh 12G -- cargo test --offline
grep -c 'FAILED' .bench/xcii219-test.log -> 0
grep -c 'test result: ok' .bench/xcii219-test.log -> 146
cap.sh: group=2367148 rc=0 sampled_group_peak_rss_kb=9523492 max_process_vmhwm_kb=861708
```

```text
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.29s
cap.sh: group=2390874 rc=0 sampled_group_peak_rss_kb=1894248 max_process_vmhwm_kb=722912
```

(The full-suite cap line above is the re-validation run; the earlier full run's
line was `cap.sh: group=2336779 rc=0 sampled_group_peak_rss_kb=10167428 max_process_vmhwm_kb=1750612`.)

### Format

The new/changed files are rustfmt-clean; the pre-existing tree is not
rustfmt-normalized, so `rustfmt --check` was scoped to the touched files:

```text
$ rustfmt --check --edition 2021 src/tools/fail_open.rs src/tools/arith_derive/solve.rs tests/xcii219_fail_open.rs tests/xcii219_solver_claim.rs
rustfmt: my files clean
```

## Not done / scoped out

* `src/tools/emit.rs` was **not** edited; the emitter still emits the 11
  unlabelled `TRY`s. They are listed above as follow-up.
* `src/tools/arith_derive/*` other than the `solve.rs` documentation was not
  touched; the solver behaviour is unchanged.
* `tests/capture_outcome.rs`, `coverage.csv`, `TODO.md`, HOL sources and
  `.bench/s2n-bignum-bench` were not touched.
* No commit, no push.
