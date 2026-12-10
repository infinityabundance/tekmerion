# XCII.471 — scoped reference API over the assurance tools (P1.2 / T11.86.6)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, `HEAD b5ddf11` (`T11.86.3: add a content-addressed failure store`).
- **Task:** P1.2 / T11.86.6. Implement a scoped, model-agnostic reference API over
  the existing assurance tools, with versioned JSON schemas, an external-agent
  workflow demonstration and tests. Leave the edits for orchestrator review.
- **Status:** development/reference interface only. **No new proof, no kernel or
  HOL run, no cargo, no network.** The API reads existing committed evidence and
  reuses the shipped authorities.
- **Working tree:** edits are uncommitted; nothing was committed, pushed or
  tagged.

## 1. Boundary

New files:

| Path | Purpose |
|---|---|
| `tools/tekmerion_api.py` | The reference JSON CLI: nine read-only operations, fixed envelope, stable error classes, canonical JSON, path safety. |
| `schemas/tekmerion.api-response.v1.json` | Response envelope schema. |
| `schemas/tekmerion.api-request.v1.json` | Logical request schema. |
| `schemas/tekmerion.capabilities-result.v1.json` | Capability discovery result. |
| `schemas/tekmerion.claim-assessment-result.v1.json` | Claim result (status, residual, suggestions). |
| `schemas/tekmerion.evidence-status-result.v1.json` | Aggregated task evidence status. |
| `schemas/tekmerion.failure-result.v1.json` | Failure list/show/graph/negative result. |
| `schemas/tekmerion.withholding-status-result.v1.json` | Withholding protocol status. |
| `schemas/tekmerion.coverage-summary-result.v1.json` | Coverage summary and consistency checks. |
| `dev/test_tekmerion_api.py` | 26 `unittest` tests: capability discovery, both real claims, every failure view, withholding, coverage, unknown operation, missing file, malformed JSON, path traversal, canonical JSON, exit codes, no traceback leakage. |
| `dev/agent_workflow_demo.py` | External-agent-style client that drives the API through the documented read-only sequence. It imports no internal module. |
| `research/assessments/xcii471-ai-api.md` | This assessment. |

Nothing under `src/**`, `Cargo.toml`, `TODO.md`, the top-level `README.md`,
`CLAIMS.md`, any evidence bundle, failure object or frozen file was changed.
The API does not write to the repository.

## 2. This is a reference CLI, not a production network service

`tools/tekmerion_api.py` is a **development/reference interface**. In one line:
this is a reference CLI, not a production network service. It runs as a local
Python process and returns one JSON document on stdout.

The API has no server, no daemon, no network listener, no authentication,
authorization, rate limiting, request logging or deployment surface.

The API is also **not a new authority**. Its claim status is the status produced
by `tools/claim_assessment.py`; its withholding status is the output of
`tools/evidence_dimensions.py --check-withholding`; its failure views are read
from `dev/failure_store/store.py`; its coverage view is the committed
`research/axis-a/coverage-summary.json`. It reuses those authorities rather than
duplicating them.

**Suggested repairs are never accepted evidence.** A response may carry a
`residual` and a `suggestion` / `next_action`, but every suggestion is labelled
`"label": "suggestion"` and `"status": "suggestion"` and carries
`"is_evidence": false`, `"admitted": false` and `"checked": false`. The
`promotion` record reports zero admitted and zero checked suggestions and
`evidence_from_suggestions: false`. A suggestion does not change a claim status,
does not validate a role, and is never used to derive any status.

The envelope repeats the trust boundary in every response:

```json
{
  "authority": "existing-tools-only",
  "kind": "reference-cli",
  "mutates_repository": false,
  "network": false,
  "production_service": false,
  "promotion": "none",
  "suggestions_are_evidence": false
}
```

## 2a. Packaging status and limitation (T11.87.5)

The versioned API schemas now ship with the crate. `Cargo.toml`'s `include`
list contains `schemas/**`, so all eight files under `schemas/` are part of the
published package:

```text
schemas/tekmerion.api-request.v1.json
schemas/tekmerion.api-response.v1.json
schemas/tekmerion.capabilities-result.v1.json
schemas/tekmerion.claim-assessment-result.v1.json
schemas/tekmerion.coverage-summary-result.v1.json
schemas/tekmerion.evidence-status-result.v1.json
schemas/tekmerion.failure-result.v1.json
schemas/tekmerion.withholding-status-result.v1.json
```

`tools/**` was already included, so the reference CLI and the two authority
modules it invokes (`tools/claim_assessment.py` and
`tools/evidence_dimensions.py`) ship as well.

**The reference CLI is still repository-only.** `dev/**` is deliberately *not*
in `include`. `tools/tekmerion_api.py` imports `dev/failure_store/store.py` and
reads repository data at:

```text
dev/failure_store/store.py
research/failures/
research/axis-a/coverage.csv
research/axis-a/coverage-summary.json
research/assessments/claims/
research/protocols/withholding.json
research/evidence/
```

A consumer of the crate therefore gets the schemas and the Python tools, but
must have a repository checkout to run the full reference CLI. This is a
documented packaging boundary, not a claim that the CLI is self-contained. The
agent interface is intended to ship as a separate package that owns its data
dependencies; it is not moved into this crate.

The packaging check recorded here is **static**. `cargo package --list` was not
run because available memory was 3 GB, below the project's 3x cap rule. The
static check read `Cargo.toml` with `tomllib`, expanded the `include` patterns
and matched the working tree:

- `schemas/**` matches all 8 schema files;
- `dev/**` matches 0 files;
- `tools/tekmerion_api.py`, `tools/claim_assessment.py` and
  `tools/evidence_dimensions.py` match;
- `dev/failure_store/store.py` does not match.

`Cargo.toml` also records this boundary under
`[package.metadata.tekmerion.packaging]`. No source file was changed; the only
changes are `Cargo.toml` and this documentation.

## 3. Operations

Every operation is read-only and idempotent. Responses are deterministic: lists
are sorted, and the JSON is canonical (sorted keys, `(",", ":")` separators,
UTF-8, `ensure_ascii=False`).

| Operation | Input | Reused authority | Result |
|---|---|---|---|
| `capabilities` | none | this tool | Operations, schemas, error classes, exit codes, authority map. |
| `evidence.status` | `--task TASK` | coverage table, `claim_assessment.py`, evidence manifest, failure store | Coverage row, matching claims, bundle presence, matching failures, aggregate status. |
| `claim.assess` | `--claim FILE` | `claim_assessment.py --json` | Full assessment, validated roles, typed residual, labelled suggestions. |
| `failure.list` | none | `FailureStore.records("event")` | Every event, derived kind/category, counts. |
| `failure.show` | `--id ID` (full id or unique prefix) | failure store | Event, diagnoses, links, negative knowledge, next actions. |
| `failure.graph` | none | `FailureStore.records("link")` | Sorted edges with direction meaning and counts. |
| `failure.negative` | none | failure store, `may_exclude` | Negative knowledge with authority and exclusion result. |
| `withholding.status` | none | `evidence_dimensions.py --check-withholding` | Declared status, records/accepted counts, validator output. |
| `coverage.summary` | none | committed coverage summary | Summary plus six derived consistency checks. |

Exit status is stable:

| Exit | Meaning |
|---|---|
| `0` | Success: claim `ESTABLISHED`, or a read returned its data. |
| `1` | Claim assessment completed but the claim is not `ESTABLISHED` (`UNRESOLVED`, `REFUTED` or `STALE`). |
| `2` | `invalid-input`: malformed request, malformed JSON, ambiguous id prefix. |
| `3` | `not-found`: missing claim file, event id, store or summary. |
| `4` | `unknown-operation`. |
| `5` | `refused`: absolute path, `..` traversal, task path shape, or validator refusal. |
| `70` | `internal`: an unexpected defect, reported as JSON, never a traceback. |

The five error classes are `unknown-operation`, `invalid-input`, `not-found`,
`refused` and `internal`. Every error response has the fixed envelope with
`ok: false`, a `status` of `error` or `refused`, and an
`error: {code, message, detail, retryable}` object.

### 3.1 Path and input rules

- `--claim` is repository-relative. An absolute path is refused with
  `refused/absolute-path`; any `..` component is refused with
  `refused/parent-traversal`; a resolved path that escapes the repository is
  refused with `refused/outside-repository`.
- `--task` must look like `arch.op.THEOREM`; path separators and `..` are
  refused. It is used only for lookups, never as a path.
- Inputs are never interpolated into a shell. Subprocesses receive argument
  lists.
- `--repo DIR` is the session root (default: the tool's repository). It exists so
  the tests can point at throwaway fixtures.

## 4. Schemas

The schemas are versioned and stored twice, deliberately:

- canonically as the `SCHEMAS` dictionary in `tools/tekmerion_api.py`;
- as files under `schemas/`, one per document.

`dev/test_tekmerion_api.py::CapabilityTest.test_schema_files_match_the_embedded_schemas`
asserts that every file equals the embedded definition, and
`test_capabilities_lists_every_operation` asserts that every file is present and
canonical. The tool uses a small built-in validator (no dependency) supporting
`type`, `required`, `properties`, `additionalProperties`, `items`, `enum`,
`const` and `minLength`. Every successful result is checked against its result
schema, and every response is checked against the envelope schema before it is
emitted. A response that fails its own schema is replaced by an `internal` error
instead of emitting malformed data.

Schema identifiers:

| Schema id | File |
|---|---|
| `tekmerion.api-response/1` | `schemas/tekmerion.api-response.v1.json` |
| `tekmerion.api-request/1` | `schemas/tekmerion.api-request.v1.json` |
| `tekmerion.capabilities/1` | `schemas/tekmerion.capabilities-result.v1.json` |
| `tekmerion.api-claim-assessment/1` | `schemas/tekmerion.claim-assessment-result.v1.json` |
| `tekmerion.api-evidence-status/1` | `schemas/tekmerion.evidence-status-result.v1.json` |
| `tekmerion.api-failure/1` | `schemas/tekmerion.failure-result.v1.json` |
| `tekmerion.api-withholding-status/1` | `schemas/tekmerion.withholding-status-result.v1.json` |
| `tekmerion.api-coverage-summary/1` | `schemas/tekmerion.coverage-summary-result.v1.json` |

## 5. Commands and verbatim output

### 5.1 Compile

```text
$ python3 -m py_compile tools/tekmerion_api.py dev/agent_workflow_demo.py
(no output; exit status 0)
```

### 5.2 Tests

```text
$ python3 -m unittest dev/test_tekmerion_api.py -v
test_capabilities_lists_every_operation (dev.test_tekmerion_api.CapabilityTest.test_capabilities_lists_every_operation) ... ok
test_capability_schema_rows_are_present_and_canonical (dev.test_tekmerion_api.CapabilityTest.test_capability_schema_rows_are_present_and_canonical) ... ok
test_schema_files_match_the_embedded_schemas (dev.test_tekmerion_api.CapabilityTest.test_schema_files_match_the_embedded_schemas) ... ok
test_absolute_and_parent_paths_are_refused (dev.test_tekmerion_api.ClaimTest.test_absolute_and_parent_paths_are_refused) ... ok
test_established_x86_checked_claim (dev.test_tekmerion_api.ClaimTest.test_established_x86_checked_claim) ... ok
test_malformed_claim_json_is_invalid_input (dev.test_tekmerion_api.ClaimTest.test_malformed_claim_json_is_invalid_input) ... ok
test_missing_claim_file_is_not_found (dev.test_tekmerion_api.ClaimTest.test_missing_claim_file_is_not_found) ... ok
test_output_is_canonical_json (dev.test_tekmerion_api.ClaimTest.test_output_is_canonical_json) ... ok
test_variant_a_stays_unresolved_without_kernel_evidence (dev.test_tekmerion_api.ClaimTest.test_variant_a_stays_unresolved_without_kernel_evidence) ... ok
test_every_success_response_satisfies_its_schema (dev.test_tekmerion_api.ErrorContractTest.test_every_success_response_satisfies_its_schema) ... ok
test_missing_operation_and_arguments (dev.test_tekmerion_api.ErrorContractTest.test_missing_operation_and_arguments) ... ok
test_no_traceback_leakage_across_error_classes (dev.test_tekmerion_api.ErrorContractTest.test_no_traceback_leakage_across_error_classes) ... ok
test_unknown_operation (dev.test_tekmerion_api.ErrorContractTest.test_unknown_operation) ... ok
test_unknown_option_and_duplicate_argument (dev.test_tekmerion_api.ErrorContractTest.test_unknown_option_and_duplicate_argument) ... ok
test_reads_are_idempotent (dev.test_tekmerion_api.EvidenceStatusTest.test_reads_are_idempotent) ... ok
test_task_validation_rejects_path_shapes (dev.test_tekmerion_api.EvidenceStatusTest.test_task_validation_rejects_path_shapes) ... ok
test_unknown_task_is_uncovered_not_a_crash (dev.test_tekmerion_api.EvidenceStatusTest.test_unknown_task_is_uncovered_not_a_crash) ... ok
test_x86_task_aggregates_checked_evidence_and_unresolved_claim (dev.test_tekmerion_api.EvidenceStatusTest.test_x86_task_aggregates_checked_evidence_and_unresolved_claim) ... ok
test_graph (dev.test_tekmerion_api.FailureStoreTest.test_graph) ... ok
test_list_is_deterministic_and_complete (dev.test_tekmerion_api.FailureStoreTest.test_list_is_deterministic_and_complete) ... ok
test_negative_knowledge_never_excludes (dev.test_tekmerion_api.FailureStoreTest.test_negative_knowledge_never_excludes) ... ok
test_show_full_id_and_unique_prefix (dev.test_tekmerion_api.FailureStoreTest.test_show_full_id_and_unique_prefix) ... ok
test_show_missing_and_ambiguous_ids (dev.test_tekmerion_api.FailureStoreTest.test_show_missing_and_ambiguous_ids) ... ok
test_show_positional_id_matches_flag_form (dev.test_tekmerion_api.FailureStoreTest.test_show_positional_id_matches_flag_form) ... ok
test_coverage_summary (dev.test_tekmerion_api.WithholdingAndCoverageTest.test_coverage_summary) ... ok
test_withholding_defined_no_runs (dev.test_tekmerion_api.WithholdingAndCoverageTest.test_withholding_defined_no_runs) ... ok

----------------------------------------------------------------------
Ran 26 tests in 2.444s

OK
```

### 5.3 Capabilities

The canonical one-line form is `python3 tools/tekmerion_api.py capabilities --json`.
`--json` is a no-op because the output is always JSON; `--pretty` changes only
the whitespace. The exact command below is the readable form.

```text
$ python3 tools/tekmerion_api.py capabilities --json --pretty
{
  "api_version": "1.0.0",
  "error": null,
  "ok": true,
  "operation": "capabilities",
  "result": {
    "api_version": "1.0.0",
    "authority": {
      "claim_assessment": "tools/claim_assessment.py (subprocess, --json)",
      "coverage": "research/axis-a/coverage-summary.json (read-only)",
      "failure_store": "dev/failure_store/store.py (imported, read-only)",
      "reuse": "these authorities are reused, not duplicated",
      "withholding": "tools/evidence_dimensions.py --check-withholding"
    },
    "error_codes": [
      "internal",
      "invalid-input",
      "not-found",
      "refused",
      "unknown-operation"
    ],
    "exit_codes": {
      "0": "success",
      "1": "claim not established",
      "2": "invalid-input",
      "3": "not-found",
      "4": "unknown-operation",
      "5": "refused",
      "70": "internal"
    },
    "operations": [
      {
        "arguments": [],
        "idempotent": true,
        "mutating": false,
        "name": "capabilities",
        "summary": "List operations, schemas, error classes and exit codes."
      },
      {
        "arguments": [
          "--claim FILE"
        ],
        "idempotent": true,
        "mutating": false,
        "name": "claim.assess",
        "summary": "Assess one typed claim and return its residual and suggestions."
      },
      {
        "arguments": [],
        "idempotent": true,
        "mutating": false,
        "name": "coverage.summary",
        "summary": "Return the read-only Axis A coverage summary and consistency checks."
      },
      {
        "arguments": [
          "--task TASK"
        ],
        "idempotent": true,
        "mutating": false,
        "name": "evidence.status",
        "summary": "Aggregate coverage, claims, bundle presence and failures for one task."
      },
      {
        "arguments": [],
        "idempotent": true,
        "mutating": false,
        "name": "failure.graph",
        "summary": "Return the sorted failure link graph."
      },
      {
        "arguments": [],
        "idempotent": true,
        "mutating": false,
        "name": "failure.list",
        "summary": "Return every failure event in deterministic id order."
      },
      {
        "arguments": [],
        "idempotent": true,
        "mutating": false,
        "name": "failure.negative",
        "summary": "Return negative knowledge with its exclusion authority."
      },
      {
        "arguments": [
          "--id ID"
        ],
        "idempotent": true,
        "mutating": false,
        "name": "failure.show",
        "summary": "Return one failure event with diagnoses, links and negative knowledge."
      },
      {
        "arguments": [],
        "idempotent": true,
        "mutating": false,
        "name": "withholding.status",
        "summary": "Return the withholding protocol status and validator output."
      }
    ],
    "schemas": [
      {
        "id": "tekmerion.api-response/1",
        "key": "api-response",
        "matches_canonical": true,
        "path": "schemas/tekmerion.api-response.v1.json",
        "present": true,
        "sha256": "78a08fdc517125ba698a0e62475fb9f47c5a505fc20c0776398ed115e300b69f"
      },
      {
        "id": "tekmerion.capabilities/1",
        "key": "capabilities-result",
        "matches_canonical": true,
        "path": "schemas/tekmerion.capabilities-result.v1.json",
        "present": true,
        "sha256": "d98007530ec3b40bfd5c08c581813869f91373c956f1a08f36a59e761fd00e5a"
      },
      {
        "id": "tekmerion.api-claim-assessment/1",
        "key": "claim-assessment-result",
        "matches_canonical": true,
        "path": "schemas/tekmerion.claim-assessment-result.v1.json",
        "present": true,
        "sha256": "ae688db43bde6d6940e57846d5a03d59e1429f9eb77e984bcbcc14cd5a161784"
      },
      {
        "id": "tekmerion.api-coverage-summary/1",
        "key": "coverage-summary-result",
        "matches_canonical": true,
        "path": "schemas/tekmerion.coverage-summary-result.v1.json",
        "present": true,
        "sha256": "dd845965ddf094b427b63cd9ce4601f7b46ec4d78d4ced57a3577d93e2155713"
      },
      {
        "id": "tekmerion.api-evidence-status/1",
        "key": "evidence-status-result",
        "matches_canonical": true,
        "path": "schemas/tekmerion.evidence-status-result.v1.json",
        "present": true,
        "sha256": "ee3b76cdd3cd7dedc4aba76ce77371ef3a1b18d8e736423b343735ebf734391c"
      },
      {
        "id": "tekmerion.api-failure/1",
        "key": "failure-result",
        "matches_canonical": true,
        "path": "schemas/tekmerion.failure-result.v1.json",
        "present": true,
        "sha256": "144aaefc395ce2c32e0b16dbfae9a78a8776ae43c0b7e2700bde8eb743010917"
      },
      {
        "id": "tekmerion.api-request/1",
        "key": "request",
        "matches_canonical": true,
        "path": "schemas/tekmerion.api-request.v1.json",
        "present": true,
        "sha256": "9aa3838061ddb07f4e78fc60af3f44c8630eb3b7a28596221bdc3db087678b68"
      },
      {
        "id": "tekmerion.api-withholding-status/1",
        "key": "withholding-status-result",
        "matches_canonical": true,
        "path": "schemas/tekmerion.withholding-status-result.v1.json",
        "present": true,
        "sha256": "f48258f6d825eaf14ad57b9c057e744168f9b4730ad512c9f60ca081ba232c30"
      }
    ],
    "trust_boundary": {
      "authority": "existing-tools-only",
      "kind": "reference-cli",
      "mutates_repository": false,
      "network": false,
      "note": "Read-only reference interface. It reuses tools/claim_assessment.py, tools/evidence_dimensions.py and dev/failure_store/store.py. A suggestion returned by this API is never admitted or checked evidence.",
      "production_service": false,
      "promotion": "none",
      "suggestions_are_evidence": false
    }
  },
  "schema": "tekmerion.api-response/1",
  "status": "ok",
  "trust_boundary": {
    "authority": "existing-tools-only",
    "kind": "reference-cli",
    "mutates_repository": false,
    "network": false,
    "note": "Read-only reference interface. It reuses tools/claim_assessment.py, tools/evidence_dimensions.py and dev/failure_store/store.py. A suggestion returned by this API is never admitted or checked evidence.",
    "production_service": false,
    "promotion": "none",
    "suggestions_are_evidence": false
  }
}
```

### 5.4 External-agent workflow demonstration

The demo is a client only: it imports no internal module and reads no repository
file directly. It fails if the refusal state is misreported or a suggestion is
promoted.

```text
$ python3 dev/agent_workflow_demo.py
Tekmerion reference API — external-agent workflow
repository: /mnt/1tb_kingston/Tekmerion
client: dev/agent_workflow_demo.py (API subprocess only, no imports)

[1/6] capabilities
    exit=0 ok=True status=ok
    operations=9 schemas_ready=8/8
    authority=tools/claim_assessment.py (subprocess, --json)

[2/6] evidence.status --task x86.bignum_madd.BIGNUM_MADD_CORRECT
    exit=0 aggregate=mixed
    coverage.status=official_accepted
    evidence_bundle.verdict_status=checked admitted=false
    claim x86-bignum-madd-checked: ESTABLISHED
    claim variant-a-generalises: UNRESOLVED
    matching failure events=3

[3/6] claim.assess --claim research/assessments/claims/variant-a-generalises.claim.json
    exit=1 ok=True api_status=not-established
    assessment.status=UNRESOLVED
    validated_roles=variant_a_transfer
    missing evidence=variant_a_kernel_verdict reason=no-checked-verdict
    suggestions=2 admitted=0 checked=0

[4/6] failure.list
    exit=0 events=8
    selected 317fe20b63c467839e3ca8013d21d1434dcc20007fc45c9d770c58c7b06ac5b6 backend_exception implementation-fault logical_invalidity=false

[5/6] failure.show --id 317fe20b63c4
    exit=0 diagnoses=2 links=2 negative=1
    event.observation.kernel_verdict=absent
    next-action [suggestion] a sealed kernel verdict is absent; a future sealed close is a suggestion, not evidence established by this observation
    next-action [suggestion] do not treat this observation as a refutation or exclude its domain; logical_invalidity is false
    next-action [suggestion] the resolved_by link is a hypothesis; the resolution is not independently established
    next-action [suggestion] the replay command is recorded but was not run for this item; re-running it is a suggestion and produces no evidence by itself

[6/6] promotion check
    assessment.status=UNRESOLVED (unchanged)
    kernel-role-validated=false
    suggestions: admitted=0 checked=0 evidence_from_suggestions=false

RESULT: refusal state correctly reported; no suggestion was promoted.
```

### 5.5 Withholding status

```text
$ python3 tools/tekmerion_api.py withholding.status --pretty
{
  "api_version": "1.0.0",
  "error": null,
  "ok": true,
  "operation": "withholding.status",
  "result": {
    "accepted": 0,
    "declared_status": "defined-no-runs",
    "interpretation": "the protocol is defined but has no runs; independent construction is unknown, not established",
    "protocol": "target-proof-withholding",
    "protocol_path": "research/protocols/withholding.json",
    "record_count": 0,
    "sha256": "1e9e0ef21ce20f2c43858d9ccfbaed663f840e0d1d42e4825004114c293d641f",
    "validator": {
      "command": "python3 tools/evidence_dimensions.py --check-withholding research/protocols/withholding.json",
      "exit": 0,
      "ok": true,
      "output": [
        "records 0",
        "accepted 0"
      ]
    },
    "version": 1
  },
  "schema": "tekmerion.api-response/1",
  "status": "ok",
  "trust_boundary": {
    "authority": "existing-tools-only",
    "kind": "reference-cli",
    "mutates_repository": false,
    "network": false,
    "note": "Read-only reference interface. It reuses tools/claim_assessment.py, tools/evidence_dimensions.py and dev/failure_store/store.py. A suggestion returned by this API is never admitted or checked evidence.",
    "production_service": false,
    "promotion": "none",
    "suggestions_are_evidence": false
  }
}
```

### 5.6 Coverage summary

```text
$ python3 tools/tekmerion_api.py coverage.summary --pretty
{
  "api_version": "1.0.0",
  "error": null,
  "ok": true,
  "operation": "coverage.summary",
  "result": {
    "consistency": {
      "accepted_is_sum_of_arch": true,
      "failures_are_sum_of_arch": true,
      "statuses_partition_total": true,
      "superseded_is_sum_of_arch": true,
      "total_is_sum_of_arch": true,
      "unsupported_is_sum_of_arch": true
    },
    "path": "research/axis-a/coverage-summary.json",
    "sha256": "bd8501756760e675c47cf4b6a07c6a750eb08856d9d96633ec90f2066d280201",
    "status": "consistent",
    "summary": {
      "arm": 463,
      "by_arch": {
        "arm": {
          "accepted": 120,
          "official_failure": 0,
          "superseded": 0,
          "unsupported": 343
        },
        "x86": {
          "accepted": 136,
          "official_failure": 0,
          "superseded": 0,
          "unsupported": 299
        }
      },
      "construction": {
        "generated": 212,
        "transplanted": 44
      },
      "corpus": "s2n-bignum-bench v1.1 functional_correctness",
      "official_accepted": 256,
      "official_failure": 0,
      "provenance": {
        "mixed": 67,
        "ported": 72,
        "structural": 117
      },
      "source": "research/receipts/xcii1-official-eval-48.csv (48) + xcii2-official-eval-triple.csv + xcii2-official-eval-half.csv (6) + xcii2-official-eval-heldout.csv + xcii2-official-eval-dualc.csv (4) + xcii2-official-eval-p521.csv + xcii4-official-eval-sqr48alt.csv (1) + xcii5-official-eval-armschoolbook.csv (5) + xcii7-official-eval-x86-schoolbook.csv (6) + xcii9-official-eval-p521-triple.csv (1, supersedes the p521 FAIL) + xcii12-official-eval-karatsuba.csv (1) + xcii13-official-eval-karatsuba-mul.csv (1) + xcii14-official-eval-karatsuba-3limb.csv (2) + xcii15-official-eval-x86-fastmul.csv (6) + xcii16-official-eval-modp.csv (4) + xcii17-official-eval-montgomery.csv (6) + xcii18-official-eval-amontmul.csv (2; the six non-alt Montgomery closes are EXCLUDED, see xcii18 receipt) + xcii19-official-eval-x86-montgomery.csv (6) + xcii20-official-eval-x86-montgomery2.csv (8) + xcii31-official-eval-mod-condsub.csv (4) + xcii32-official-eval-mod-condsub.csv (4) + xcii33-official-eval-byte-order.csv (28) + xcii35-official-eval-word.csv (14) + xcii36-official-eval-fixed-width.csv (14) + xcii41-official-eval-short-loop.csv (8; independently re-verified 2026-12-04) + xcii42-official-eval-loop-ext.csv (6) + xcii43-official-eval-copy.csv (2) + xcii46-official-eval-comparisons.csv (14) + xcii48-official-eval-optadd.csv (2) + xcii50-official-eval-optsub.csv (4) + xcii52-official-eval-pow2.csv (2) + xcii53-official-eval-modular-loops.csv (8) + xcii55-official-eval-scan.csv (12) + xcii58-official-eval-madd-shifts.csv (6; its two `bignum_madd` rows are now `superseded`, XCII.81, because the current tree refuses the madd close) + xcii85-official-eval-add.csv (1) + xcii89-official-eval-sub.csv (1) + xcii96-official-eval-x86add.csv (1) + xcii98-official-eval-x86sub.csv (1) + xcii100-official-eval-windows.csv (2) (frozen official runs); xcii245-official-eval-madd.csv (1, re-evaluated from XCII.245) + xcii321-official-eval-muladd.csv (1, the exposed-analogue muladd_const route) + xcii403-madd-closure.md (1, the sealed x86 bignum_madd verdict)",
      "status_vocabulary": [
        "unsupported",
        "generated",
        "official_failure",
        "official_timeout",
        "official_accepted",
        "superseded",
        "stale"
      ],
      "superseded": 0,
      "superseded_tasks": [],
      "total": 898,
      "unsupported": 642,
      "x86": 435
    }
  },
  "schema": "tekmerion.api-response/1",
  "status": "ok",
  "trust_boundary": {
    "authority": "existing-tools-only",
    "kind": "reference-cli",
    "mutates_repository": false,
    "network": false,
    "note": "Read-only reference interface. It reuses tools/claim_assessment.py, tools/evidence_dimensions.py and dev/failure_store/store.py. A suggestion returned by this API is never admitted or checked evidence.",
    "production_service": false,
    "promotion": "none",
    "suggestions_are_evidence": false
  }
}
```

### 5.7 Receipt lint

```text
$ python3 tools/receipt_lint.py
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

### 5.8 Working tree

```text
$ git status --short
?? dev/agent_workflow_demo.py
?? dev/test_tekmerion_api.py
?? research/assessments/xcii471-ai-api.md
?? schemas/
?? tools/tekmerion_api.py
```

## 6. What is demonstrated

- An external-agent-style client completes the documented read-only sequence
  using only the API subprocess and JSON envelopes: capabilities → x86 evidence
  status → variant-A claim assessment → matching failure event → its next
  actions → promotion check.
- Capability discovery reports nine operations, eight present canonical
  schemas, the five error classes and the stable exit-code table.
- The established x86 `checked` claim is returned as `ESTABLISHED` with
  `construction_record` and `evidence_bundle` validated and an empty residual.
- The variant-A generalisation claim is returned as `UNRESOLVED` with only
  `variant_a_transfer` validated; the transfer role supports `transferred`, not
  `generalises`. The missing kernel role is typed as `MissingEvidence` with
  reason `no-checked-verdict`, and the missing mechanism is typed as
  `MissingMechanism` for `generalises`.
- The matching failure event is `317fe20b…`, an `backend_exception` in the
  `implementation-fault` category with `logical_invalidity: false`. Its diagnoses,
  links (`resolved_by` kept as a hypothesis) and negative knowledge are returned.
- Every next action is labelled `suggestion`, with `admitted: false` and
  `checked: false`. The promotion record reports zero admitted, zero checked and
  `evidence_from_suggestions: false`.
- Withholding is `defined-no-runs` with zero records and zero accepted; the
  validator exits 0. The interpretation says independent construction is
  unknown, not established.
- The coverage summary is returned from the committed file and six derived
  consistency checks all hold.
- Unknown operations, missing files, malformed JSON, ambiguous ids and path
  traversal return typed JSON errors with stable exit codes and no traceback.
- Responses are canonical JSON and repeated reads are byte-identical.

## 7. What is not demonstrated, and is not claimed

- **No production service.** There is no server, no network listener, no
  authentication, no authorization, no rate limit and no deployment. It is a
  local reference CLI.
- **No new authority.** The API does not establish, admit or promote anything.
  Claim status is the shipped claim tool's status; withholding status is the
  shipped validator's status; failure views are the shipped store's records.
- **No suggested repair is evidence.** A suggestion is explicitly labelled and
  carries `admitted: false` and `checked: false`. It never changes a status.
- **No proof, kernel, HOL, cargo or network run.** The API only reads committed
  files and invokes the shipped Python tools.
- **Variant-A remains unresolved.** The transfer receipt records an emitted
  answer but no sealed kernel verdict for the variant object; the generalisation
  is not established.
- **The failure event is not a refutation.** It is a backend/tactic exception
  with `logical_invalidity: false`; it does not refute the theorem and does not
  exclude its domain.
- **Coverage and withholding summaries are not admissions.** They report
  committed state; they do not validate a proof, bind an artifact or admit an
  observation.

## 8. Reproduction

```sh
python3 -m py_compile tools/tekmerion_api.py dev/agent_workflow_demo.py
python3 -m unittest dev/test_tekmerion_api.py -v
python3 tools/tekmerion_api.py capabilities --json
python3 tools/tekmerion_api.py capabilities --json --pretty
python3 dev/agent_workflow_demo.py
python3 tools/tekmerion_api.py evidence.status --task x86.bignum_madd.BIGNUM_MADD_CORRECT
python3 tools/tekmerion_api.py claim.assess --claim research/assessments/claims/x86-bignum-madd-checked.claim.json
python3 tools/tekmerion_api.py claim.assess --claim research/assessments/claims/variant-a-generalises.claim.json
python3 tools/tekmerion_api.py failure.list
python3 tools/tekmerion_api.py failure.show --id 317fe20b63c4
python3 tools/tekmerion_api.py failure.graph
python3 tools/tekmerion_api.py failure.negative
python3 tools/tekmerion_api.py withholding.status --pretty
python3 tools/tekmerion_api.py coverage.summary --pretty
python3 tools/receipt_lint.py
git status --short
```
