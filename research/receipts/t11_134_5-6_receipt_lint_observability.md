# T11.134.5–6 — receipt-lint `uncommitted-claim` rule and observability doctor/memory assertion fix

- **Tasks:** T11.134.5 (receipt lint catches a receipt disagreeing with its own commit) and T11.134.6 (resolve the pre-existing failing `t11_130_observability` doctor/memory assertion without weakening memory policy thresholds or hiding warnings).
- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Measured repository state** (`sh tools/receipt_state.sh`, stored in `research/receipts/t11_134_5-6-measurements/receipt-state.txt`):

```text
base=abd6a14f5a32ac05d71613a681f32a9b85e8262a branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

  `git --no-pager rev-parse HEAD` measured `abd6a14f5a32ac05d71613a681f32a9b85e8262a` (the task context named `ff009c56`; the measured HEAD is reported here). Git history was not mutated: no branch switch, commit, amend or push was performed.
- **Measurement directory:** `research/receipts/t11_134_5-6-measurements/`. All committed/working blobs are below 8,388,608 bytes (see `blob-sizes.txt`).
- **Language / dependencies:** Rust and Markdown only. No `.py` file was created, edited or touched (`git status --porcelain -- '*.py'` is empty; `python-files-status.txt`). No new dependency. No protected proof, answer or `.bench` path was opened or modified; `research/axis-a/proof-consultations.jsonl` remains 0 lines (`proof-consultations-lines.txt`).

## 1. T11.134.5 — native receipt-lint rule

### Semantics

`src/tools/receipt_lint.rs` now emits the new offence kind `uncommitted-claim` in addition to the unchanged existing rules (`state-line`, `no-commit-claim`, `untracked-but-tracked:*`, count and acronym checks).

A line is an `uncommitted-claim` when all of the following hold:

1. The scanned file is a receipt whose path is present in the `git_tracked` set (`git ls-files` relative to the work-tree root) passed into `scan_file`.
2. The line contains one of the predicate forms below (case-insensitive, word-boundary matched after backticks are stripped). Exact probe phrases are listed in a fenced block so this receipt itself is not a claim:

   ```text
   remain/remains/remained/remaining uncommitted
   left/leave/leaves/leaving uncommitted
   are/is/were/was/still/kept/keep/stays/stay uncommitted
   tree uncommitted; work uncommitted
   uncommitted for the orchestrator; uncommitted for orchestrator
   uncommitted in the working tree; uncommitted in the worktree; uncommitted on the working tree
   ```

3. The line is not exempt. Exemptions are:
   - **whole-receipt correction:** the existing `receipt-state-lint: corrected` marker or correction phrases suppress the receipt from the offender list and report it as corrected;
   - **fenced context:** lines inside ```/~~~ fences are skipped before rule evaluation;
   - **quoted context:** a line whose trimmed text starts with `>`;
   - **negation:** `no uncommitted`, `not uncommitted`, `without uncommitted`, `zero uncommitted`, `0 uncommitted`, `never uncommitted`, `non-uncommitted`;
   - **git-quoting context:** existing `is_git_quoting` needles (`git diff`, `git status`, `git-ignored`, `--untracked-files`, ...);
   - **historical context:** `at the time`, `at write time`, `at diff time`, `at run time`, `when written`, `were true when written`, `not the current state`, `superseded by`, `orchestrator committed`, `committed it afterwards`, `committed afterwards`, `subsequently committed`, `since been committed`, `was/were committed`, `now/later/once committed`, `pre-existing`, `preexisting`, `historical`;
   - **ignored-scratch context:** if the line or its immediately preceding line mentions `git-ignored`, `.bench/` or `scratch`, and the line does not itself present `changes`, `edits`, `this receipt`, `follow-up` or `this task` as the subject of that claim, the line is describing scratch artifacts rather than the receipt's own changes.
4. When `tracked` is `None` (for example a target outside a git work tree), the rule does not fire because commitment of the receipt cannot be established. This matches the existing fail-open treatment of the `untracked-but-tracked` rule when the tracked set is unavailable and is stated in the module documentation.

Existing `no-commit-claim` behavior is unchanged, including its `has_commit_evidence` guard. Existing self-test case output is unchanged (19 cases, matching `tests/fixtures/t11_131_5/receipt_lint_selftest.txt`; `receipt-lint-self-test.txt`), and the fixture ledger output is unchanged.

### Python prototype divergence

`tools/receipt_lint.py` is read-only for this task and was not edited. The Python prototype does **not** contain `uncommitted-claim`; the rule is native-only in `src/tools/receipt_lint.rs`. On the current ledger both native and Python accept the ledger, but Python would not detect a future tracked receipt with this defect. This is an intentional, recorded divergence.

### Corrections to flagged receipts

The rule initially flagged 23 tracked receipts; after adding the ignored-scratch context exemption, the final pre-correction scan flagged **22 offenders, rc=1** (`lint-before-final.txt`). Each corrected receipt received an append-only section at the end with the marker `<!-- receipt-state-lint: corrected -->` and a note that the earlier repository-state sentence described the write-time state and the work was subsequently committed. No historical content was rewritten or erased.

Corrected receipts (22):

```text
research/receipts/ix52-two-guard-modes.md
research/receipts/t11_131_8b-python-test-batch.md
research/receipts/t11_131_8c-python-test-batch.md
research/receipts/t11_132_1_oracle_parity.md
research/receipts/t11_132_4-5-7_acceptance_independence_benchmark.md
research/receipts/t11_132_6_rust_quality_audit.md
research/receipts/t11_133_4_ai_contract.md
research/receipts/t11_133_6_plan_estimator.md
research/receipts/t11_133_7_obstruction_intelligence.md
research/receipts/t11_133_8_flight_recorder.md
research/receipts/t11_133_9_evidence_intelligence.md
research/receipts/t11_134_1-4-7_reuse_safety.md
research/receipts/xcii1b-structure-dispatch.md
research/receipts/xcii364-bound-adjudication.md
research/receipts/xcii453-modular-madd.md
research/receipts/xcii455-modular-close.md
research/receipts/xcii488-source-identity.md
research/receipts/xcii612-bridge-v2-live.md
research/receipts/xcii618-n25519-reduce-step.md
research/receipts/xcii640-preflight-fixes.md
research/receipts/xcii646-n25519-five-round.md
research/receipts/xcii679-reserve2-run.md
```

Pre-existing corrected receipts already acknowledged by the lint (13) were left untouched. Post-correction run:

```text
receipt_lint: 0 offender(s), 35 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
```

Full before/after runs are in `lint-before-final.txt` and `lint-after.txt` (the earlier 23-offender run before the scratch-context exemption is in `lint-before.txt`).

### Tests added

- `src/tools/receipt_lint.rs` unit tests: `uncommitted_claim_matches_only_current_assertions`, `uncommitted_claim_requires_a_tracked_receipt_and_correction_exemption`.
- `tests/t11_134_receipt_lint.rs`: temporary git-repository test with tracked offender, untracked receipt writing pre-commit state (not flagged), corrected receipt (exempt/acknowledged), historical/fenced/quoted/negated exemptions; plus real-ledger zero-offender test through the native binary.

## 2. T11.134.6 — observability doctor/memory assertion

### Measured host condition

`free -g` (`free-g.txt`):

```text
              total        used        free      shared  buff/cache   available
Mem:             125          87          26           0          12          37
Swap:            125         125           0
```

Doctor JSON memory check (`doctor-memory.txt`, exact output):

```text
{"data":{"available_bytes":40215797760,"available_gb":37.5,"note":"AGENTS.md §7a: a 16G per-process RLIMIT_AS run requires >=48G available (3x). The CLI budget mechanism is cooperative VmRSS monitoring and does not install RLIMIT_AS.","three_times_16g_policy_ok":false,"total_bytes":134721679360},"detail":"available 37.5 GiB of 125.5 GiB (3x-16G policy gate ok=false)","name":"memory","status":"warn"}
```

Doctor summary (`doctor-summary.txt`): `{"exit_code":1,"fail":0,"ok":14,"warn":1}`; human run exit code was `1` with `[warn] memory: available 37.4 GiB of 125.5 GiB (3x-16G policy gate ok=false)` (`doctor-human.txt`; the 0.1 GiB difference is between two separately measured invocations).

### Fix and semantics

`tests/t11_130_observability.rs` (`t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats`) was updated at the doctor assertion only. The memory policy and `src/tools/doctor.rs` were not changed; the `memory` check remains `status = "warn"` when available memory is below 48 GiB and `three_times_16g_policy_ok = false`. The test now:

- validates the doctor schema and `python_invoked == false`;
- asserts `doctor.code == summary.exit_code` and `summary.fail == 0`;
- accepts exit code `0` only with `warn == 0`, or exit code `1` only with `warn > 0`; any failure exit (`2`) is rejected by the `fail == 0` assertion.

Doctor warning-vs-failure exit semantics are therefore explicit: `0` = all checks ok, `1` = warnings only (the host memory policy warning), `2` = at least one failure. No warning was hidden and no threshold was lowered.

## 3. Build and test results (actual, capped)

Memory preflight for the 8G cap: available memory 36–38 GiB at each run, above the required 3×8 GiB = 24 GiB gate (`cap.sh` preflight lines in the logs). The 16G cap was not used because available memory was below the AGENTS.md 3×16 GiB = 48 GiB gate.

- **First native build attempt under 8G (dev-profile defaults):** `rustc-LLVM ERROR: out of memory`, rc=101, `sampled_group_peak_rss_kb=7743008`, `max_process_vmhwm_kb=7716764` (`build-receipt_lint.txt`). The default dev profile's `codegen-units=1` and `debuginfo=2` exhausted the 8G cap; no cap was raised.
- **Successful `receipt_lint` build under the same 8G cap** with memory-light dev-profile overrides (`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_DEV_OPT_LEVEL=0`): `Finished dev profile`, cap `rc=0`, `sampled_group_peak_rss_kb=3918884`, `max_process_vmhwm_kb=4014056` (`build-receipt_lint-8g-final.txt`; preliminary pre-exemption build in `build-receipt_lint-8g.txt`).
- **Required test command under 8G cap (offline, `-j1`):**
  `tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --test t11_134_receipt_lint --test t11_131_5_governance_tools --test t11_130_observability`
  Results (`tests-8g.txt`): `t11_130_observability` **12 passed / 0 failed**; `t11_131_5_governance_tools` **10 passed / 0 failed**; `t11_134_receipt_lint` **2 passed / 0 failed**; cap `rc=0`, `sampled_group_peak_rss_kb=631624`, `max_process_vmhwm_kb=388328`.
- **`receipt_lint` unit tests under 8G cap:** `cargo test -j1 --offline --lib receipt_lint` -> **5 passed / 0 failed**; cap `rc=0`, `sampled_group_peak_rss_kb=5178684`, `max_process_vmhwm_kb=5193668` (`unit-receipt-lint-8g.txt`).

## 4. Other required checks

- `target/debug/receipt_lint --self-test` -> `receipt_lint self-test ok: 19 cases`, rc=0 (`receipt-lint-self-test.txt`), unchanged from the recorded fixture.
- Tracking self-check of this new receipt: a temporary git repository containing only this receipt staged as tracked returned `receipt_lint: 0 offender(s), 0 corrected receipt(s)`, rc=0 (`new-receipt-tracked-lint.txt`); the final real-ledger run is in `lint-after-final.txt`.
- `target/debug/port_inventory --check` initially returned `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=516025 markdown_bytes=50997`, rc=0 (`port-inventory-check-before.txt`). Adding this receipt as a caller reference made the inventory stale, so `target/debug/port_inventory --write` was run once to regenerate `research/rust-port-inventory.{json,md}` with all Python statuses preserved; the post-refresh `--check` result is recorded in `port-inventory-check.txt` (rc=0). The inventory files changed as a consequence of this added receipt reference and are included in `git status --short`.
- `target/debug/python_runtime_gate --root /mnt/1tb_kingston/Tekmerion --list-exceptions` -> `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16`, rc=0 (`python-runtime-gate.txt`).
- `git status --porcelain -- '*.py'` -> empty (`python-files-status.txt`); `research/axis-a/proof-consultations.jsonl` -> 0 lines (`proof-consultations-lines.txt`).
- `git status --short` and blob sizes are recorded in `git-status-short.txt` and `blob-sizes.txt` in the measurement directory; every file is below 8,388,608 bytes.

## 5. Honest limits

- The Python prototype `tools/receipt_lint.py` does not carry the new rule (read-only constraint); only the native binary enforces `uncommitted-claim`.
- The rule is line-oriented and tracked-receipt-gated. It does not fire when `git ls-files` cannot be obtained, and it does not attempt cross-line semantic inference beyond the immediate previous-line ignored-scratch context.
- The 8G build success required memory-light dev-profile overrides; the default dev-profile build still exceeds an 8G per-process cap on this host (recorded as a capped result, not silently retried with a higher cap).
- No live HOL/OCaml build, proof, network access, or Python runtime test was performed for this task.
- The working tree changes remain for the orchestrator; nothing was committed, pushed, switched or amended by this task.
