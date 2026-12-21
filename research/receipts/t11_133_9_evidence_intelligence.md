# T11.133.9 — Evidence impact/counterfactuals, coverage intelligence and evidence portability (receipt)

- **Task:** T11.133.9 — read-only `diff --against HEAD` evidence comparison, `impact` dependency/counterfactual queries, coverage `--group-by obstruction|arithmetic-family` and `--opportunities`, portable evidence `inspect`/`export`, and offline self-contained certificate checking. Native Rust CLI; no new dependency, no Python runtime, no network.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `032d4db8`. Working-tree changes only; nothing committed, pushed, switched or amended.
- **Language/authority:** native Rust only; no `.py` file was opened or modified; protected paths (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`, answer text) were never opened or listed. `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).
- **Measurement directory:** `research/receipts/t11_133_9-measurements/` (all changed/added source, schema, test, receipt and measurement blobs are below 8,388,608 bytes; see `blob-sizes.txt`).

## 1. Files changed / added

Modified:
- `src/bin/tekmerion.rs` — `diff --against <ref>` mode (two-run-id mode preserved), `impact <artifact>`, `evidence inspect|export <target>`, `coverage --group-by obstruction|arithmetic-family` and `--opportunities`; human help topics for the new surface; token controls remain global (`--summary`, `--fields`, `--max-output-bytes`, `--artifact-ref`, `--output`).
- `src/tools/coverage.rs` — additive `build_dashboard_ext` (existing `build_dashboard` signature/behaviour preserved) attaching grouping and opportunities; human renderer sections.
- `src/tools/cli_contract.rs` — summary support for the new documents and coverage grouping/opportunities; schema references for `diff`, `impact`, `evidence`; new commands accepted for `--summary`/`--fields`/`--artifact-ref`.
- `src/tools/cli_discovery.rs` — machine-readable `COMMAND_HELP` entries for `impact` and `evidence`, updated `diff` and `coverage` options/notes, completion scripts updated for the new commands and options.
- `src/tools/cli_support.rs` — `COMMANDS` entries for `impact` and `evidence`, updated `diff`/`coverage` argument lists, schema inventory entries for the three added schemas.
- `src/tools/mod.rs` — registers `coverage_intelligence` and `evidence_intelligence`.
- `schemas/tekmerion.coverage-dashboard.v1.json` — additive optional properties `group_by`, `groups`, `grouping`, `opportunities`.

Added:
- `src/tools/coverage_intelligence.rs` — deterministic arithmetic-family mapping from the documented `src/bin/axis_a_families.rs` VERBS table joined to `research/axis-a/families.csv`; obstruction grouping from committed failure records and committed frontier refusal/diagnostic fields only (unclassified rows are `(ungrouped)` with a reason); ranked opportunity view from committed frontier leverage with explicit overlap/non-guarantee caveats.
- `src/tools/evidence_intelligence.rs` — read-only git-plumbing `diff --against` (unaffected/invalidated/recheck/new obligations/size/memory/proof-construction/dependency/new-assumption sections and profile-derived re-verification estimate); `impact` artifact resolution and established-vs-predicted dependency/counterfactual queries; portable evidence `inspect`/`export` with integrity, requirements, assumptions-or-unknown, provenance, dependencies, offline recheck status, payload or stable reference.
- `schemas/tekmerion.evidence-diff.v1.json` (`tekmerion.evidence-diff/1`)
- `schemas/tekmerion.evidence-impact.v1.json` (`tekmerion.evidence-impact/1`)
- `schemas/tekmerion.evidence-portable.v1.json` (`tekmerion.evidence-portable/1`)
- `tests/t11_133_9_evidence_intelligence.rs` (6 integration tests)
- `research/receipts/t11_133_9_evidence_intelligence.md` and `research/receipts/t11_133_9-measurements/**`

No `research/rust-port-inventory.{json,md}` change was needed: `port_inventory --check` remains green (`port-inventory-check.txt`).

## 2. Implementation summary

### 2.1 `diff --against <ref>`

- Uses read-only git plumbing (`git --no-optional-locks -C <repo> --no-pager -c core.quotepath=off`): `rev-parse --is-inside-work-tree`, `rev-parse --verify --quiet <ref>^{commit}`, `ls-tree -r --name-only -z`, `diff --name-status --no-renames --no-ext-diff <sha> --`, `ls-files --others --exclude-standard -z`, and `show`/`cat-file -s` for ref blobs. Non-git directories fail closed with `refused` (exit 5); unknown refs fail closed with `not-found` (exit 3).
- Scope is committed evidence/certificate state: certificate files, `research/evidence/**`, claims, coverage ledgers, assumption ledger, dependency records, construction records and failure records. Non-evidence source/schema/test changes in the workspace are ignored (the working-tree no-diff case reports `no_changes=true` and `changed_paths.total=0`).
- Sections: `unaffected` (tracked ref evidence/certificates with no workspace change), `invalidated_certificates`, `invalidated_evidence`, `recheck_required`, `new_obligations` (coverage.csv tasks added vs ref), `certificate_size_regressions` (bytes increased vs ref), `memory_regressions` (numeric recorded memory metric increase in changed committed JSON records only; otherwise unavailable with reason), `proof_construction_changes` (coverage construction/status changes and construction-record files), `dependency_changes` (capability-dependency-graph edge add/remove plus changed dependency records; unavailable if no graph/records), `new_assumptions` (entries added to `research/assumptions.json`), and `estimated_reverification`.
- `estimated_reverification` is computed only from the real local `ProfileStore` (`verify|certificate` estimate per changed certificate) and is `available=false` with a reason when the profile store or profile is absent; no ETA is invented.
- Output is deterministic (sorted paths/items, no timestamps), bounded (item caps with `omitted` counts), and supports `--summary`, `--fields`, `--max-output-bytes`, `--artifact-ref`.
- `diff <run-id-a> <run-id-b>` retains the existing `runs compare` behaviour and schema `tekmerion.run-compare/1`.

### 2.2 `impact <artifact>`

- Resolves capabilities/primitives, lemma names, assumption ids, evidence bundles/members, certificates, claims and construction records by exact identifier or path; ambiguous identifiers fail closed (`invalid-input`), unknown artifacts fail closed (`not-found`), unsupported directories fail closed (`unsupported`), protected paths are refused, and coverage task ids are refused with `unknown-operation` (exit 4; `deps <task>` remains the task-dependency command, preserving the existing `t11_133_1` contract).
- Every output labels `established_dependencies` (recorded facts: capability node/edges, assumption/lemma records, manifest member digests, claim role digests, coverage rows, construction records, literal failure-record mentions) separately from `predicted_consequences` (declared heuristic frontier missing-capability membership, lemmas/assumptions literal mentions, leverage/prerequisite relationships). `label_legend.optimality_claimed=false` and `optimality_claimed=false`.
- Answers: dependents (certificates/tasks/claims/evidence bundles/construction records/obstructions), `invalid_if_changed`, obstructions affecting related tasks, `additional_relationships` (may help; overlap/non-guarantee stated), `reusable_evidence` (only digest-verified manifest members/claim roles/certificates/records), `recheck_required`, and `assumptions` (explicit record for an assumption artifact, explicit unknown with reason for artifacts that carry no assumption ledger).
- Read-only; no checker execution; bounded item lists; `--summary`/`--fields`/`--max-output-bytes`/`--artifact-ref` supported.

### 2.3 Coverage intelligence

- `coverage --group-by arithmetic-family` maps each matched coverage row's `op` through the documented VERBS table in `src/bin/axis_a_families.rs` (mirrored in `coverage_intelligence.rs`) and joins `research/axis-a/families.csv` metadata where present. Counts are computed over the matched rows only; unmatched ops would be reported as `(unclassified)`.
- `coverage --group-by obstruction` uses only committed classifications: `research/failures` records with literal task ids and `research/axis-a/coverage-frontier.json` `obligations[].refusal_overlay` / `diagnostic_evidence` fields. Rows without a committed classification go into `(ungrouped)` with `label=unknown` and a reason; when the classification sources are absent, `grouping.available=false` with the reason and every matched row is ungrouped.
- `coverage --opportunities` ranks committed frontier `leverage.entries` deterministically (rank, score, capability) with real counts and explicit caveats: `opportunities_may_overlap=true`, `does_not_guarantee_proof_closure=true`, `optimality_claimed=false`, plus overlap and closure notes. If frontier leverage is absent, `available=false` with a reason.
- Existing filters, HTML, watch/NDJSON and pagination are preserved; grouping/opportunities compose with `--summary`, `--fields`, `--limit`/`--cursor` and `--artifact-ref` (`coverage_rows` artifact ref preserved).

### 2.4 Evidence portability and offline check

- `tekmerion evidence inspect <target>` and `tekmerion evidence export <target>` emit `tekmerion.evidence-portable/1` for native certificates, claims and evidence bundles (path, file stem, task id, manifest/directory or claim id; unknown ids fail closed exit 3, unsupported kinds exit 5, protected paths refused).
- Reports: kind, path, bytes, sha256, schema/version, recomputed integrity (blob digest/length and parse/diagnostic stage report for certificates; claim role digest checks; manifest member presence/size/sha256 for bundles), verification requirements, assumptions (explicit unknown with reason where the artifact kind has no assumption ledger), provenance, dependencies, `recheck` (offline entry point, self-containment, no repo-state/network/journal requirement), `verdict_issued=false`, `optimality_claimed=false`, and `payload` (inline UTF-8 payload below the 65,536-byte cap, otherwise a content-addressed stable reference; `--summary`/`--artifact-ref` retain the reference only; `--output` writes the document).
- Bundle inspection/exports report member digests and never dump member payloads (answer/proof bytes are only hashed for integrity and never emitted).
- `tekmerion check <certificate-file> --offline [--format json]` continues to use the existing single authoritative `verify`/`refcheck` path (no duplicate verdict logic). The acceptance test writes the exported payload to a temp copy and runs `check --offline` from the temp working directory with a private state directory; it verifies the fixture and records the `offline` field note. A tampered blob payload reports `integrity.ok=false` with a reason in evidence inspection, and offline check does not report `verified`.

### 2.5 Support / deferred matrix

| Capability | Status | Notes |
|---|---|---|
| `diff --against <ref>` (git plumbing, read-only) | supported | fail-closed non-git/unknown ref; working-tree no-diff and synthetic git fixture tested |
| `diff` sections (unaffected/invalidated/recheck/new obligations/size/memory/proof/deps/assumptions) | supported | absent inputs/graphs report `available=false`/null with reason |
| Re-verification range/time | supported only from real `ProfileStore` history | profile absent → `available=false` with reason; no fabricated ETA |
| Run-to-run `diff <a> <b>` | preserved | exact `runs compare` alias, `tekmerion.run-compare/1` |
| `impact <artifact>` | supported | capability/lemma/assumption/evidence bundle-member/certificate/claim/construction record; established vs predicted labels |
| `impact` on coverage task ids | refused (`unknown-operation`, exit 4) | preserves existing `t11_133_1` contract; use `deps <task>` |
| `impact` obstructions/additions | supported where committed records exist | unavailable with reason otherwise; no optimality claim |
| `coverage --group-by arithmetic-family` | supported | op→family from documented VERBS mapping; families.csv metadata joined |
| `coverage --group-by obstruction` | supported over committed classifications only | unclassified rows `(ungrouped)` with reason; absent sources explicit unavailable |
| `coverage --opportunities` | supported | frontier leverage entries; overlap/non-guarantee caveats explicit |
| Existing coverage filters/HTML/watch/NDJSON/pagination | preserved | existing tests remain green |
| `evidence inspect` / `evidence export` | supported | certificates, claims, evidence bundles; payload bounded/stable reference |
| `evidence` payload embedding | supported below 65,536-byte inline cap | larger payloads keep stable reference; member payloads never dumped |
| `check <certificate> --offline` | supported via existing verify path | path/state-independent test from temp cwd and private state dir |
| Tampered certificate integrity | reported honestly | `integrity.ok=false`; no manufactured verdict |
| Unavailable graph / unknown artifact / protected path | explicit unavailable or fail-closed | no fabricated data |
| `explain --dependencies` | unchanged | existing T11.133.7 implementation already answers dependency questions |

## 3. Resources, builds and tests (actual outputs)

`free -g` before measurements (`free-g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          83          32           0          11          42
Swap:            125         125           0
```

Disk: `/mnt/1tb_kingston` had 46G available (`df -h`); cap 8G preflight passed.

Build (`cargo-build.txt`, capped 8G, rc 0):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo build --offline --bin tekmerion
cap.sh: group=2582363 rc=0 sampled_group_peak_rss_kb=27008 max_process_vmhwm_kb=27008 elapsed_s=0.096
```

Required test command (`cargo-test-combined.txt`, capped 8G, rc 0):

```
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_9_evidence_intelligence --test t11_133_8_flight_recorder --test t11_133_7_obstruction_intelligence --test t11_133_6_plan_estimator --test t11_133_4_ai_contract --test t11_133_1_cli_discovery
```

Result lines from the saved log:

```
tests/t11_133_1_cli_discovery.rs: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_4_ai_contract.rs: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_6_plan_estimator.rs: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_7_obstruction_intelligence.rs: test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_8_flight_recorder.rs: test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests/t11_133_9_evidence_intelligence.rs: test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=... rc=0
```

`t11_130_observability` (`cargo-test-t11_130.txt`, capped 8G, rc 101): 11 passed, 1 failed — the pre-existing host-memory doctor assertion at `tests/t11_130_observability.rs:1504`. `doctor --format json` (`doctor.json`, rc 1) reports the memory check as `status=warn`, `detail="available 42.6 GiB of 125.5 GiB (3x-16G policy gate ok=false)"`; the host has fewer than 48 GiB available. Doctor thresholds, decisions and existing tests were not changed.

New acceptance test coverage (`tests/t11_133_9_evidence_intelligence.rs`, 6 tests):
- working-tree `diff --against HEAD` no-diff, schema validation, determinism, human/summary/fields/max-output-bytes controls, unknown ref (not-found) and non-git directory (refused);
- synthetic git fixture with changed certificate, evidence member, coverage ledger (new obligation + construction change), dependency edge, assumption entry and recorded memory metric: verifies invalidated certificates, size regression, memory regression, new obligations, proof/construction change, dependency change, new assumption, profile-derived re-verification range, determinism, summary/fields/artifact-ref;
- `impact` capability/evidence/assumption/claim artifacts, established-vs-predicted labels, invalid-if-changed, reusable evidence, recheck list, bounded output, missing-graph availability and unknown-artifact fail-closed;
- coverage arithmetic-family grouping (sum of group counts equals matched rows, 47 groups, `bignum/mod` count, metadata join), obstruction grouping (unique names, classified+ungrouped equals matched, ungrouped label/reason), absent-source ungrouped honesty, opportunities ranking/caveats/real top counts, determinism, pagination/summary/fields/artifact-ref compatibility;
- evidence export→inspect→offline `check` round-trip from a temp working directory with a private state dir, export payload digest match, tampered blob integrity failure, unknown id fail-closed, unsupported kind refused, bundle inspection and export controls;
- capabilities/help/completion/schema references for the added surface, and schema validation of every new output against the committed schemas.

Schema validation is exercised in the tests via `schema_validate::validate_file` for `tekmerion.evidence-diff.v1.json`, `tekmerion.evidence-impact.v1.json`, `tekmerion.evidence-portable.v1.json`, `tekmerion.coverage-dashboard.v1.json`, `tekmerion.capabilities-cli.v1.json`, `tekmerion.capabilities-result.v1.json` and `tekmerion.completion-report.v1.json`. `schema list --json` (`schema-list.json`) reports all three added schemas with `valid_json=true` and matching ids; the pre-existing `schemas/tekmerion.engine-prediction.v1.json` parse error is unchanged and was not touched.

## 4. CLI demonstrations (actual saved outputs)

All under `research/receipts/t11_133_9-measurements/`:
- `cli-diff-head.json` (rc 0): `tekmerion.evidence-diff/1`, `no_changes=true`, `changed_paths.total=0`, unaffected certificates/evidence counted, `estimated_reverification.available=false` with reason, `memory_regressions.available=false` with reason. `cli-diff-head.txt` is the bounded human rendering.
- `cli-impact-capability.json` (rc 0): `impact bound_derivation` — established capability node/edges, predicted obligation membership, dependents tasks, leverage additional relationship, recheck list; `cli-impact-bounded.json` (rc 0) shows the truncation marker under `--max-output-bytes 1024`.
- `cli-impact-evidence.json` (rc 0): `impact research/evidence/x86.bignum_madd/MANIFEST.json` — 10 established dependency records, 1 dependent claim, 6 digest-verified reusable members, invalid-if-changed and recheck sections; `cli-impact-assumption.json` (rc 0) resolves assumption `A1` with an explicit assumption record and unknown downstream impact.
- `cli-coverage-arithmetic-family.json` (rc 0): 47 groups over 898 matched rows, unclassified rows 0, `bignum/mod` count 75 with families.csv metadata.
- `cli-coverage-obstruction.json` (rc 0): `grouping.available=true`, 57 classified rows, 841 ungrouped rows, 11 unique group names, `(ungrouped)` label `unknown` with reason.
- `cli-coverage-opportunities.json` (rc 0): 9 ranked leverage entries with real counts, `top_shared_blockers` and caveats (`opportunities_may_overlap=true`, `does_not_guarantee_proof_closure=true`, `optimality_claimed=false`); `cli-coverage-opportunities.txt` is the human view.
- `cli-evidence-inspect.json` / `cli-evidence-export.json` (rc 0): certificate portable document; integrity ok, embedded payload included on export (sha256 matches the file), output omitted on inspect, assumptions explicit unknown, offline recheck self-contained, `verdict_issued=false`. `cli-evidence-export-summary.json` (rc 0) retains only the stable reference.
- `cli-evidence-inspect-bundle.json` (rc 0): evidence bundle manifest with 6 recomputed member digests, payload omitted, `verdict_issued=false`.
- `cli-evidence-unknown.json` (rc 3): unknown evidence target fails closed with `not-found`.
- `cli-offline-check.json` (rc 0): `tekmerion check /tmp/t11_133_9-offline/add_comm_8.cert --offline --format json` on a temp copy with a private state directory outside the repository; completion report `verdict=verified` with `field_notes.offline` recorded (stderr empty, `cli-offline-check.stderr.txt`).

## 5. Governance tools (actual, saved)

- `port_inventory --check` (`port-inventory-check.txt`): `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=486788 markdown_bytes=50975`.
- `python_runtime_gate --root . --list-exceptions` (`python-runtime-gate.txt`): `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16`.
- `receipt_lint` (`receipt-lint-pre.txt` before this receipt, `receipt-lint.txt` after writing): pre-write output `receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`; post-write output is recorded verbatim in `receipt-lint.txt`.
- `git --no-optional-locks status --short` (`git-status.txt`): modified/added files are limited to the allowed source/schema/test/receipt/measurement paths; no `.py` file appears. Protected paths were never listed.

## 6. Blob sizes and honest limits

- `blob-sizes.txt` lists every changed/added source, schema, test, receipt and measurement file sorted by size. All are below 8,388,608 bytes; no evidence blob exceeds the 8 MiB limit.
- Diff scope is deliberately bounded to evidence/certificate/ledger paths; non-evidence project changes are ignored so a clean workspace compared to its own ref reports `no_changes=true`. It does not re-execute a checker and does not decide whether a changed certificate is mathematically valid.
- `memory_regressions` is reported only from numeric memory metrics recorded in changed committed JSON records (`peak_memory_bytes`, `memory_bytes`, `estimated_peak_memory_bytes`, `max_memory_bytes`, `required_memory_bytes`); if no such record changed, the section is `available=false` with a reason rather than inferred.
- `estimated_reverification` requires a local `verify|certificate` profile in the state directory; otherwise it is `available=false` with a reason. No fixed ETA or artificial range is produced.
- Obstruction grouping classifies only rows with committed failure/refusal records (57 of 898 in the current ledger); the remaining 841 rows are explicitly `(ungrouped)` with a reason. This is a coverage gap in committed metadata, not a fabricated classification.
- Opportunity ranking is the committed heuristic frontier leverage ranking: opportunities overlap, are not causal, and do not guarantee proof closure; optimality is never claimed.
- `impact` separates established committed facts from predicted consequences of declared heuristic mappings. Coverage task ids are refused with `unknown-operation` (exit 4) to preserve the existing T11.133.1 contract; `tekmerion deps <task>` is the task dependency view.
- Evidence export is self-contained for certificates/claims below the inline payload cap and keeps a content-addressed stable reference for larger payloads; bundle export embeds the manifest payload (bounded) and member digests, never member answer/proof payloads. `--summary`/`--artifact-ref` omit the inline payload and retain the stable reference.
- Offline `check` reuses the existing native verification path and still writes a local run journal into the chosen state directory; it requires no repository session, committed run journal or network. The acceptance test runs it from a temp working directory with a private state directory.
- The pre-existing `t11_130_observability` host-memory doctor assertion remains unchanged and is reported honestly; no thresholds, decisions or existing tests were changed.
- No commit, push, branch switch or amend was performed; changes remain uncommitted for the orchestrator.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
