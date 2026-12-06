# XCII.229 — the `madd` accumulator certificate is computed, not typed (T11.43.4)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging` (checked out; no commit, no push — the orchestrator commits)
- Deliverable: add a typed `AccumulatorCertificate` whose coefficients come from
  `solve_complete`; build the goal-0 accumulator step from it with the HOL lemma
  names kept in a typed mapping; make the tests check the certificate/proof rather
  than emitted strings; add a strict capture variant (`TEKMERION_STRICT_ACC=1`).
- **Result in one line: the certificate is built from the decoded `madd`
  relations, `solve_complete` returns exactly `(1, 1, −1)` and the combination
  replays to the target; the emitted step is driven by it (lemma names looked up
  through the certificate's component labels, base numerals computed, certification
  gated), and the strict capture — which removes the `TRY` guard and ends in `NO_TAC`
  — still observes `Residual` at **2** subgoals with the **same** snapshot as the
  default capture, so the accumulator genuinely closes and is not merely swallowed.
  Honest limit: because the solver's `(1, 1, −1)` is the same combination the
  template hard-coded, the default artifact is **byte-identical** to the pre-change
  tree (`0b92f6e8…`, 436247 B). The certificate selects and witnesses the
  combination and supplies the names/numerals; it does not synthesise the
  `REAL_ARITH` skeleton (reindexing, register-stability cuts, `LET_TRANS` bound),
  which is still emitted.**

## 1. What changed

- `src/tools/arith_derive/accumulator.rs` (new, 292 lines)
  - `AccumulatorComponent { label, equation }`,
    `AccumulatorCertificate { components, coefficients, target, report }`,
    `AccumulatorRefusal { MissingComponent, NotSolvable }`, and
    `accumulator_certificate(&MaddRelations) -> Result<..>`.
  - The three components are built from the decoded relations' symbols
    (`A`, `Z_k`, `S_k`/`S_{k+1}`, the decoded contribution `P`, the carried pair
    `C_k`, the post-state `A'`):
    `pre-state = A − C_k − Z_k − S_k`, `carry = A' − A − P`,
    `append = S_{k+1} − S_k − P`; target `A' − C_k − Z_k − S_{k+1} = 0`.
  - `solve_complete` supplies the coefficients (not a literal); the combination is
    replayed and refused unless it equals the target. Missing decoded symbols are
    refused, never fabricated.
  - One unit test (`the_identity_has_the_constant_solver_coefficients`) proves the
    solver returns `(1, 1, −1)` on the conservation shape and the certificate replays.
- `src/tools/arith_derive/mod.rs`: register/export the module (2 lines).
- `src/tools/emit.rs` (**+136 / −5**, two hunks; restored from HEAD and spliced
  programmatically, so no whole-file reflow):
  - `STRICT_ACC_ENV`, `strict_acc_flag`, `strict_acc_requested` — the strict
    accumulator experiment (`TEKMERION_STRICT_ACC=1`).
  - `accumulator_component_lemma(label)` — the typed component label → HOL lemma
    mapping (`pre-state → EQUAL_FROM_CONGRUENT_REAL`, `carry → ACC_BOUND_3WORD`,
    `append → NSUM_APPEND_ONE`).
  - `accumulator_driver(outer, summation)` — decodes the relations, builds the
    certificate, requires the coefficients to be `(1, 1, −1)`, and returns the
    lemma names (looked up through the certificate's component labels) and the two
    base numerals computed from `ExactInt` (`2^64`, `2^128`). If the certificate is
    unavailable it returns the template marked `certified = false`.
  - `inner_padown_close` now assembles `body_accumulator` from the driver: the
    lemma tokens and the two numerals are substituted, and the strict flag replaces
    `TRY(core)` with `core THEN NO_TAC`.
- `src/tools/config.rs`: declare `TEKMERION_STRICT_ACC` in `ENV_VARS`,
  `ALL_ENV_VARS` and the test sample (the env-contract guard requires it).
- `tests/xcii229_accumulator_certificate.rs` (new, 281 lines): the certificate is
  computed from the decoded chain and its coefficients are `(1, 1, −1)`; the target
  names the post-state accumulator and the appended sum; a relations value missing
  relation (5) is refused; the strict flag parses; the default step is `TRY`-guarded.

## 2. The certificate (actual unit-test output)

`cargo test --offline --lib accumulator::`:

```
running 1 test
test tools::arith_derive::accumulator::tests::the_identity_has_the_constant_solver_coefficients ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 446 filtered out; finished in 0.00s
```

`cargo test --offline --test xcii229_accumulator_certificate`:

```
running 4 tests
test the_strict_accumulator_flag_is_off_by_default ... ok
test a_relations_value_without_the_contribution_is_refused ... ok
test the_certificate_coefficients_are_computed_from_the_decoded_chain ... ok
test the_default_accumulator_is_guarded ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The first test calls `accumulator_certificate(&decoded_madd_relations(..))` and
asserts `certificate.coefficients == [(1), (1), (−1)]`, `certificate.check()` is
`Ok`, and the target contains `A'` and `S_{k+1}`. No coefficient is written in the
test; it is read from the certificate the solver produced.

## 3. Does the certificate drive the construction, or only witness it?

**It drives the selection and the provenance, not the whole tactic.**

- It **drives**: which lemma names are emitted (looked up through
  `accumulator_component_lemma` by the certificate's component labels, never typed at
  the accumulator call site); the two base numerals (`2^64`, `2^128` computed from
  `ExactInt`, replacing the hand-typed constants); whether the step is emitted as
  certified or as a marked template; and the strict splice.
- It **does not** synthesise the HOL `REAL_ARITH` skeleton, the register-stability
  cuts, the `NSUM_APPEND_ONE` split or the `LET_TRANS` bound. Those are decoded
  output still emitted as text.
- Because `solve_complete`'s answer is exactly the `(1, 1, −1)` the template had
  already hard-coded, the default emitted tactic is **byte-identical** to the
  pre-change tree: the rebuild below hashes to the brief's artifact `0b92f6e8…`
  (436247 B). The certificate therefore *selects the same combination and reports
  the path*; it is not a claim that the generated proof differs.

This is the same honest position as XCII.216's carrier ledger: the certificate
reports the path, not a different proof. The new evidence is the strict capture
(§5), which shows the step closes without the `TRY` guard.

## 4. Resources (`AGENTS.md` §7a)

At task start:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          52          38           0          35          72
Swap:            125          43          82
$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.73 avg300=0.45 total=1132784754
full avg10=0.00 avg60=0.73 avg300=0.44 total=1120409028
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.1T  136G  90% /mnt/1tb_kingston
```

Immediately before capture 1:

```
               total        used        free      shared  buff/cache   available
Mem:             125          50          40           0          36          75
Swap:            125          56          68
some avg10=0.00 avg60=0.06 avg300=0.52 total=1137866323
full avg10=0.00 avg60=0.06 avg300=0.51 total=1125336166
```

Immediately before capture 2 (strict):

```
               total        used        free      shared  buff/cache   available
Mem:             125          49          40           0          36          75
Swap:            125          56          68
```

Available memory (~75 G) is far above 3× the 6 G cap; disk had 136 G free. Both
captures ran under `tools/cap.sh`, one at a time. All artifacts are under
`.bench/xcii229/` (git-ignored).

## 5. Captures (two, 6 G, one at a time)

Both use the brief's command (the second prefixed with `TEKMERION_STRICT_ACC=1`):

```
tools/cap.sh --timeout 2400 6G -- bash tools/capture_emitted.sh \
  --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --mode answer \
  --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
  --query .bench/xcii162/madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
  --cap 6G --timeout 1800 --workdir .bench/xcii229/final
```

**Capture 1 — default** (`.bench/xcii229/final`), verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii229/final/emitted.tactic bytes=436247 sha256=0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"ac570c10cd11027eed4029e8a24b6b0e423d6e7a255af6ee69d02cce89c00ae7","subgoals":2,"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=3547652 rc=20 sampled_group_peak_rss_kb=57716 max_process_vmhwm_kb=58116
```

**Capture 2 — strict accumulator** (`TEKMERION_STRICT_ACC=1`, workdir
`.bench/xcii229/strict`), verbatim:

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/xcii229/strict/emitted.tactic bytes=436254 sha256=efac81fbc489181ab9c29f82a4662ffeddcf361f66ad8e2e153e449f1981d07f
CAPTURE_OUTCOME={"outcome":"Residual","problem":"3827c297f37f883465ecfec166e5f42bea0ebebfa2366871696b4561be33afcd","attempt":"dcc093509f8f1ab7ac8bd5b30e6299917ea00f380f4c2ffdc66f5569dd761a51","subgoals":2,"snapshot_sha256":"d3d73df5b8f7edf0522dbb5566e59ab198c4f181c83a977a9d3cf79fab8a71b2","snapshot_bytes":10780,"verified_close":false}
EMITTED_SUBGOALS=2
cap.sh: group=3550434 rc=20 sampled_group_peak_rss_kb=68620 max_process_vmhwm_kb=68992
```

**The strict outcome is `Residual` at 2 subgoals** — not `TacticFailed`. The strict
step is unguarded and ends in `THEN NO_TAC`; applied to a tactic that leaves any
goal, `NO_TAC` raises `Failure "NO_TAC"` and the capture would classify the attempt
`TacticFailed`. It did not, and the snapshot (`d3d73df5…`, 10780 B) is **identical**
to the default capture. So the accumulator closes on the real goal and its closure
does not depend on the `TRY` guard swallowing a residual.

`rc=20` is the residual exit code; neither cap fired
(`max_process_vmhwm_kb` ~58–69 MB). The artifacts differ by exactly 7 bytes
(436247 → 436254 = −5 for `TRY(`/`)` + 12 for ` THEN NO_TAC`).

**Rebuild check.** After restoring `emit.rs` from HEAD and re-splicing the two
hunks, the final source reproduces both captured artifacts byte-for-byte:

```
$ sha256sum /tmp/xcii229_rebuild.tactic .bench/xcii229/final/emitted.tactic
0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b  /tmp/xcii229_rebuild.tactic
0b92f6e81b7eb4858428f00735f54bfa8fe8f620113c83b0a9f4fa097a218c3b  .bench/xcii229/final/emitted.tactic
$ sha256sum /tmp/xcii229_rebuild_strict.tactic .bench/xcii229/strict/emitted.tactic
efac81fbc489181ab9c29f82a4662ffeddcf361f66ad8e2e153e449f1981d07f  /tmp/xcii229_rebuild_strict.tactic
efac81fbc489181ab9c29f82a4662ffeddcf361f66ad8e2e153e449f1981d07f  .bench/xcii229/strict/emitted.tactic
```

The strict emission is visible at the accumulator call site: the default has
`REPEAT CONJ_TAC THENL [ TRY(REWRITE_TAC[NSUM_APPEND_ONE; ...`, the strict has
`REPEAT CONJ_TAC THENL [ REWRITE_TAC[NSUM_APPEND_ONE; ...` and the branch ends
`... ASM_REWRITE_TAC[])\n    ]\n  ]\n] THEN NO_TAC; MATCH_MP_TAC ...`
(exactly one `THEN NO_TAC` in the strict artifact; zero `TRY(REWRITE_TAC[NSUM_APPEND_ONE`).

## 6. `list-goals` evidence (both captures)

The capture harness prints the residual goal state to `emitted.console`. Both
captures report, verbatim:

```
2 subgoals (2 total)
```

and the surviving goals' hypotheses include the two `ensures` state reads

```
read PC s16 = word (pc + 80)
read PC s15 = word (pc + 132)
```

i.e. the prologue-exit (`pc + 0x50`) and outer back-edge (`pc + 0x84`) `ensures`
from XCII.223. Goal 0 (the 267-hypothesis accumulator congruence) is **gone** in
both captures; the accumulator step is not a residual. The count is **2**, the same
as the default capture.

## 7. Validation (actual output, final tree)

- `cargo test --offline --no-fail-fast` — **154** `test result: ok` lines and
  **one** failing target, `xcii218_sealed_targets`, which is **pre-existing and
  unrelated**: its `the_script_is_deterministic` shells out to
  `tools/select_sealed_targets.py`, which reads `research/axis-a/coverage.csv`,
  `research/receipts/` and `.bench/s2n-bignum` (none touched by this task). With
  the working changes stashed, the script still returns `rc=2`:

  ```
  $ python3 tools/select_sealed_targets.py --out /tmp/sealed_head.json
  select_sealed_targets: only 3 distinct ops; need at least 6
  head rc=2
  ```

  This is a data-driven environment failure (the candidate pool has shrunk), not a
  regression from this change. Every other test target passes, including the new
  suite and all accumulator-emission pins (`xcii220`, `xcii222`, `xcii223`,
  `xcii203`, `xcii210`, `xcii213`, `xcii221`).
- `cargo clippy --offline --all-targets -- -D warnings` — `rc=0`,
  `Finished dev profile ... in 3.06s`. Clean.
- `cargo test --offline --test xcii229_accumulator_certificate` — 4 passed.
- `cargo test --offline --lib accumulator::` — 1 passed.

## 8. Files changed

```
 M src/tools/arith_derive/mod.rs   (2 lines: register/export)
 M src/tools/config.rs             (3 lines: declare TEKMERION_STRICT_ACC)
 M src/tools/emit.rs               (136 insertions, 5 deletions: strict flag,
                                    certificate driver, accumulator assembly)
?? src/tools/arith_derive/accumulator.rs        (new)
?? tests/xcii229_accumulator_certificate.rs     (new)
?? research/receipts/xcii229-accumulator-certificate.md (this file)
```

No change to `src/bin/capture_outcome.rs`, `coverage.csv`, `TODO.md`, HOL sources,
the prelude, `.bench/hol-light-stamp3`, or `.bench/s2n-bignum-bench`. `emit.rs` was
restored from HEAD before the two hunks were spliced, so there is no whole-file
reflow in the diff. `.bench/` artifacts are git-ignored.

## 9. Stop condition

Stopped after the second capture. The certificate is obtainable on the decoded
chain (`Solved`, `(1, 1, −1)`, replay exact) and is wired into the emitted step; the
strict capture proves the accumulator closes without `TRY`. Exact goals remaining:
the two `ensures` at `pc + 0x50` and `pc + 0x84`; the count is **2**, not 3. The
certificate drives the lemma/numeral selection and the certification gate, not the
HOL arithmetic skeleton — stated plainly, not overclaimed.
