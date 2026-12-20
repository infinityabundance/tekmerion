# T11.131.7e — Native Rust boundary, proof-access and development-prototype ports

- **Task:** T11.131.7e. Final named batch of `T11.131.7` native Rust ports:
  `tools/arith_boundary.py`, `tools/proof_access.py` and the pending
  development prototypes under `dev/` (`agent_workflow_demo`,
  `assurance_lifecycle`, `dsfb_discovery`, `e2e_demo`,
  `invariant_placement`, `research_scheduler`, `todo_tracker`). The Python
  prototypes were read-only reference implementations; all ported tools are
  native Rust with no Python runtime dependency. No new `.py` file was added,
  and no Python source was modified or deleted.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `ce4b47dc` from `baseline_and_protected_paths.txt`. Changes remain in
  the working tree for orchestrator publication.
- **Language:** Rust only for executable code and tests. `python3` was used
  only during fixture recording and for the existing
  `tools/receipt_lint.py` check; no committed fixture or test invokes Python.
- **Measurement directory:** `research/receipts/t11_131_7e-measurements/`.
  Fixture tree summary (`fixture_sizes_and_sha256.txt`): `file_count 167`,
  `total_bytes 185729`, `max_file
  tests/fixtures/t11_131_7e/research_scheduler/expected/out/schedule.json
  27939`, `limit_bytes 8388608`, `over_limit_count 0`,
  `python_files_count 0`.
- **Protected paths:** `research/axis-a/proof-consultations.jsonl` is 0 lines;
  `git status --short -- TODO.md research/todo-* research/axis-a
  research/decisions tools/*.py tools/bridge*.ml` is empty
  (`protected_status_bytes=0`; `baseline_and_protected_paths.txt`). No protected
  ledger, pinned baseline/threshold, decision, frozen sealed evidence,
  historical receipt/measurement, TODO file, proof/bridge source, Python file
  or answer text was modified. The proof-access tests use a temporary fixture
  repository only and never point at the real `.bench` proof roots.

## 1. Files added / changed

Native Rust modules under `src/tools/`:
- `arith_boundary.rs`, `proof_access.rs`
- `dev_agent_workflow_demo.rs`, `dev_native_child.rs`
- `dev_assurance_lifecycle_demo.rs`, `dev_assurance_lifecycle_lifecycle.rs`
- `dev_dsfb_discovery_demo.rs`, `dev_dsfb_discovery_discovery.rs`
- `dev_e2e_demo_demo.rs`
- `dev_invariant_placement_demo.rs`, `dev_invariant_placement_placement.rs`
- `dev_research_scheduler_schedule.rs`
- `dev_todo_tracker_parser.rs`, `dev_todo_tracker_review.rs`,
  `dev_todo_tracker_storage.rs`, `dev_todo_tracker_tracker.rs`

Native Rust binaries under `src/bin/` (9 new):
`arith_boundary`, `proof_access`, `dev_agent_workflow_demo`,
`dev_assurance_lifecycle_demo`, `dev_dsfb_discovery_demo`, `dev_e2e_demo`,
`dev_invariant_placement_demo`, `research_scheduler`, `todo_tracker`.

Shared wiring:
- `src/tools/mod.rs` — module declarations for the new modules.
- `src/tools/port_inventory.rs` — caller-scan excludes for the T11.131.7e
  receipt, measurements, test and fixture tree.
- `research/rust-port-inventory.overrides.json` — the 15 scoped files marked
  `ported` with this receipt and parity notes.
- `research/rust-port-inventory.json` / `.md` regenerated with
  `port_inventory --write`; `port_inventory --check` is clean. Counts after
  regeneration (`inventory_status_counts.txt`): `files 322`,
  `status_counts {'pending': 196, 'ported': 126}`; all 15 scoped entries report
  `ported` with this receipt.

Tests and recorded fixtures:
- `tests/t11_131_7e_boundary_access_dev_prototypes.rs` — 9 integration tests
  covering every scoped tool, Python-recorded fixture parity, refusal/error
  paths, ELF/probe/sanitisation helpers, lifecycle refusal codes and fixture
  hygiene. No Python is invoked; write-mode tests use temporary copies; no
  HOL/kernel/proof build, network or protected path is touched.
- `tests/fixtures/t11_131_7e/` — 167 fixture files, 185,729 B total, largest
  27,939 B; no `.py`/`.pyc` files and no answer/query text.

## 2. Ported modules and parity

| Python source | Native Rust owner | Parity / boundary |
|---|---|---|
| `tools/arith_boundary.py` | `src/tools/arith_boundary.rs` + `src/bin/arith_boundary.rs` | Native string-literal/proof-block scanner, dedicated-module/registration audit, baseline write/read and policy refusal evaluation. Recorded synthetic-tree fixtures make `--json`, summary stdout, `--check` exit codes, missing-baseline and refusal cases byte-identical; `--write-baseline --commit synthetic-base` reproduces the recorded baseline file bytes. |
| `tools/proof_access.py` | `src/tools/proof_access.rs` + `src/bin/proof_access.rs` | Native default-deny chmod lock, relock, metadata-only status, persistent unlock, unlock-run with restoration, JSON state and JSONL exposure record. Temporary fixture repo matches lock/relock stdout, normalized status JSON, state JSON, unlock/refusal stderr and exit codes byte-for-byte; exposure UTC timestamp and absolute repo path are explicitly normalized in the fixture. No real proof root is touched by tests. |
| `dev/agent_workflow_demo.py` | `src/tools/dev_agent_workflow_demo.rs` + `src/bin/dev_agent_workflow_demo.rs` | Native client runs the native `tekmerion_api` binary (no Python subprocess). Recorded live-repo fixture matches stdout/stderr/exit code byte-for-byte after normalizing the repository prefix, stopping at the same current `STALE` x86 claim check in Python and Rust. The full six-step success path is implemented from the prototype sequence but is not reachable while that claim is `STALE`; no success-path parity is claimed. |
| `dev/assurance_lifecycle/demo.py` | `src/tools/dev_assurance_lifecycle_demo.rs` + `src/bin/dev_assurance_lifecycle_demo.rs` | Deterministic demo stdout matches the Python-recorded fixture byte-for-byte with exit 0. |
| `dev/assurance_lifecycle/lifecycle.py` | `src/tools/dev_assurance_lifecycle_lifecycle.rs` | Native record validation, dependency graph/topological order, fingerprint/verdict/admission blocks, register/check/admit/supersede/revoke/invalidate, replay/snapshot, obligations, audit rows and refusal codes. Demo parity fixture plus Rust library refusal tests cover illegal transition, unchecked verdict, substitution, unknown dependency and stale revocation. |
| `dev/dsfb_discovery/demo.py` | `src/tools/dev_dsfb_discovery_demo.rs` + `src/bin/dev_dsfb_discovery_demo.rs` | Deterministic demo stdout matches the Python-recorded fixture byte-for-byte with exit 0. |
| `dev/dsfb_discovery/discovery.py` | `src/tools/dev_dsfb_discovery_discovery.rs` | Native residual-directed discovery (DSFB) classification, failure-store loading, split, rule library/evaluation, certificate registry, selection/coverage, trace and content identity. Recorded demo output matches Python byte-for-byte. |
| `dev/e2e_demo/demo.py` | `src/tools/dev_e2e_demo_demo.rs` + `src/bin/dev_e2e_demo.rs` | Native demo uses the native `evidence_dimensions` binary and native `failure_store`; ELF `.text` byte flip, probe-record cloning, workspace sanitisation, audit rendering, failure-event recording and restoration are native. Recorded live-repo fixture matches stdout/stderr/demo-log.json byte-for-byte after workspace-path normalization; both Python and Rust stop at the current `admit-observation-real` refusal (the protected semantics path is unavailable in this environment). Helper tests cover ELF flip, probe cloning and sanitisation. The optional `--with-kernel` capped sealed-capture path is implemented but not exercised by tests and no kernel/proof run was performed. |
| `dev/invariant_placement/demo.py` | `src/tools/dev_invariant_placement_demo.rs` + `src/bin/dev_invariant_placement_demo.rs` | Deterministic demo stdout matches the Python-recorded fixture byte-for-byte with exit 0. |
| `dev/invariant_placement/placement.py` | `src/tools/dev_invariant_placement_placement.rs` | Native affine symbolic state, program graph/successors, cut selection, invariants, residuals and obligation checks; recorded demo output matches Python byte-for-byte. |
| `dev/research_scheduler/schedule.py` | `src/tools/dev_research_scheduler_schedule.rs` + `src/bin/research_scheduler.rs` | Native coverage/count cross-checks, failure-store record verification, clustering/ranking, rarity quota, priors/capabilities validation, prerequisite closure/hypergraph/leverage, refusal-to-capability graph and JSON/Markdown rendering. Recorded synthetic fixtures make all six output artifacts, stdout/stderr, missing-coverage refusal exit code 2 and `--refusal-only` behavior byte-identical. |
| `dev/todo_tracker/parser.py` | `src/tools/dev_todo_tracker_parser.rs` | Native TODO census parsing (sections, checkboxes, numbered/prose items, duplicates, acceptance/dependencies, digests); synthetic fixture outputs match Python byte-for-byte. |
| `dev/todo_tracker/review.py` | `src/tools/dev_todo_tracker_review.rs` | Native prose classification/review rows and duplicate decisions/renames; exported review files and rows match Python byte-for-byte on the synthetic fixture. |
| `dev/todo_tracker/storage.py` | `src/tools/dev_todo_tracker_storage.rs` | Native SQLite schema, requirement/section/attempt/history/prose/duplicate/defer storage, summary/historical counts and consistency queries; fixture exports, audit and restore outputs match Python. |
| `dev/todo_tracker/tracker.py` | `src/tools/dev_todo_tracker_tracker.rs` + `src/bin/todo_tracker.rs` | Native scan/lint/audit/status/next/lists/inspect/reconcile/resume/report/restore commands, exports, cursors, lint checks and error exits; synthetic-fixture parity covers all exercised commands. The only normalized field is the wall-clock `"at"` history timestamp (replaced with `<TIMESTAMP>` in fixture comparisons); all other bytes match. |

Shared boundary: all paths remain argument/root-confined; tests operate on
temporary files/copies.

**Recorded volatile fields and normalizations** (explicit, not hidden):
- `proof_access`: absolute fixture repo path normalized to `<REPO>`; exposure
  JSONL `timestamp_utc` normalized to `<TIMESTAMP>` in the parity fixture.
- `e2e_demo`: workspace path normalized to `<WORKSPACE>` in stdout/stderr and
  the demo log; the log's tool-output lines already carry the prototype's
  `<workspace>` token.
- `agent_workflow_demo`: repository path normalized to `<REPO>` in stdout.
- `todo_tracker`: wall-clock history `"at"` fields normalized to `<TIMESTAMP>`
  in `inspect`/audit JSON comparisons; deterministic files and other outputs
  are compared byte-for-byte.
- `research_scheduler`, `arith_boundary`, invariant-placement demo,
  residual-directed-discovery demo and assurance-lifecycle demo require no
  normalization; their recorded fixtures are byte-identical.

## 3. Remaining blockers and next step

All 15 T11.131.7e scoped files are marked `ported` in
`research/rust-port-inventory.overrides.json`; `research/rust-port-inventory.md`
reports `files 322`, `status_counts {'pending': 196, 'ported': 126}`
(`inventory_status_counts.txt`). No fake parity is claimed for the two live
demo success paths: the current repository reports `x86-bignum-madd-checked`
as `STALE` (so `agent_workflow_demo` stops at step 2) and the current
environment lacks the protected semantics path needed by
`admit-observation-real` (so `e2e_demo` stops at that refusal); Python and Rust
stop identically in both cases and those stopping paths are fixture-tested.
The optional e2e `--with-kernel` path was not executed. Next step: T11.131.8
(Rust ports of the Python test suites under `dev/`) or any remaining pending
`T11.131.7` rows in the inventory, following the same native-only pattern.

## 4. Literature consulted

External references were fetched on 2026-12-20 with the agent `fetch` tool
(`literature_fetch.txt`; no external file was copied into the repository and
no proof/benchmark claim depends on them):

- Reason maintenance / truth maintenance system —
  <https://en.wikipedia.org/wiki/Truth_maintenance_system> (redirects to
  Reason maintenance; base vs derived facts and dependency justification
  records; fetch reported `oldid=1370316083`). Background for dependency-aware
  lifecycle invalidation/supersession/replay.
- Principle of least privilege —
  <https://en.wikipedia.org/wiki/Principle_of_least_privilege> (minimal
  necessary access and privilege bracketing; fetch reported
  `oldid=1389223457`). Background for default-deny proof access and
  temporary unlock restoration.
- Content-addressable storage —
  <https://en.wikipedia.org/wiki/Content-addressable_storage> (content hash
  address and unchanged-content check; fetch reported `oldid=1389040001`).
  Background for failure-store record addressing and digest-bound artifacts.

Parity is against the local Python prototypes and the fixtures recorded from
them only.

## 5. Actual commands and outputs

### Memory and build

`free -g` before the final build/test runs (`free_g.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          57          61           0           7          67
Swap:            125         120           4
```

Build of the nine new binaries plus `port_inventory` under the 8 G cap
(`cargo_build_bins.txt`; full warnings in the measurement file, final lines):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin arith_boundary --bin proof_access --bin dev_invariant_placement_demo --bin dev_dsfb_discovery_demo --bin dev_assurance_lifecycle_demo --bin todo_tracker --bin research_scheduler --bin dev_agent_workflow_demo --bin dev_e2e_demo --bin port_inventory
warning: `tekmerion` (lib) generated 118 warnings (run `cargo fix --lib -p tekmerion` to apply 53 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.02s
cap.sh: group=475336 rc=0 sampled_group_peak_rss_kb=25716 max_process_vmhwm_kb=27160 elapsed_s=0.044
rc=0
```

### Inventory

`port_inventory_write_check.txt`:

```
$ ./target/debug/port_inventory --write
PORT_INVENTORY_WRITE_OK files=322 bytes=9163054 lines=222794 json_bytes=422734 markdown_bytes=50987
wrote ./research/rust-port-inventory.json and ./research/rust-port-inventory.md
rc=0
$ ./target/debug/port_inventory --check
PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=422734 markdown_bytes=50987
rc=0
```

### Tests

New integration tests (`cargo_test_new.txt`), 9 passed / 0 failed, under the
8 G cap and low-memory test profile:

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_131_7e_boundary_access_dev_prototypes -- --test-threads=1
running 9 tests
test agent_workflow_demo_parity ... ok
test arith_boundary_parity_and_refusals ... ok
test deterministic_demo_parity ... ok
test e2e_demo_parity_and_helpers ... ok
test fixtures_are_compact_and_contain_no_python ... ok
test lifecycle_refusal_paths ... ok
test proof_access_parity_refusals_and_exposure_log ... ok
test research_scheduler_parity_and_refusals ... ok
test todo_tracker_parity_and_errors ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.51s

cap.sh: group=475655 rc=0 sampled_group_peak_rss_kb=5498208 max_process_vmhwm_kb=350680 elapsed_s=7.367
rc=0
```

Existing relevant tests (`cargo_test_existing_relevant.txt`), same cap/profile,
rc=0:

```
Running tests/t11_131_0_1_inventory_foundation.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
Running tests/t11_131_2a_reference_api_core.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.24s
Running tests/t11_131_2b_evidence_dimensions.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.93s
Running tests/t11_131_7a_arithmetic_experiment_tools.rs
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.55s
Running tests/t11_131_7b_report_benchmark_tools.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.46s
Running tests/t11_131_7c_arithmetic_lattice_policy_tools.rs
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.79s
Running tests/t11_131_7d_cache_prediction_snapshot_report_tools.rs
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.04s
cap.sh: group=483097 rc=0 sampled_group_peak_rss_kb=72712 max_process_vmhwm_kb=33972 elapsed_s=29.471
rc=0
```

### Parity/demo commands

`parity_demos.txt` records the actual commands, exit codes, `cmp` results and
SHA-256 hashes on compact/temporary inputs. Key recorded results:

```
=== arith_boundary (synthetic fixture copies) ===
rc=0
cmp=identical ok.json
rc=1
cmp=identical refuse.summary
=== proof_access (temporary fixture repo only) ===
rc=0
cmp=identical lock.stdout
rc=0
cmp=identical status_locked.json (repo path normalised)
rc=0
rc=1
cmp=identical status_unlocked.json (repo path normalised)
rc=2
cmp=identical unlock_missing_reason.stderr
=== deterministic demos ===
cmp=identical invariant_placement/demo.stdout
cmp=identical dsfb_discovery/demo.stdout
cmp=identical assurance_lifecycle/demo.stdout
=== todo_tracker (temporary synthetic repo) ===
rc=0
cmp=identical scan_json.stdout
cmp=identical out/continuation.json
cmp=identical out/duplicates-review.md
cmp=identical out/inventory.json
cmp=identical out/ledger.json
cmp=identical out/prose-review.md
cmp=identical out/report.md
rc=0
cmp=identical status_json.stdout
rc=1
cmp=identical lint_json.stdout
=== research_scheduler (temporary synthetic fixture) ===
rc=0
cmp=identical stdout.txt
cmp=identical out/schedule.json
cmp=identical out/schedule.md
cmp=identical out/hypergraph.json
cmp=identical out/hypergraph.md
cmp=identical out/refusal.json
cmp=identical out/refusal.md
rc=2
cmp=identical refuse_missing_coverage.stderr
=== agent_workflow_demo (native tekmerion_api) ===
rc=1
cmp=identical agent expected.stdout (repo path normalised)
cmp=identical agent expected.stderr
=== e2e_demo (native evidence_dimensions/failure_store; temporary workspace) ===
rc=1
cmp=identical e2e expected.stdout (workspace normalised)
cmp=identical e2e expected.stderr
cmp=identical e2e expected.demo-log.json (workspace normalised)
```

Recorded hashes in `parity_demos.txt` include
`arith_boundary/expected/ok.json` and the Rust output at
`e17b7dc22231a1223a9c9d5181a48aef87e0a4d56ec1c43e64147ab8d9e800fd`,
`research_scheduler/expected/out/schedule.json` and Rust output at
`3b68abd7d4ca6f6070e35b5356b272394e7bd3473dcfe90683d79acf1048ec40`,
`research_scheduler/expected/out/refusal.json` and Rust output at
`989c28c946ac614499c888341209c1de3a4e4e1f43de1220cb2674f41eec20a0`,
and the normalized e2e demo log and expected fixture at
`c835c0a7817b9081a6ea9a4b81ee7f18e32cb340b944b14bc7de9063767ef740`.

### Receipt lint, protected paths and diff

`python3 tools/receipt_lint.py` (`python_receipt_lint.txt`):

```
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
rc=0
```

Protected-path state is in `baseline_and_protected_paths.txt`:

```
$ git rev-parse --short HEAD
ce4b47dc
$ git branch --show-current
staging
$ git status --short -- TODO.md research/todo-* research/axis-a research/decisions tools/*.py tools/bridge*.ml
protected_status_bytes=0
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

`git diff --stat` (`git_diff_stat.txt`; new files are not part of the diff
summary, and the full working-tree list is in `baseline_and_protected_paths.txt`):

```
$ git diff --stat
 research/rust-port-inventory.json           | 204 +++++++++++++++++-----------
 research/rust-port-inventory.md             |  40 +++---
 research/rust-port-inventory.overrides.json |  75 ++++++++++
 src/tools/mod.rs                            |  17 +++
 src/tools/port_inventory.rs                 |   4 +
 5 files changed, 239 insertions(+), 101 deletions(-)
```
