# XCII.166 — capture exactness, the two identities, and the whole environment (T11.31.1–T11.31.3)

**Status: the three capture defects are fixed and tested. Only the unique final residual
block is read; a missing, duplicated, unterminated or self-contradictory record is a typed
`Unobservable`, never a guess. Theorem admission is exact field equality. Every record now
carries two identities — a problem identity `P` stable across refinement attempts and an
attempt identity `A = H(P, candidate, execution)` — and `A` binds the Rust emitter, the linked
native objects and the compiler. The logical environment is hashed in load order and is no
longer sorted. The six published anchors are byte-identical, `cargo test --offline` is green,
clippy is clean, and the ledger is untouched at 253. No evaluator was run; no judge
`OK`/`PROFILE` is claimed.**

Branch `staging`, one commit (the commit that adds this receipt; see
`git log -1 --format=%H`). No branch was created. `.bench/` artefacts are git-ignored; no
`.o` was committed.

## 1. Resources (`AGENTS.md` §7a)

`free -g` before any run:

```
              total        used        free      shared  buff/cache   available
Mem:             125         109          13           0           2          16
Swap:            125         121           4
```

Available was **16 GB**, so the brief's formula gives `min(12G, 16/3) = 5G`. Every build,
test and clippy run went through `tools/cap.sh` at `5G`, one at a time, no network. `free -g`
at the end:

```
              total        used        free      shared  buff/cache   available
Mem:             125         101          19           0           4          23
Swap:            125         120           4
```

The peak sampled group RSS in this session was **511 MB** (the `capture_outcome` integration
test build); no run approached the cap.

## 2. What changed

Tracked files (plus this new receipt):

```
 TODO.md                    |  30 +++-
 src/bin/capture_outcome.rs | 494 +++++++++++++++++++++++++++++++++++++++++++++++++++--------------
 tests/capture_outcome.rs   | 326 +++++++++++++++++++++++++++++++++++++++++++++------
 tools/capture_emitted.sh   |  62 ++++++---
 4 files changed, 745 insertions(+), 167 deletions(-)
```

`src/tools/emit.rs`, `src/tools/arith_derive/**`, the ledger/aggregates, `REPORT.md`,
`.bench/**`, the evaluator/setup/objects, the README and tags are untouched.

## 3. T11.31.1 — parse only the final residual block

The old `printed_subgoal_count()` scanned the whole transcript and returned the first
`N subgoal[s]` line, so a transcript such as

```
5 subgoals (5 total)
…
===RESIDUAL===
1 subgoal (1 total)
```

reported **5**. The parser is now scoped to the residual record and the record is typed:

* `residual_block()` returns `Result<&str, ResidualError>`. `Missing` (no marker),
  `Duplicate` (more than one `===RESIDUAL===`, or more than one `===END===` after it) and
  `Unterminated` (no `===END===`) are all `Unobservable` in `classify()`.
* `printed_subgoal_count()` parses the block only and returns
  `Result<Option<usize>, ResidualError>`. A second goal-count line is `AmbiguousCount`; a count
  that contradicts its own printed `(N total)` is also `AmbiguousCount`.
* `adjudicator_admitted()` now splits each line into whitespace fields and requires the head
  field to be exactly `CheckedVerdict` and the theorem field to be exactly `theorem=T`. The old
  `contains("theorem=T")` test admitted `theorem=T_EXTRA`; it no longer does.

A positive count printed alongside `===CLOSED===`/`No subgoals` is likewise rejected as
contradictory. An empty-goal print remains `Residual` with zero goals, not a close.

Tests (actual names, both the binary unit suite and the integration suite):

```
test tests::an_earlier_goal_count_is_not_reported ... ok
test tests::a_duplicate_residual_block_is_rejected ... ok
test tests::a_contradictory_goal_count_is_rejected ... ok
test tests::a_theorem_name_must_match_exactly ... ok
test an_earlier_goal_count_is_not_reported ... ok
test a_duplicate_residual_block_is_rejected ... ok
test a_theorem_name_must_match_exactly ... ok
```

`an_earlier_goal_count_is_not_reported` requires `subgoals: 1` and rejects `subgoals: 5`.
`a_duplicate_residual_block_is_rejected` requires `Unobservable` (exit 23) and no count.
`a_theorem_name_must_match_exactly` asserts that `CheckedVerdict theorem=BIGNUM_ADD_CORRECT_EXTRA`
is not admitted while the exact `theorem=BIGNUM_ADD_CORRECT` is.

The classifier was also run on the real XCII.165 console
(`.bench/xcii165/after/emitted.console`) and still reports the same residual:

```
{"outcome":"Residual",…,"subgoals":4,"snapshot_sha256":"d666a74a8cbf…",…}
```

so the stricter parse does not disturb a genuine capture.

## 4. T11.31.2 — two identities

The former six-component key `K` is split:

```
P = ProblemContextId = H(binary, specification, logical environment, kernel)
A = AttemptId        = H(P, candidate, execution environment)
```

The canonical encoding is unchanged in form (domain tag, then for each component
`u64be(label.len) || label || u64be(bytes.len) || bytes`), with distinct domains
`tekmerion.capture.problem.v1` and `tekmerion.capture.attempt.v1`. `A` hashes `P` as a
length-prefixed component, so an attempt cannot be transplanted to another problem.

`context-key` prints both `P=<hex>` and `A=<hex>`. `classify` requires `--problem` and
`--attempt` (both 64-hex) and every `Closed`/`Residual`/failure record carries
`"problem"` and `"attempt"`; omitting either is a usage error. `tools/capture_emitted.sh`
prints `CAPTURE_PROBLEM_ID` and `CAPTURE_ATTEMPT_ID` and passes both to the classifier.

Test `changing_the_candidate_changes_the_attempt_but_not_the_problem` (integration) proves:

```
base     = (bin,  spec, cand,   lib, kernel, exec)
refined  = (bin,  spec, cand-2, lib, kernel, exec)  → P equal,  A different
otherbin = (bin-2,spec, cand,   lib, kernel, exec)  → P different, A different
```

`the_problem_identity_binds_its_own_components` additionally checks every component:
`binary`, `specification`, `library` and `kernel` move `P` (and therefore `A`);
`candidate` and `execution` move `A` only.

The residual record now carries `P`, so residual comparison across refinement attempts is
keyed on it. This receipt does **not** claim obligation alignment was added; that is a
separate step.

## 5. T11.31.3 — bind the whole environment, preserve load order

* The **execution-environment** manifest (fed to `A`) now contains the Rust emitter
  executable (`sha256sum $emit_bin`), the compiler version and executable, and the linked
  native objects (`hol_lib.cmxa`, `x25_prelude_<arch>.cmx`, `x25_defs.cmx`) in link order.
* The **logical-environment** manifest (fed to `P`) records the prelude, defs and every lemma
  file **in load order**. The `LC_ALL=C sort` is removed: OCaml declaration order can change
  meaning, so reordering the lemmas must change the identity.

Test `reordering_two_lemma_files_changes_the_key` (integration) hashes two real lemma files,
builds the manifest in both orders, and requires both `P` and `A` to change:

```
test reordering_two_lemma_files_changes_the_key ... ok
```

The canonical-encoding guard remains in
`the_identity_encoding_is_length_prefixed_and_order_fixed` (byte moves between components
and the `P`-inside-`A` dependency).

## 6. Non-regression: six anchors byte-identical

Live identity guard on the six published anchors
(`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt`,
`TEKMERION_XCII30_DUMP=.bench/xcii166/anchors`):

```
$ sha256sum .bench/xcii166/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt          376129 B
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt          376644 B
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt          372319 B
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt          376452 B
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt 373177 B
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt 377206 B
```

All six match the published identities and byte counts. The change is confined to the
capture classifier and its shell wrapper; the emitter and `emit.rs` are untouched.

## 7. Full suite, clippy, ledger

```
$ tools/cap.sh --timeout 3000 5G -- cargo test --offline -- --test-threads=1
106 test-result blocks; 0 `FAILED` lines; rc=0
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.10s
cap.sh: group=3916949 rc=0 sampled_group_peak_rss_kb=265416 max_process_vmhwm_kb=235216
```

(The only `panicked` grep hit is the test name `hand_built_ill_typed_terms_are_refused_not_panicked`,
which passes.)

```
$ tools/cap.sh --timeout 1200 5G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
cap.sh: group=3920696 rc=0 sampled_group_peak_rss_kb=56752 max_process_vmhwm_kb=98708
```

`research/axis-a/evidence-keys.csv` has **253** data rows
(`tail -n +2 research/axis-a/evidence-keys.csv | wc -l` → `253`) and is not modified.

The targeted suites:

```
$ cargo test --offline --test capture_outcome -- --test-threads=1
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

$ cargo test --offline --bin capture_outcome -- --test-threads=1
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## 8. Honest limits

* **No capture run and no evaluator.** This change is to the adjudicator and the identity
  bookkeeping. The wrapper was syntax-checked (`bash -n`), the classifier was run on a real
  XCII.165 console, and `context-key` was exercised on synthetic files; the full
  emit → compile → capture path was not re-run in this session, because no emitted answer is
  claimed. No `EMITTED_SUBGOALS` value is claimed here.
* **The identities are new; old records are not migrated.** Records written before this
  commit carry the single `K` and cannot be compared with the new `P`/`A` scheme. This receipt
  makes no claim about historical records.
* **`P` is stable, but no attempt history is stored.** The record now carries `P`, so
  cross-attempt comparison can be keyed on it; obligation alignment itself is out of scope
  (T11.31.4–T11.31.6).
* **Load order is proven at the key level.** `reordering_two_lemma_files_changes_the_key`
  shows the manifest order changes `P`; the wrapper no longer sorts the manifest. The test
  drives the real `context-key` binary, not a real capture.
* **Scope.** ARM and x86 `madd`/bignum capture only; no target template and no `CHEAT_TAC`.

## 9. Reproduction

```
free -g
tools/cap.sh --timeout 900 5G -- cargo test --offline --test capture_outcome -- --test-threads=1
tools/cap.sh --timeout 900 5G -- cargo test --offline --bin capture_outcome -- --test-threads=1
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii166/anchors \
  tools/cap.sh --timeout 1800 5G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
tools/cap.sh --timeout 3000 5G -- cargo test --offline -- --test-threads=1
tools/cap.sh --timeout 1200 5G -- cargo clippy --offline --all-targets -- -D warnings
```
