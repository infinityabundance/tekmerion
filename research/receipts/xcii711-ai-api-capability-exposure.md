# XCII.711 — AI-facing reference API capability exposure (T11.113.3)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Task:** T11.113.3 (P0) — extend the existing read-only reference CLI
  `tools/tekmerion_api.py` to expose proof checking, proof adjudication, exact
  certificate synthesis, obstruction analysis and structured verification
  diagnostics, backed by shipped authorities/binaries.
- **Status:** development/reference interface extension only. **No new
  authority, no network or server, no proof build, no HOL/kernel run, no cargo
  run, and no human proof file was read.** Fully read-only and local.

## 1. What changed

| Path | Role |
|---|---|
| `tools/tekmerion_api.py` | Bumped `API_VERSION` `1.1.0` → `1.2.0`; added five operations, five embedded/canonical schemas, binary wrappers with bounded timeouts/process-group kill, strict argument/path validation, canonical JSON envelopes. |
| `schemas/tekmerion.api-request.v1.json`, `schemas/tekmerion.api-response.v1.json` | Version const updated to `1.2.0`. |
| `schemas/tekmerion.proof-check-result.v1.json` | New canonical schema for `proof.check`. |
| `schemas/tekmerion.proof-adjudicate-result.v1.json` | New canonical schema for `proof.adjudicate`. |
| `schemas/tekmerion.certificate-synthesis-result.v1.json` | New canonical schema for `certificate.synthesize`. |
| `schemas/tekmerion.obstruction-analysis-result.v1.json` | New canonical schema for `obstruction.analyze`. |
| `schemas/tekmerion.verification-diagnostics-result.v1.json` | New canonical schema for `verification.diagnostics`. |
| `tests/fixtures/api/adjudicate.answer.txt` | 40-byte fixture answer for `proof.adjudicate`. |
| `tests/fixtures/api/adjudicate.transcript.txt` | 262-byte structured-verdict fixture transcript for `proof.adjudicate`. |
| `tests/test_tekmerion_api_extensions.py` | 29 fixture/refusal/subprocess-failure/read-only/schema tests for the five new operations. |
| `dev/test_tekmerion_api.py` | Existing 27-test API suite updated for the fourteen-operation capability list, added operation schema coverage, and current-tree claim/coverage expectations (the x86 checked claim is now `STALE`; coverage accepted is 279/898, unsupported 619). |
| `README.md` | Development-tooling paragraph updated from nine to fourteen operations and the new capabilities/limits, citing this receipt. |
| `TODO.md` | T11.113.3 marked done with receipt pointer. |
| `research/DASHBOARD.md`, `research/dashboard.json` | Derived dashboard refresh after the TODO state change (committed separately). |

## 2. Operations added (API_VERSION 1.2.0)

| Operation | Arguments | Backing shipped authority/binary |
|---|---|---|
| `proof.check` | `--cert FILE` | `target/debug/refcheck` (or `TEKMERION_REFCHECK` test override). Thin structured wrapper: parses the stage table into `{stage, step, measure, outcome, detail, ms}` rows plus verdict/returncode/blobs and bounded raw stdout/stderr. No checker reimplementation. |
| `proof.adjudicate` | `--answer FILE --transcript FILE --exit-code N --theorem NAME --conclusion-sha256 HEX --object-sha256 HEX [--answer-digest HEX] [--source TASK]` | `target/debug/adjudicate` (or `TEKMERION_ADJUDICATE`). Validates repo-relative regular files and argument shapes (64-hex digests, theorem token, integer exit code, task-shaped source) before running; returns structured `CheckedVerdict` or exact `Rejection`. |
| `certificate.synthesize` | none | `target/debug/cegis` (or `TEKMERION_CEGIS`). Parses the deterministic N2 CEGIS pilot header/rows/reuse/solver summary into `goals[{name, proved, lemmas_used, certificate_digest, checker_accept}]`, `reuse`, `solver_calls`, `budget`, `exhausted`, `reused`, `cadical`. Explicitly labelled exact certificate synthesis over fixed submitted goals, not arbitrary theorem proving. |
| `obstruction.analyze` | exactly one of `--claim FILE` or `--task TASK` | `tools/claim_assessment.py` (typed residual/suggestions), `dev/failure_store/store.py` (matching events/negative knowledge) and `target/debug/obligations --json` (global obligation context). Emits typed obstruction items `{class, detail, source, suggestion}`; suggestions remain non-evidence. |
| `verification.diagnostics` | none | `target/debug/obligations --json` and `--dashboard --json` (or `TEKMERION_OBLIGATIONS`) plus the existing `op_coverage_summary` consistency check. Returns obligations counts/actionable ids/blockers/critical rows, coverage summary consistency, and boolean consistency checks. |

All five operations are registered in `OPERATIONS`, listed by `capabilities`,
and each has a canonical schema under `schemas/` whose parsed JSON is asserted
identical to the embedded `SCHEMAS` entry.

## 3. Path safety, refusals and stable exit codes

- File inputs (`--cert`, `--answer`, `--transcript`, `--claim`) are resolved by
  the existing `safe_repo_path`: absolute paths are refused (`absolute-path`),
  any `..` component is refused (`parent-traversal`), and a symlink whose target
  escapes the repository is refused (`outside-repository`). Existing paths must
  be regular files (`invalid-input` otherwise).
- Missing files and missing/unexecutable shipped binaries return a clean
  `not-found` envelope (exit 3); never a traceback.
- Malformed arguments (missing/duplicate flags, bad hex digest, non-integer or
  out-of-range `--exit-code`, bad theorem name or task shape, both/neither
  `--claim`/`--task`, stdin transcript sentinel `-`) are refused before running
  any binary with exit 2.
- Binaries are invoked via `subprocess.Popen` argument lists (`shell=False`),
  in their own session/process group, with bounded timeouts (refcheck 300 s,
  adjudicate/cegis/obligations 120 s) and bounded captured stdout/stderr
  (32,768 chars each, `truncated` flag). Timeout/exec/parse failures and
  unexpected process exits map to `refused`/`invalid-input`/`not-found` clean
  envelopes, not tracebacks.
- Stable exit codes unchanged: `0` success (or `proof.check`/`proof.adjudicate`
  accepted), `1` not-established/completed-without-acceptance, `2`
  invalid-input, `3` not-found, `4` unknown-operation, `5` refused, `70`
  internal (unexpected defect only). Canonical JSON remains sorted keys, no
  insignificant whitespace, `ensure_ascii=False`.

## 4. Explicit limits and trust boundary

- This remains a **local read-only reference CLI**, not a production network
  service, not a server/daemon, and not a live mathematical reasoning service.
- No new authority is introduced: proof checking is `refcheck`; adjudication is
  `adjudicate`; synthesis is the existing deterministic N2 CEGIS pilot `cegis`
  over fixed submitted helper-lemma goals, **not arbitrary theorem proving**;
  diagnostics are `obligations` JSON plus the existing coverage summary.
- Suggestions returned by `obstruction.analyze` are labelled
  `label=suggestion`, `status=suggestion`, `is_evidence=false`,
  `admitted=false`, `checked=false`; `evidence_from_suggestions` is false.
- Failure events/negative knowledge keep their own authority and epistemic
  category; superseded events are not listed as current obstructions.
- Operations do not write repository files (`mutates_repository: false`); the
  only temporary writes are internal to the shipped `cegis` pilot (under the
  system temp directory) and none are in the repository.

## 5. Verbatim commands and outputs

### 5.1 Free memory before the capped suite

```console
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          34          51           0          38          90
Swap:            125          39          85
```

### 5.2 Capability discovery and canonical schemas

```console
$ python3 tools/tekmerion_api.py capabilities --json | python3 -c 'import json,sys; d=json.load(sys.stdin); print("api_version="+d["api_version"]); print("operations="+",".join(o["name"] for o in d["result"]["operations"])); print("schemas="+",".join(s["key"]+":"+("present" if s["present"] else "missing")+":"+("match" if s["matches_canonical"] else "drift") for s in d["result"]["schemas"]))'
api_version=1.2.0
operations=capabilities,certificate.synthesize,claim.assess,coverage.summary,evidence.status,failure.graph,failure.list,failure.negative,failure.show,obstruction.analyze,proof.adjudicate,proof.check,verification.diagnostics,withholding.status
schemas=api-response:present:match,capabilities-result:present:match,certificate-synthesis-result:present:match,claim-assessment-result:present:match,coverage-summary-result:present:match,evidence-status-result:present:match,failure-result:present:match,obstruction-analysis-result:present:match,proof-adjudicate-result:present:match,proof-check-result:present:match,request:present:match,verification-diagnostics-result:present:match,withholding-status-result:present:match
```

### 5.3 `proof.check` on the committed fixture certificate

```console
$ python3 tools/tekmerion_api.py proof.check --cert tests/fixtures/native/add_comm_8.cert | python3 -c 'import json,sys; d=json.load(sys.stdin); r=d["result"]; out={"status":d["status"],"ok":d["ok"],"error":d["error"],"verdict":r["verdict"],"accepted":r["accepted"],"returncode":r["returncode"],"certificate":r["certificate"],"tool":r["tool"],"stages":[{"stage":s["stage"],"step":s["step"],"measure":s["measure"],"outcome":s["outcome"],"ms":s["ms"]} for s in r["stages"]],"blobs":len(r["blobs"]),"annotated_deletions":r["annotated_deletions"],"truncated":r["truncated"]}; print(json.dumps(out, sort_keys=True))'
{"accepted": true, "annotated_deletions": 25, "blobs": 2, "certificate": {"path": "tests/fixtures/native/add_comm_8.cert", "sha256": "5588fc0294cdb346fffb477b70c955518eee3cc1a9e5ada6c5ff2afa471ed2fe", "size": 27209}, "error": null, "ok": true, "returncode": 0, "stages": [{"measure": "wall", "ms": 0.032, "outcome": "ok", "stage": "read", "step": "-"}, {"measure": "wall", "ms": 0.115, "outcome": "ok", "stage": "parse", "step": "-"}, {"measure": "wall", "ms": 0.027, "outcome": "ok", "stage": "digests", "step": "-"}, {"measure": "wall", "ms": 0.062, "outcome": "ok", "stage": "cnf", "step": "0"}, {"measure": "wall", "ms": 0.044, "outcome": "ok", "stage": "encoding", "step": "0"}, {"measure": "parse+replay", "ms": 0.292, "outcome": "ok", "stage": "lrat_grammar", "step": "0"}, {"measure": "wall", "ms": 0.001, "outcome": "ok", "stage": "lrat_accept", "step": "0"}, {"measure": "wall", "ms": 0.39, "outcome": "ok", "stage": "root", "step": "-"}, {"measure": "wall", "ms": 0.002, "outcome": "ok", "stage": "result", "step": "-"}], "status": "ok", "tool": {"env_override": null, "name": "refcheck", "path": "target/debug/refcheck"}, "truncated": false, "verdict": "ACCEPTED"}
```

Path refusal (absolute path) before touching the filesystem:

```console
$ python3 tools/tekmerion_api.py proof.check --cert /etc/passwd; echo rc=$?
{"api_version":"1.2.0","error":{"code":"refused","detail":{"path":"/etc/passwd","reason":"absolute-path"},"message":"--cert path must be repository-relative","retryable":false},"ok":false,"operation":"proof.check","result":null,"schema":"tekmerion.api-response/1","status":"error","trust_boundary":{"authority":"existing-tools-only","kind":"reference-cli","live_reasoning_service":false,"mutates_repository":false,"network":false,"note":"Read-only local reference CLI. It reuses tools/claim_assessment.py, tools/evidence_dimensions.py, dev/failure_store/store.py and the shipped target/debug binaries refcheck, adjudicate, cegis and obligations as thin structured wrappers. A suggestion returned by this API is never admitted or checked evidence, and this is not a live mathematical reasoning service.","production_service":false,"promotion":"none","suggestions_are_evidence":false,"synthesis_scope":"existing N2 CEGIS pilot over fixed submitted goals; not arbitrary theorem proving"}}
rc=5
```

### 5.4 `proof.adjudicate` admitted fixture and structured refusal

```console
$ sha256sum tests/fixtures/api/adjudicate.answer.txt tests/fixtures/api/adjudicate.transcript.txt tests/fixtures/native/add_comm_8.cert
e36c2bfa97299294d8cdc7e1be54170cbdfe388e8a4703047f04d7f586267b9b  tests/fixtures/api/adjudicate.answer.txt
4849b37b88115c3d3f61b40f05d7443fad45abde23bb94074a81daee2019fffc  tests/fixtures/api/adjudicate.transcript.txt
5588fc0294cdb346fffb477b70c955518eee3cc1a9e5ada6c5ff2afa471ed2fe  tests/fixtures/native/add_comm_8.cert
$ python3 tools/tekmerion_api.py proof.adjudicate --answer tests/fixtures/api/adjudicate.answer.txt --transcript tests/fixtures/api/adjudicate.transcript.txt --exit-code 0 --theorem BIGNUM_ADD_CORRECT --conclusion-sha256 1111111111111111111111111111111111111111111111111111111111111111 --object-sha256 2222222222222222222222222222222222222222222222222222222222222222 --answer-digest e36c2bfa97299294d8cdc7e1be54170cbdfe388e8a4703047f04d7f586267b9b --source x86.bignum_add.BIGNUM_ADD_CORRECT | python3 -c 'import json,sys; d=json.load(sys.stdin); r=d["result"]; print(json.dumps({"status":d["status"],"ok":d["ok"],"error":d["error"],"admitted":r["admitted"],"returncode":r["returncode"],"rejection":r["rejection"],"verdict":r["verdict"],"inputs":r["inputs"],"tool":r["tool"]}, sort_keys=True))'
{"admitted": true, "error": null, "inputs": {"answer": {"path": "tests/fixtures/api/adjudicate.answer.txt", "sha256": "e36c2bfa97299294d8cdc7e1be54170cbdfe388e8a4703047f04d7f586267b9b", "size": 40}, "answer_digest": "e36c2bfa97299294d8cdc7e1be54170cbdfe388e8a4703047f04d7f586267b9b", "conclusion_sha256": "1111111111111111111111111111111111111111111111111111111111111111", "exit_code": 0, "object_sha256": "2222222222222222222222222222222222222222222222222222222222222222", "source": "x86.bignum_add.BIGNUM_ADD_CORRECT", "theorem": "BIGNUM_ADD_CORRECT", "transcript": {"path": "tests/fixtures/api/adjudicate.transcript.txt", "sha256": "4849b37b88115c3d3f61b40f05d7443fad45abde23bb94074a81daee2019fffc", "size": 262}}, "ok": true, "rejection": null, "returncode": 0, "status": "ok", "tool": {"env_override": null, "name": "adjudicate", "path": "target/debug/adjudicate"}, "verdict": {"answer_sha256": "e36c2bfa97299294d8cdc7e1be54170cbdfe388e8a4703047f04d7f586267b9b", "conclusion_sha256": "1111111111111111111111111111111111111111111111111111111111111111", "frees": 0, "hyp": 0, "mask": [1, 2, 3], "object_sha256": "2222222222222222222222222222222222222222222222222222222222222222", "source": "x86.bignum_add.BIGNUM_ADD_CORRECT", "theorem": "BIGNUM_ADD_CORRECT"}}
$ python3 tools/tekmerion_api.py proof.adjudicate --answer tests/fixtures/api/adjudicate.answer.txt --transcript tests/fixtures/api/adjudicate.transcript.txt --exit-code 1 --theorem BIGNUM_ADD_CORRECT --conclusion-sha256 1111111111111111111111111111111111111111111111111111111111111111 --object-sha256 2222222222222222222222222222222222222222222222222222222222222222 | python3 -c 'import json,sys; d=json.load(sys.stdin); r=d["result"]; print(json.dumps({"status":d["status"],"ok":d["ok"],"admitted":r["admitted"],"returncode":r["returncode"],"rejection":r["rejection"],"verdict":r["verdict"]}, sort_keys=True))'
{"admitted": false, "ok": true, "rejection": "ProcessFailed { code: Some(1) }", "returncode": 1, "status": "not-established", "verdict": null}
```

### 5.5 `certificate.synthesize` (existing N2 CEGIS pilot)

```console
$ python3 tools/tekmerion_api.py certificate.synthesize | python3 -c 'import json,sys; d=json.load(sys.stdin); r=d["result"]; print(json.dumps({"status":d["status"],"ok":d["ok"],"error":d["error"],"capability":r["capability"],"scope":r["scope"],"tool":r["tool"],"goals":r["goals"],"reuse":r["reuse"],"solver_calls":r["solver_calls"],"budget":r["budget"],"exhausted":r["exhausted"],"reused":r["reused"],"cadical":r["cadical"],"returncode":r["returncode"],"truncated":r["truncated"]}, sort_keys=True))'
{"budget": 64, "cadical": "cadical", "capability": "exact-certificate-synthesis", "error": null, "exhausted": false, "goals": [{"certificate_digest": "413a6731fe8c5d94f7acf9bf2e3a303c96cf0d730b3000562e3c1c587e3fca1d", "checker_accept": true, "lemmas_used": ["comm8"], "name": "congr_left", "proved": true}, {"certificate_digest": "ce2e3a10b7e844b021d239552f2e64fcddf54304504ab9d0f2c194f425e61f67", "checker_accept": true, "lemmas_used": ["comm8"], "name": "congr_right", "proved": true}, {"certificate_digest": "6b71793d6f7eaf1dd6fce9d07d77cbb962c7792498a8d7c2a8b046e14b406105", "checker_accept": true, "lemmas_used": [], "name": "assoc", "proved": true}, {"certificate_digest": "d85b8c73721fddc22ff2c873b62c12a91c49a0e9e2ac2828cb67e7d7ca72f74e", "checker_accept": true, "lemmas_used": ["comm8_alt"], "name": "alt_once", "proved": true}], "ok": true, "returncode": 0, "reuse": [{"goals": ["congr_left", "congr_right"], "lemma": "comm8", "times_used": 2}, {"goals": ["alt_once"], "lemma": "comm8_alt", "times_used": 1}], "reused": 1, "scope": "existing N2 CEGIS pilot: exact certificate synthesis over fixed submitted helper-lemma goals only; not arbitrary theorem proving and not a new authority", "solver_calls": 6, "status": "ok", "tool": {"env_override": null, "name": "cegis", "path": "target/debug/cegis"}, "truncated": false}
```

### 5.6 `obstruction.analyze` claim and task modes

```console
$ python3 tools/tekmerion_api.py obstruction.analyze --claim research/assessments/claims/variant-a-generalises.claim.json | python3 -c 'import json,sys; d=json.load(sys.stdin); r=d["result"]; print(json.dumps({"status":d["status"],"ok":d["ok"],"error":d["error"],"mode":r["mode"],"result_status":r["status"],"subject":r["subject"],"obstructions":r["obstructions"],"suggestions":len(r["suggestions"]),"negative_knowledge_ids":[n["id"] for n in r["negative_knowledge"]],"promotion":r["promotion"],"notes":r["notes"]}, sort_keys=True))'
{"error": null, "mode": "claim", "negative_knowledge_ids": ["9e95b3d62d764244ac3da9526ab9aad1ff4612cac02a2dd77907f8d25fd2e878"], "notes": ["claim variant-a-generalises has status UNRESOLVED"], "obstructions": [{"class": "MissingEvidence", "detail": "no-checked-verdict: object_sha256=5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820", "source": "claim:research/assessments/claims/variant-a-generalises.claim.json#residual[0]", "suggestion": {"action": "obtain and bind a validated checked_verdict record for role variant_a_kernel_verdict; the role is not evidence until it validates", "admitted": false, "basis": "residual[0]:MissingEvidence", "capability": "", "checked": false, "is_evidence": false, "kind": "obtain-evidence", "label": "suggestion", "role": "variant_a_kernel_verdict", "status": "suggestion"}}, {"class": "MissingMechanism", "detail": "roles declaring this transition: variant_a_transfer, variant_a_kernel_verdict; validated transitions: transferred", "source": "claim:research/assessments/claims/variant-a-generalises.claim.json#residual[1]", "suggestion": {"action": "a validated record must support transition 'generalises'; prose and a declared chain are not authority", "admitted": false, "basis": "residual[1]:MissingMechanism", "capability": "", "checked": false, "is_evidence": false, "kind": "supply-mechanism", "label": "suggestion", "role": "", "status": "suggestion"}}], "ok": true, "promotion": {"evidence_from_suggestions": false, "suggestions_admitted": 0, "suggestions_checked": 0, "suggestions_total": 2}, "result_status": "obstructed", "status": "ok", "subject": {"claim": {"id": "variant-a-generalises", "path": "research/assessments/claims/variant-a-generalises.claim.json", "sha256": "c656bccbcae3f5b38997bafe311643592730c68218ae1ccfe01803c3fe1e9f35", "status": "UNRESOLVED", "target": {"kind": "theorem", "name": "BIGNUM_MADD_CORRECT", "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"}, "transition": "generalises"}, "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"}, "suggestions": 2}
$ python3 tools/tekmerion_api.py obstruction.analyze --task x86.bignum_madd.BIGNUM_MADD_CORRECT | python3 -c 'import json,sys; d=json.load(sys.stdin); r=d["result"]; print(json.dumps({"status":d["status"],"ok":d["ok"],"error":d["error"],"mode":r["mode"],"result_status":r["status"],"claims":[c["id"]+":"+c["status"] for c in r["subject"]["claims"]],"obstruction_sources":[o["source"] for o in r["obstructions"]],"obligation_context":{k:v for k,v in (r["subject"]["obligation_context"] or {}).items() if k!="tool"},"negative_knowledge_ids":[n["id"] for n in r["negative_knowledge"]],"promotion":r["promotion"],"notes":r["notes"]}, sort_keys=True))'
{"claims": ["variant-a-generalises:UNRESOLVED", "x86-bignum-madd-checked:STALE"], "error": null, "mode": "task", "negative_knowledge_ids": ["9e95b3d62d764244ac3da9526ab9aad1ff4612cac02a2dd77907f8d25fd2e878"], "notes": ["2 claim(s) are not ESTABLISHED: variant-a-generalises, x86-bignum-madd-checked", "1 matching failure event(s) are superseded and are not listed as current obstructions"], "obligation_context": {"actionable_count": 230, "available": true, "blocked_by_count": 41, "counts": {"AWAITING_INDEPENDENT_REPRODUCTION": 0, "AWAITING_REVIEW": 189, "BLOCKED": 0, "DUPLICATE": 0, "OPEN": 41, "PARTIAL": 0, "REGRESSED": 0, "REJECTED_PROPOSAL": 0, "SATISFIED": 2, "STALE": 0, "STANDING_NOTE": 0, "SUPERSEDED": 0}, "mapping_note": "the obligations registry is global and has no task-keyed entries; no task-level obligation mapping is inferred", "registry": "research/obligations.json", "satisfied_count": 2}, "obstruction_sources": ["claim:research/assessments/claims/variant-a-generalises.claim.json#residual[0]", "claim:research/assessments/claims/variant-a-generalises.claim.json#residual[1]", "claim:research/assessments/claims/x86-bignum-madd-checked.claim.json#residual[0]", "failure_store.event:317fe20b63c467839e3ca8013d21d1434dcc20007fc45c9d770c58c7b06ac5b6", "failure_store.event:5020694644ce42d2d1dcaee143993dd88ef4531f2d1e5c5687aad56ba3a89973", "failure_store.event:b893cbf384ffe15e1f81d65a283864b9102e9bbcc61e3330c4044377fc15dd9a", "failure_store.event:c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068", "failure_store.negative:9e95b3d62d764244ac3da9526ab9aad1ff4612cac02a2dd77907f8d25fd2e878"], "ok": true, "promotion": {"evidence_from_suggestions": false, "suggestions_admitted": 0, "suggestions_checked": 0, "suggestions_total": 3}, "result_status": "obstructed", "status": "ok"}
```

### 5.7 `verification.diagnostics` and unknown-operation refusal

```console
$ python3 tools/tekmerion_api.py verification.diagnostics | python3 -c 'import json,sys; d=json.load(sys.stdin); r=d["result"]; o=r["obligations"]; print(json.dumps({"status":d["status"],"ok":d["ok"],"error":d["error"],"result_status":r["status"],"checks":r["checks"],"obligations":{"registry":o["registry"],"tool":o["tool"],"returncode":o["returncode"],"dashboard_returncode":o["dashboard_returncode"],"summary_counts":o["summary"]["counts"],"actionable_count":len(o["summary"]["actionable"]),"actionable_first":o["summary"]["actionable"][:5],"blocked_by_count":len(o["summary"]["blocked_by"]),"satisfied_count":len(o["summary"]["satisfied"]),"dashboard_actionable_count":len(o["dashboard"]["actionable"]),"critical_count":len(o["dashboard"]["critical"]),"blockers":o["dashboard"]["blockers"]},"coverage":{"path":r["coverage"]["path"],"sha256":r["coverage"]["sha256"],"status":r["coverage"]["status"],"consistency":r["coverage"]["consistency"]}}, sort_keys=True))'
{"checks": {"actionable_matches_dashboard": true, "counts_match_dashboard": true, "coverage_consistent": true, "dashboard_shape": true, "obligations_summary_shape": true}, "coverage": {"consistency": {"accepted_is_sum_of_arch": true, "failures_are_sum_of_arch": true, "statuses_partition_total": true, "superseded_is_sum_of_arch": true, "total_is_sum_of_arch": true, "unsupported_is_sum_of_arch": true}, "path": "research/axis-a/coverage-summary.json", "sha256": "f09628d9894a4347da937249f6d1f572feabb48b77f12a30bf8d8accd85092c7", "status": "consistent"}, "error": null, "obligations": {"actionable_count": 230, "actionable_first": ["ALE.01", "ALE.04", "ANON-0845fd3687fe8a3e", "ANON-0a03ea4fed7855ba", "ANON-0b9c729e90041d4b"], "blocked_by_count": 41, "blockers": {"OPEN": 3, "RESOLVED": 0, "STALE": 0}, "critical_count": 230, "dashboard_actionable_count": 230, "dashboard_returncode": 0, "registry": "research/obligations.json", "returncode": 0, "satisfied_count": 2, "summary_counts": {"AWAITING_INDEPENDENT_REPRODUCTION": 0, "AWAITING_REVIEW": 189, "BLOCKED": 0, "DUPLICATE": 0, "OPEN": 41, "PARTIAL": 0, "REGRESSED": 0, "REJECTED_PROPOSAL": 0, "SATISFIED": 2, "STALE": 0, "STANDING_NOTE": 0, "SUPERSEDED": 0}, "tool": {"env_override": null, "name": "obligations", "path": "target/debug/obligations"}}, "ok": true, "result_status": "consistent", "status": "ok"}
$ python3 tools/tekmerion_api.py does.not.exist; echo rc=$?
{"api_version":"1.2.0","error":{"code":"unknown-operation","detail":{"known_operations":["capabilities","certificate.synthesize","claim.assess","coverage.summary","evidence.status","failure.graph","failure.list","failure.negative","failure.show","obstruction.analyze","proof.adjudicate","proof.check","verification.diagnostics","withholding.status"]},"message":"unknown operation 'does.not.exist'","retryable":false},"ok":false,"operation":"does.not.exist","result":null,"schema":"tekmerion.api-response/1","status":"error","trust_boundary":{"authority":"existing-tools-only","kind":"reference-cli","live_reasoning_service":false,"mutates_repository":false,"network":false,"note":"Read-only local reference CLI. It reuses tools/claim_assessment.py, tools/evidence_dimensions.py, dev/failure_store/store.py and the shipped target/debug binaries refcheck, adjudicate, cegis and obligations as thin structured wrappers. A suggestion returned by this API is never admitted or checked evidence, and this is not a live mathematical reasoning service.","production_service":false,"promotion":"none","suggestions_are_evidence":false,"synthesis_scope":"existing N2 CEGIS pilot over fixed submitted goals; not arbitrary theorem proving"}}
rc=4
```

## 6. Tests

Focused extension tests (29 tests):

```console
$ python3 -m unittest tests.test_tekmerion_api_extensions -v
test_capabilities_lists_all_fourteen_operations_and_new_schemas (tests.test_tekmerion_api_extensions.CapabilityDiscoveryTest.test_capabilities_lists_all_fourteen_operations_and_new_schemas) ... ok
test_schema_files_match_embedded_schemas (tests.test_tekmerion_api_extensions.CapabilityDiscoveryTest.test_schema_files_match_embedded_schemas) ... ok
test_unknown_operation_lists_new_operations (tests.test_tekmerion_api_extensions.CapabilityDiscoveryTest.test_unknown_operation_lists_new_operations) ... ok
test_extra_argument_is_refused (tests.test_tekmerion_api_extensions.CertificateSynthesisTest.test_extra_argument_is_refused) ... ok
test_missing_binary_is_clean_not_found (tests.test_tekmerion_api_extensions.CertificateSynthesisTest.test_missing_binary_is_clean_not_found) ... ok
test_real_cegis_pilot_is_structured_and_deterministic (tests.test_tekmerion_api_extensions.CertificateSynthesisTest.test_real_cegis_pilot_is_structured_and_deterministic) ... ok
test_subprocess_failure_missing_cadical_and_garbage_are_clean (tests.test_tekmerion_api_extensions.CertificateSynthesisTest.test_subprocess_failure_missing_cadical_and_garbage_are_clean) ... ok
test_claim_analysis_exposes_typed_residual_and_suggestions (tests.test_tekmerion_api_extensions.ObstructionAnalysisTest.test_claim_analysis_exposes_typed_residual_and_suggestions) ... ok
test_refusals_and_malformed_inputs (tests.test_tekmerion_api_extensions.ObstructionAnalysisTest.test_refusals_and_malformed_inputs) ... ok
test_stale_x86_claim_is_obstructed (tests.test_tekmerion_api_extensions.ObstructionAnalysisTest.test_stale_x86_claim_is_obstructed) ... ok
test_task_analysis_aggregates_claims_events_negative_and_obligations (tests.test_tekmerion_api_extensions.ObstructionAnalysisTest.test_task_analysis_aggregates_claims_events_negative_and_obligations) ... ok
test_unknown_task_is_uncovered (tests.test_tekmerion_api_extensions.ObstructionAnalysisTest.test_unknown_task_is_uncovered) ... ok
test_fixture_verdict_is_admitted (tests.test_tekmerion_api_extensions.ProofAdjudicateTest.test_fixture_verdict_is_admitted) ... ok
test_malformed_arguments_and_paths_are_refused (tests.test_tekmerion_api_extensions.ProofAdjudicateTest.test_malformed_arguments_and_paths_are_refused) ... ok
test_missing_binary_and_subprocess_failure_are_clean (tests.test_tekmerion_api_extensions.ProofAdjudicateTest.test_missing_binary_and_subprocess_failure_are_clean) ... ok
test_rejections_are_structured_not_established (tests.test_tekmerion_api_extensions.ProofAdjudicateTest.test_rejections_are_structured_not_established) ... ok
test_transcript_variants_rejected_in_temp_repo (tests.test_tekmerion_api_extensions.ProofAdjudicateTest.test_transcript_variants_rejected_in_temp_repo) ... ok
test_corrupted_certificate_is_structured_not_established (tests.test_tekmerion_api_extensions.ProofCheckTest.test_corrupted_certificate_is_structured_not_established) ... ok
test_missing_binary_is_clean_not_found (tests.test_tekmerion_api_extensions.ProofCheckTest.test_missing_binary_is_clean_not_found) ... ok
test_missing_certificate_is_not_found (tests.test_tekmerion_api_extensions.ProofCheckTest.test_missing_certificate_is_not_found) ... ok
test_path_refusals (tests.test_tekmerion_api_extensions.ProofCheckTest.test_path_refusals) ... ok
test_real_fixture_certificate_is_accepted_and_stages_parsed (tests.test_tekmerion_api_extensions.ProofCheckTest.test_real_fixture_certificate_is_accepted_and_stages_parsed) ... ok
test_subprocess_failure_and_malformed_output_are_clean (tests.test_tekmerion_api_extensions.ProofCheckTest.test_subprocess_failure_and_malformed_output_are_clean) ... ok
test_new_operations_do_not_mutate_repository_files (tests.test_tekmerion_api_extensions.ReadOnlyAndCanonicalTest.test_new_operations_do_not_mutate_repository_files) ... ok
test_new_operations_emit_canonical_json_and_valid_schemas (tests.test_tekmerion_api_extensions.ReadOnlyAndCanonicalTest.test_new_operations_emit_canonical_json_and_valid_schemas) ... ok
test_extra_argument_is_refused (tests.test_tekmerion_api_extensions.VerificationDiagnosticsTest.test_extra_argument_is_refused) ... ok
test_missing_binary_is_clean_not_found (tests.test_tekmerion_api_extensions.VerificationDiagnosticsTest.test_missing_binary_is_clean_not_found) ... ok
test_real_diagnostics_are_consistent_and_deterministic (tests.test_tekmerion_api_extensions.VerificationDiagnosticsTest.test_real_diagnostics_are_consistent_and_deterministic) ... ok
test_subprocess_failure_and_malformed_output_are_clean (tests.test_tekmerion_api_extensions.VerificationDiagnosticsTest.test_subprocess_failure_and_malformed_output_are_clean) ... ok

----------------------------------------------------------------------
Ran 29 tests in 3.251s

OK
```

Existing API suite (27 tests; stale repository-state expectations updated):

```console
$ python3 -m unittest dev/test_tekmerion_api.py -v
test_capabilities_lists_every_operation (dev.test_tekmerion_api.CapabilityTest.test_capabilities_lists_every_operation) ... ok
test_capability_schema_rows_are_present_and_canonical (dev.test_tekmerion_api.CapabilityTest.test_capability_schema_rows_are_present_and_canonical) ... ok
test_schema_files_match_the_embedded_schemas (dev.test_tekmerion_api.CapabilityTest.test_schema_files_match_the_embedded_schemas) ... ok
test_absolute_and_parent_paths_are_refused (dev.test_tekmerion_api.ClaimTest.test_absolute_and_parent_paths_are_refused) ... ok
test_malformed_claim_json_is_invalid_input (dev.test_tekmerion_api.ClaimTest.test_malformed_claim_json_is_invalid_input) ... ok
test_missing_claim_file_is_not_found (dev.test_tekmerion_api.ClaimTest.test_missing_claim_file_is_not_found) ... ok
test_output_is_canonical_json (dev.test_tekmerion_api.ClaimTest.test_output_is_canonical_json) ... ok
test_variant_a_stays_unresolved_without_kernel_evidence (dev.test_tekmerion_api.ClaimTest.test_variant_a_stays_unresolved_without_kernel_evidence) ... ok
test_x86_checked_claim_is_stale_at_current_tree (dev.test_tekmerion_api.ClaimTest.test_x86_checked_claim_is_stale_at_current_tree) ... ok
test_every_success_response_satisfies_its_schema (dev.test_tekmerion_api.ErrorContractTest.test_every_success_response_satisfies_its_schema) ... ok
test_missing_operation_and_arguments (dev.test_tekmerion_api.ErrorContractTest.test_missing_operation_and_arguments) ... ok
test_no_traceback_leakage_across_error_classes (dev.test_tekmerion_api.ErrorContractTest.test_no_traceback_leakage_across_error_classes) ... ok
test_unknown_operation (dev.test_tekmerion_api.ErrorContractTest.test_unknown_operation) ... ok
test_unknown_option_and_duplicate_argument (dev.test_tekmerion_api.ErrorContractTest.test_unknown_option_and_duplicate_argument) ... ok
test_reads_are_idempotent (dev.test_tekmerion_api.EvidenceStatusTest.test_reads_are_idempotent) ... ok
test_superseded_refusal_is_not_current (dev.test_tekmerion_api.EvidenceStatusTest.test_superseded_refusal_is_not_current) ... ok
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
test_withholding_defined_with_pilot_records (dev.test_tekmerion_api.WithholdingAndCoverageTest.test_withholding_defined_with_pilot_records) ... ok

----------------------------------------------------------------------
Ran 27 tests in 2.729s

OK
```

Full Python suite, capped 6G with `TEKMERION_CAP_LEDGER` (4 pre-existing ResourceWarnings in
`tests/test_answer_version.py`; omitted from this quote, full log
`.bench/xcii711/unittest_full.log`):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii711/sessions.jsonl tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
----------------------------------------------------------------------
Ran 199 tests in 21.599s

OK (skipped=1)
cap.sh: group=1383964 rc=0 sampled_group_peak_rss_kb=170532 max_process_vmhwm_kb=235108 elapsed_s=21.657
```

Ledger summary:

```console
$ python3 tools/session_budget.py --ledger .bench/xcii711/sessions.jsonl
kernel_sessions=1 elapsed_s=21.657 max_session_s=21.657 nonzero_rc=0
```

## 7. Validation checks

```console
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
```

```console
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (24639 bytes), research/dashboard.json (42892 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

```console
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=39 measured_kernel_sessions=2355 measured_elapsed_s=100095.220 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

(The marginal-cost check reads committed `HEAD`; after this receipt commits, its
harness marker changes the measured-receipt counts and the derived
`research/axis-a/marginal-cost.{json,md}` outputs are refreshed in a separate
derived-output commit, matching the XCII.710 pattern. The dashboard refresh
caused by the TODO state change is committed separately as a derived output.)

Proof lock / exposure status:

```console
$ python3 tools/proof_access.py status
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  "repo": "/mnt/1tb_kingston/Tekmerion",
  "roots": [
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 362,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/arm/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 357,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/x86/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 3,
      "entries_all_locked": null,
      "exists": true,
      "files": 674,
      "locked": true,
      "mode": "0000",
      "path": ".bench/ml_files"
    }
  ],
  "schema": "tekmerion.proof-access-status/v1",
  "state_file": ".bench/proof-access-state.json",
  "state_manifest_used_for_locked": false
}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Staged blob sizes for the implementation/doc/schema/test paths (command per
AGENTS.md §7b; receipt file itself is a few tens of KB and under the same
limit):

```console
$ git ls-files -s -- README.md TODO.md dev/test_tekmerion_api.py tools/tekmerion_api.py schemas tests/fixtures/api tests/test_tekmerion_api_extensions.py | awk '{print $2}' | git cat-file --batch-check='%(objectsize) %(rest)' | sort -rn | head
1897072
133156
106445
42436
31501
4336
3691
3060
2869
2794
```

## 8. Honesty and limits

- This is a reference CLI extension, not a production network service and not a
  live mathematical reasoning service. It adds no new proof, no new authority,
  no coverage or ledger admission, and no promotion of suggestions to evidence.
- `certificate.synthesize` exposes only the existing deterministic N2 CEGIS
  pilot over its fixed submitted helper-lemma goals; it is not a general
  theorem prover. A missing binary is a clean `not-found`; a missing `cadical`
  backend is reported as `not-found` with the pilot's stderr.
- `proof.check` does not reimplement or strengthen `refcheck`; it parses the
  shipped stage table and reports the shipped verdict/return code. Timing cells
  (`ms`) come from `refcheck` and are wall-clock measurements, so repeated runs
  can differ in those cells while all structural fields/verdict are stable.
- `obstruction.analyze` performs direct mapping only: typed claim residuals and
  suggestions from `claim_assessment.py`, matching failure-store events and
  negative knowledge, and the global obligations summary context. It does not
  infer task-to-obligation mappings (the registry has no task-keyed entries).
- Suites and binary wrappers were run locally with the 6G cap for the full
  Python suite; no HOL/kernel/cargo command was run and no human proof file was
  read (proof-consultations log remains 0 lines; proof lock `locked: true`).

```text
$ sh tools/receipt_state.sh
base=4564d0ebd98528a1c4d3bcf8ea9f9435dc874890 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=1 elapsed_s=21.657 max_session_s=21.657 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
