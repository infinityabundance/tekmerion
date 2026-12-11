# XCII.496 — machine-readable evidence supersession (T11.89.18, P1)

Date: 2026-12-11
Branch: `staging`
Scope: `tools/supersession.py` (new), `tools/tekmerion_api.py`,
`schemas/tekmerion.*.json`, `research/axis-a/supersessions.json` (new),
`dev/failure_store/**`, `dev/test_tekmerion_api.py`,
`tests/test_supersession.py` (new).

## Boundary

This item makes a historical refusal machine-readably **superseded**. It is a
**status record**, not a new proof, certificate, admission or evidence byte. No
evidence file was edited, re-generated or deleted. The historical
`refusal.json` remains in place; the registry only records that a later record
is the current effective one for the stated claim.

The append-only failure store was **not** rewritten: the supersession is a
derived annotation on read (`records("event")` / `show`), so every record keeps
its content address and `sha256(file) == file.stem`.

## Registry

`research/axis-a/supersessions.json` (digests recomputed from the named files
when the registry was written; re-checked by `--validate`):

```json
{
  "note": "Machine-readable evidence supersession. Each digest is recomputed from the named file by tools/supersession.py --validate. A supersession is a status record, not a proof, certificate or admission.",
  "schema": "tekmerion.supersessions/1",
  "supersessions": [
    {
      "claim": "E11.60.1-current-artifact",
      "id": "x86-madd-refusal-to-current-observation",
      "reason": "the observation path now admits",
      "recorded_at": "2026-12-11",
      "superseded": {
        "kind": "refusal",
        "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json",
        "sha256": "f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063"
      },
      "superseding": {
        "kind": "observation",
        "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json",
        "sha256": "3e88d35fbbccc936380a2d3e8a330c6aadcc62732c7b2a31238da50638431a71"
      },
      "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"
    },
    {
      "claim": "construction-record.x86.bignum_madd.BIGNUM_MADD_CORRECT",
      "id": "x86-madd-refusal-to-bound-observation",
      "reason": "construction-record evidence retirement: the construction record now cites the admitted bound observation instead of the historical refusal",
      "recorded_at": "2026-12-11",
      "superseded": {
        "kind": "refusal",
        "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json",
        "sha256": "f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063"
      },
      "superseding": {
        "kind": "bound-observation",
        "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json",
        "sha256": "8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284"
      },
      "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"
    }
  ]
}
```

The three digests are the digests of the files on disk:

```
$ sha256sum research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/{refusal,observation,bound-observation}.json
f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063  .../refusal.json
3e88d35fbbccc936380a2d3e8a330c6aadcc62732c7b2a31238da50638431a71  .../observation.json
8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284  .../bound-observation.json
```

The `bound-observation.json` digest is the one already cited by the construction
record (`evidence[4].sha256`); the construction record was not modified.

## Commands and verbatim output

### `--validate`

```
$ python3 tools/supersession.py --validate
ok: 2 supersession(s) valid; digests recomputed
rc=0
```

```
$ python3 tools/supersession.py --validate --json
{
  "digests_recomputed": true,
  "entry_count": 2,
  "ok": true,
  "registry": "/mnt/1tb_kingston/Tekmerion/research/axis-a/supersessions.json"
}
```

A missing digest, a missing file, a mismatched digest, a duplicate entry and a
cycle each return rc=1 with `PROBLEM <detail>` on stderr (see
`tests/test_supersession.py::RegistryValidationTest`).

### `--status`

```
$ python3 tools/supersession.py --status x86.bignum_madd.BIGNUM_MADD_CORRECT
task: x86.bignum_madd.BIGNUM_MADD_CORRECT
current effective record(s):
  research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json (bound-observation) sha256=8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284 supersession_ids=x86-madd-refusal-to-bound-observation
  research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json (observation) sha256=3e88d35fbbccc936380a2d3e8a330c6aadcc62732c7b2a31238da50638431a71 supersession_ids=x86-madd-refusal-to-current-observation
superseded record(s):
  research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json (refusal) sha256=f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063
    id: x86-madd-refusal-to-current-observation
      reason: the observation path now admits
      claim: E11.60.1-current-artifact
      superseded_by: research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json (observation)
    id: x86-madd-refusal-to-bound-observation
      reason: construction-record evidence retirement: the construction record now cites the admitted bound observation instead of the historical refusal
      claim: construction-record.x86.bignum_madd.BIGNUM_MADD_CORRECT
      superseded_by: research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json (bound-observation)
rc=0
```

### API `evidence.status`

```
$ python3 tools/tekmerion_api.py evidence.status --task x86.bignum_madd.BIGNUM_MADD_CORRECT
rc=0
```

Response excerpt (the full response is one canonical JSON document with the
fixed envelope; `api_version` is now `1.1.0`, an additive minor bump):

```json
{
  "api_version": "1.1.0",
  "current_effective": [
    {
      "kind": "bound-observation",
      "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json",
      "sha256": "8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284",
      "supersession_ids": ["x86-madd-refusal-to-bound-observation"]
    },
    {
      "kind": "observation",
      "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json",
      "sha256": "3e88d35fbbccc936380a2d3e8a330c6aadcc62732c7b2a31238da50638431a71",
      "supersession_ids": ["x86-madd-refusal-to-current-observation"]
    }
  ],
  "notes": [
    "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json is superseded and is not the current effective record; it is superseded by research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json, research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json"
  ],
  "operation": "evidence.status",
  "refusal_failure_row": [
    {
      "attempt": "x86.bignum_madd.BIGNUM_MADD_CORRECT/strict-admission",
      "effective_status": "superseded",
      "epistemic_category": "policy-refusal",
      "id": "05e23172d22c97c7dd80b77ca32215b71aea42b096b0d861392385db9a87edbc",
      "kind": "assurance_refusal",
      "logical_invalidity": false,
      "obligation": "strict admission of a sealed observation for x86.bignum_madd.BIGNUM_MADD_CORRECT",
      "outcome_type": "policy_refusal",
      "superseded_by": [
        "x86-madd-refusal-to-bound-observation",
        "x86-madd-refusal-to-current-observation"
      ],
      "superseded_paths": [
        "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json"
      ],
      "superseded_reasons": [
        "construction-record evidence retirement: the construction record now cites the admitted bound observation instead of the historical refusal",
        "the observation path now admits"
      ]
    }
  ],
  "result.status": "unresolved",
  "status": "ok",
  "superseded": [
    {
      "kind": "refusal",
      "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json",
      "reasons": [
        "construction-record evidence retirement: the construction record now cites the admitted bound observation instead of the historical refusal",
        "the observation path now admits"
      ],
      "sha256": "f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063",
      "superseded_by": [
        {"kind": "observation", "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json", "sha256": "3e88d35fbbccc936380a2d3e8a330c6aadcc62732c7b2a31238da50638431a71"},
        {"kind": "bound-observation", "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json", "sha256": "8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284"}
      ],
      "supersession_ids": [
        "x86-madd-refusal-to-bound-observation",
        "x86-madd-refusal-to-current-observation"
      ]
    }
  ]
}
```

(The `supersessions` array in the live response is the two registry entries shown
above, verbatim.)

The top-level `result.status` is `unresolved` because the committed claim tree is
already `STALE` (pre-existing, see below). It is **not** derived from the
refusal: the response separately names `observation.json` and
`bound-observation.json` as the current effective records and marks the refusal
`effective_status: "superseded"`.

### Failure-store JSON output

`store.py show <refusal-event>` now annotates the provenance without editing
the record:

```json
{
  "effective_status": "superseded",
  "provenance": [
    {
      "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json",
      "role": "observation",
      "sha256": "f1f883661862b99672e97b20ae0b9139f63368945ea23137c7641c6e58887063",
      "superseded_by": [
        "x86-madd-refusal-to-bound-observation",
        "x86-madd-refusal-to-current-observation"
      ],
      "supersessions": [
        {
          "id": "x86-madd-refusal-to-current-observation",
          "reason": "the observation path now admits",
          "superseding": {
            "kind": "observation",
            "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json",
            "sha256": "3e88d35fbbccc936380a2d3e8a330c6aadcc62732c7b2a31238da50638431a71"
          }
        },
        {
          "id": "x86-madd-refusal-to-bound-observation",
          "reason": "construction-record evidence retirement: the construction record now cites the admitted bound observation instead of the historical refusal",
          "superseding": {
            "kind": "bound-observation",
            "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json",
            "sha256": "8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284"
          }
        }
      ]
    }
  ],
  "superseded_by": [
    "x86-madd-refusal-to-bound-observation",
    "x86-madd-refusal-to-current-observation"
  ]
}
```

`failure.list` and `failure.show` carry the same `superseded_by` /
`effective_status` keys. `index.json` is a derived view and was left untouched
(it is outside the allowed file set); the annotation is produced on read.

## Tests

```
$ python3 -m unittest tests.test_supersession -v
...
Ran 12 tests in 0.551s
OK
```

```
$ python3 -m unittest dev.test_tekmerion_api.EvidenceStatusTest.test_superseded_refusal_is_not_current -v
...
Ran 1 test in 0.143s
OK
```

`tests/test_supersession.py` covers: the shipped registry validates; `--status`
names `observation.json` and `bound-observation.json` current and
`refusal.json` superseded with both reasons; a missing digest, a missing file, a
mismatched digest, a duplicate and a cycle are each refused; `evidence.status`
reports the refusal as `superseded`; `failure.list` / `failure.show` expose
`superseded_by`; and a consumer reading `current_effective` never receives the
refusal.

## Pre-existing failures in `dev/test_tekmerion_api.py`

The committed tree already fails five tests in `dev/test_tekmerion_api.py`
before this item; none is caused by the supersession change and none is fixed
here (out of scope):

```
FAIL test_established_x86_checked_claim
     claim is STALE: construction record digest ea8c849a7ec78408ae9dcddfc494c029f1107a883369763a43f0d9dd170a531f != claim's dc6b2684f6f88e8199454eb84338062672d57752c7660fdb8c23101c785a1c25
FAIL test_x86_task_aggregates_checked_evidence_and_unresolved_claim
     claim STALE changes the aggregate (unresolved, not mixed)
FAIL test_graph
     7 links committed, test expects 6
FAIL test_list_is_deterministic_and_complete
     10 events committed, test expects 8
FAIL test_withholding_defined_no_runs
     protocol is defined-with-pilot-records, test expects defined-no-runs
```

Likewise `dev/test_failure_store.py::test_real_records_are_reproducible_and_content_addressed`
fails because two newer committed events are not in `seed_real`, and
`store.py verify` reports a pre-existing `src/tools/emit.rs` digest mismatch
(recorded `9b61a4092bf2b24d479dd8582c1f39b1a2c20be964caf0dd775053e19dfe4468`,
actual `14641db32f9bea70b9b8178e4861d15268fc778434ebc78471c04101386018bb`) for
event `c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068`. These
are reported, not repaired.

## Compatibility note

The API change is additive: `result` gains `supersessions`, `superseded` and
`current_effective`; existing fields are unchanged. The response envelope leaves
`result` unconstrained, so an envelope-only consumer is unaffected. The
`api_version` moves `1.0.0` → `1.1.0` (minor) and both shipped schema files
were updated with the embedded copies (the schema/capability tests pass). No
in-repo consumer pins `1.0.0`; an external consumer that asserts exact equality
on `api_version` would observe `1.1.0`, which is the intended minor-version
signal for the shape addition.

## git status --short

```
 M dev/failure_store/store.py
 M dev/test_tekmerion_api.py
 M schemas/tekmerion.api-request.v1.json
 M schemas/tekmerion.api-response.v1.json
 M schemas/tekmerion.evidence-status-result.v1.json
 M tools/tekmerion_api.py
?? research/axis-a/supersessions.json
?? research/receipts/xcii496-supersession.md
?? tests/test_supersession.py
?? tools/supersession.py
```
