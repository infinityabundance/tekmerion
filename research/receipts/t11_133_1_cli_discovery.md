# T11.133.1–.2 — Frontier CLI discovery / schema introspection / search / unified command surface (receipt)

- **Task:** T11.133.1–2 — frontier self-discovery, schema introspection, intelligent target resolution, machine-readable help, contextual completion, and the unified public command surface in the native Rust CLI.
- **Language / trust boundary:** native Rust only. No new dependency, no Python invocation, no network. Discovery/search/schema/help/status/inspect/diff code lives in `src/tools/cli_discovery.rs` and is documented **not on the verdict path**. `check` is an exact alias of `verify` and dispatches to the existing `verify::verify_cli` path; no duplicate verdict implementation exists.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`. Worktree started clean at `3b0f9dbb` ("TODO: add frontier CLI and AI-native interface requirements"). Changes are left uncommitted for the orchestrator; nothing was committed, pushed, switched or amended.
- **Measurement directory:** `research/receipts/t11_133_1-measurements/` (all blobs verified below 8,388,608 bytes).

## 1. Files added / changed

Modified:
- `src/bin/tekmerion.rs` — `help <command> --json` / `--format json`, `capabilities --json`, hidden `__complete` helper, and new commands/aliases `check`, `completions`, `inspect`, `status`, `search`, `schema`, `diff`; general/command human help extended while existing human help text stays compatible.
- `src/tools/cli_support.rs` — capabilities manifest extended additively via `cli_discovery::manifest_extension`, schema inventory extended (capabilities-cli + API request/response schemas with role), truthful `authority` updates (`porting_blockers` now empty since all 7 claim kinds are native; `operations_native` lists new real operations), completion scripts delegate to the contextual generator.
- `src/tools/mod.rs` — `pub mod cli_discovery;`.
- `schemas/tekmerion.capabilities-result.v1.json` — additive optional top-level properties for the new manifest sections (existing required keys unchanged).

Added:
- `src/tools/cli_discovery.rs` — manifest extension, command-help metadata + `help_json`, schema list/show, deterministic search, fail-closed `resolve_unique_target`, status summary, read-only artifact/run inspection, completion candidates, contextual bash/zsh/fish completion generation.
- `schemas/tekmerion.capabilities-cli.v1.json` — `$id: tekmerion.capabilities-cli/1` schema for the full CLI integration manifest (reported in capabilities `schemas` with `present=true`, `matches_canonical=true`).
- `tests/t11_133_1_cli_discovery.rs` — 8 integration tests covering the new deliverables and regression parity.
- `research/receipts/t11_133_1_cli_discovery.md` and `research/receipts/t11_133_1-measurements/**`.

## 2. What is implemented

### 2.1 Capabilities integration manifest (T11.133.1)
`tekmerion capabilities --format json` (and `--json`, byte-identical) now emits `api_version: 1.3.0+rust-cli`, schema `tekmerion.capabilities-cli/1`, retaining all stable T11.130 keys (`api_version`, `operations`, `error_codes`, `exit_codes`, `authority`, `schemas`, `trust_boundary`) and adding:
- `interface` — manifest/CLI/event/report/help/search/status/inspect schema versions, additive-minor compatibility (`backward_compatible_with: ["1.2.0+rust-cli"]`, `breaking_changes: false`).
- `domains` — real committed ledger summary: coverage 898 total / 279 `official_accepted` / 619 `unsupported`; 47 families from `families.csv` with domain prefixes; 89 operations from `coverage.csv`; committed capability vocabulary from `coverage_frontier.rs` (9 capabilities + 8 primitives), `coverage_lattice.rs` vocabulary (12) and `coverage-lattice.csv` required capability tokens; semantic classifications; explicit unavailable facets (`obstruction_class`, `proof_method`, `certificate_status`).
- `architectures` — `arm` (463 tasks, 128 accepted) and `x86` (435 tasks, 151 accepted) from `coverage.csv`; instruction-semantics availability honestly reported as `unknown-in-cli` (`bundled_in_cli=false`, `evaluated_by_cli=false`, model paths from `src/tools/dropin.rs`, `present_by_arch` null because the protected `.bench` tree is not opened).
- `construction_methods` — provenance/solver labels and 53 distinct receipt references from `coverage.csv`, 8 committed construction records; CLI does not synthesise constructions.
- `verification_methods` — certificate native checker stages, claim kinds (7 native full, 0 partial, 0 blocked), task ledger summary (checker not re-executed), evidence-bundle partial transcript note.
- `resource_limits` — cooperative verification budgets (10 Hz VmRSS sampling, no RLIMIT_AS), AGENTS.md 16G/3x/3 GB/1-parallel policy, 8 MiB blob limit, default state dir.
- `guarantees`, `limitations`, `recovery` (error classes → exit codes + recovery operations + real recovery commands), `next_actions`, `resolution_policy` (ambiguous → fail-closed), `internal_commands` (`__complete`, documented).
- `schemas` entries now carry `role` and cover 10 schemas (7 T11.130 + `tekmerion.capabilities-cli/1` + API request/response), all `present=true`, `matches_canonical=true`.
- `authority` remains truthful: `implementation=native-rust`, `python_invoked=false`, `network=false`, `observability_on_verdict_path=false`, `capabilities_schema=tekmerion.capabilities-cli/1`, `porting_blockers=[]`.

Validated against both `schemas/tekmerion.capabilities-result.v1.json` and `schemas/tekmerion.capabilities-cli.v1.json`.

### 2.2 Schema command
- `tekmerion schema` / `schema list` / `schema --list` lists committed `schemas/*.json` (sorted, with filename, path, `$id`, title, bytes, `valid_json`, `parse_error`, sha256); `--format json`/`--json` emits `tekmerion.schema-list/1`.
- `tekmerion schema <id-or-filename>` / `schema show <...>` / `schema --schema <...>` returns the committed schema document (normalized JSON).
- Unknown schema returns structured `not-found` (exit 3); traversal-like names are never joined to a path and also return `not-found`. Reads only `schemas/*.json`, never writes.
- Honest finding: one pre-existing committed schema (`tekmerion.engine-prediction.v1.json`) has a duplicate key `outcome`, so the strict JSON reader reports `valid_json=false` with `parse_error`; listing reports it rather than hiding it.

### 2.3 Machine-readable help
`tekmerion help <command> --json` / `--format json` emits `tekmerion.help/1` with `command`, `summary`, `usage`, `arguments`, `options`, `exit_codes`, `related_commands`, `alias_of`, `aliases`, `examples`, `notes`. `tekmerion help --json` lists all commands. Unknown topics fail closed with `not-found` (exit 3) in JSON mode. Human help remains compatible and lists all public commands/aliases.

### 2.4 Search + fail-closed resolution
`tekmerion search <query> [--limit N] [--format human|json] [--json]` searches real committed ledgers (`coverage.csv`, `coverage-lattice.csv`, `families.csv`, `coverage-frontier.json`, committed capability vocabularies):
- matches task ids, capability ids/aliases (`_`/`-`/space normalization), families (including tolerant parsing of committed `families.csv` unquoted commas in rationale), architecture aliases (`arm`↔`aarch64`/`arm64`, `x86`↔`x86_64`/`x86-64`), operations, domains and semantic classifications (status/solver/provenance/construction), plus descriptions.
- classification `exact` (query equals id or declared alias) vs `related`; deterministic sort `(exact first, kind rank, id)`; counts `total/exact/related/returned`; `--limit` bounded; empty query/invalid limit fail with `invalid-input` (exit 2); zero matches is a successful empty result; repeat runs byte-identical.
- `cli_discovery::resolve_unique_target` requires exact case-insensitive id equality; duplicates of the same `(kind,id)` collapse, multiple distinct candidates return `ResolutionError::Ambiguous` (structured `invalid-input`, exit 2) listing sorted candidates; unknown returns `NotFound` (exit 3). Prefixes are never resolved. Behaviour is documented in `resolution_policy` and tested directly and via `inspect` ambiguous run-prefix refusal.

### 2.5 Contextual completion
`completion`/`completions` bash/zsh/fish scripts remain valid (verified with `bash -n`, `zsh -n`, `fish -n`) and include contextual candidates via the internal documented helper `tekmerion __complete <target|task|certificate|claim|arch|family|op|run|schema> [prefix]`:
- task ids + certificate/claim paths for verify/check/inspect/search/deps/explain; `--arch`/`--family`/`--op` dynamic; schema filenames and `$id`s; run ids from the state dir if present; sorted, deduped, prefix-filtered, capped at 200 and deterministic. Unknown helper kind exits 2.

### 2.6 Unified command surface (T11.133.2)
Public surface now includes `verify|check|explain|inspect|status|coverage|runs|diff|doctor|completions|capabilities` (plus `completion`, `search`, `schema`, `help` and existing plumbing `config|stats|diagnostics|deps|bench`):
- `check` — exact alias of `verify`; same execution path, report schema (`operation="verify"`), verdict and exit codes. Tested semantic parity on accepted certificate and unknown-task error parity.
- `completions` — exact alias/wrapper of `completion`.
- `status` — read-only `tekmerion.status/1`: environment via `doctor::doctor_json` (checks summary, runtime, memory), local run-store state (`runs_total`, by status/verdict/kind, latest run), verification summary, committed coverage status (898/279/619, baseline match, unavailable facets). Unreadable/unavailable fields reported as `available=false`/null with a reason; no fabricated values.
- `inspect` — read-only `tekmerion.inspect/1` / `tekmerion.run-inspect/1`: run ids reuse `verify::inspect_run_json`; certificates reuse `refcheck::diagnose`; claims reuse `claim::load_claim` (metadata only, no role assessment); evidence-bundle manifests reuse `evidence_bundle::read_evidence_manifest` and report member presence/digest checks; task ids reuse `verify::task_summary_json`. Unsupported file kinds/directories refused with `unsupported` (exit 5); missing targets `not-found` (exit 3); ambiguous run prefixes fail closed as `invalid-input` (exit 2).
- `diff` — genuine minimal run-to-run comparison (exact alias of `runs compare`, schema `tekmerion.run-compare/1`); scope documented and limited to local runs.
- Deferred honestly: `impact` is not implemented and remains an unknown command (`unknown-operation`, exit 4); certificate/artifact-level `diff` and deeper impact analysis belong to T11.133.9.

## 3. Commands, resources and test results (actual)

`free -g` recorded before measurements (`t11_133_1-measurements/free-g.txt`):

```
              total        used        free      shared  buff/cache   available
Mem:            125          84          39           0           2          41
Swap:            125         125           0
```

Capped build (`t11_133_1-measurements/cargo-build.txt`):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline --bin tekmerion
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
cap.sh: group=1348162 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.028
rc=0
```

New integration tests (`t11_133_1-measurements/cargo-test-t11_133_1.txt`):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_133_1_cli_discovery
running 8 tests
... all 8 ok ...
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.89s
cap.sh: group=1348286 rc=0 ... elapsed_s=0.935
```

Existing T11.130 observability tests (`t11_133_1-measurements/cargo-test-t11_130_observability.txt`):

```
$ tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline --test t11_130_observability
running 12 tests
11 passed; 1 failed
```

**Honest failure report:** `t11_130_8_9_coverage_explain_doctor_capabilities_completion_config_stats` fails at `tests/t11_130_observability.rs:1504` asserting `doctor` exit code `0`, because on this host `doctor` returns `1` from the pre-existing memory policy warning (available ≈40.2 GiB < 48 GiB 3×16G gate; see `cli-doctor.json` memory check `three_times_16g_policy_ok=false`). `doctor.rs`, the doctor thresholds and the existing test were not touched; all other 11 T11.130 tests pass. The T11.130 reference receipt recorded 66 GiB available when that test last passed. This is an environment/host-memory condition, not a regression from these changes. Capabilities/schema/completion sub-assertions of that test are independently covered by the new tests and `cli_support::` unit tests.

`cli_support` unit tests (`t11_133_1-measurements/cargo-test-lib-cli-support.txt`):

```
running 3 tests
test tools::cli_support::tests::completion_scripts_are_generated_for_three_shells ... ok
test tools::cli_support::tests::capabilities_validate_against_existing_capabilities_schema ... ok
test tools::cli_support::tests::benchmark_reports_real_measurements ... ok
test result: ok. 3 passed; 0 failed; ...
cap.sh: ... rc=0
```

Required governance tool commands:
- `target/debug/receipt_lint` (`tool-receipt-lint.txt`): `receipt_lint: 0 offender(s), 12 corrected receipt(s) ...` exit 0.
- `target/debug/port_inventory --check` (`tool-port-inventory-check.txt`): exit 1, `PORT_INVENTORY_CHECK_FAIL problems=2 codes=inventory-json-stale,inventory-md-stale`. The diff summary showed no added/removed files but 29 Python-file caller lists differ because `research/todo-index.json` was updated by base commit `3b0f9dbb` after the inventory was last generated at `68b0f849` (see `port-inventory-context.txt`). This tracked ledger was not modified (outside allowed files); reported as pre-existing stale.
- `target/debug/python_runtime_gate --root . --list-exceptions` (`tool-python-runtime-gate.txt`): `PYTHON_RUNTIME_GATE_OK files=65 lines=12491 exceptions=16` exit 0.

## 4. CLI demonstrations (actual saved outputs)

All outputs are under `research/receipts/t11_133_1-measurements/`:
- `capabilities --format json` (`cli-capabilities.json`, 40,449 bytes) and `--json` (`cli-capabilities-json-alias.json`) byte-identical (`alias-and-parity-checks.txt`); 19 operations, 10 schemas all present/canonical, `guarantees=6`, `limitations=8`, architectures `arm` 463 / `x86` 435, domains 898/279/619, families 47, ops 89.
- `schema --format json` (`cli-schema-list.json`): 22 committed schema files, sorted; `tekmerion.capabilities-cli.v1.json` id `tekmerion.capabilities-cli/1` valid; engine-prediction strict parse error reported honestly. `schema tekmerion.capabilities-cli.v1.json` and `schema tekmerion.doctor/1` show documents; unknown `schema definitely.not.a/schema` (`cli-schema-unknown.json`) exit 3 `code=not-found`.
- `help verify --json` (`cli-help-verify.json`), `help check --format json` (`cli-help-check.json`, `alias_of=verify`, 20 options), `help status --json`, general `help --json`, human `help verify` (`cli-help-verify-human.txt`, unchanged usage line) and `help` (`cli-help-all.txt`).
- `search` (`cli-search-*.json`): task exact (`counts {exact:1,related:0,total:1,returned:1}`); capability exact and hyphen alias both `semantic_decoding` exact; family `bignum/mod` exact; `arm --limit 3` `{exact:1,related:519,returned:3,total:520}` with architecture exact first and related tasks after; `official_accepted` classification exact + related tasks; no-match zero result; empty query exit 2 (`cli-search-empty-query-error.json`); human output (`cli-search-human.txt`).
- `status --state-dir /tmp/tekmerion-t11-133-demo-state --format json` (`cli-status.json`): doctor `ok=14 warn=1 fail=0 exit=1` (memory warning), `runs_total=2`, `verified=2`, coverage `279/898`, 619 unsupported, `baseline_matches_current=true`.
- `verify` / `check` demo reports (`cli-verify-add-comm.json`, `cli-check-add-comm.json`, `cli-verify-sub-add.json`): both accepted certificate paths `verdict=verified`, exit 0; parity tests compare semantic projections.
- `inspect` demo outputs: run (`cli-inspect-run.json`, schema `tekmerion.run-inspect/1`, verdict verified), certificate (`cli-inspect-cert.json`, 9 stages accepted, proposition recorded), claim (`cli-inspect-claim.json`, id variant-a-generalises, 2 required roles, `verdict_issued=false`), evidence bundle (`cli-inspect-bundle.json`, 6 members), unsupported file (`cli-inspect-unsupported.json`) exit 5 `code=unsupported`.
- `diff` vs `runs compare` (`cli-diff.json`, `cli-runs-compare.json`) byte-identical (`alias-and-parity-checks.txt`), schema `tekmerion.run-compare/1`.
- `completion bash` (`cli-completion-bash.txt`, 2,791 bytes; bounded full script), zsh (2,126), fish (1,708); `completions bash` identical (`alias-and-parity-checks.txt`); syntax checks `completion-syntax-check.txt`: bash/zsh/fish `-n` ok. Internal helper outputs: `cli-complete-arch.txt` (`arm`,`x86`), `cli-complete-family-p2.txt`, `cli-complete-target.txt`, `cli-complete-schema.txt`, `cli-complete-run.txt` (2 deterministic run ids from demo state).
- `doctor --format json` (`cli-doctor.json`): 14 ok, 1 warn (memory gate), 0 fail.

## 5. Blob sizes

`blob-sizes.txt` lists sizes of all changed/added source, schema, test, receipt and measurement files; the largest file is well below 8,388,608 bytes. No measurement artefact, benchmark artefact or binary was committed. `.bench/` is untouched (demo state used `/tmp`).

## 6. Honest limits / deferred items

- `impact` is not implemented (unknown command, exit 4); artifact/target-level `diff` is deferred to T11.133.9. `diff` currently only compares two recorded local runs via `runs compare`.
- Instruction-semantics availability for ARM/x86 is `unknown-in-cli`: the CLI does not open or bundle the protected external HOL Light models.
- Evidence-bundle verification path still reports bundles containing `sealed.transcript.xz` as partial/porting-blocked; `inspect` reports member presence/digests only and issues no verdict.
- Coverage facets `obstruction_class`, `proof_method`, `certificate_status` remain unavailable in committed `coverage.csv` and are reported/refused as before.
- Search is deterministic over committed ledgers/vocabularies only, not live theorem search.
- `tekmerion.engine-prediction.v1.json` fails the strict JSON reader due to a duplicate key in the committed file; schema listing reports `valid_json=false`/`parse_error` honestly rather than inventing an id.
- `port_inventory --check` fails on pre-existing stale caller metadata caused by `research/todo-index.json` changes in base commit `3b0f9dbb`; tracked inventory files were not modified.
- Existing T11.130 test failure described in §3 is the host memory policy warning (available < 48 GiB), not a code regression; all other T11.130 tests pass.
- No `.py` file was added or edited; no protected proof/answer path was opened; nothing was committed, pushed, switched or amended.

## 7. Orchestrator verification addendum

- Orchestrator rerun of `cargo test --offline --test t11_133_1_cli_discovery`
  under the 8G cap: `8 passed; 0 failed`, rc=0.
- Orchestrator rerun of `cargo test --offline --test t11_130_observability`
  under the 8G cap: `11 passed; 1 failed` — the single failure is the
  pre-existing host memory policy check (`doctor` exits 1 because available
  memory is below 48 GiB on this host); no CLI verdict/observability test
  failed and the doctor threshold was not modified.
- Search improvement applied during verification: punctuation/case-normalized
  identity matching plus a small documented arithmetic synonym map
  (`montgomery` -> mont/montmul, `multiplication` -> mul/muladd, etc.) and
  all-token matching for natural-language queries; dotted task-id queries keep
  narrow substring semantics so an exact id search still returns only that
  task. Verified `search "P-384 Montgomery multiplication"` returns 19 related
  P-384/monthmul tasks deterministically, `search P-384` returns 2 exact
  entities, and `search arm.bignum_add.BIGNUM_ADD_CORRECT` returns
  `{exact:1,related:0,total:1}`. Added assertions for the natural query and
  dotted-id narrowness to `tests/t11_133_1_cli_discovery.rs`.
- `research/rust-port-inventory.{json,md}` regenerated with
  `target/debug/port_inventory --write` after the new receipt updated caller
  metadata; `port_inventory --check` now returns
  `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794 json_bytes=486691 markdown_bytes=50975`.
- `receipt_lint` 0 offenders; `python_runtime_gate` `PYTHON_RUNTIME_GATE_OK`.
- All changed/new blobs are below 8,388,608 bytes; no `.py` file changed; proof
  consultation log 0 lines.
