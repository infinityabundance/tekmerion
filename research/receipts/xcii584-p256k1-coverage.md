# XCII.584 — official evaluator, dependency-closed replay, and ledger admission of ARM `demont_p256k1` (+1 coverage)

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `f44c8df` (not switched; no commit, no push)
- **Deliverable:** take `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT`
  through the full official evidence cycle — binding rows, one
  unmodified-evaluator run, one dependency-closed replay chunk, the refreshed
  identity audit, the ledger admission, the canonical fold and checks — and
  record +1 coverage. This is the p256k1 analogue of XCII.569 (p521).
- **Result in one line:** the answer is **`OK`** under the unmodified official
  evaluator and **`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`** in the genuine stamped
  session; the ledger is **261 / 898** accepted (**637** unsupported) with every
  accepted row `currently_admissible=yes`.
- **Scope:** +1 coverage, no synthesis claim. p256k1 is **development-exposed**
  (the XCII.583 capture is a disclosed cross-modulus transfer of the certified
  Montgomery recurrence).

## 0. Resource record

Before any run (`free -g`): **96 GB available** RAM (≥ 3 × 12 G) and 42 GB free
disk. One HOL process at a time; the two heavy runs were the evaluator (one
theorem) and one replay chunk. No cap fired in any run. `cargo test` ran under
`tools/cap.sh 8G` (`sampled_group_peak_rss_kb=133352`).

## 1. Inputs — the exact adjudicated bytes

The answer used is the exact bytes of the XCII.583 emission and the sealed
capture, and the digest was re-confirmed from the file fed to the evaluator and
to the replay generator (not hand-typed):

```console
$ sha256sum .bench/xcii583/capture-arm-p256k1/answer.fed
9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68  .../answer.fed
$ wc -c .bench/xcii583/capture-arm-p256k1/answer.fed
8374
```

| binding | value |
|---|---|
| object | `.bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o` sha256 `9c7c31bf…` |
| sealed query | `research/sealed/population2/queries/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.txt` sha256 `d8e65135…` |
| expected conclusion | `2805ceee565d3c5ea207a55def30485b36c9995f7a6877e27249c2235bc65f77` (in-capture `===EXPECTED===`) |
| verdict | `status=checked`, `hyp=0`, `frees=0`, `mask=1,2,3`, `object_sha256=9c7c31bf…` |

## 2. Binding rows (append-only)

`research/axis-a/expected-statements.csv` gains one row in the same prose form as
the p521 row, derived from the in-capture `===EXPECTED===` digest:

```csv
arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT,research/sealed/population2/queries/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.txt,2805ceee565d3c5ea207a55def30485b36c9995f7a6877e27249c2235bc65f77,"sealed population-2 query; digest derived in the standard capture (xcii583)"
```

`research/axis-a/artifact-bindings.csv` gains one row, derived from `sha256sum`
of the object:

```csv
arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT,.bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o,9c7c31bffef4cfbd526960b89e6e21630f5c84b0ccbf4b05b6d42ad6fd9916b7,sha256sum .bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o
```

## 3. Official evaluator (one run, unmodified)

From `.bench/s2n-bignum-bench/` (unmodified `combine-answer-and-setup.py`,
`run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`):

1. copy the answer to `work-xcii584-p256k1/<TASK>/answer.txt`;
2. `tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii584-p256k1 1`;
3. `tools/cap.sh --timeout 3000 12G -- bash run-answers.sh <evaldir> 1`;
4. read `<evaldir>/<TASK>.judge.txt`.

Combine:

```console
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT: syntactic check PASSED
eval-20261213_114353
cap.sh: group=3712692 rc=0 sampled_group_peak_rss_kb=223292 max_process_vmhwm_kb=182672
```

Evaluator run:

```console
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_114353/ml_files_arm_bignum_demont_p256k1.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_114353/ml_files_arm_bignum_demont_p256k1.ml: Running
cap.sh: group=3712801 rc=0 sampled_group_peak_rss_kb=686828 max_process_vmhwm_kb=670424
```

Judge / profile (the judge file is exactly the two bytes `O K`; `.run.errlog` is
empty, 0 bytes):

```console
$ od -c eval-20261213_114353/arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261213_114353/ml_files_arm_bignum_demont_p256k1.run.outlog
PROFILE arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 0.505 OK
```

**Verdict `OK`**, exit `0`, no cap fired, peak sampled group RSS 687 MB. Recorded
in `research/receipts/xcii584-official-eval-demont-p256k1.csv` (frozen
`Problem,Verdict` format) and `xcii584-official-eval-demont-p256k1.md`.

## 4. Dependency-closed replay (one chunk, 12G / 3600 s)

`gen_x584.py` (a copy-adaptation of `gen_x569.py`) inserts the adjudicated answer
**verbatim** as the binding `x584_tac`, which is handed to `prove` of the located
`_CORRECT` statement; the located statement is cross-checked to the benchmark
`problems.json` query (equal modulo whitespace/backticks); the shared XCII.34
harness links the genuine inlined `X25` prelude/defs; the cheated `ml_files` corpus
is never loaded. The generator refuses unless the answer digest and length match
`9f9847e8… / 8374`.

The `let`-bound structure (rather than inlining beside the statement) is required:
OCaml 5.4's post-parse `Selection.size_expr` guard fires on the inlined
`prove (stmt, <answer>)` form for this 8374-byte answer, while the same bytes
compile when bound to a `let` and passed to `prove` — exactly the sealed driver's
structure. The answer text is byte-for-byte identical; only the syntactic
placement differs (isolated empirically; see the replay receipt §2.1).

```console
$ bash .bench/xcii34/run_chunk.sh x584demontp256k1 arm 3600 X584_t_000
=== COMPILE X584_t_000 11:47:26 ===
=== COMPILE MAIN 11:47:27 ===
=== LINK 11:47:27 ===
=== RUN x584demontp256k1 11:47:27 timeout=3600s ===
=== DONE x584demontp256k1 rc=0 11:47:58 ===
```

Decisive lines from `.bench/xcii34/work/x584demontp256k1.out`:

```text
X58_TASK_START arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 1797162477.661199
X58_TASK arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT PASS 1,2,3
X58_NHYPS arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 0
X58_NFREES arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 0
X58_REGISTRY arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 3
X58_AXIOMS arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 3
X58_TASK_END arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT 1797162478.377584
```

Task-local wall `0.716385 s`; chunk wall ~32 s. Cap line:
`cap.sh: group=3715595 rc=0 sampled_group_peak_rss_kb=177184 max_process_vmhwm_kb=177184`.
Acceptance (`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`) is met.

`research/receipts/xcii25-dependency-closed-replay.json` grows **260 → 261**
(append-only; `before b592a54c… → after fd28ace4…`, +94 lines, −0; every
pre-existing row byte-identical). The new row's `construction` is
`generated:research/receipts/xcii583-benchmark-folds.md`; its `rerun_receipt` is
`research/receipts/xcii584-demont-p256k1-replay.md`.

## 5. Identity audit refresh

`tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`
(application order: the coverage flip in §7 was applied **before** this refresh,
because the resolver reads `official_accepted` rows from `coverage.csv`):

```console
BASE_ROWS 261
EVENTS_APPLIED 147
REJECTIONS 0
ACCEPTED_TASKS 261
RESOLVED_IDENTITIES 261
MISSING 0
ledger_sha256 fd28ace4e777bb337614c9fb4bf3ba3999b2ca0dbe1417e288621e7d3c6ead7b
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

The diff is the added p256k1 identity plus the `replay_sha256`/`ledger_sha256`
move `b592a54c… → fd28ace4…`. `engine_sha256` also moved
`ebc4a97a… → 3452b0ab…` because the current `src/tools/emit.rs` (and the release
binaries) differ from the bytes recorded when the table was last regenerated —
a pre-existing source-identity condition (the open emission-census TODO), not a
p256k1-driven change. It is measured, not typed.

## 6. Provenance — measured `structural`

`python3 .bench/verify-xcii65/measure.py .bench/xcii583/capture-arm-p256k1/answer.fed .bench/s2n-bignum/arm/proofs/bignum_demont_p256k1.ml`:

```console
body=765 token_run=8 token_lcs=121 token_coverage=0.010458 lcs_coverage=0.158170
```

`classify_coverage(0.158170) == structural` (< 0.88), so the ledger records
`structural` and the XCII.22 provenance audit gains one row (`body_tokens 765`,
`token_run 8`, `token_lcs 121`, `token_coverage 0.010458`, `lcs_coverage 0.158170`,
`provenance structural`, `own_upstream arm/bignum_demont_p256k1.ml`). The append is
byte-preserving for all 260 prior tasks; `260 → 261` tasks.

## 7. Ledger and tooling

### 7.1 `coverage.csv`

```diff
-"arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT","arm","demont","p256k1","unsupported","","",""
+"arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT","arm","demont","p256k1","official_accepted","solver-free","structural","generated:research/receipts/xcii583-benchmark-folds.md"
```

- `status = official_accepted` — the XCII.584 `OK` row is in `VERDICT_RECEIPTS`;
  `official_ok_rows()` and `valid_proof` agree.
- `solver = solver-free` — the applied tactic invokes none of
  `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` (measured: 0
  occurrences in the 8374-byte answer).
- `provenance = structural` — measured (§6), not typed.
- `construction = generated:research/receipts/xcii583-benchmark-folds.md` — the
  XCII.583 certified-recurrence emission, generated, not transplanted (no human
  proof read: the capture manifest records `upstream_proof reachable=no read=no`).

### 7.2 Tools and tests (population constants)

- `tools/evidence_dimensions.py`: one line,
  `"xcii584-official-eval-demont-p256k1.csv",` added to `VERDICT_RECEIPTS`.
- `tools/dependency_closure.py`: `ACCEPTED_ROWS = 261` (+ the mirrored `/261` and
  `261 accepted rows` prose).
- `tests/axis_a_ledger.rs`: verdict-receipt list gains xcii584; `ledger_ok` /
  `csv_ok` / summary accepted `260 → 261`; solver-free set gains p256k1
  (`free + assisted = 261`); measured provenance `structural 117 → 118`
  (population `259 → 260`); construction `generated 215 → 216` (census `259 →
  260`); generated text-structural headline `116 → 117`.
- `tests/xcii218_sealed_targets.rs`: retrospective official set `260 → 261`.
- `tests/evidence_lifecycle.rs`: the four regenerated report strings move with the
  population (`unknown 214 → 215`, `unknown 215 → 216`, `yes=259 → yes=260`,
  denominator `227/260 → 228/261`).
- `tests/test_dependency_closure.py`: `261 × 17` cells; `evidence_record_complete
  x/261`; gap rows `33 → 34`, recoverable `0 → 8` (permanent 231 / policy 15
  unchanged); the recoverable set is the fresh p256k1 row; certificate gaps
  `15 → 16` (recoverable certificates `0 → 1`).

These are mirrored population constants, the same moves XCII.569 made for
`258 → 259`.

### 7.3 `coverage-summary.json` — regenerated from `coverage.csv`

Written by `.bench/xcii584/gen_summary.py` (derived, never typed; `indent=2`):

```json
{
 "total": 898,
 "arm": 463,
 "x86": 435,
 "official_accepted": 261,
 "official_failure": 0,
 "superseded": 0,
 "unsupported": 637,
 "by_arch": {
  "arm": {"accepted": 124, "official_failure": 0, "superseded": 0, "unsupported": 339},
  "x86": {"accepted": 137, "official_failure": 0, "superseded": 0, "unsupported": 298}
 },
 "provenance": {"structural": 119, "ported": 75, "mixed": 67},
 "construction": {"generated": 217, "transplanted": 44}
}
```

The `source` prose gains `+ xcii584-official-eval-demont-p256k1.csv (1; the ARM
demont_p256k1 close)`.

## 8. Canonical fold and checks

### 8.1 Canonical fold (`--bound-observations`)

The bound observation was rebuilt from the XCII.583 capture with
`tools/bound_observation_from_capture.py … --exposure development-exposed
--record-name bound-observation.json --also-observation-json` (it writes
`bound-observation.json` + `observation.json` + `answer.fed` + `statement.txt` +
`capture.log.gz` + `run/`). It binds `status=checked`, `conclusion 2805ceee…`,
`object 9c7c31bf…`, `hyp=0`, `frees=0`, `mask=[1,2,3]`, and records the honest
`audit_identity_same=False` split (the audit names the historical harness answer;
the capture adjudicated the emitter-only answer), so the fold reports it as
`components-disagree:certificate` — the same state p256/sm2/p521 had at admission.

```console
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
  bound-observation unavailable arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT: components-disagree:certificate
  freeze engine_binaries target/release/emit: no digest-mismatch:...
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:...
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 261
observation_denominator 228 admitted, 33 refused, of 261 (benchmark 228/261, extra 0/0)
current_emission_rows 260
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=261 no=0 unknown=0
valid_proof: yes=261 no=0 unknown=0
currently_reproducible: yes=0 no=46 unknown=215
dependency_closed: yes=261 no=0 unknown=0
artifact_bound: yes=261 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=216
statement_bound: yes=261 no=0 unknown=0
revoked: yes=0 no=261 unknown=0
currently_admissible: yes=261 no=0 unknown=0
evidence_key: available=227 unavailable=34
proof_key: available=227 unavailable=34
construction_key: available=227 unavailable=34
observation_key: available=227 unavailable=34
collection_key: unknown reason=unavailable-observation-key n=261 type=ordered-log
evidence_key_admitted 227 refused 34
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 16 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=227 unavailable=1 current_artifact_superseded=31
freeze_authenticity: no
bindings: statement=261/261 executable=261/261 certificate=245/261 semantics=261/261 dependencies=261/261 target_manifest=261/261 kernel=227/261 engine=227/261 configuration=227/261 ledger=261/261 observation=261/261 transcript=227/261 verdict=261/261
```

`rows 261` and **every** accepted row `currently_admissible=yes` (yes=261 no=0
unknown=0) satisfy the acceptance bar. `currently_reproducible=unknown` for p256k1
is the honest absence of a `current-emission.csv` census row (the same state p521
had at admission; `--refresh-emission` only recomputes existing rows, so it would
not add one and is not needed for admission). The `components-disagree:certificate`
line is the honest certificate split recorded above.

The fold leaves the ledger-derived cells of the 214 emission-censused rows with an
updated `currently_reproducible_reason` / `policy_differences` only: the *value*
stays `unknown`/`46 no`, but the reason string records the current source identity
`e619060e…` (it previously recorded `3a5cfec5…`). This is a measured source-identity
move, not a hand edit; `--check-dimensions` reports no regression (§8.2). The
`evidence-keys.csv` diff is only the `ledger` column on the 260 prior rows (the
replay digest `b592a54c… → fd28ace4…`) plus the new row.

### 8.2 `--check-dimensions`

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 261
dimensions_checked 2349
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

`rc=0`: the 261-row table adds no dimension regression.

## 9. Tests — verbatim

```console
$ tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets
running 2 tests
test result: ok. 2 passed; 0 failed; ...                       # admissibility_guard
running 7 tests
test result: ok. 7 passed; 0 failed; ...                       # axis_a_ledger
running 25 tests
test result: ok. 25 passed; 0 failed; ...                      # evidence_lifecycle
running 5 tests
test result: ok. 5 passed; 0 failed; ...                       # xcii218_sealed_targets
cap.sh: group=3717646 rc=0 sampled_group_peak_rss_kb=133352 max_process_vmhwm_kb=75092
```

```console
$ python3 -m unittest tests.test_dependency_closure
..........
----------------------------------------------------------------------
Ran 10 tests in 0.912s

OK
```

All four cargo targets and the Python suite pass.

## 10. Public count (derived from the regenerated summary)

From `research/axis-a/coverage-summary.json`:

- **261 / 898 accepted** (ARM 124 / 463; x86 137 / 435), **0 failures**,
  **0 superseded**, **637 unsupported**.
- Provenance **119 structural / 75 ported / 67 mixed**; construction **217
  generated / 44 transplanted**; solver **192 solver-free / 69 solver-assisted**
  (last from `coverage.csv`; the summary does not carry a solver block).
- Generated text-structural headline: **117 / 898** (the 119 measured structural
  minus the one disclosed staged-proof port `arm.bignum_mul_4_8` and the sealed
  x86 `bignum_madd`, which is outside the generated census).

`README.md` now states **261/898 = 217 generated + 44 transplanted** (and the
117/898 structural headline), that the five Montgomery reduction rows are
development-exposed, and records p256k1's certified-recurrence provenance
(`lcs_coverage 0.158170`, `structural`). `TODO.md` was not touched.

## 11. Exposure disclosure

`arm.bignum_demont_p256k1` is **development-exposed** (`exposure =
development-exposed` in the bound observation; identity
`sealed-capture-adjudication/dev-exposed`). XCII.583 applied the certified
Montgomery recurrence to a development-exposed object; the closing capture binds
the frozen population-2 object/query, and is not a sealed evaluation. This +1
coverage row is a cross-modulus transfer check of disclosed data, not independent
synthesis and not a generalisation result. The answer is a **generated** close
(`construction = generated:…`), solver-free, with measured `structural` textual
provenance; no sealed claim is made.

## 12. What was touched

`git --no-optional-locks status --short`:

```text
 M README.md
 M research/axis-a/artifact-bindings.csv
 M research/axis-a/coverage-summary.json
 M research/axis-a/coverage.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/evidence-keys.csv
 M research/axis-a/expected-statements.csv
 M research/receipts/xcii22-provenance-audit.json
 M research/receipts/xcii25-dependency-closed-replay.json
 M research/receipts/xcii329-accepted-identity-audit.json
 M tests/axis_a_ledger.rs
 M tests/evidence_lifecycle.rs
 M tests/test_dependency_closure.py
 M tests/xcii218_sealed_targets.rs
 M tools/dependency_closure.py
 M tools/evidence_dimensions.py
?? research/axis-a/observations/arm__bignum_demont_p256k1__BIGNUM_DEMONT_P256K1_CORRECT/
?? research/receipts/xcii584-demont-p256k1-replay.md
?? research/receipts/xcii584-official-eval-demont-p256k1.csv
?? research/receipts/xcii584-official-eval-demont-p256k1.md
```

`git --no-pager diff --stat`:

```text
 README.md                                              |  20 +-
 research/axis-a/artifact-bindings.csv                  |   9 +-
 research/axis-a/coverage-summary.json                  |  14 +-
 research/axis-a/coverage.csv                           |   2 +-
 research/axis-a/evidence-dimensions.csv                | 429 +++++++++++++++---------------
 research/axis-a/evidence-keys.csv                      | 521 +++++++++++++++++++------------------
 research/axis-a/expected-statements.csv                |  13 +-
 research/receipts/xcii22-provenance-audit.json         |   2 +-
 research/receipts/xcii25-dependency-closed-replay.json |  94 +++++++
 research/receipts/xcii329-accepted-identity-audit.json |  12 +-
 tests/axis_a_ledger.rs                                 |  59 +++--
 tests/evidence_lifecycle.rs                            |  20 +-
 tests/test_dependency_closure.py                       |  44 ++--
 tests/xcii218_sealed_targets.rs                        |  12 +-
 tools/dependency_closure.py                            |   6 +-
 tools/evidence_dimensions.py                           |   1 +
 16 files changed, 689 insertions(+), 569 deletions(-)
```

The two large diffs are mechanical: `evidence-keys.csv` changes only its `ledger`
column on the 260 prior rows, and `evidence-dimensions.csv` changes only the
`currently_reproducible_reason`/`policy_differences` cells (source identity) plus
the one new row (§8.1).

Git-ignored scratch under `.bench/xcii584/`, `.bench/xcii34/gen/X584_t_000.ml`,
`.bench/xcii34/work/x584demontp256k1*`, `.bench/s2n-bignum-bench/work-xcii584-p256k1/`
and `.bench/s2n-bignum-bench/eval-20261213_114353/` is uncommitted.

Not touched: `TODO.md`, `src/**`, `Cargo.*`, `proofs/**`, the sealed inputs, the
benchmark evaluator/problem/setup files, `research/axis-a/current-emission.csv`
(no census row for p256k1; `currently_reproducible=unknown`), and the committed
`evidence-record-completeness.*` report.

No commit was created and no branch was switched; HEAD is `f44c8df`.

## Appendix — exact command lines

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g

# 1. official evaluator (one run)
TASK=arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT
mkdir -p .bench/s2n-bignum-bench/work-xcii584-p256k1/$TASK
cp .bench/xcii583/capture-arm-p256k1/answer.fed \
   .bench/s2n-bignum-bench/work-xcii584-p256k1/$TASK/answer.txt
cd .bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii584-p256k1 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_114353 1
cat eval-20261213_114353/$TASK.judge.txt

# 2. dependency-closed replay (one chunk)
cd /mnt/1tb_kingston/Tekmerion
python3 .bench/xcii584/gen_x584.py
bash .bench/xcii34/run_chunk.sh x584demontp256k1 arm 3600 X584_t_000
grep '^X58_' .bench/xcii34/work/x584demontp256k1.out
python3 .bench/xcii584/append_row.py

# 3. binding rows + provenance + audit + ledger + fold
#    (expected-statements.csv / artifact-bindings.csv rows are appended by hand from the captured digests)
python3 .bench/xcii584/append_provenance.py
python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
python3 .bench/xcii584/gen_summary.py
python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv

# 4. tests
tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets
python3 -m unittest tests.test_dependency_closure
```

---

## Addendum — census-refresh reconciliation (RED Python suite on `dfbae96`)

After the XCII.584 fold, commit `82b10d1` ("refresh the census at the certified
constructor") regenerated `research/axis-a/current-emission.csv` with the p256k1
emission row, so the p256k1 row became `currently_reproducible=yes`. The census
refresh **post-dated the fold**, so `research/axis-a/evidence-keys.csv` still
carried that row's `certificate` component as `unknown` (the observation's
certificate had disagreed with the then-current audit, when there was no emission
row). `tools/dependency_closure.py --audit` then refused:

```
refusing: 1 internal inconsistencies
  refuse arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT:currently_reproducible=yes-but-certificate='unknown'
```

and `python3 -m unittest tests.test_dependency_closure` was red (5 failures).

**Correction (no hand-edited digests).** Re-ran the canonical fold
`tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --bound-observations
research/axis-a/observations` (the default audit is the current
`research/receipts/xcii329-accepted-identity-audit.json`; no `--audit` override was
needed). `certificate_evidence()` now reads the emission row (`matches=yes`,
`emitted=audit=9f9847e8…`) and returns that digest, which equals the bound
observation's recorded certificate, so the observation is used
(`bound_observations: used=228 unavailable=0`). The p256k1 components are now:

| component | value |
|---|---|
| artifact | `9c7c31bf…` |
| statement | `2805ceee…` |
| certificate | `9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68` |
| semantics | `4e08e32c…` |
| dependencies | `c81b4f0e…` |
| target_manifest | `4437f90f…` |
| kernel | `a8fa499d…` |
| engine | `6419c890…` |
| configuration | `bf2de2e2…` |
| ledger | `fd28ace4…` |
| observation_sha256 | `f1aac5c4…` |
| transcript_sha256 | `b307b5d6…` |
| verdict | `7200b5d3…` |
| proof_key = evidence_key | `27331d0f89e99802c3e641c4da2fa4c2a4a88c261ead5770c4e09f11525569ec` |
| construction_key | `f21b506d…` |
| observation_key | `734f7b55…` |

**Scope of the change.** The fold changed exactly one row — p256k1 — and only in
the improving direction: its `certificate`/`kernel`/`engine`/`configuration`/
`observation`/`transcript`/`verdict` components become available and its
`evidence_key` moves `unknown → 27331d0f…`. No other row's
`currently_admissible` or `evidence_key` changed (0 and 1 changed respectively;
the one is p256k1). `--check-dimensions` stays at **0 regressions**
(`rows 261`, `dimensions_checked 2349`, `policy_regressions 0`).

**Completeness (re-run `python3 tools/dependency_closure.py --audit`, rc=0, no
internal inconsistency):**

```
rows 261
components 17
evidence_record_complete 228/261
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

The p256k1 row is now fully complete and absent from the gap table (0 gap cells);
the 33 gap rows are the refused captures alone, with 15 certificate gaps all
`policy-superseded` (no recoverable cell). The census refresh post-dated the
fold, so this is the reconciled (pre-p256k1) gap profile, not a regression.

**Test constants moved to the new measured values** (old → new):
`tests/test_dependency_closure.py` — gap records `254 → 246`, `gap_rows 34 → 33`,
recoverable `8 → 0`, permanent `231 → 231`, policy `15 → 15`; recoverable task
set `{p256k1} → {}`; certificate gaps `16 → 15`, certificate recoverable
`1 → 0`, certificate policy `15 → 15`, certificate permanent `0 → 0`.
`tests/evidence_lifecycle.rs` — `currently_reproducible`
`yes=0 no=46 unknown=215 → yes=215 no=46 unknown=0` (the census refresh resolved
the stale emitter-source `unknown`s; the 46 `no` are the 44 transplanted plus the
two generated madd rows). No assertion was weakened.

**Verbatim tests after the correction:**

```console
$ python3 -m unittest tests.test_dependency_closure
..........
----------------------------------------------------------------------
Ran 10 tests in 0.923s

OK
```

```console
$ tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle
running 2 tests   -> test result: ok. 2 passed; 0 failed   (admissibility_guard)
running 7 tests   -> test result: ok. 7 passed; 0 failed   (axis_a_ledger)
running 25 tests  -> test result: ok. 25 passed; 0 failed  (evidence_lifecycle)
cap.sh: group=3724433 rc=0 sampled_group_peak_rss_kb=244360 max_process_vmhwm_kb=242416
```

Wrote only the evidence tables (`evidence-dimensions.csv`, `evidence-keys.csv`,
`evidence-record-completeness.{csv,md,json}`), the two test-constant files, and
this addendum. No `src/`, no `TODO.md`, no commit.
