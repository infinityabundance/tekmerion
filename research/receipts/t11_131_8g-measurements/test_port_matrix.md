# T11.131.8g test-port matrix (Python -> native Rust)

Native integration target: `tests/t11_131_8g_python_test_batch.rs`
Support module: `tests/t11_131_8g_support/mod.rs`
Total native tests in target: **132** (confirmed by `cargo test -- --list`-equivalent
run in `cargo_test_8g.txt`: `running 132 tests`, `132 passed; 0 failed`).

| Python test file | Python `def test_` | Rust module (`tests/t11_131_8g_batch/`) | tests | parity notes / limits |
| --- | ---: | --- | ---: | --- |
| `tests/test_sealed_preflight.py` | 18 | `sealed_preflight.rs` | 18 | Relaxation/op and selected-task-id handling, malformed relaxation ignored, unrecorded relaxation refused, freeze identity branch/commit/tag, reserve leaks in allowlist/selected population/extra spent, malformed reserve, stamp refusal/stale/match and warning without flag. Native `sealed_preflight` + `sealed_bench` binaries over bounded temp git fixtures. |
| `tests/test_sealed_spend_gate.py` | 7 | `sealed_spend_gate.rs` | 7 | Plan-only success with frozen jail and no answer; cmul route expectations and wrong-route refusal; nonzero/written-answer/summary-mismatch refusals; unknown op and frozen emitter mismatch refusal before running; reserve3 spend refusal leaves target active and approval matches state; jail script plan-only/route support sources; real public tomont plan-only gate when release emitter and bubblewrap are present. Native `sealed_spend_gate` + `sealed_spend` reserve3 test-only gate seam; shell jail script fixtures in temp repos. |
| `tests/test_sparse_linear_cert.py` | 12 | `sparse_linear_cert.rs` | 12 | rustc-compiled `tools/sparse_linear_cert.rs` unit tests; committed montmul/fold4 fixture byte identity and equivalence; small rational/integer systems; medium/large sparse path agreement; block decomposition; inconsistent/obstructed refusals; nonintegral refusal; exhausted limits; single-prime speculation refused; adversarial malformed certificates/systems. Native `native_arith_check` cross-verification. |
| `tests/test_t11_118_5_void_attempt2.py` | 6 | `t11_118_5_void_attempt2.rs` | 6 | Committed attempt-1 void/anchored files; returned target and versioned snapshots; attempt-2 preregistration pins and OTS anchoring; preflight gates; capped honest clean attempt-2 result; attempt-2 apply_spend gate refusal/check-only/approval. OTS proofs parsed natively with `ots_status::parse_ots` (not the Python `ots` CLI); native `sealed_spend` attempt2 seam. |
| `tests/test_t11_118_7_attempt_ledger.py` | 6 | `attempt_ledger.rs` | 6 | Both attempts logged and automatic retry labelled; manual switch hand-choice accounting; missing transcript/attempt refusal; structural retry decision and no task specialisation; hand-choice construction accounting; persist attempt evidence preserving both transcripts. Drift adapted: `sealed_capture.sh` now invokes native `attempt_ledger` via `tools/run_native.sh`; `re_adjudicate` bounded failure-message selection now delegates to `attempt_ledger` (fixing a real structural-signature mismatch). |
| `tests/test_tekmerion_api_extensions.py` | 29 | `tekmerion_api_extensions.rs` | 29 | API 1.2.0 operations and schemas; unknown operation; `proof.check` fixture/corrupt/missing/path refusals/subprocess failures; `proof.adjudicate` admitted/structured rejections/transcript variants/malformed arguments/subprocess failures; `certificate.synthesize` pilot determinism/refusals; `obstruction.analyze` claim/stale/task/unknown/refusals; `verification.diagnostics` consistency/refusals; canonical JSON and schemas; read-only repository hashes. Seven duplicate Python method-name occurrences across classes are class-prefixed in Rust (see unmatched names below). |
| `tests/test_template_provenance.py` | 7 | `template_provenance.rs` | 7 | Committed map counts/classes; row view counts and separation; unmatched route classification spot checks; source tags/schema/construction records; negative mutations refused; helper detection/report limits; CLI check. Census freshness drift (`current-emission.csv` emitter source identity `877fc9b8...` recorded vs current `4df8241a...`/`e804aac5...` after Rust additions) is cross-checked explicitly and `--check` fails closed with the exact CENSUS ERROR. |
| `tests/test_tiered_exact_arith.py` | 10 | `tiered_exact_arith.rs` | 10 | rustc-compiled `tools/tiered_exact_arith.rs` unit tests; selftest promotions/overflow/no precision loss; committed sparse-linear fixtures equivalence/determinism; incremental dsfb fixtures with candidates; small/large systems and adaptive dense/sparse paths; large exact values; bench timings/digests/peak RSS; malformed inputs/options; deterministic verify across runs. Native `BigRat`/`BigInt`. |
| `tools/test_research_dashboard.py` | 13 | `research_dashboard.rs` | 13 | Deterministic relative rendering and ledger sums; strict self-containment headline/fail-closed; third clean-provenance headline/fail-closed; canonical value parity; committed dashboard/JSON current and `--check`; write twice byte identity; reserve spend status; missing/malformed spent manifest; drift detection for dashboard.json/CLAIMS block/CLAIMS prose/corrupted canonical ledger. Temp copies also mirror `research/todo-open` and `research/todo-archive` because `derive_metrics` reads the post-split TODO sources (drift). Counts are derived from committed status/dashboard files. |
| `tools/test_variant_target_manifest.py` | 24 | `variant_target_manifest.rs` | 24 | Committed manifests validate against bytes/verdicts; generator reproduces committed manifests; committed conclusion bound matches source authority; synthetic checked/not-checked acceptance; object/statement/query/conclusion/verdict flip refusals with kind/record_id/field; missing/malformed identity; null conclusion; checked-verdict mismatch; verdict object/conclusion/theorem/hypothesis binding refusals; validator fallback and refusal during fallback; generator fallback without bench; duplicate/missing variant/wrong schema refusals. |
| **TOTAL** | **132** | | **132** | |

## Unmatched / renamed test names

All 132 native tests correspond 1:1 to the 132 Python `def test_` methods. Name
comparison (`mapping_names_diff.txt`) shows changes only in
`tests/test_tekmerion_api_extensions.py`, where three Python method names occur
in multiple classes and Rust requires unique function names:

| Python name (occurrences) | Native Rust names |
| --- | --- |
| `extra_argument_is_refused` (2: CertificateSynthesis, VerificationDiagnostics) | `certificate_synthesis_extra_argument_is_refused`, `verification_diagnostics_extra_argument_is_refused` |
| `missing_binary_is_clean_not_found` (3: ProofCheck, CertificateSynthesis, VerificationDiagnostics) | `missing_binary_is_clean_not_found` (ProofCheck), `certificate_synthesis_missing_binary_is_clean_not_found`, `verification_diagnostics_missing_binary_is_clean_not_found` |
| `subprocess_failure_and_malformed_output_are_clean` (2: ProofCheck, VerificationDiagnostics) | `subprocess_failure_and_malformed_output_are_clean` (ProofCheck), `verification_diagnostics_subprocess_failure_and_malformed_output_are_clean` |

The other 122 test names match exactly after stripping `test_`. No Python test was
dropped or merged.

Every test spawns only native Rust binaries/tools or library calls; no test invokes
a Python interpreter (`python_free_scan` below). No protected proof/answer path is
opened and no network is used.
