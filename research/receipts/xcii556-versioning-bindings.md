# XCII.556 — certificate versioning bound to adjudication evidence, and pre/post-drift accounting (T11.95.5 + T11.95.6)

Task: T11.95.5 + T11.95.6. Repository: `/mnt/1tb_kingston/Tekmerion`.
Branch: `staging` (not switched, not committed, not pushed). Date: 2026-12-12.
No HOL runs were performed.

**Result up front.** `tools/answer_version.py` now records a version only when the
verdict is bound to *this* answer, *this* theorem, *this* object digest and the
declared population identity, and the previous certificate exists. The XCII.548
manifest now tags every row `pre-drift`/`post-drift` with a `drift_reason` and
publishes reconciling per-phase counts; a validator refuses any manifest whose
counts do not reconcile, so a post-drift row cannot be counted as a frozen
`checked` result. All 21 tests pass.

---

## 0. Resource check

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          26          86           0          12          98
Swap:            125          34          91
```

Available memory 98 GiB, far above the 4 GB stop threshold. Only small files were
written; no build or proof ran.

---

## 1. T11.95.5 — versioning bindings (`tools/answer_version.py`)

The old tool parsed a free-text `===VERDICT===` line and never checked that the
verdict belonged to the new answer, the requested theorem, or the standard
executable. It now requires all of the following before writing anything:

| binding | requirement |
|---|---|
| theorem | adjudication `theorem` equals the final dotted component of `--task` |
| object | adjudication `object_sha256` equals `--expected-object` |
| answer | adjudication `answer_sha256` / `answer_fed_sha256` equals sha256 of `--new-answer` |
| conclusion | `conclusion_sha256` is present |
| kernel | `status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3` |
| old certificate | `--old-certificate` exists and its sha256 equals `--old-digest` |
| population | `--experiment-id` equals the manifest's top-level `experiment_id` (missing is refused) |
| regression rows | every row belongs to that population identity, is `checked`, and its verdict is bound to its object |

Evidence is authenticated, not free text. The preferred input is a structured
`--adjudication-record` JSON. A `--transcript` is accepted only when its verdict
line itself carries an answer digest; otherwise it is refused and the caller must
supply the adjudicator's record.

The module docstring now states the boundary: this tool records a version and its
evidence, it **does not confer admission on its own**, and an admission must still
go through the existing observation/adjudication path.

### Negative controls (each refuses, rc=2)

| control | test | refusal message |
|---|---|---|
| wrong theorem | `test_a_wrong_theorem_is_refused` | `does not match task component` |
| wrong object | `test_a_wrong_object_is_refused` | `does not match --expected-object` |
| wrong answer digest | `test_a_wrong_answer_digest_is_refused` | `answer digest does not match` |
| missing old certificate | `test_a_missing_old_certificate_is_refused` | `old certificate is missing` |
| missing population identity | `test_a_manifest_without_a_population_identity_is_refused` | `population identity missing` |
| transcript with no answer digest | `test_a_transcript_without_an_answer_digest_is_refused` | `no answer digest … --adjudication-record` |

Additional refusals covered: old certificate digest mismatch, a variant from
another population, an unbound/other-object variant verdict, a non-`checked`
verdict, a transcript with no verdict line, a byte-identical answer, and a
repeated version.

The positive path uses a real triple — theorem `BIGNUM_MADD_CORRECT`, the
`--expected-object` digest, and the sha256 of the new answer file — and is tested
through both the transcript-with-answer-digest path and the structured
adjudication-record path.

---

## 2. T11.95.6 — pre/post-drift accounting (`research/experiments/xcii548/variant-manifest.json`)

Every one of the 148 rows now carries `phase` (`pre-drift` / `post-drift`) and a
`drift_reason`. Phase assignment follows the receipt
(`research/receipts/xcii548-single-engine.md`, "Drift notice"): the frozen phase
completed under revision `1ce08bc4` before commits `d49d9a4` (reproducible build)
and `c7b0d0d` (answer versioning); the continuation ran after them and is
diagnostic only.

Top-level `pre_drift_counts` / `post_drift_counts` were added, with a note that
the old aggregate `counts` block is a raw all-phase total and is **not** the
frozen measurement:

```
pre_drift_counts
  schedule_reordering      total 50  checked 29  failed 21  not_run 0
  instruction_substitution total 18  checked 18  failed 0   not_run 0
post_drift_counts
  instruction_substitution total 30  checked 30  failed 0   not_run 0
  register_permutation     total 50  checked 21  failed 0   not_run 29
```

This matches the receipt exactly (pre-drift schedule 29/21, substitution 18/0;
post-drift substitution 30/0, register 21/0 with 29 not run). Kernel statuses were
not changed; the only row-level additions are `phase` and `drift_reason`.

### Validator (`research/experiments/xcii548/validate_manifest.py`)

It recomputes the per-phase counts from the rows and refuses unless:

* every row has a valid `phase` and a non-empty `drift_reason`;
* `pre_drift_counts` / `post_drift_counts` equal the recomputed counts;
* the per-phase counts reconcile with the receipted totals; and
* the frozen `checked` total is derived only from `pre-drift` rows.

Because the frozen tally is built only from `pre-drift` rows, promoting a
post-drift row to `pre-drift` breaks reconciliation and is refused. The manifest
edit script called `validate()` before writing, so a non-reconciling manifest is
never written. Tests `test_a_post_drift_checked_row_cannot_be_counted_as_frozen`
and `test_declared_pre_counts_cannot_absorb_a_post_drift_row` exercise this.

---

## 3. Verification (verbatim)

```
$ python3 -m pytest tests/test_answer_version.py -v
============================= test session starts ==============================
platform linux -- Python 3.14.10, pytest-9.0.3, pluggy-1.6.0 -- /usr/bin/python3
cachedir: .pytest_cache
rootdir: /mnt/1tb_kingston/Tekmerion
plugins: anyio-4.16.0, platformdirs-4.14.10
collecting ... collected 21 items

tests/test_answer_version.py::AnswerVersionTest::test_a_byte_identical_answer_is_refused PASSED [  4%]
tests/test_answer_version.py::AnswerVersionTest::test_a_checked_version_with_a_real_triple_is_recorded PASSED [  9%]
tests/test_answer_version.py::AnswerVersionTest::test_a_manifest_without_a_population_identity_is_refused PASSED [ 14%]
tests/test_answer_version.py::AnswerVersionTest::test_a_missing_old_certificate_is_refused PASSED [ 19%]
tests/test_answer_version.py::AnswerVersionTest::test_a_non_checked_verdict_is_refused PASSED [ 23%]
tests/test_answer_version.py::AnswerVersionTest::test_a_structured_adjudication_record_is_accepted PASSED [ 28%]
tests/test_answer_version.py::AnswerVersionTest::test_a_transcript_without_a_verdict_is_refused PASSED [ 33%]
tests/test_answer_version.py::AnswerVersionTest::test_a_transcript_without_an_answer_digest_is_refused PASSED [ 38%]
tests/test_answer_version.py::AnswerVersionTest::test_a_variant_from_another_population_is_refused PASSED [ 42%]
tests/test_answer_version.py::AnswerVersionTest::test_a_variant_without_a_bound_verdict_is_refused PASSED [ 47%]
tests/test_answer_version.py::AnswerVersionTest::test_a_verdict_bound_to_another_object_is_refused PASSED [ 52%]
tests/test_answer_version.py::AnswerVersionTest::test_a_wrong_answer_digest_is_refused PASSED [ 57%]
tests/test_answer_version.py::AnswerVersionTest::test_a_wrong_object_is_refused PASSED [ 61%]
tests/test_answer_version.py::AnswerVersionTest::test_a_wrong_theorem_is_refused PASSED [ 66%]
tests/test_answer_version.py::AnswerVersionTest::test_an_old_certificate_that_does_not_match_the_digest_is_refused PASSED [ 71%]
tests/test_answer_version.py::AnswerVersionTest::test_the_same_version_twice_is_refused PASSED [ 76%]
tests/test_answer_version.py::Xcii548DriftManifestTest::test_a_non_reconciling_post_count_is_refused PASSED [ 80%]
tests/test_answer_version.py::Xcii548DriftManifestTest::test_a_post_drift_checked_row_cannot_be_counted_as_frozen PASSED [ 85%]
tests/test_answer_version.py::Xcii548DriftManifestTest::test_a_row_without_a_phase_is_refused PASSED [ 90%]
tests/test_answer_version.py::Xcii548DriftManifestTest::test_declared_pre_counts_cannot_absorb_a_post_drift_row PASSED [ 95%]
tests/test_answer_version.py::Xcii548DriftManifestTest::test_the_checked_manifest_reconciles_with_the_receipt PASSED [100%]

============================== 21 passed in 0.49s ==============================
```

```
$ python3 research/experiments/xcii548/validate_manifest.py
validate_manifest: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii548/variant-manifest.json (pre-drift + post-drift counts reconcile with the receipt)
rc=0
```

Per-phase row tallies recomputed from the manifest:

```
rows: 148
('post-drift', 'instruction_substitution', 'checked') 30
('post-drift', 'register_permutation', 'checked') 21
('post-drift', 'register_permutation', 'not-run') 29
('pre-drift', 'instruction_substitution', 'checked') 18
('pre-drift', 'schedule_reordering', 'checked') 29
('pre-drift', 'schedule_reordering', 'tactic-failed') 21
```

Kernel statuses are identical to the pre-change manifest (148 keys, 0 status
differences).

---

## 4. Artefact digests

```
412bc233a4cbdfd819434f3730cb1682a9c72315cfe37b6446def6b4f5ee38a1  tools/answer_version.py
0c48087c0036dcb730305c2615755727e75bf5c13136249ca0001f16d7ce0ce8  tests/test_answer_version.py
fe9ccc63c20eab60fdabef52497beef2778cafa45480e8e57c3e85d3d0367dc1  research/experiments/xcii548/validate_manifest.py
0434c32e01e4a593ad8bebb5441aa75598f2f429b37de2b72cb8d1975c12a8c0  research/experiments/xcii548/variant-manifest.json
```

---

## 5. Files and git state

Allowed writes only: `tools/answer_version.py`,
`tests/test_answer_version.py`, `research/experiments/xcii548/variant-manifest.json`,
`research/experiments/xcii548/validate_manifest.py`, and this receipt. Not touched:
`TODO.md`, `src/**`, `research/experiments/xcii533|xcii534|xcii464/**`,
`Cargo.*`, proofs, and the kernel statuses in the 548 manifest.

```
$ git --no-optional-locks status --short
 M research/experiments/xcii548/variant-manifest.json
 M tests/test_answer_version.py
 M tools/answer_version.py
?? research/experiments/xcii548/validate_manifest.py
?? research/receipts/xcii556-versioning-bindings.md
```

`git rev-parse --abbrev-ref HEAD` → `staging`. Nothing was committed or pushed.

---

## 6. Boundary

* The binding rule is only as strong as the adjudicator record it is given. It
  now refuses free text without an answer digest, but it does not itself re-run
  the kernel; it authenticates the record and refuses anything that does not bind
  the answer, theorem, object, conclusion, population and previous certificate.
* The manifest accounting is scoped to XCII.548 and the receipted drift notice.
  It encodes the distinction; it does not re-adjudicate any row. Post-drift rows
  remain diagnostic evidence and are not counted in any rate.
* No claim of a completed certificate version or of admission is made. Recording a
  version requires the full development-variant re-check described in
  `xcii553-exit-gated.md`; that was not run here.
