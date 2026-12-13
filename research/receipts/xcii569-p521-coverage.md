# XCII.569 — official evaluator, dependency-closed replay, and ledger admission of ARM `demont_p521` (+1 coverage)

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `7b089b7` (not switched; no commit, no push)
- **Deliverable:** take `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT`
  through the full official evidence cycle — one unmodified-evaluator run, one
  dependency-closed replay chunk, the refreshed identity audit, the ledger
  admission, the canonical fold and checks — and record +1 coverage.
- **Result in one line:** the answer is **`OK`** under the unmodified official
  evaluator and **`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`** in the genuine stamped
  session; the ledger is **259 / 898** accepted (**639** unsupported) with every
  accepted row `currently_admissible=yes`.
- **Scope:** +1 coverage, no synthesis claim. p521 is **development-exposed**.

## 0. Resource record

Before any run (`free -g`): **94 GB available** RAM (≥ 40 GB required; every
capped command used `12G`, so ≥ 3 × cap). Disk free ≥ 8 GB. One HOL process at a
time; the two heavy runs were the evaluator (one theorem) and one replay chunk.

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          30          76           0          19          94
Swap:            125          44          80
```

No cap fired in any run. `cargo test` ran under `tools/cap.sh 8G`
(`sampled_group_peak_rss_kb=496316`).

## 1. Inputs — the exact adjudicated bytes

The answer used is the exact bytes of the admitted bound observation, whose
digest was re-confirmed from the file fed to the evaluator and to the replay
generator (not hand-typed):

```console
$ sha256sum research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/answer.fed
eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7  .../answer.fed
$ wc -c research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/answer.fed
6614
```

The observation record already binds object `e20dadf0…`, conclusion
`2184fc5b…`, `status=checked hyp=0 frees=0 mask=1,2,3`, class
`development-exposed`.

## 2. Official evaluator (one run, unmodified)

From `.bench/s2n-bignum-bench/` (unmodified `combine-answer-and-setup.py`,
`run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`):

1. copy the answer to `work-xcii569-p521/<TASK>/answer.txt`;
2. `tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii569-p521 1`;
3. `tools/cap.sh --timeout 3000 12G -- bash run-answers.sh <evaldir> 1`;
4. read `<evaldir>/<TASK>.judge.txt`.

### 2.1 Combine — verbatim

```console
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT: syntactic check PASSED
eval-20261213_021434
cap.sh: group=2359813 rc=0 sampled_group_peak_rss_kb=232568 max_process_vmhwm_kb=182120
```

### 2.2 Evaluator run — verbatim

```console
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_021434/ml_files_arm_bignum_demont_p521.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_021434/ml_files_arm_bignum_demont_p521.ml: Running
cap.sh: group=2359954 rc=0 sampled_group_peak_rss_kb=772528 max_process_vmhwm_kb=671328
```

### 2.3 Judge / profile — verbatim

The judge file is exactly the two bytes `O K`; `.run.errlog` is empty (0 bytes).

```console
$ od -c eval-20261213_021434/arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261213_021434/ml_files_arm_bignum_demont_p521.run.outlog
PROFILE arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT 0.806 OK
```

### 2.4 Verdict

**`OK`**, exit `0`, no cap fired, peak sampled group RSS 773 MB. The receipt
`research/receipts/xcii569-official-eval-demont-p521.csv` records the row in the
frozen `Problem,Verdict` format:

```csv
Problem,Verdict
arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT,OK
```

## 3. Dependency-closed replay (one chunk, 12G / 3600 s)

`.bench/xcii569/gen_x569.py` is a copy-adaptation of the XCII.565 generator
`gen_x565.py` (itself from `gen_x245.py`): the adjudicated answer is inserted
**verbatim** in place of the `_CORRECT` proof tactic by mechanical text
substitution; the located statement is cross-checked to the benchmark
`problems.json` query (equal modulo whitespace/backticks); the shared XCII.34
harness (`run_chunk.sh`, unchanged) links the genuine inlined `X25` prelude/defs;
the cheated `ml_files` corpus is never loaded. The generator refuses unless the
answer digest and length match `eb8d0c4e… / 6614`.

```console
$ python3 .bench/xcii569/gen_x569.py
[X569_t_000] arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT
  block lines 97..146  answer eb8d0c4e6abc… (6614 B)
  stripped prefix: ['needs "arm/proofs/base.ml";;', 'let p_521 = new_definition `p_521 = 6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057151`;;']
generated 1 task modules; moduli=['p_521']
```

```console
$ bash .bench/xcii34/run_chunk.sh x569demontp521 arm 3600 X569_t_000
=== COMPILE X569_t_000 02:15:40 ===
=== COMPILE MAIN 02:15:40 ===
=== LINK 02:15:40 ===
=== RUN x569demontp521 02:15:40 timeout=3600s ===
=== DONE x569demontp521 rc=0 02:16:13 ===
```

Decisive lines from `.bench/xcii34/work/x569demontp521.out`:

```text
X58_TASK_START arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT 1797128172.280745
X58_TASK arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT PASS 1,2,3
X58_NHYPS arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT 0
X58_NFREES arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT 0
X58_REGISTRY arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT 3
X58_AXIOMS arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT 3
X58_TASK_END arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT 1797128173.408699
```

Task-local wall `1797128173.408699 − 1797128172.280745 = 1.127954 s`; chunk wall
33 s. Cap line:
`cap.sh: group=2361554 rc=0 sampled_group_peak_rss_kb=174540 max_process_vmhwm_kb=174540`.
Acceptance (`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`) is met.

## 4. Replay ledger — one appended row (append-only)

`research/receipts/xcii25-dependency-closed-replay.json` grows **258 → 259**. The
file round-trips byte-for-byte under `json.dumps(obj, indent=1) + "\n"`, so the
append is purely additive; every pre-existing row and top-level key is verified
unchanged before writing.

```console
before_sha256 42b3f7ab01f593b9a972f4ec44a87305da05217b5296010ea725192a5c5c9e50
after_sha256 9ede3113001fb414f969c9efc0fc7875bc9d62b29498497f0fb46317a899fe5e
rows 258 -> 259
new_top_level_key xcii569_extension
existing_rows_byte_identical True
```

`git diff --numstat` on the file: **94 insertions, 0 deletions**. The appended
row:

```json
{
 "task": "arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT",
 "arch": "arm",
 "status": "PASS",
 "axiom_mask_ids": [1, 2, 3],
 "axiom_mask_standard": true,
 "extra_axiom_ids": [],
 "nhyps": 0,
 "nfrees": 0,
 "session_registry_size": 3,
 "session_axioms_count": 3,
 "wall_s_task_local": 1.127954,
 "estimate_xcii21_prove_s": null,
 "chunk": "x569demontp521",
 "defining_upstream_file": ".bench/s2n-bignum/arm/proofs/bignum_demont_p521.ml",
 "benchmark_template": "ml_files/arm/bignum_demont_p521.ml",
 "answer_sha256": "eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7",
 "identity": "re-run-current",
 "rerun": true,
 "rerun_receipt": "research/receipts/xcii569-p521-coverage.md",
 "construction": "generated:research/receipts/xcii569-p521-coverage.md"
}
```

An `xcii569_extension` block records the receipt, head `7b089b7`, the one task
(`closed: 1`, `passes: 1`), the answer source, session control (`registry 3`,
`axioms 3`, injected-axiom mask `[4]`), the method, the mask set `[[1,2,3]]`, the
chunk cap line, and the row.

## 5. Identity audit refresh

`tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`
now resolves **259** accepted identities from the coverage ledger against the
259-row replay ledger. Verbatim:

```console
BASE_ROWS 259
EVENTS_APPLIED 145
REJECTIONS 0
ACCEPTED_TASKS 259
RESOLVED_IDENTITIES 259
MISSING 0
ledger_sha256 9ede3113001fb414f969c9efc0fc7875bc9d62b29498497f0fb46317a899fe5e
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 ebc4a97aaee736bc0910b4b43e30943cb5b1e9638a9a0f461ef48514d6f5bfe5
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

`sha256` before `de9b90f1…` → after `2f371cc3…`; the only diff is the added
p521 task plus the `replay_sha256`/`ledger_sha256` move
`42b3f7ab… → 9ede3113…` (no existing task changed). Note the ordering: the
coverage flip in §6 was applied before this refresh, because the resolver reads
`official_accepted` rows from `coverage.csv`.

## 6. Ledger and tooling

### 6.1 `coverage.csv` — line 73

```diff
-"arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT","arm","demont","p521","unsupported","","",""
+"arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT","arm","demont","p521","official_accepted","solver-free","structural","generated:research/receipts/xcii561-p521-montgomery.md"
```

- `status = official_accepted` — the XCII.569 `OK` row is now in
  `VERDICT_RECEIPTS`; `official_ok_rows()` and `valid_proof` agree.
- `solver = solver-free` — the applied tactic invokes none of
  `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` (the ledger's
  documented criterion; the demont p256/sm2 rows were classified the same way).
- `provenance = structural` — **measured**, not the brief's `ported`; see §10.
- `construction = generated:research/receipts/xcii561-p521-montgomery.md` — the
  close is generated, not transplanted (XCII.561 §9.3: no human proof read).

### 6.2 Tools and tests (population constants)

- `tools/evidence_dimensions.py`: one line, `"xcii569-official-eval-demont-p521.csv",`
  added to `VERDICT_RECEIPTS` (after the xcii564 demont receipt).
- `tools/dependency_closure.py`: `ACCEPTED_ROWS = 259` (+ the mirrored `/259`
  prose).
- `tests/axis_a_ledger.rs`: verdict-receipt list gains xcii569; `ledger_ok` /
  `csv_ok` / summary accepted `258 → 259`; solver-free set gains p521
  (`free + assisted = 259`); measured provenance `structural 116 → 117`
  (population `257 → 258`); construction `generated 213 → 214` (census `257 →
  258`); generated text-structural headline `115 → 116`.
- `tests/xcii218_sealed_targets.rs`: retrospective official set `258 → 259`.
- `tests/evidence_lifecycle.rs`: the four regenerated report strings move with
  the population (see §7/§8).
- `tests/test_dependency_closure.py`: `259 × 17` cells; `evidence_record_complete
  x/259`; gap rows `262 → 270`, gap tasks `35 → 36`, recoverable `16 → 24`
  (permanent 231 / policy 15 unchanged); recoverable set gains p521; certificate
  gaps `17 → 18` (recoverable certificates `2 → 3`).

The two demont-style tools/tests edits are mirrored population constants, the
same moves XCII.566/XCII.567 made for 256 → 258.

### 6.3 `coverage-summary.json` — regenerated from `coverage.csv`

Written by `.bench/xcii569/gen_summary.py` (derived, never typed; `indent=2`
serialization matching the committed file):

```json
{
 "total": 898,
 "arm": 463,
 "x86": 435,
 "official_accepted": 259,
 "official_failure": 0,
 "superseded": 0,
 "unsupported": 639,
 "by_arch": {
  "arm": {"accepted": 123, "official_failure": 0, "superseded": 0, "unsupported": 340},
  "x86": {"accepted": 136, "official_failure": 0, "superseded": 0, "unsupported": 299}
 },
 "provenance": {"structural": 118, "ported": 74, "mixed": 67},
 "construction": {"generated": 215, "transplanted": 44}
}
```

The `source` prose gains `+ xcii569-official-eval-demont-p521.csv (1; the ARM
demont_p521 close)`.

### 6.4 `xcii22-provenance-audit.json` — one appended row

Measured with the faithful `src/tools/provenance.rs` re-implementation
`.bench/verify-xcii65/measure.py` on the exact answer bytes against the task's
own upstream proof:

```console
$ python3 .bench/verify-xcii65/measure.py .bench/xcii561/capture-run4/answer.fed \
    .bench/s2n-bignum/arm/proofs/bignum_demont_p521.ml
body=664 token_run=5 token_lcs=91 token_coverage=0.007530 lcs_coverage=0.137048
```

`classify_coverage(0.137048) == structural` (< 0.88). The row records
`body_tokens 664`, `token_run 5`, `token_lcs 91`, `token_coverage 0.007530`,
`lcs_coverage 0.137048`, `provenance structural`, `own_upstream
arm/bignum_demont_p521.ml`. The append is byte-preserving for all 258 prior tasks
(compact `sort_keys` serialization round-trip verified); `258 → 259` tasks.

## 7. Canonical fold and checks

### 7.1 Canonical fold (`--bound-observations`, default committed audit)

```console
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
  bound-observation unavailable arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT: components-disagree:certificate
  bound-observation unavailable arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT: components-disagree:certificate
  bound-observation unavailable arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT: components-disagree:certificate
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=1c6bb2ec49b0ab6adee6c189b5bec19768df6f59385201f2ce42b936512be134:actual=5d50054af38b3ffe974e68fbd490e39197bdaaa2b8592b41410851a919441624
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=d5377018ff2f91093ddd27abe9cfe7d7de1311b9c83f95dd815000f1af458108:actual=546d164718ea225b0cf24aec8e132b659fa43a2be36b9c0ca2001d519a2feb01
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 259
observation_denominator 226 admitted, 33 refused, of 259 (benchmark 226/259, extra 0/0)
current_emission_rows 256
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=259 no=0 unknown=0
valid_proof: yes=259 no=0 unknown=0
currently_reproducible: yes=210 no=46 unknown=3
dependency_closed: yes=259 no=0 unknown=0
artifact_bound: yes=259 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=214
statement_bound: yes=259 no=0 unknown=0
revoked: yes=0 no=259 unknown=0
currently_admissible: yes=259 no=0 unknown=0
evidence_key: available=223 unavailable=36
proof_key: available=223 unavailable=36
construction_key: available=223 unavailable=36
observation_key: available=223 unavailable=36
collection_key: unknown reason=unavailable-observation-key n=259 type=ordered-log
evidence_key_admitted 223 refused 36
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 18 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=223 unavailable=3 current_artifact_superseded=31
freeze_authenticity: no
bindings: statement=259/259 executable=259/259 certificate=241/259 semantics=259/259 dependencies=259/259 target_manifest=259/259 kernel=223/259 engine=223/259 configuration=223/259 ledger=259/259 observation=259/259 transcript=223/259 verdict=259/259
```

`rows 259` and **every** accepted row `currently_admissible=yes` (yes=259 no=0
unknown=0) satisfy the acceptance bar. The three `bound-observation unavailable …
components-disagree:certificate` lines are the honest absence of a census
certificate for the three demont rows; `currently_reproducible=unknown` for p521
is the honest absence of an `emission census` row (the audited artefact is the
partial tactic, like p256/sm2). Neither gates `currently_admissible`.

The fold also refreshed one pre-existing stale cell: the `x86.bignum_madd` row's
strict `construction-record` evidence digest `ea8c849a… → e1b91988…`, matching
the on-disk record `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`
(sha256 `e1b91988…` at `HEAD` and in the working tree). That is a pre-existing
staleness corrected by the tool, not a hand edit; `--check-dimensions` reports no
regression (§7.3).

### 7.2 `--check-emission` (singular flag; the brief's `--check-emissions`)

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
...
emitter_source_sha256 68424d088a1bc3ce7739cdc9a8387a49f73b37fdb8b4551eec7740afff482131
emitter_binary_sha256 arm=f8f43a11cb5167aa9cb949ef69c8eec955251f5dd44d263a7a5025967a57887e
emitter_binary_sha256 x86=ad31f68189375bc1c8356c4bbb80b82578389d8293ad79148b668da38c8571c6
rows 256
currently_reproducible_yes 210
currently_reproducible_not_yes 46
```

`rc=1`: the 46 rows are the **pre-existing** emitter-vs-audited-identity split
(unchanged by this task); no row is `stale-emitter-source`.

### 7.3 `--check-dimensions`

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 259
dimensions_checked 2331
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

`rc=0`: the 259-row table adds no dimension regression.

## 8. Tests — verbatim

```console
$ tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test xcii218_sealed_targets --test evidence_lifecycle
running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out   # axis_a_ledger
running 25 tests
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out  # evidence_lifecycle
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out   # xcii218_sealed_targets
cap.sh: group=2363633 rc=0 sampled_group_peak_rss_kb=496316 max_process_vmhwm_kb=236808
```

```console
$ python3 -m unittest tests.test_dependency_closure
..........
----------------------------------------------------------------------
Ran 10 tests in 0.959s

OK
```

All four targets pass.

## 9. Public count (derived from the regenerated summary)

From `research/axis-a/coverage-summary.json`:

- **259 / 898 accepted** (ARM 123 / 463; x86 136 / 435), **0 failures**,
  **0 superseded**, **639 unsupported**.
- Provenance **118 structural / 74 ported / 67 mixed**; construction **215
  generated / 44 transplanted**; solver **190 solver-free / 69 solver-assisted**
  (last from `coverage.csv`; the summary does not carry a solver block).
- Generated text-structural headline: **116 / 898** (the 118 measured structural
  minus the one disclosed staged-proof port `arm.bignum_mul_4_8` and the sealed
  x86 `bignum_madd`, which is outside the generated census).

`README.md` and `CHANGELOG.md [Unreleased]` now state **259/898 = 215 generated +
44 transplanted** (and the 116/898 structural headline in the README results
row), every figure taken from the regenerated summary/ledger.

## 10. Provenance disclosure — the brief said `ported`; the measurement says `structural`

The brief asked for `provenance = ported`. That is contradicted by the committed
measurement path: the p521 answer (6614 B, `eb8d0c4e…`) shares only
`token_lcs 91 / body 664 = 0.137048` with its own upstream proof
(`arm/bignum_demont_p521.ml`), which `classify_coverage` maps to **`structural`**
(`< 0.88`), not `ported` (`≥ 0.99`). Recording `ported` would (a) be a hand-typed
false claim, and (b) fail the anti-drift guard
`accepted_rows_declare_provenance_from_the_xcii22_audit`, which recomputes the
class from the audit's recorded `lcs_coverage`. The tree is treated as truth:
the row and the audit record **`structural`**, with the measured counters, and
the derived aggregates move accordingly (`structural 116 → 117` in the measured
population; `118` in the full 259-row summary; generated-structural headline
`115 → 116`). This is the only departure from the brief's literal cell value, and
it is a factual correction, not a weakening of any check.

The construction cell remains exactly as the brief specified:
`generated:research/receipts/xcii561-p521-montgomery.md`.

## 11. Exposure disclosure

`arm.bignum_demont_p521` is **development-exposed** (`exposure =
development-exposed` in the bound observation). XCII.561 compared the ARM
hand-proof ranges during development; the closing capture binds the frozen
population-2 object/query, and is not a sealed evaluation. This +1 coverage row
is a cross-modulus transfer check of disclosed data, not independent synthesis
and not a generalisation result.

## 12. What was touched

`git --no-optional-locks status --short`:

```text
 M CHANGELOG.md
 M README.md
 M research/axis-a/coverage-summary.json
 M research/axis-a/coverage.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/evidence-keys.csv
 M research/receipts/xcii22-provenance-audit.json
 M research/receipts/xcii25-dependency-closed-replay.json
 M research/receipts/xcii329-accepted-identity-audit.json
 M tests/axis_a_ledger.rs
 M tests/evidence_lifecycle.rs
 M tests/test_dependency_closure.py
 M tests/xcii218_sealed_targets.rs
 M tools/dependency_closure.py
 M tools/evidence_dimensions.py
?? research/receipts/xcii569-official-eval-demont-p521.csv
?? research/receipts/xcii569-p521-coverage.md
```

`git --no-pager diff --stat`:

```text
 CHANGELOG.md                                           |   4 +-
 README.md                                              |  18 +-
 research/axis-a/coverage-summary.json                  |  14 +-
 research/axis-a/coverage.csv                           |   2 +-
 research/axis-a/evidence-dimensions.csv                |   3 +-
 research/axis-a/evidence-keys.csv                      | 517 +++++++++++++++++++------------------
 research/receipts/xcii22-provenance-audit.json         |   2 +-
 research/receipts/xcii25-dependency-closed-replay.json |  94 +++++++
 research/receipts/xcii329-accepted-identity-audit.json |  10 +-
 tests/axis_a_ledger.rs                                 |  61 +++--
 tests/evidence_lifecycle.rs                            |  10 +-
 tests/test_dependency_closure.py                       |  29 ++-
 tests/xcii218_sealed_targets.rs                        |  14 +-
 tools/dependency_closure.py                            |   6 +-
 tools/evidence_dimensions.py                           |   1 +
```

`evidence-keys.csv` changes only its `ledger` column on the 258 prior rows (the
replay digest `42b3f7ab… → 9ede3113…`) plus the one new row; `evidence-dimensions.csv`
gains the p521 row and refreshes the one stale `x86.bignum_madd` construction-record
digest (§7.1). Git-ignored scratch under `.bench/xcii569/` and `.bench/xcii34/`
(generator, logs, `X569_t_000` module, `x569demontp521` work) is uncommitted.

Not touched: `TODO.md`, `src/**`, `Cargo.*`, `proofs/**`, the sealed inputs, the
benchmark evaluator/problem/setup files, `research/axis-a/artifact-bindings.csv`
and `expected-statements.csv` (the p521 rows already existed).

No commit was created and no branch was switched; HEAD is `7b089b7`.

## Appendix — exact command lines

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g

# 1. official evaluator (one run)
TASK=arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT
mkdir -p .bench/s2n-bignum-bench/work-xcii569-p521/$TASK
cp research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/answer.fed \
   .bench/s2n-bignum-bench/work-xcii569-p521/$TASK/answer.txt
cd .bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii569-p521 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_021434 1
cat eval-20261213_021434/$TASK.judge.txt

# 2. dependency-closed replay (one chunk)
cd /mnt/1tb_kingston/Tekmerion
python3 .bench/xcii569/gen_x569.py
bash .bench/xcii34/run_chunk.sh x569demontp521 arm 3600 X569_t_000
grep '^X58_' .bench/xcii34/work/x569demontp521.out
python3 .bench/xcii569/append_row.py

# 3. audit + ledger + fold
python3 .bench/xcii569/append_provenance.py
python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
python3 .bench/xcii569/gen_summary.py
python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv

# 4. tests
tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test xcii218_sealed_targets --test evidence_lifecycle
python3 -m unittest tests.test_dependency_closure
```
