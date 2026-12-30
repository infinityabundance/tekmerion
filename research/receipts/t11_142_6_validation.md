# T11.142.6 — Full validation suite and light checks

- **Date (UTC):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `83093439` (working tree only; orchestrator owns git)
- **Scope:** one sequential full offline no-fail-fast test-suite run after the T11.142.5 reconciliation, plus the required light checks; exact outputs recorded verbatim.
- **Memory preflight:** `free -g` before the suite: `Mem: total 125 used 28 free 64 shared 0 buff/cache 34 available 97` (`research/receipts/t11_142_6_measurements/free_before.txt`). `free -g` after: identical (`free_after.txt`). 97 GiB available ≥ 3 × 16G cap.
- **Command:** `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline -j1 --no-fail-fast > research/receipts/t11_142_6_measurements/full_suite.log 2>&1`
- **Suite exit code:** `RC=101` (`full_suite.rc`), because two frozen-verification tests fail on the intentionally unmodified sealed `research/sealed/frozen.json` (see below).

## 1. Full-suite actual results

Summary derived from `research/receipts/t11_142_6_measurements/full_suite.log` (`full_suite_summary.txt`):

- `test_result_lines=582`
- `passed=4809`
- `failed=2`
- `ignored=9`
- Failing targets (exactly two):
  - `tests/t11_139_25_freeze_completeness.rs` → `fresh_freeze_verifies_and_binds_the_authoritative_closure_and_config`
    - `freeze_sealed_engine: verify=fail manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json errors=4`
    - `freeze_sealed_engine: verify FAIL: target_identity.artifact_bindings.bytes: recorded=62773 current=62995`
    - `freeze_sealed_engine: verify FAIL: target_identity.artifact_bindings.sha256: recorded="5fa78ada19673ded2038b1820b5e7d82c2b8c0efc4d804aa47336596c57c8065" current="00862a8f684ca26e15593ca682652065e65bfe2ea629724e262e4551c13a4111"`
    - `freeze_sealed_engine: verify FAIL: target_identity.expected_statements.bytes: recorded=175204 current=175821`
    - `freeze_sealed_engine: verify FAIL: target_identity.expected_statements.sha256: recorded="2603b27ec76cf0b24e1c14511eeea4412ffe61d66944e2b229f6d91a31b05d05" current="df890be06595fe50347a8115a361422a1100216abc6e6c7f4996855f494baab3"`
  - `tests/xcii228_sealed_freeze.rs` → `the_freeze_is_deterministic`
    - `the freezer must reproduce the committed frozen.json byte for byte` (committed frozen.json predates the T11.142.5 `artifact-bindings.csv`/`expected-statements.csv` update)
- **Root cause (both failures):** `research/sealed/frozen.json` (sealed/protected file) binds the pre-admission `expected-statements.csv` and `artifact-bindings.csv` digests; the sanctioned admission changed those two files, so a refreeze is required. `research/sealed/frozen.json` was intentionally **not** edited by this task (hard rule: no sealed/reserve/protected file edits; owner/orchestrator decides refreeze). Smallest next action: sanctioned native refreeze (`freeze_sealed_engine` write path) binding the admitted `artifact-bindings.csv` (`sha256 00862a8f…`, 62,995 B) and `expected-statements.csv` (`sha256 df890be0…`, 175,821 B), then refresh the frozen-pin fixtures/rehearsal pin.
- **Environment note:** no host-memory preflight failure; the cap preflight allowed the run. No test was skipped for environment reasons.
- **Cap lines (verbatim):**
  - `cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1`
  - `cap.sh: preflight memory available_gb=97 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0`
  - `cap.sh: group=4075337 rc=101 sampled_group_peak_rss_kb=1365728 max_process_vmhwm_kb=1451668 elapsed_s=1148.489`

## 2. Light checks (exact outputs)

`research/receipts/t11_142_6_measurements/light_checks.txt` holds the complete transcript. Summary:

| check | rc | exact output (head/summary) |
|---|---:|---|
| `todo_lint --root .` | 0 | `todo_lint: OK TODO.md=75636 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open` |
| `todo_index --root . --check` | 0 | `todo_index: OK` |
| `t11_128 doctrine-laws --root . --check` | 0 | `doctrine_laws: OK laws=6 capabilities=7 checklist_entries=19 todo_items=78 grandfathered=78 new_declared=0 problems=0` |
| `fixture_refresh --root . --check` | 0 | 12 targets `OK`; `fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json` |
| `research_dashboard --root . --check` | 0 | `research_dashboard: OK (accepted=288/898, unsupported=610; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)` |
| `semantic_coverage_metrics --root . --check` | 0 | `semantic_coverage_metrics: OK accepted=288 strict_self_contained=255` |
| `math_dependency_metrics --root . --check` | 0 | `math_dependency_metrics: OK json=research/axis-a/math-dependency-compression-metrics.json md=research/axis-a/math-dependency-compression-metrics.md L_math=3.555556` |
| `coverage_frontier_metamorphic --root . --check` | 0 | `coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True` |
| `decision_0036_audit --root . --check --git-check` | 0 | `decision_0036_audit: OK modules=45 wired_production=3 wired_shared=1 prototypes=26 diagnostic=15` |
| `freeze_sealed_engine --verify` | 1 | `freeze_sealed_engine: verify=fail manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json errors=4` + the four `artifact_bindings` / `expected_statements` byte/sha256 mismatches above (sealed file, out of scope) |
| `frozen_artifact verify --manifest research/sealed/frozen.json` | 0 | `verify: emit ok digest=8e1a911e… bytes=9474824 stored=3053420 …`, `verify: emit_x86 ok digest=bbc2eae1… bytes=9615824 stored=3078540 …`, `verify=ok artifacts=2 store=research/sealed/artifacts` |

`research/receipts/t11_142_5_admission_and_repair.md` and this receipt were then checked with:

- `receipt_lint research/receipts` → `RC=0`, `receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts` (`receipt_lint.txt`).

## 3. Measurement files and hashes

- `research/receipts/t11_142_6_measurements/full_suite.log` — 710 KB, SHA-256 `c2d531b6f45bd3bf9d87b6bedaf6de705aba15abec67c677ffee5d0224b63b76`; `full_suite.rc` `4a0645a58e98357c9419d001db49c79542ed99fa3ef1eb4034c79f4063d7d6ad`; `full_suite_summary.txt` `64f5da434ee7d216a21130bd1910b7edaa4e93a44442b812515f4b293fe7e6ad`; `light_checks.txt` `9fb47ccf95ce67c8801e545f6fc80388c6966ab6fd8d903a478eeeed3b0baaf1`.
- Complete hash list of measurement artifacts: `research/receipts/t11_142_6_measurements/measurement_hashes.txt`.
- No measurement file exceeds 8,388,608 bytes.
