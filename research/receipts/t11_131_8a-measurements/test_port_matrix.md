# T11.131.8a Python-test port matrix (first batch)

All 15 files are marked `ported` in `research/rust-port-inventory.overrides.json`
with target owner `tests/t11_131_8a_python_test_batch.rs` and receipt
`research/receipts/t11_131_8a-hooks-migration-test-port.md`.

| Python test file | Rust location | tests | ported behaviour / notes |
|---|---|---:|---|
| `tests/test_todo_lint.py` | `t11_131_8a_batch/todo_governance.rs` | 4 | valid fixture index/lint; deterministic index/staleness; size limit + done item; archive record requirement |
| `tests/test_commit_attribution.py` | `t11_131_8a_batch/todo_governance.rs` | 7 | trailer refusal (case/indent/body), message file, mirror filter/commit metadata, hook native ordering/no `python3` (hook assertion updated for T11.131.8a migration) |
| `dev/test_claim_range.py` | `t11_131_8a_batch/reference_claims.rs` | 5 | benign, unbound close refusal, bound checked verdict, `--since-tag` boundary, shallow clone refusal (file:// clone) |
| `tests/test_supersession.py` | `t11_131_8a_batch/reference_claims.rs` | 12 | validation errors (missing digest/file, mismatch, duplicate, cycle), shipped registry, status, API `evidence.status`/`failure.list`/`failure.show`, refusal never current |
| `dev/test_claim_assessment.py` | `t11_131_8a_batch/reference_claims.rs` | 10 | all cases ported; committed claim is pre-existing STALE (construction-record digest drift) and asserted STALE; temp copy with current real digest exercises ESTABLISHED |
| `tests/test_extract_sealed_queries.py` | `t11_131_8a_batch/sealed_evidence.rs` | 3 | bounded temp problems/targets fixture; exact bytes/digest/source/rule, default absent, query-not-proof |
| `tests/test_sealed_verdict_wording.py` | `t11_131_8a_batch/sealed_evidence.rs` | 4 | CHECKED wording + `bash -n`; both banners parse/build identical adjudication entries; `re_adjudicate` accepts both |
| `tests/test_sealed_bench_schema.py` | `t11_131_8a_batch/sealed_evidence.rs` | 3 | emitted vs proved; separate `kernel_verdict`; mapping validation errors |
| `tests/test_answer_self_containment.py` | `t11_131_8a_batch/sealed_evidence.rs` | 8 | repo counts/unbound names; fail-closed mmlemma/swlemma; comments/strings/quotations; binders; query symbols/exec; allowlist exclusions; missing answer; render/`--check` |
| `tests/test_t11_118_8_ots_status.py` | `t11_131_8a_batch/sealed_evidence.rs` | 12 | original/upgraded proof parsing, bad magic, anchor SHAs, canonical status, JSON/check/summary, tamper refusal, downgrade validation, block observations; clean temp root avoids synthetic `tests/fixtures/*.ots` pollution; native `unified_diff` underflow panic fixed |
| `tests/test_clean_provenance_status.py` | `t11_131_8a_batch/measurement_reports.rs` | 6 | exact counts/third headline; included/excluded/sensitivity; deterministic write/check/drift; fail-closed inputs; protected input hashes; dashboard/CLAIMS/checks |
| `tests/test_tomont_memory_diagnosis.py` | `t11_131_8a_batch/measurement_reports.rs` | 7 | stage split/runtime/compile burst/absence; `parse_capture` exe-mtime and absent-exe; OCAMLPARAM policy merge |
| `tools/test_session_budget.py` | `t11_131_8a_batch/measurement_reports.rs` | 14 | JSONL/TSV/key-value/empty/rounding/malformed/negative/missing; receipt prose/idempotence/marker replacement/refusals/round-trip/CLI (exercised via native binary) |
| `tests/test_xcii713_report.py` | `t11_131_8a_batch/measurement_reports.rs` | 2 | report JSON/Markdown byte-for-byte; captured demo digest/fields |
| `tests/test_xcii708_report.py` | `t11_131_8a_batch/measurement_reports.rs` | 6 | fresh render deterministic; committed report is pre-existing stale matching Python `--check` MISMATCH rc=1; scaling parity; honesty; preloaded wall-time; prototype; boundary |

Totals: **15 files, 103 tests** in
`tests/t11_131_8a_python_test_batch.rs`, plus **9 tests** in
`tests/t11_131_8a_python_runtime_gate.rs` (6 gate/helper + 3 migration/gate
surface checks). Every test runs without Python; fixtures are bounded temp
directories under the system temp dir.
