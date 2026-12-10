# XCII.413 — a negative may only become positive when its evidence re-checks

T11.69.3 / T11.69.4 / T11.69.5 and the ledger half of T11.69.6.  The defect was
that `recorded_policy_dimensions()` accepted any non-empty policy name plus a
reason, so a fabricated policy could promote a known `no` to `yes`; the
regenerated table kept only one assessment; and `replay_lifecycle_events()`
authorised a transition because a receipt file existed, not because its
evidence checked.

## 1. Cited evidence for promotion

A negative→positive transition now requires an `evidence` object in the
`policy_differences` entry.  The expected kind is fixed per dimension; the
artefact is re-checked from its bytes and must name the same subject.

| dimension | required cited artefact | what is checked |
|---|---|---|
| `currently_admissible` | `observation-record` | the file exists, its recorded `sha256` equals the bytes, `recompute_bound_observation` returns no problems, and the record names the subject |
| `currently_reproducible` | `emission-record` | the row for the subject has `matches = yes` and `emitted_sha256 == audit_sha256` |
| `independently_constructed` | `construction-record` | `validate_construction_record` returns no problems and the record names the subject |
| every other dimension | `receipt` | the file exists and its recorded `sha256` equals the bytes |

A missing citation is `uncited-promotion:uncited-evidence`; a citation of the
wrong kind or a failing artefact names the failure.  Generation also refuses
(rc=1, nothing written) when a difference it is about to write promotes `no` to
`yes` without a citation that re-checks.

## 2. Policy registry

The accepted ids are exactly the existing `DIMENSION_POLICIES` plus the two
lifecycle ids already committed in `research/receipts/supersession-events.json`:
`supersession-on-reemission-failure-v1` and
`sealed-checked-verdict-reinstatement-v1`.  An id outside this registry is
refused by name (`unknown-policy:<id>`), and the id must also be the policy that
governs that dimension.

## 3. Refusals, recorded verbatim

Fabricated policy (real dimension policy replaced by an arbitrary name):

```text
$ python3 tools/evidence_dimensions.py --check-dimensions /tmp/x413demo/fabricated.csv \
    --authoritative-dimensions /tmp/x413demo/authoritative.csv
rows 1
dimensions_checked 9
policy_differences_recorded 0
allowed_transitions 0
  refuse demo.SYNTHETIC_CORRECT:independently_constructed:no->yes:unknown-policy:invented-policy-v1
policy_regressions 1
[exit 1]
```

A real policy id and an arbitrary reason, with no cited artefact:

```text
$ python3 tools/evidence_dimensions.py --check-dimensions /tmp/x413demo/uncited.csv \
    --authoritative-dimensions /tmp/x413demo/authoritative.csv
  refuse demo.SYNTHETIC_CORRECT:independently_constructed:no->yes:uncited-promotion:uncited-evidence
policy_regressions 1
[exit 1]
```

A bare column edit (no `policy_differences` at all):

```text
$ python3 tools/evidence_dimensions.py --check-dimensions /tmp/x413demo/bare.csv \
    --authoritative-dimensions /tmp/x413demo/authoritative.csv
  refuse demo.SYNTHETIC_CORRECT:independently_constructed:no->yes:no-policy-difference
policy_regressions 1
[exit 1]
```

A genuine promotion, citing an admitted observation record:

```text
$ python3 tools/evidence_dimensions.py --check-dimensions /tmp/x413demo/gen-regenerated.csv \
    --authoritative-dimensions /tmp/x413demo/gen-authoritative.csv
policy-difference x86.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT currently_admissible no->yes policy=reviewer-conjunction-v1 regression=False
rows 1
dimensions_checked 9
policy_differences_recorded 1
allowed_transitions 0
policy_regressions 0
[exit 0]
```

## 4. Both assessments kept (T11.69.4)

Each generated row now carries an `assessments` column: a JSON object keyed by
policy whose entries are `EvidenceAssessment { subject, policy, verdict,
evidence }`.  The historical assessment is the five-conjunct historical fold;
the strict assessment additionally requires a bound observation when a
construction record is present.  Neither is derived from the other.

The 256th row (`x86.bignum_madd.BIGNUM_MADD_CORRECT`):

```text
primary currently_admissible = no
historical.verdict = yes | policy = historical
strict.verdict     = no  | policy = strict
historical evidence = ['official-eval', 'dependency-replay', 'artifact-binding', 'expected-statement', 'lifecycle-replay']
strict evidence     = ['official-eval', 'dependency-replay', 'artifact-binding', 'expected-statement', 'lifecycle-replay', 'construction-record']
```

The historical list never mentions the construction record or a bound
observation.  The test `a_strict_change_does_not_alter_the_historical_assessment`
removes the construction record and observes `strict` move `no → yes` while
`historical` stays `yes`.

## 5. Lifecycle authentication (T11.69.5)

An event must now name `artifact` and `artifact_sha256`; the digest is checked
against the artifact bytes when present and against the committed expected
identity in `artifact-bindings.csv`; a receipt that claims an artifact digest
(`artifact_sha256=` or `object_sha256=`) must agree; the `policy` must be in the
registry; and a statement identity must be available (the event's
`statement_sha256`, else the committed `expected-statements.csv` row).  Only
then is the event identity
`H(previous_event, artifact, statement, policy, receipt)` computed and the state
advanced.  States are keyed by `(task, artifact)`.

Wrong artifact digest against the committed binding:

```text
$ python3 tools/evidence_dimensions.py --replay-events /tmp/x413life/wrong.json \
    --artifact-bindings /tmp/x413life/binding.csv
  refuse event[0]:demo.SYNTHETIC_CORRECT:artifact-digest-disagrees-with-bound-record:event=0000000000000000000000000000000000000000000000000000000000000000:committed=a82326a7def63077b2576ee96f88fd242349f411a69946c111a648c329c6cb81
refused 1
[exit 1]
```

The artifact digest disagrees with the receipt's claim:

```text
$ python3 tools/evidence_dimensions.py --replay-events /tmp/x413life/receipt.json \
    --artifact-bindings /tmp/x413life/binding.csv
  refuse event[0]:demo.SYNTHETIC_CORRECT:artifact-digest-disagrees-with-receipt:event=a82326a7def63077b2576ee96f88fd242349f411a69946c111a648c329c6cb81:receipt=0000000000000000000000000000000000000000000000000000000000000000
refused 1
[exit 1]
```

The test `two_artifacts_of_the_same_task_keep_separate_state` accepts a first
artifact and a second artifact of the same task, supersedes only the first, and
observes `first.o` superseded while `second.o` stays accepted.  The committed
stream still replays:

```text
$ python3 tools/evidence_dimensions.py --replay-events research/receipts/supersession-events.json
  x86.bignum_madd.BIGNUM_MADD_CORRECT: accepted
schema tekmerion.supersession-events/4
events 3
accepted_states 1
superseded_states 0
refused 0
[exit 0]
```

## 6. Denominators (T11.69.8, ledger half)

`--admit-strict research/axis-a/observations` now counts every task directory,
including the 34 that carry only a `refusal.json`:

```text
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
observations 256
admitted 222
refused 34
...
denominator 222 admitted, 34 refused, of 256 (historical 222/255)
engine_live_bytes mismatch=222 unknown=0 (construction pin retained; not a K_proof input)
[exit 0, 222 observation records recomputed from bytes]
```

The historical population excludes the extra ledger row whose refusal is
`no-audited-answer-identity` (`x86__bignum_madd__BIGNUM_MADD_CORRECT`), so the
historical denominator stays `222/255`.

Generation prints the same line:

```text
observation_denominator 222 admitted, 34 refused, of 256 (historical 222/255)
```

## 7. The committed table still passes

```text
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 256
dimensions_checked 2304
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
[exit 0]
```

## 8. Controls wired into the suite

`tests/evidence_lifecycle.rs` (15 tests, offline) now includes the two ledger
controls and the lifecycle controls:

* `a_fabricated_policy_promotion_is_refused` — a fabricated policy id is refused
  by name.
* `a_promotion_without_cited_evidence_is_refused` — a real policy id and a
  reason are refused without a cited artefact.
* `a_genuine_promotion_with_a_bound_observation_passes`.
* `the_256th_row_keeps_historical_and_strict_assessments` and
  `a_strict_change_does_not_alter_the_historical_assessment`.
* `a_lifecycle_event_with_a_wrong_artifact_digest_is_refused`,
  `an_event_whose_artifact_digest_disagrees_with_its_receipt_is_refused`,
  `two_artifacts_of_the_same_task_keep_separate_state`.

Removing either check makes its control test fail; all checks assert non-zero
status on the bad fixture and zero on the good one.

```text
$ tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle --test axis_a_ledger
Running tests/axis_a_ledger.rs
test result: ok. 7 passed; 0 failed; 0 ignored
Running tests/evidence_lifecycle.rs
test result: ok. 15 passed; 0 failed; 0 ignored
```

`checker_controls` (which exercises `--admit-strict` on a tampered record) still
passes: `4 passed; 0 failed`.

## 9. Files

* `tools/evidence_dimensions.py` — the policy registry, the per-dimension
  evidence validators, the dual `assessments` column, the authenticated
  lifecycle replay keyed by `(task, artifact)`, and the denominator report.
* `tests/evidence_lifecycle.rs` — the controls and the dual-assessment tests.
* `TODO.md` — T11.69.3, T11.69.4, T11.69.5 and the ledger half of T11.69.6.
* `research/receipts/xcii413-evidence-justification.md` — this receipt.

The committed authoritative `research/axis-a/evidence-dimensions.csv`, the
observation directory and the artifact bindings are read-only inputs; only the
`--out` table carries the new `assessments` column.

Commit: the `staging` commit that carries this receipt (see `git log`).
