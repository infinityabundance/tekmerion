# T11.136.3/.7/.8/.11/.13/.14 — port-closure fixes, fixture-refresh reasons, trust-guard audit, metric rename, boundary resolution and decision-0036 audit

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
`4aea2993c726c280bf002ed8a8dbd05d8fc78cd8`. Edits are left in the working tree
for orchestrator verification and publication. No `.py` file was created,
edited, renamed or deleted; no protected path was opened or modified; no new
dependency was added; `tools/bridge_fwd_mont.ml` was read only to verify absent
tokens and was not modified. Raw command outputs are stored under
`research/receipts/t11_136_governance_measurements/`.

## Files changed or created

- `CHANGELOG.md`, `SOUNDNESS.md` — define residual-directed discovery (DSFB) on
  first use.
- `src/tools/coverage_frontier_metamorphic.rs` — add
  `protected_changed_explanation` and `repository_protected_paths_modified:
  false` to the report; regenerated
  `research/axis-a/coverage-frontier-metamorphic.json`.
- `src/tools/fixture_refresh.rs`, `src/bin/fixture_refresh.rs`,
  `tests/t11_136_7_fixture_refresh.rs` — native refresh tool and tests.
- `research/fixture-refresh-manifest.json` — written reasons for the five
  fixtures refreshed by commit `246e1c006ed785c844abd6b7935b4fbef1a7ac67`.
- `research/fixture-refresh-manifest-t11_136_governance.json` — written reasons
  for the T11.131.3 parity fixtures refreshed by this task.
- `tests/fixtures/t11_136_7_refresh_sources/` — deterministic source snapshots
  used by the manifests.
- `tests/fixtures/t11_131_3/performance_ambitions_report/out.{json,md}` and
  `tests/fixtures/t11_131_3/memory_ledger/{ledger.expected.json,ledger.expected.md,build.stdout,check.stdout,adjudicate.stdout}`
  — refreshed through `fixture_refresh` after TODO/report provenance changed.
- `research/release-checklist.md` §7b — fixture refresh process.
- `src/tools/math_dependency_metrics.rs`, `tests/t11_120_math_dependency_metrics.rs`,
  `research/axis-a/math-dependency-compression-metrics.{json,md}` — metric rename
  to `private_corpus_success` and explicit outside-private-corpus success `0`.
- `src/tools/construction_boundary.rs`, `src/bin/t11_127.rs`,
  `research/construction-boundary.json`,
  `schemas/tekmerion.construction-boundary.v1.json`,
  `tests/t11_127_construction_boundary.rs` — resolved bridge entries, bridge
  resolution checker, stale pending/present-token refusal.
- `src/tools/decision_0036_audit.rs`, `src/bin/decision_0036_audit.rs`,
  `schemas/tekmerion.decision-0036-module-audit.v1.json`,
  `research/decision-0036-module-audit.{json,md}`,
  `tests/t11_136_14_decision_0036_audit.rs` — checked decision 0036 ledger and
  checker.
- `research/decisions/0036-no-new-standalone-prototype-until-wired.md` — appendix
  recording the audit, statuses, ledger, checker and tests.
- `research/schema-compatibility-policy.md`,
  `tests/t11_134_8_support/schema_baseline.json` — recorded additive schema
  change and new `/1` ledger schema baseline.
- Derived reports refreshed for changed inputs: `research/axis-a/lifecycle-perf-receipt.{json,md}`,
  `research/axis-a/performance-ambitions.{json,md}`,
  `research/axis-a/mathematical-memory-ledger.{json,md}`,
  `research/rust-port-inventory.{json,md}`,
  `research/rust-port-acceptance-matrix.{json,md}`,
  `research/receipts/t11_131_9-parity-matrix.{json,md}`,
  `research/todo-index.{json,md}`, `research/DASHBOARD.md`,
  `research/dashboard.json`, `research/CLAIMS.md`.
- `TODO.md` — concise progress notes for the six items (boxes remain open for
  orchestrator disposition); size under the 100,000-byte limit.

## 1. T11.136.3 — acronym fixes and `protected_changed=True`

`CHANGELOG.md` and `SOUNDNESS.md` now spell out "residual-directed discovery
(DSFB)" on first use. Root receipt lint reports zero offenders. The
coverage-frontier-metamorphic report now includes:

```json
"protected_changed_explanation": "protected_changed=True is expected: the mutation is applied only to temporary fixture copies under the system temp directory (prepare_fixture and mutate_protected_membership); the protected aggregate projection changed while every development projection is identical and all sentinel-privacy checks pass. No repository protected path was opened for writing or modified.",
"repository_protected_paths_modified": false
```

This distinguishes the deliberate temporary-fixture mutation from a real
protected-path modification: `prepare_fixture` copies public inputs into
temporary base/mutated roots and `mutate_protected_membership` edits only those
temporary copies. The existing CLI status line is unchanged
(`protected_changed=True`) so existing expected outputs remain valid.

Full-suite total from the final capped offline run
(`full_suite_cargo_test_no_fail_fast_final.txt`):

```text
test_result_lines=541
passed=4560 failed=3 ignored=9 measured=0 filtered=0
failing_targets=t11_128_doctrine_laws,t11_133_9_evidence_intelligence
```

The three failing tests are unrelated to these six items: two
`t11_128_doctrine_laws` assertions report the pre-existing adoption-baseline
omission of later `T11.127.15/16` and `T11.136.*` TODO identifiers, and
`t11_133_9_diff_against_head_working_tree_no_diff_and_fail_closed` asserts a
clean working tree via `git diff --against HEAD` and therefore fails by design
while task edits are left in the working tree. All touched suites pass (see
§7).

## 2. T11.136.7 — fixture refresh requires a written reason per file

Native `fixture_refresh` (`src/tools/fixture_refresh.rs`,
`src/bin/fixture_refresh.rs`) requires a manifest with schema
`tekmerion.fixture-refresh-manifest/1`. Every entry requires:

- a relative `target` under `tests/fixtures/`,
- exactly one of a relative `source` path inside the repository root or inline
  `content`, and
- a non-empty written `reason`.

The tool fails closed on missing/empty reasons, missing or ambiguous
source/content, duplicate targets, absolute or parent-traversing paths,
protected paths (`.bench` components/prefixes, answer texts, proof-consultation
logs) and `.py` paths. It refuses to do anything without an explicit `--check`
or `--apply`; all entries are validated and read before the first write, and
writes are atomic per target. `--check` reports drift without writing.

The five refreshed fixtures from commit `246e1c006ed785c844abd6b7935b4fbef1a7ac67`
have written reasons in `research/fixture-refresh-manifest.json`. Actual output
of the explicit apply (idempotent at current bytes) and check:

```text
fixture_refresh: unchanged target=tests/fixtures/t11_131_2a/failure_store_verify.txt bytes=992 sha256=237ba91c925326a5a8d720529b0a6f04ab1408304bddc91df4cb1f94120075da
fixture_refresh: unchanged target=tests/fixtures/t11_131_2b/generation_ed.csv bytes=678292 sha256=d3d77f682793cd30c3b000d0a6c86dcbc4bffd8ab88dc0f44445bfc437a01077
fixture_refresh: unchanged target=tests/fixtures/t11_131_4/benchmark/expected_script_sha256.txt bytes=65 sha256=75036263467821377abe8077c17974846598449ffd796302be6dcb98389b0104
fixture_refresh: unchanged target=tests/fixtures/t11_131_6a/sealed/attempt2_prereg/expected.json bytes=21863 sha256=6e8ab5631f872f7c61b06b5dc4c1d1ec20c2045ea7fe9e5038f2603fb5c6eaa5
fixture_refresh: unchanged target=tests/fixtures/t11_131_7h/xcii708_report.json bytes=48591 sha256=2ae31e16021636202ac7cda0f47db57c3689a65ad069a8a66611d5572daed313
fixture_refresh: applied entries=5 updated=0 unchanged=5 manifest=./research/fixture-refresh-manifest.json
rc=0
```

The separate governance manifest recorded seven entries for the T11.131.3
parity fixtures and was applied through the same tool; the earlier applies
updated five entries and then two additional stdout digests, and the final
captured apply is idempotent (`fixture_refresh: applied entries=7 updated=0
unchanged=7`; `--check` reports `OK entries=7`). The process is documented in
`research/release-checklist.md` §7b. Tests:

```text
test plan_refuses_protected_paths_and_bad_manifest_before_any_write ... ok
test parse_manifest_refuses_missing_reason_bad_paths_and_ambiguity ... ok
test committed_manifest_records_five_reasons_and_checks_clean ... ok
test apply_and_check_from_source_and_content ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

## 3. T11.136.8 — trust-guard change audit and refusal rerun

Git audit (`git_log_trust_files.txt`, `git_log_library_trust_guard.txt`):

```text
6657bb49 T11.131.6g: port sealed clean and red-team tooling to Rust
 src/tools/library_trust_guard.rs | 66 ++++++++++++++++++++++++++--------------------------
 1 file changed, 37 insertions(+), 29 deletions(-)
62e77b6a T11.131.5: port governance tooling to Rust
 src/tools/library_trust_guard.rs | 468 +++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 468 insertions(+)
```

`src/tools/library_trust_guard.rs` was **not modified** around the
preregistration hash move. Its latest change is `6657bb49`, which predates the
attempt-2 fixture recording `d8aa70e2` (`git merge-base --is-ancestor 6657bb49
d8aa70e2` returns 0). The exact precise line explaining that change is the
extraction of `evaluate_guard(args: &GuardArgs) -> (i32, String, String)` from
`run_cli`, so `sealed_clean_capture` can call the guard in-process and receive
code/stdout/stderr; refusal branches, reasons and exit code 3 are unchanged.
Current and recorded SHA-256 is
`44d3da631279436c87c963b94ba2f45295edef19ea58ca3e12cc43ef45be93ec` in both
`sha256_trust_files.txt` and the fixture at `d8aa70e2` and current HEAD.

The preregistration hash move was in `src/tools/sealed_clean_capture.rs`:
commit `890b4364b82da054f5320c28661472aec2dfdbb8` (T11.118) added the
worker-memory plan constants and host-core scaling
(`DEFAULT_PER_WORKER_MEMORY_GB`, `DEFAULT_PER_WORKER_MEMORY_MARGIN_MB`,
`available_cores`, `compute_worker_plan_with_cores`). Commit `246e1c00` updated
the fixture capture-driver digest from
`51589b71366a835c5e263b2d3cf1eb3f9e3a093af8f1dc79e569043e8bd07af9` to
`bbbeb41a84e833e320848a4a0899d4c592e2f27b4b0c0f6471df0402d395b1fc`; the
`library_trust_guard` entry in the same expected document was unchanged.

Dedicated refusal tests rerun under `tools/cap.sh 8G`:

```text
library_trust_guard_matches_recorded_fixtures ... ok (1 passed)
attempt2_build_preregistration_fixture_parity_and_real_refusal ... ok (1 passed)
guard_accepts_kernel_replay_library ... ok
guard_refuses_preloaded_library_by_default ... ok
guard_dev_opt_in_is_narrow_and_fails_closed ... ok
preloaded_trust_guard_still_refuses_dev_image_and_accepts_clean_lib ... ok
sealed_capture_refuses_preloaded_image_and_honours_dev_opt_in ... ok
sealed_clean::test_sealed_clean_worker_plan_is_bounded_by_budget_memory_and_cap ... ok
test result: ok. 6 passed (guard_ filter), 1 passed (sealed capture preloaded), 6 passed (sealed_clean module)
```

## 4. T11.136.11 — rename unfamiliar-implementation success to private-corpus success

Renamed the metric key and prose to `private_corpus_success` in
`src/tools/math_dependency_metrics.rs`,
`tests/t11_120_math_dependency_metrics.rs` and regenerated
`research/axis-a/math-dependency-compression-metrics.{json,md}`. The metric now
records `outside_private_corpus_success: 0` with the note that no success
outside the sealed/private corpus is measured or claimed, and the definition,
trajectory note and limitation remove the implied external-generalisation
claim:

```text
private_corpus_success: 5/5 committed private dev-corpus construction records; success outside the sealed/private corpus remains 0
L_math = 279 / 81 = 3.444444
```

Test output:

```text
test derived_metrics_have_honest_denominators_and_committed_report_matches ... ok
test missing_renamed_or_inconsistent_inputs_fail_closed ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

## 5. T11.136.13 — stale construction-boundary entries resolved

`research/construction-boundary.json` now marks both forward-Montgomery bridge
violations `status: "resolved"` with `bridge_tokens: ["FWD_WC_TEL_2",
"FWD_WC_TEL_3"]` and `resolution` evidence citing commit `40a334d0` (T11.135.1
root/per-split elimination), the T11.136 receipt and the checker. The checker
(`construction_boundary::validate_bridge_resolution`) reads the current
`tools/bridge_fwd_mont.ml` and fails if:

- a resolved violation still has any tracked token present
  (`StaleResolvedViolation`), or
- a pending `recorded_wrong_side_of_boundary` violation has all tracked tokens
  already absent (`StalePendingViolation`).

`t11_127 construction-boundary --check` calls the resolution check. Current
bridge token grep is empty:

```text
bridge_token_removal_commit.txt:
40a334d0 T11.135.1: root and per-split elimination with refined low-half/32-bit rows
1bfe91d5 T11.126.1-2: linearise carry and word atoms with bounded splits
bridge_token_matches.txt:
grep_rc=1
```

Boundary check and tests:

```text
construction_boundary: OK primitives=11 frozen=11 discovered_capabilities=1 recorded_violations=2
test committed_declaration_matches_default_and_validates ... ok
test resolved_bridge_entries_pass_and_stale_or_present_tokens_fail ... ok
test refuses_missing_unknown_and_domain_specific_primitives ... ok
test refuses_bad_discovery_logs_and_cycles ... ok
test refuses_unrecorded_or_planless_bridge_violations_and_schema_drift ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The schema change is additive (optional `bridge_tokens`/`resolution`), recorded
in `research/schema-compatibility-policy.md`, and the baseline was regenerated
with `schema_conformance --write-baseline`; `schema_conformance` reports
`breaking=0`.

## 6. T11.136.14 — Decision 0036 compliance audit ledger

Created the checked deterministic ledger `research/decision-0036-module-audit.json`
(rendered `research/decision-0036-module-audit.md`) with schema
`schemas/tekmerion.decision-0036-module-audit.v1.json`, checker
`decision_0036_audit`, and tests `tests/t11_136_14_decision_0036_audit.rs`.
The audit universe is the 45 `src/tools/**/*.rs` modules added by the recorded
11 commits for T11.118, T11.120–T11.125, T11.127 and T11.128 (T11.119 and
T11.126 added no new `src/tools` modules). Each entry records task, introducing
commit, purpose, status, wiring evidence, blocker and integration plan.

Actual summary:

```text
decision_0036_audit: OK modules=45 wired_production=1 wired_shared=1 prototypes=28 diagnostic=15
```

Checked wiring evidence:

- `src/tools/canonical_equivalence.rs` — `wired_production_path`, called by
  `src/tools/emit.rs` at `canonical_equivalence::emit_canonical_preflight`
  (opt-in `--canonical-preflight`; it never changes emitted tactic bytes).
- `src/tools/rehearsal_path_guard.rs` — `wired_shared_path`, called by
  `src/tools/sealed_spend_gate.rs` at `rehearsal_path_guard::preflight_plan_only`.

The remaining 28 modules are recorded as `prototype_awaiting_integration` with
their exact blocker and integration plan, and 15 report/checker modules are
recorded as `diagnostic_tool` (not construction prototypes, not on the verdict
path). `--git-check` re-derives the added-module universe from the recorded
commits with `git show --name-only --diff-filter=A` and fails closed on any
unlisted relevant module or wrong commit attribution. Decision 0036 contains
the audit appendix. Test output:

```text
test committed_ledger_schema_fields_counts_and_git_universe ... ok
test missing_fields_nonexistent_modules_and_bad_wiring_fail_closed ... ok
test unlisted_module_wrong_attribution_and_stale_markdown_fail_closed ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

## 7. Checks and verbatim outputs

Captured in `research/receipts/t11_136_governance_measurements/`:

```text
receipt_lint .:
receipt_lint: 0 offender(s), 1 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion
rc=0

receipt_lint research/receipts:
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0

todo_lint --root .:
todo_lint: OK TODO.md=99997 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
rc=0

todo_index --root . --check:
todo_index: OK
rc=0

research_dashboard --root . --check:
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0

schema_conformance --root .:
schema_conformance: ok (109 schema(s), breaking=0, additive=0)
rc=0

oracle_parity --verify-freeze --root .:
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
rc=0

port_inventory --root . --check:
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=621516 markdown_bytes=51581
rc=0

port_acceptance --root . --check:
PORT_ACCEPTANCE_CHECK_OK rows=322 ported=29 retired=293 pending=0 json_bytes=1162285 markdown_bytes=56278
rc=0

port_parity --root . --check:
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
rc=0

coverage_frontier_metamorphic --root . --check:
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True
rc=0

math_dependency_metrics --root . --check:
math_dependency_metrics: OK json=research/axis-a/math-dependency-compression-metrics.json md=research/axis-a/math-dependency-compression-metrics.md L_math=3.444444
rc=0

fixture_refresh --root . --check:
fixture_refresh: OK entries=5 manifest=./research/fixture-refresh-manifest.json
rc=0

git status --porcelain -- '*.py': (empty)
research/axis-a/proof-consultations.jsonl: 0 lines
```

Additional refreshed tests:

```text
t11_131_3_measurement_tools: test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
t11_131_8c performance_ambitions_report:: filter: test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 122 filtered out
t11_131_8e lifecycle_perf_receipt:: filter: test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 232 filtered out
t11_131_8a test_python_runtime_gate_real_repository_is_clean: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out
t11_131_8f memory_ledger:: filter: test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 214 filtered out
t11_131_3 coverage_frontier_metamorphic_check_parity: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out
t11_131_8d metamorphic_noninterference_actual: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 193 filtered out
```

## 8. Limitations and honest notes

- The full suite ended with rc 101 because of the two pre-existing
  `t11_128_doctrine_laws` assertions (missing adoption-baseline entries for
  later TODO identifiers) and the clean-working-tree assertion in
  `t11_133_9_evidence_intelligence`; these were not changed by this task.
- The T11.131.3 parity fixtures and derived reports were refreshed because
  `TODO.md` and `lifecycle-perf-receipt` provenance hashes changed; the committed
  7.9 MB `mathematical-memory-ledger.json` was regenerated from the same five
  input measurements and remains under the 8 MiB blobs limit
  (`7932725` bytes in `memory_ledger build` output).
- The decision 0036 ledger records honest statuses; only two modules have
  checked external production/shared wiring and no broader integration claim is
  made.
- `FWD_WC_TEL_2`/`FWD_WC_TEL_3` were verified absent by reading the current
  bridge source; this task did not modify the bridge or any OCaml file.
