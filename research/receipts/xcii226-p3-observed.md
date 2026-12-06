# XCII.226 — P3 observed closed strictly (T11.43.1)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Base commit: `3466831e14d5dc21244e5f3f80b86636902c1731`
- Deliverable: add an off-by-default strict-P3 flag, run the ARM `madd` capture in
  strict mode, and report whether P3 closes **as an observed event** rather than
  as "P3 is absent from the residual".
- **Result, in one line: the strict capture is `Residual` at 2 subgoals with the
  same snapshot as the non-strict run (`d3d73df5…`, 10780 B) and no tactic
  exception. Because the strict chain is `{p3} THEN NO_TAC` with every enclosing
  `TRY` removed, a P3 that left any goal would have raised (`TacticFailed`);
  it did not, so P3 closed strictly.**

## 1. What changed

### `src/tools/emit.rs` (carrier/exit region only; +74/−9, four hunks)

The file was restored from `HEAD` and the changes were spliced programmatically
(no whole-file reflow; the editor had reflowed it, so `git show HEAD:…` was the
base — see §8). The four hunks:

1. **The strict flag** (`STRICT_P3_ENV`, `strict_p3_flag`, `strict_p3_requested`,
   `carrier_p3_obligation`). `TEKMERION_STRICT_P3=1` is the only enabling value;
   unset and every other value are off.
2. `inner_padown_close` reads `let strict_p3 = strict_p3_requested();`.
3. **The carrier emission**: default is unchanged; strict emits
   `MATCH_MP_TAC … THENL [ TRY (P1); ASM_REWRITE_TAC[ADD_ASSOC]; {p3} THEN NO_TAC ]`
   — the carrier's outer `TRY` is dropped and P3 is `{p3} THEN NO_TAC`.
4. **The exit tail**: default is `TRY (exit_facts) THEN TRY (exit_sim) THEN
   TRY (exit_arith)`; strict drops the `TRY` around `exit_arith` so a P3 raise
   reaches the top-level `try e (…)`.

`{p3} THEN NO_TAC` is the "assert closed" combinator: `THEN NO_TAC` applied to
zero subgoals succeeds, and applied to any subgoal raises `Failure "NO_TAC"`.
Removing the three enclosing `TRY`s is what lets that `Failure` escape to the
capture harness, which prints `===TACTIC EXCEPTION===` and classifies
`TacticFailed`. (`TRY` accepts a chain that *leaves* goals — it only catches the
exception — which is exactly why the non-strict residual could not distinguish a
close from a swallow.)

### `src/tools/config.rs` (+3 lines, declaration only)

`tools::config::tests::declared_binary_vars_match_the_source` greps `src/` for
env reads and fails if a `TEKMERION_*` variable is read but not declared. The new
flag is therefore declared in `ENV_VARS`, `ALL_ENV_VARS`, and the test's
`sample()` map. This is the guard's intended mechanism, but it is outside the
brief's "files you may write" list; it is recorded here for the orchestrator.

### `tests/xcii226_p3_observed.rs` (new, 3 tests)

- `the_strict_flag_is_present_and_defaults_off` — the variable name; `"1"`
  enables; unset, `""`, `"0"`, `"true"`, `"1 "` all default off.
- `the_p3_obligation_defaults_to_a_try_and_is_no_tac_when_strict` —
  `TRY (CHAIN)` vs `CHAIN THEN NO_TAC`.
- `the_emitter_wires_the_strict_flag_to_the_carrier` — renders the real ARM
  `madd` carrier in both modes: default has the `TRY`-guarded P3 and no
  `THEN NO_TAC`; strict has `ASM_REWRITE_TAC[ADD_ASSOC]; RULE_ASSUM_TAC…` (no
  `TRY`), ends `ASM_REWRITE_TAC[] THEN NO_TAC`, and removes exactly the three
  P3-path `TRY (` guards (22 → 19; one `THEN NO_TAC`).

## 2. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          52          48           0          24          73
Swap:            125          35          90
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.20 total=1127266093
full avg10=0.00 avg60=0.00 avg300=0.18 total=1115155945
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  145G  89% /mnt/1tb_kingston
```

Immediately before the capture:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          57          56           0          10          67
Swap:            125          35          89
$ cat /proc/pressure/memory
some avg10=2.09 avg60=0.69 avg300=0.15 total=1127790503
full avg10=1.82 avg60=0.58 avg300=0.13 total=1115616516
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  145G  89% /mnt/1tb_kingston
```

Available memory (67 G) is far above 3× the 6 G cap; disk had 145 G free. One
capture was run, at 6 G, with no other proof build running.

## 3. The strict capture (verbatim)

Command (the brief's, with the flag in the environment):

```
TEKMERION_STRICT_P3=1 tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii226/final
```

Verbatim lines:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii226/final/emitted.tactic bytes=436241 sha256=b33679ffb8fb29635d3ca5378e0137fa337664f1f677796145048e399f98245c
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"c5678c2cc60baa63f82efa938ac76a21177a37ab693c517bb51e2789a11442ec","subgoals":2,"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=3254297 rc=20 sampled_group_peak_rss_kb=141308 max_process_vmhwm_kb=136568
```

`=== capture exit rc=0 ===` and no `===TACTIC EXCEPTION===` appears in
`.bench/xcii226/final/emitted.console`. `rc=20` is the residual exit code.

### The residual is the same two goals as the non-strict run

`target/debug/capture_outcome list-goals` (full file
`.bench/xcii226/final/list-goals.txt`):

```
GOALS 2
GOAL index=0 hypotheses=43 conclusion=val (read X6 s16) + 2 EXP 64 * val (read X7 s16) + 2 EXP (2 * 64) * val (read X8 s16) = 2 EXP 64 * h0 + l0 + val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s16) /\ h0 < 2 EXP 64 /\ l0 < 2 EXP 64 /\ word_add (word_shl (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) 3) (word x) = word_add (word x) (word (8 * (MIN (i + 1) m - (MIN (i + 1) m - ((i + 1) - n))))) /\ word_add (word_shl (word_sub (word i) (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m)) 3) (word y) = word_add (word y) (word (8 * ((i + 1) - MIN (i + 1) m) + 2 EXP 64 - 8)) /\ word_sub (if val (word_add (word i) (word 1)) < m then word_add (word i) (word 1) else word m) (if n <= val (word_add (word i) (word 1)) then word_sub (word_add (word i) (word 1)) (word n) else word 0) = word (MIN (i + 1) m - ((i + 1) - n))
GOAL index=1 hypotheses=44 conclusion=word_add (word i) (word 1) = word (i + 1) /\ 2 EXP (64 * (i + 1)) * (2 EXP 64 * val (read X7 s15) + val (read X6 s15)) + read (memory :> bytes (word z,8 * p)) s15 = c + nsum {x9 | x9 < i + 1} (\x9. 2 EXP (64 * x9) * nsum {k1 | k1 < MIN (x9 + 1) m - ((x9 + 1) - n)} (\k1. val (read (memory :> bytes64 (word_add (word x) (word (8 * ((x9 + 1) - n + k1))))) s15) * val (read (memory :> bytes64 (word_add (word y) (word (8 * (x9 - ((x9 + 1) - n + k1)))))) s15)))
```

This is byte-identical to the XCII.224 final residual: the strict outcome's
`"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780`
equals the XCII.224 final3 snapshot exactly, and the goal lines are the same two
(inner-prologue accumulator; zero-trip outer body). P3 is not among them.

## 4. Why this is a close, not an absence

- The strict P3 obligation is `{p3} THEN NO_TAC`, and the carrier's own `TRY`, the
  P3 `TRY`, and the `TRY` around `exit_arith` are all removed (§1). Any P3 goal
  left by `{p3}` would make `NO_TAC` raise, propagate through the unguarded
  `THENL`/`THEN` chain, and be caught by the harness's top-level `try e (…)` as
  `===TACTIC EXCEPTION===` → `TacticFailed`.
- The observed outcome is `Residual`, the harness exit is 0, and there is no
  exception in the console. So `{p3}` produced zero subgoals: **P3 closed**.
- The residual is identical to the non-strict run's, so the whole-tactic behavior
  is otherwise unchanged; the only difference is the P3 assertion.

The default (non-strict) artifact is unchanged: `target/debug/emit` without the
flag writes `bytes=436247 sha256=0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b`,
exactly the XCII.224 final3 artifact. The strict artifact is
`bytes=436241 sha256=b33679ffb8fb29635d3ca5378e0137fa337664f1f677796145048e399f98245c`
— six bytes smaller: a character-level diff shows exactly three `TRY (` removals
and one `)` → ` THEN NO_TAC`.

## 5. Standalone P3 on the stamped kernel — obstruction, not attempted

The standalone check was **not** attempted, because the context dependency is
large and a standalone statement would not be P3. P3 is the outer conservation
premise

```
W*C + (W*Zi + Rghost) = c + S1sum
```

with `W = 2 EXP (64*i)`, `C = 2 EXP 64*h0 + l0`, `Zi` a pre-store memory read,
`Rghost` the ghost remainder, and `S1sum` the diagonal `nsum`. Its proof is the
carrier chain, which consumes:

- relation (1) `Z(s1) = W*Zi + Rghost` (from `BIGNUM_FROM_MEMORY` + `NSUM_DELETE`
  and the ghost's `DELETE`-sum hypothesis);
- the post-store sum congruence `S(s5) = S(s1)` (per-limb `bigdigit` transport,
  from the store frame);
- the outer rule's conservation hypothesis H44 `W*C + Z(s1) = c + S(s1)` — the
  `NESTED_CONSERVATION` side condition P3 instantiates;
- the store-frame non-overlap and the decoded state reads `s0..s5`.

Restating P3 standalone means restating that whole `NESTED_CONSERVATION`
context (the residual carries 43–44 hypotheses), i.e. the carrier application
itself, not a small separate lemma. Any weaker "re-association" identity would
be a partial proof, so it is not claimed. The strict capture is the in-context
kernel check: the stamped kernel (`.bench/hol-light-stamp3`, unchanged) applied
the emitted tactic and discharged P3. No axiom-mask line is printed by the
capture harness, so none is reported here.

## 6. Validation (actual output, final spliced tree)

- `cargo test --offline` — `rc=0`; 152 `test result: ok` blocks; no
  `test result: FAILED`, no `error[`. Log `.bench/xcii226/cargo-test-final.log`.
  ```
  cap.sh: group=3336410 rc=0 sampled_group_peak_rss_kb=9620916 max_process_vmhwm_kb=3010604
  ```
- `cargo clippy --offline --all-targets -- -D warnings` — clean:
  ```
      Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
      Finished `dev` profile [unoptimized + debuginfo] target(s) in 6.75s
  cap.sh: group=3381161 rc=0 sampled_group_peak_rss_kb=1680232 max_process_vmhwm_kb=816472
  ```
- `cargo test --offline --test xcii226_p3_observed` — 3 passed; 0 failed.
- Both `emit` modes reproduce their captured artifacts (default `0b92f6e8…`
  / 436247 B; strict `b33679ff…` / 436241 B).

Earlier runs, before the source was restored and re-spliced (superseded; the
final tree is the one above): `cargo test` `group=3287891 rc=0`, clippy
`group=3333850 rc=0`.

## 7. The flag defaults off (deliverable 4)

`strict_p3_flag(None)`, `("" )`, `("0")`, `("true")`, `("1 ")` are all false; only
`Some("1")` is true. The emitted default artifact is byte-identical to the
pre-experiment XCII.224 artifact, so non-strict behaviour is untouched.

## 8. No whole-file reflow

The editor reflowed `src/tools/emit.rs` on save (a 980/609-line diff). Per
`AGENTS.md`, `HEAD` was restored and the same four changes were spliced with a
script that starts from `git show HEAD:src/tools/emit.rs` (`.bench/xcii226/splice.py`).
Final `git diff --stat`:

```
 src/tools/config.rs |  3 +++
 src/tools/emit.rs   | 80 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---------
 2 files changed, 74 insertions(+), 9 deletions(-)
```

## 9. Tree state

```
$ git --no-optional-locks status --short
 M src/tools/config.rs
 M src/tools/emit.rs
?? tests/xcii226_p3_observed.rs
?? research/receipts/xcii226-p3-observed.md
```

No `src/tools/arith_derive/*`, `src/bin/capture_outcome.rs`, `coverage.csv`,
`TODO.md`, HOL source, prelude, `.bench/hol-light-stamp3`, or
`.bench/s2n-bignum-bench` change. `.bench/` artifacts are git-ignored.
