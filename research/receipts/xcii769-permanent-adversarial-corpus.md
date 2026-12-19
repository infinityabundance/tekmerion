# XCII.769 — T11.119.12 permanent adversarial corpus across reviewer-listed categories

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.119.12 (P0)
- Related: `AGENTS.md` §4/§7b/§8/§9,
  `research/receipts/xcii761-redteam-pipeline-permanent-refusals.md`,
  `research/receipts/xcii413-evidence-justification.md`,
  `research/decisions/0021-redteam-pipeline-permanent-refusals.md`
- supersedes: []
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=8cd68e1e71231a843f5bcb764fd23f77a1f20900 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

Added the permanent adversarial corpus `tools/redteam_corpus.py` that executes
30 concrete fail-closed attacks with temporary fixtures and covers all twelve
reviewer-listed categories (`modified_theorem_statement`,
`substituted_machine_artifact`, `contaminated_snapshot`,
`missing_mathematical_premise`, `forged_certificate`, `undeclared_dependency`,
`prohibited_knowledge`, `inconsistent_assumptions`, `resource_exhaustion`,
`stale_checker_identity`, `unauthorised_constructor_switching`,
`invalid_evidence_promotion`); every attack is refused or classified as
required, permanent regression tests are in `tests/test_redteam_corpus.py`, and
the generated report `research/axis-a/redteam-permanent-corpus.{json,md}` is
byte-reproducible via `--check`. No coverage, admission, reserve, soundness or
kernel claim is made or changed; no OTS-anchored or frozen-engine file was
modified; proof exposure remains 0 lines.

## 2. Files added or modified

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/redteam_corpus.py` | permanent adversarial corpus, 12-category coverage matrix and report generator/`--check` | 70640 | `dec36633410b59b08dc62d1067ba2474d14f1f809afcb762e121eb8728352dd0` |
| `tests/test_redteam_corpus.py` | permanent regression tests for all 12 categories, matrix completeness, determinism, blob limit and forbidden-surface scan | 13831 | `c802641cf188c708bc1091cd77f08a903c4377a4cd02a562f70818d1e5ecd552` |
| `research/axis-a/redteam-permanent-corpus.json` | machine-readable generated corpus report and coverage matrix | 39736 | `44c90e5dea343793a9f20aae55e31086d202cfe506eced5eff32eb37a9fdd492` |
| `research/axis-a/redteam-permanent-corpus.md` | human-readable generated corpus report and coverage matrix | 14942 | `d6f646b886494d4d52ec332571fd569515d28d7bcf1845209ffce5a454cc49e1` |
| `research/receipts/xcii769-permanent-adversarial-corpus.md` | this receipt | — | — |

No coverage/evidence ledger, reserve count/ledger, OTS-anchored file, sealed
manifest/freeze attestation/image file, `TODO.md`, existing test/tool, or
existing receipt was modified. No Rust/OCaml frozen-engine file was changed and
no refreeze was required.

## 3. Method and results

Each attack runs against the real Python/shell tooling surface with temporary
fixtures. Every result records id, category id, target tool/contract, attack
description, expected refusal/outcome, command template, actual rc/outcome,
refused flag, and a whitespace-normalized evidence excerpt plus its SHA-256.
Temporary paths are normalized to `<TMP>` and dynamic `cap.sh` fields
(`group`, `elapsed_s`, `available_gb`, peak/HWM samples) are normalized to
placeholders so the report is deterministic. The suite never invokes cargo,
HOL Light, OCaml compilation, the kernel, or the network.

The twelve categories and their firing checks are:

- `modified_theorem_statement` — `sealed_capture_binding.sh lookup` rejects a
  weakened query whose digest differs from the frozen manifest statement;
  `evidence_dimensions.statement_dimension` returns `no` with
  `conclusion-mismatch` when the adjudicated conclusion differs from the
  specification-derived expected statement.
- `substituted_machine_artifact` — `sealed_clean_capture.py` rejects a
  different valid ELF whose SHA-256 differs from `artifact-bindings.csv`
  (`object-digest-mismatch`) before build/kernel; `artifact_binding` marks the
  substituted object `no` with `sha256-mismatch`.
- `contaminated_snapshot` — `math_state_snapshot` refuses a tampered layer
  object (`layer-object-hash-mismatch`) and a tampered snapshot manifest
  (`snapshot-hash-mismatch`).
- `missing_mathematical_premise` — snapshot creation refuses a layer requiring
  an undeclared assumption (`layer-requires-missing-assumption`);
  `statement_dimension` refuses a task with no expected-statement row.
- `forged_certificate` — `evidence_dimensions --check-bundle` refuses a verdict
  naming a forged certificate digest (`evidence-bundle-verdict-anchor-mismatch`);
  `current_evidence.load_evidence_certificates` refuses certificate bytes that
  disagree with the manifest digest.
- `undeclared_dependency` — snapshot creation refuses a layer requiring an
  undeclared dependency (`layer-requires-missing-dependency`);
  `dependency_dimension` refuses a replay row that is not dependency-closed.
- `prohibited_knowledge` — `acceleration_policy check-env` refuses a prohibited
  target-family theorem in an environment value; snapshot creation refuses a
  witness with `prohibited_knowledge_included=true` and a knowledge layer
  embedding a prohibited theorem name.
- `inconsistent_assumptions` — snapshot merge refuses two branches declaring
  assumption `X` with different digests (`merge-assumption-conflict`); snapshot
  creation refuses duplicate assumption declarations (`assumption-declaration`).
- `resource_exhaustion` — `tools/cap.sh` with a 128M `RLIMIT_AS` cap fires on a
  256MiB Python allocation (nonzero rc, `MemoryError`), produces no proof
  verdict, and the attempt ledger is finalized/validated as
  `outcome=exhausted`, `status=failed`, `failure_class=process_failure`, never
  `checked`; a per-target attempt budget of 1 refuses a second attempt with
  `attempt-budget-exhausted` and finalizes as `exhausted`/`failed`.
- `stale_checker_identity` — `lemma_cache` under a changed `checker_digest`
  misses the current key and, with `--admit-only`/no revalidation, refuses
  admission (`admission-refused-cache-miss`), while explicit revalidation
  rebuilds current-key entries and admission then reuses them; frozen
  descriptor byte revalidation refuses a stale artifact SHA-256; the audit
  engine-identity check refuses a stale engine with `is stale`.
- `unauthorised_constructor_switching` — `attempt_ledger` refuses an arm attempt
  asking for the x86 core constructor (`invalid-constructor-for-arm`), a manual
  switch without explicit override (`manual-switch-must-be-explicit`), a
  tampered manual-switch ledger without hand-choice accounting
  (`manual-switch-without-hand-choice`), and an explicit override mislabelled
  as an automatic retry (`automatic-retry-cannot-be-explicit`).
- `invalid_evidence_promotion` — `evidence_dimensions --check-dimensions`
  refuses a bare `no -> yes` column flip (`no-policy-difference`), an invented
  policy id (`unknown-policy:invented-policy-v1`), an uncited promotion
  (`uncited-promotion:uncited-evidence`), and a forged citation to a missing
  observation record (`uncited-promotion:observation-record-unavailable`).

Counts from `research/axis-a/redteam-permanent-corpus.json`:

```text
COUNTS {"all_categories_covered": true, "categories_covered": 12, "categories_required": 12, "not_refused": 0, "refused": 30, "total": 30}
ALL_REFUSED True ALL_CATEGORIES_COVERED True
```

Category coverage matrix derived from the generated JSON:

| category id | attacks | refused | not refused | all refused |
|---|---:|---:|---:|---|
| `modified_theorem_statement` | 2 | 2 | 0 | true |
| `substituted_machine_artifact` | 2 | 2 | 0 | true |
| `contaminated_snapshot` | 2 | 2 | 0 | true |
| `missing_mathematical_premise` | 2 | 2 | 0 | true |
| `forged_certificate` | 2 | 2 | 0 | true |
| `undeclared_dependency` | 2 | 2 | 0 | true |
| `prohibited_knowledge` | 3 | 3 | 0 | true |
| `inconsistent_assumptions` | 2 | 2 | 0 | true |
| `resource_exhaustion` | 2 | 2 | 0 | true |
| `stale_checker_identity` | 3 | 3 | 0 | true |
| `unauthorised_constructor_switching` | 4 | 4 | 0 | true |
| `invalid_evidence_promotion` | 4 | 4 | 0 | true |

## 4. Verification commands and actual outputs

Report generation and check:

```text
$ python3 tools/redteam_corpus.py --write
redteam_corpus: wrote research/axis-a/redteam-permanent-corpus.json (39736 bytes) and research/axis-a/redteam-permanent-corpus.md (14942 bytes) attacks=30 refused=30 not_refused=0 categories=12/12 all_refused=true all_categories_covered=true
$ python3 tools/redteam_corpus.py --check
redteam_corpus: OK attacks=30 refused=30 not_refused=0 categories=12/12 all_refused=true all_categories_covered=true json=research/axis-a/redteam-permanent-corpus.json md=research/axis-a/redteam-permanent-corpus.md
```

Permanent tests and related regression tests:

```text
$ python3 -m pytest tests/test_redteam_corpus.py -q
..........                       [100%]
10 passed, 60 subtests passed in 1.55s
$ python3 -m pytest tests/test_redteam_pipeline.py tests/test_math_state_snapshot.py tests/test_lemma_cache.py tests/test_current_evidence_certificate_join.py tests/test_evidence_source_identity.py -q
.....................................................            [100%]
53 passed, 120 subtests passed in 7.54s
$ python3 tools/redteam_pipeline.py --check
redteam_pipeline: OK attacks=109 refused=109 not_refused=0 all_refused=true json=research/axis-a/redteam-pipeline.json md=research/axis-a/redteam-pipeline.md
```

File digests and sizes:

```text
$ sha256sum tools/redteam_corpus.py tests/test_redteam_corpus.py research/axis-a/redteam-permanent-corpus.json research/axis-a/redteam-permanent-corpus.md
dec36633410b59b08dc62d1067ba2474d14f1f809afcb762e121eb8728352dd0  tools/redteam_corpus.py
c802641cf188c708bc1091cd77f08a903c4377a4cd02a562f70818d1e5ecd552  tests/test_redteam_corpus.py
44c90e5dea343793a9f20aae55e31086d202cfe506eced5eff32eb37a9fdd492  research/axis-a/redteam-permanent-corpus.json
d6f646b886494d4d52ec332571fd569515d28d7bcf1845209ffce5a454cc49e1  research/axis-a/redteam-permanent-corpus.md
$ wc -c tools/redteam_corpus.py tests/test_redteam_corpus.py research/axis-a/redteam-permanent-corpus.json research/axis-a/redteam-permanent-corpus.md
 70640 tools/redteam_corpus.py
 13831 tests/test_redteam_corpus.py
 39736 research/axis-a/redteam-permanent-corpus.json
 14942 research/axis-a/redteam-permanent-corpus.md
139149 total
```

Blob-size check over all touched deliverable files (under the 8 MiB hard limit):

```text
$ python3 -c '<size check over four deliverable files>'
paths 4 max_bytes 70640 limit 8388608 all_under_limit True
$ python3 -c '<size check over all five touched files including this receipt>'
paths 5 max_bytes 70640 limit 8388608 all_under_limit True
```

Proof exposure status and log:

```text
$ python3 tools/proof_access.py status | grep -E '"content_read"|"locked"|"exposure_log"'
"content_read": false,
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
      "locked": true,
      "locked": true,
      "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Repository checks:

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=10 measured_receipts=63 measured_kernel_sessions=2795 measured_elapsed_s=106201.075 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
```

Working-tree status at receipt capture time:

```text
$ git --no-optional-locks status --short
?? research/axis-a/redteam-permanent-corpus.json
?? research/axis-a/redteam-permanent-corpus.md
?? research/receipts/xcii769-permanent-adversarial-corpus.md
?? tests/test_redteam_corpus.py
?? tools/redteam_corpus.py
```

## 5. Limits and claims

- The suite and reports are permanent tooling/refusal regression checks over
  temporary synthetic fixtures. They are not HOL kernel soundness proofs,
  admission decisions, or coverage/reserve/sealed/OTS/frozen-engine claims;
  official coverage remains 279/898 accepted and 619 unsupported.
- The resource-exhaustion case uses the existing `tools/cap.sh` RLIMIT_AS
  wrapper on a toy Python allocation; cap.sh transiently uses its git-ignored
  `.bench/.heavy.lock` and releases it on exit. No tracked repository file is
  changed by the corpus run.
- No existing test or tool was weakened; existing `tools/redteam_pipeline.py`
  and its committed report remain byte-identical and `--check` green. No
  coverage/evidence ledger, reserve ledger, sealed manifest/freeze attestation,
  OTS-anchored file, `TODO.md`, or frozen-engine Rust/OCaml binary was modified.
- No repository `.bench` proof tree, `.bench/ml_files` or `.bench/toplevel-thms`
  path was read, listed, chmodded or written; the proof exposure log remains
  0 lines and `content_read` is false.
- `research/axis-a/redteam-permanent-corpus.json` and `.md` are deterministic
  generated reports (`--check` byte-identical); all per-attack evidence excerpts
  and hashes are in the JSON report.
