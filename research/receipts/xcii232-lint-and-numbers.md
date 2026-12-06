# XCII.232 — the fail-open lint gate on the evidence path, and the XCII.222 number reconciliation (T11.43.5 / T11.43.6 / T11.43.0.1)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- **Result, in one line: the lint now fails closed on empty/unreadable input, is
  gated over the four evidence-path files (3 occurrences, all annotated with an
  inline reason, 0 unresolved violations), the XCII.222 byte counts are corrected
  to artifact `421091 B` / snapshot `34676 B` append-only (the commit message's
  `418899` / `36195` are wrong; its SHAs are right), and the XCII.216 test count
  is mechanically `5`, not the `4` a commit message cited.  The `madd` emitter
  inventory is `21` `TRY`s, `8` allowed, `13` reported — the brief's `19/8/11` is
  the pre-XCII.221 emission — and no `TRY` was fixed, so no re-capture was made.**

## 1. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          44          58           0          23          80
Swap:            125          62          63
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.04 total=1141308754
full avg10=0.00 avg60=0.00 avg300=0.03 total=1128547363
```

Immediately before the full suite:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          44          58           0          23          81
Swap:            125          63          61
$ cat /proc/pressure/memory
some avg10=0.03 avg60=0.75 avg300=0.37 total=1142919206
full avg10=0.03 avg60=0.73 avg300=0.36 total=1130130071
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  135G  90% /mnt/1tb_kingston
```

Available memory (80–81 G) is above 3× the 12 G cap; disk had 135 G free.  Every
command that could allocate more than a couple of GB went through `tools/cap.sh`,
one at a time.  The `cap.sh` summary lines, verbatim, in order:

```
cap.sh: group=3749198 rc=0 sampled_group_peak_rss_kb=24148 max_process_vmhwm_kb=24148
cap.sh: group=3750072 rc=101 sampled_group_peak_rss_kb=1226300 max_process_vmhwm_kb=1198852
cap.sh: group=3750357 rc=0 sampled_group_peak_rss_kb=4160136 max_process_vmhwm_kb=3211672
cap.sh: group=3755647 rc=0 sampled_group_peak_rss_kb=154744 max_process_vmhwm_kb=157984
cap.sh: group=3755742 rc=101 sampled_group_peak_rss_kb=2139920 max_process_vmhwm_kb=1111700
cap.sh: group=3758633 rc=0 sampled_group_peak_rss_kb=2989292 max_process_vmhwm_kb=1129304
cap.sh: group=3759684 rc=0 sampled_group_peak_rss_kb=1749124 max_process_vmhwm_kb=1973768
cap.sh: group=3760290 rc=0 sampled_group_peak_rss_kb=10284484 max_process_vmhwm_kb=2638612
```

The two `rc=101` lines are compile/lint failures during development, not caps:
the first is a closure-signature error in the new code, the second is the
`clippy::question_mark` diagnostic fixed in §2.  No cap fired (`max_process_vmhwm_kb`
is the highest per-process high-water mark; the full suite's 10.28 GB is the
sampled *group* peak of parallel test binaries, still under 12 G).

## 2. Deliverable A — the lint gate (T11.43.5)

### 2.1 `src/tools/fail_open.rs`

- `FailOpenKind` gains `EmptyInput`.  `lint_hol("")`, `lint_shell(" \n\t")`,
  `scan_hol`/`scan_shell` on empty input, and `lint_tree` over an empty path list
  all yield exactly one `EmptyInput` **violation**; `LintReport::is_clean()` is
  false for every one of them.  A file that cannot be read is classified the
  same way, so a missing evidence file can never pass vacuously.
- `FailOpen` gains `file: Option<String>` and `allowance: Option<String>`.
- `scan_tree(paths: &[&str]) -> Vec<FailOpen>` scans files and returns every
  occurrence with `file` attribution.  `lint_tree(paths)` returns the merged
  `LintReport`.  The scanner is chosen by extension: `.ml` → HOL, `.sh`/`.bash`
  → shell, `.rs` → Rust.  An unknown extension is read as shell text (the
  conservative choice).
- Shell allowance: a `|| true` or embedded `with _ -> ()` is allowed **only**
  when the same line contains `# allow-fail-open: <non-empty reason>`.  An empty
  reason, an absent marker, or any other comment is a violation.
- HOL allowance is unchanged: the `premise identity` / `carrier construction` /
  `construction = discovered` / `lifted` markers.  The allowance string records
  which marker applied.
- Rust: `//` and nested `/* … */` comments are prose (as HOL `(* … *)` already
  are), and `|| true` in Rust is a closure, not a discarded exit status.  The two
  `with _ -> ()` spellings in `src/bin/capture_outcome.rs` are both `///` prose
  (lines 115 and 835) and are not sites; a live silent catch would still be
  reported.

### 2.2 The evidence path

`tools/capture_emitted.sh`, `tools/residual_capture.sh`,
`tools/sealed_capture.sh`, `src/bin/capture_outcome.rs` are gated by
`tests/xcii232_lint_gate.rs`.  Each real occurrence carries a non-empty inline
reason; the test output is verbatim:

```
EVIDENCE_ALLOWED /mnt/1tb_kingston/Tekmerion/tools/capture_emitted.sh:210 ShellOrTrue reason=grep exit 1 means "no unhashed lines"; the manifest rc (0/4/5) already classified the closure, and a real manifest failure exits above
EVIDENCE_ALLOWED /mnt/1tb_kingston/Tekmerion/tools/residual_capture.sh:162 SilentCatch reason=the handler only suppresses the goal printer when the stack is unreadable; capture_outcome classifies a missing residual block as Unobservable, never as a zero residual
EVIDENCE_ALLOWED /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh:363 SilentCatch reason=the handler only suppresses the goal printer when the stack is unreadable; capture_outcome classifies a missing residual block as Unobservable, never as a zero residual
EVIDENCE_INVENTORY occurrences=3 allowed=3 violations=0
```

The three annotations are comment-only and behaviour-neutral; `bash -n` passes on
all three drivers.  They are listed under "Files changed" because they are
outside the brief's original writable-file list but are required by deliverable
A's "fix or annotate each occurrence".

The gate is not a blanket allowance:

- the test asserts `occurrences == allowed + violations` and that every site has
  a file;
- every allowed site must have a non-empty `allowance`;
- any unresolved violation fails the test;
- the exact `(file, line, kind)` inventory is pinned, so adding/removing an
  annotation or a site is a reviewed change;
- a synthetic tree with a bare `|| true`, an empty file, a whitespace-only file,
  and a missing file is asserted to produce a `ShellOrTrue` violation plus three
  `EmptyInput` violations.

Command and result:

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii232_lint_gate -- --nocapture
running 6 tests
test a_shell_allowance_needs_a_nonempty_inline_reason ... ok
test empty_and_whitespace_only_input_fail_closed ... ok
test scan_tree_attributes_files_and_fails_closed_on_empty_or_missing_input ... ok
test the_evidence_path_is_gated_on_allowed_with_reason_or_reported ... ok
test check_claims_pins_the_xcii216_true_count_of_five ... ok
test check_claims_accepts_the_true_count_and_rejects_a_wrong_one ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=3750357 rc=0 sampled_group_peak_rss_kb=4160136 max_process_vmhwm_kb=3211672
```

### 2.3 The `madd` inventory after the change

`src/tools/emit.rs` was **not** changed, so no re-capture was needed or made.
The existing pin `tests/xcii219_fail_open.rs` still passes unmodified, and the
inventory is unchanged from it:

```
MADD_INVENTORY occurrences=21 allowed=8 violations=13
```

This reconciles the brief's `19` occurrences / `8` allowed / `11` reported: that
was the XCII.220-era emission.  XCII.221 added the keep-step accumulate guard and
the memory-preservation `TRY` (recorded in
`research/receipts/xcii221-reindex.md`), so the tree has carried `21/8/13` since
XCII.221.  The 13 reported `TRY`s, with the lint's exact bounded context, are:

```
MADD_VIOLATION line=14 kind=Try context=(if aflag then TRY(ACCUMULATE_ARITH_TAC s THEN CLARIFY_TAC) else ALL_TAC) in
MADD_VIOLATION line=39 kind=Try context=…L_STATE_TAC THEN ASM_REWRITE_TAC[] THEN REWRITE_TAC[ADD_CLAUSES; SUB_REFL] THEN TRY (MATCH_MP_TAC CONSERV_ZERO) THEN ASM_REWRITE_TAC[]); (* non-empty diagonal: the rule's a < b premise holds.  The loo…
MADD_VIOLATION line=42 kind=Try context=…ead X10 s = word p1)) /\ ((read ZF s <=> p1 = 0))` THEN REPEAT CONJ_TAC THENL [ TRY (ASM_ARITH_TAC); TRY ((* premise identity: region=inner-initial rule=Initialisation component=accumulator transition…
MADD_VIOLATION line=66 kind=Try context=…`; `X8`] THEN ARM_VACCSTEP_KEEP_TAC BIGNUM_MADD_EXEC false "s8" [`memory`] THEN TRY(SUBGOAL_THEN `read memory s8 = read memory s1` ASSUME_TAC THENL [ ASM_REWRITE_TAC[]; ALL_TAC ] THEN SUBGOAL_THEN `!a…
MADD_VIOLATION line=66 kind=Try context=…SM_SIMP_TAC[WORD_SUB; VAL_WORD; VAL_WORD_1; ARITH] THEN REPEAT CONJ_TAC THENL [ TRY(REWRITE_TAC[NSUM_APPEND_ONE; ACC_BOUND_3WORD] THEN REWRITE_TAC[GSYM REAL_OF_NUM_CLAUSES] THEN
MADD_VIOLATION line=158 kind=Try context=…NIT_TAC "s0" THEN ARM_VSTEPS_KEEP_TAC BIGNUM_MADD_EXEC [`X7`; `X8`] (1--1) THEN TRY (ABBREV_TAC `Rghost = nsum ({j:num | j < p} DELETE i) (\j. 2 EXP (64 * j) * val (read (memory :> bytes64 (word_add (…
MADD_VIOLATION line=158 kind=Try context=…ITE_TAC[GSYM BIGNUM_FROM_MEMORY_BYTES; NSUM_DELETE] THEN ASM_REWRITE_TAC[] THEN TRY ((fun gl -> let v = fst (dest_exists (snd gl)) in EXISTS_TAC (mk_var ("s1", type_of v)) gl) THEN REPEAT CONJ_TAC THE…
MADD_VIOLATION line=158 kind=Try context=…gl)) in EXISTS_TAC (mk_var ("s1", type_of v)) gl) THEN REPEAT CONJ_TAC THENL [ TRY (MATCH_ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X6 s1):int64` VAL_BOUND))); TRY (MATCH_ACCEPT_TAC (SYM (I…
MADD_VIOLATION line=158 kind=Try context=…ACCEPT_TAC (REWRITE_RULE[DIMINDEX_64] (ISPEC `(read X6 s1):int64` VAL_BOUND))); TRY (MATCH_ACCEPT_TAC (SYM (ISPEC `(read X6 s1):int64` WORD_VAL))); TRY (X_GEN_TAC `j:num` THEN STRIP_TAC THEN SUBGOAL_T…
MADD_VIOLATION line=158 kind=Try context=…L_BOUND))); TRY (MATCH_ACCEPT_TAC (SYM (ISPEC `(read X6 s1):int64` WORD_VAL))); TRY (X_GEN_TAC `j:num` THEN STRIP_TAC THEN SUBGOAL_THEN `8 * p < 2 EXP 64` ASSUME_TAC THENL [ EVERY_ASSUM (fun th -> try…
MADD_VIOLATION line=158 kind=Try context=…e th with _ -> th) THEN ASM_REWRITE_TAC[] THEN READ_OVER_WRITE_ORTHOGONAL_TAC); TRY ((fun (asl,w) -> let tm = `2 EXP (64 * i) * val (read (memory :> bytes64 (word_add (word z) (word (8 * i)))) s1) + n…
MADD_VIOLATION line=158 kind=Try context=…bytes64 (word_add (word z) (word (8 * i)))) s1)`] THEN REPEAT CONJ_TAC THENL [ TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0]) THEN REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES] THEN ASM_REWRITE_TAC[ADD_ASSOC…
MADD_VIOLATION line=158 kind=Try context=…TAC[] ; ALL_TAC ] THEN ASM_REWRITE_TAC[ADD_ASSOC]); ASM_REWRITE_TAC[ADD_ASSOC]; TRY (RULE_ASSUM_TAC(REWRITE_RULE[ADD1; SUB_0]) THEN REWRITE_TAC[ADD1; SUB_0; ADD_CLAUSES] THEN ASM_REWRITE_TAC[ADD_ASSOC…
```

Follow-up (not done here): these are emitter text, not shell driver code.  Fixing
them requires an `emit.rs` change and a re-capture to prove the residual count is
unchanged; the brief forbids an unrecorded re-capture, so they are recorded here
as open follow-up.  The existing pin already forces any change to update the
record.

## 3. Deliverable B — reconciling the numbers (T11.43.6 / T11.43.0.1)

### 3.1 The actual artifacts

```
$ stat -c '%s %n' .bench/xcii222/final/emitted.tactic .bench/xcii223/final/emitted.tactic .bench/xcii224/final3/emitted.tactic
421091 .bench/xcii222/final/emitted.tactic
428103 .bench/xcii223/final/emitted.tactic
436247 .bench/xcii224/final3/emitted.tactic
$ sha256sum .bench/xcii222/final/emitted.tactic .bench/xcii223/final/emitted.tactic .bench/xcii224/final3/emitted.tactic
8375d38cfa7ff9fdd6072719dcd928ca3e0c0ac867407d35258e27ec024f8acc  .bench/xcii222/final/emitted.tactic
457c7f09b52b556acb00838084d942ff24cb3afecdf49cba998ebb9a58d9954e  .bench/xcii223/final/emitted.tactic
0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b  .bench/xcii224/final3/emitted.tactic
```

Snapshot bytes are the length of the `===RESIDUAL=== … ===END===` block, so the
decisive check is the adjudicator itself, re-run on the recorded consoles with
`--exit-code 0` (the capture process exited 0; `rc=20` was the driver's residual
exit code, not the process's):

```
$ target/debug/capture_outcome classify --transcript .bench/xcii222/final/emitted.console \
    --exit-code 0 --problem 3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd \
    --attempt 3e9c333e820167f1faab00152d4a0bae894abf246ef9ccf2210b9b3e5f5efd6c
{"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"3e9c333e820167f1faab00152d4a0bae894abf246ef9ccf2210b9b3e5f5efd6c","subgoals":3,"snapshot_sha256":"570427115274af26dca0ef5b22dae388f4cc4cf68dd761b46407d36fc4b8d522","snapshot_bytes":34676,"verified_close":false}

$ target/debug/capture_outcome classify --transcript .bench/xcii223/final/emitted.console \
    --exit-code 0 --problem 3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd \
    --attempt 659c155b2c957843c7ecec2dc3dd712f3950596f882e45e0e13cf38bfb020415
{"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"659c155b2c957843c7ecec2dc3dd712f3950596f882e45e0e13cf38bfb020415","subgoals":2,"snapshot_sha256":"d5c2e646be275964b241ddbb6b3ad982495ab660f2f592ee47c78a0a1c316eb2","snapshot_bytes":6797,"verified_close":false}

$ target/debug/capture_outcome classify --transcript .bench/xcii224/final3/emitted.console \
    --exit-code 0 --problem 3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd \
    --attempt 7ea916630e861f74a5258ff119c354ce77347f9f62c9a019132585f944df172f
{"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"7ea916630e861f74a5258ff119c354ce77347f9f62c9a019132585f944df172f","subgoals":2,"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780,"verified_close":false}
```

(`classify` exits 20 for a residual by construction; the shell reported "failed
with exit code 20" after printing each line.  The JSON is the output of record.)

### 3.2 The reconciliation

| capture | quantity | commit message | receipt | actual | verdict |
|---|---|---|---|---|---|
| XCII.222 | artifact bytes | 418899 | 421091 | **421091** | commit wrong |
| XCII.222 | artifact sha256 | 8375d38c… | 8375d38c… | 8375d38c… | agree |
| XCII.222 | snapshot bytes | 36195 | 34676 | **34676** | commit wrong |
| XCII.222 | snapshot sha256 | 57042711… | 57042711… | 57042711… | agree |
| XCII.223 | artifact bytes / sha | 428103 / 457c7f09… | 428103 / 457c7f09… | **428103 / 457c7f09…** | agree |
| XCII.223 | snapshot bytes / sha | 6797 / d5c2e646… | 6797 / d5c2e646… | **6797 / d5c2e646…** | agree |
| XCII.224 | artifact bytes / sha | 436247 / 0b92f6e8… | 436247 / 0b92f6e8… | **436247 / 0b92f6e8…** | agree |
| XCII.224 | snapshot bytes / sha | 10780 / d3d73df5… | 10780 / d3d73df5… | **10780 / d3d73df5…** | agree |

The XCII.222 commit message (commit `863b4969…`) was checked verbatim:

```
Capture: artifact 8375d38c (418899 B), Residual at 3, snapshot 57042711 (36195 B).
```

The wrong pair occurs nowhere in the receipt or the XCII.222 capture logs:

```
$ grep -rIn -E '(^|[^0-9])(418899|36195)([^0-9]|$)' \
    research/receipts/xcii222-accumulator-algebra.md \
    .bench/xcii222/final/emit.stdout \
    .bench/xcii222/cargo-test.log .bench/xcii222/clippy.log
(no output; grep rc=1)
```

A SHA-256 binds the bytes, so the SHAs in the commit message are only consistent
with `421091 B` / `34676 B`.  Append-only correction notes were added to
`research/receipts/xcii222-accumulator-algebra.md` §10 and, as reproduction
checks with no correction needed, to `xcii223-identity.md` §11 and
`xcii224-ensures.md` §10.  No original receipt text was edited.

### 3.3 `tools/check_claims.sh`

The new gate requires `grep -c '#\[test\]' <file>` to equal the cited count:

```
$ bash tools/check_claims.sh tests/xcii216_construction.rs 5
check_claims: OK tests/xcii216_construction.rs: cited 5, actual 5
rc=0

$ bash tools/check_claims.sh tests/xcii216_construction.rs 4
check_claims: MISMATCH tests/xcii216_construction.rs: cited 4, actual 5
rc=1

$ bash tools/check_claims.sh tests/xcii222_accumulator_algebra.rs 4
check_claims: OK tests/xcii222_accumulator_algebra.rs: cited 4, actual 4
rc=0

$ bash tools/check_claims.sh tests/xcii223_identity.rs 4
check_claims: OK tests/xcii223_identity.rs: cited 4, actual 4
rc=0

$ bash tools/check_claims.sh tests/xcii224_ensures.rs 3
check_claims: OK tests/xcii224_ensures.rs: cited 3, actual 3
rc=0

$ bash tools/check_claims.sh tests/xcii224_ensures.rs 4
check_claims: MISMATCH tests/xcii224_ensures.rs: cited 4, actual 3
rc=1
```

`tests/xcii232_lint_gate.rs` exercises both the accepting and rejecting paths
against a temporary file, so the checker cannot silently become a no-op.

### 3.4 The XCII.216 claim

```
$ grep -c '#\[test\]' tests/xcii216_construction.rs
5
```

The reviewer is right and the commit message `xcii216 4 passed` is wrong: the
tree defines **five** tests:

- `the_carrier_ledger_is_the_discovered_invariant`
- `the_emitted_carrier_records_the_discovered_p3`
- `a_wrong_signed_generator_is_refused_to_the_template`
- `a_zero_certificate_is_refused_to_the_template`
- `a_certificate_without_a_symbolic_weight_is_refused_to_the_template`

`tools/check_claims.sh tests/xcii216_construction.rs 4` fails (rc=1) and
`… 5` passes (rc=0); the gate test pins 5.

## 4. Validation (actual output, final tree)

- `tools/cap.sh 12G -- cargo test --offline` — `rc=0`; 158 `test result: ok`
  blocks; 0 `FAILED`; 0 `error[`; the only `panicked` match is the test name
  `hand_built_ill_typed_terms_are_refused_not_panicked`.  Log
  `.bench/xcii232/cargo-test.log`.

  ```
  cap.sh: group=3760290 rc=0 sampled_group_peak_rss_kb=10284484 max_process_vmhwm_kb=2638612
  ```

- `tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings` —
  `rc=0`, `Finished … in 4.54s`.  Log `.bench/xcii232/clippy.log`.

  ```
  cap.sh: group=3758633 rc=0 sampled_group_peak_rss_kb=2989292 max_process_vmhwm_kb=1129304
  ```

- `cargo test --offline --test xcii219_fail_open -- --nocapture` — 5 passed;
  `MADD_INVENTORY occurrences=21 allowed=8 violations=13`; unchanged.  Log
  `.bench/xcii232/madd-inventory.log`.

- `bash -n` on `tools/capture_emitted.sh`, `tools/residual_capture.sh`,
  `tools/sealed_capture.sh`, `tools/check_claims.sh` — all "syntax ok".

## 5. Files changed

```
$ git --no-optional-locks status --short
 M research/receipts/xcii222-accumulator-algebra.md
 M research/receipts/xcii223-identity.md
 M research/receipts/xcii224-ensures.md
 M src/tools/fail_open.rs
 M tools/capture_emitted.sh
 M tools/residual_capture.sh
 M tools/sealed_capture.sh
?? tests/xcii232_lint_gate.rs
?? tools/check_claims.sh
```

`git diff --stat`:

```
 research/receipts/xcii222-accumulator-algebra.md |  49 +++++++
 research/receipts/xcii223-identity.md            |  21 +++
 research/receipts/xcii224-ensures.md             |  22 ++++
 src/tools/fail_open.rs                           | 302 ++++++++++++++++++++++++++++++++----
 tools/capture_emitted.sh                         |   2 +-
 tools/residual_capture.sh                        |   2 +-
 tools/sealed_capture.sh                          |   2 +-
 7 files changed, 370 insertions(+), 30 deletions(-)
```

`src/tools/emit.rs` is unchanged.  No other source, test, `coverage.csv`,
`TODO.md`, upstream proof, or `.bench/s2n-bignum-bench` changed.  `.bench/`
artifacts (including `.bench/xcii232/` logs) are git-ignored.

## 6. Stop condition

Acceptance criteria met: the lint has an `EmptyInput` violation and fails closed,
`scan_tree`/`lint_tree` scan the four evidence-path files, the gate test passes
with all 3 occurrences allowed-with-reason and zero unresolved violations, the
XCII.222 numbers are corrected append-only from `stat`/`sha256sum` plus the
adjudicator's own output, `tools/check_claims.sh` works and is tested (including a
wrong citation), and the full suite is green.  Follow-up left open: the 13
`madd` emitter `TRY`s (§2.3), which need an `emit.rs` change plus a recorded
re-capture.
