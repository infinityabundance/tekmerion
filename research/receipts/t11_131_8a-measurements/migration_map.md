# T11.131.8a migration map (hooks, scripts, CI, docs)

Native resolver: `tools/run_native.sh` executes `target/release/<name>`, then
`target/debug/<name>`, then falls back to `cargo run --offline --quiet --bin <name>`
with arguments/stdout/stderr/exit status preserved. Scripts that must refuse
before launch (`cap.sh`, `cap_rss.sh`, `mem_guard.sh`) resolve the binary path
explicitly and refuse when no built binary is present.

| active surface | before | after |
|---|---|---|
| `.githooks/commit-msg` | `python3 tools/commit_attribution.py check --message-file`; `python3 tools/commit_subject_check.py --staged --message-file` | `tools/run_native.sh ... commit_attribution check --message-file`; trailer gate still runs before `commit_subject_check --staged --message-file` |
| `.githooks/pre-commit` | `python3 tools/commit_attribution.py check --message-text`; `python3 tools/commit_subject_check.py --staged --message-text` | same native binaries through `tools/run_native.sh`; stdin/defer logic unchanged |
| `.githooks/README.md` | Python script references | native `commit_attribution` / `commit_subject_check` references |
| `.github/workflows/ci.yml` | `setup-python`; `python3 tools/claim_range_check.py --since-tag`; `python3 -m unittest ... test_claim_range.py`; `python3 tools/evidence_dimensions.py --check-bundle` | Rust 1.98 install; `cargo build --offline --bin claim_range_check --bin commit_subject_check --bin commit_attribution`; `./target/debug/claim_range_check --since-tag`; `cargo test --offline --test t11_131_8a_python_test_batch dev_test_claim_range`; `cargo run --offline --quiet --bin evidence_dimensions -- --check-bundle ...`; new `python_runtime_gate --root . --list-exceptions` step; Python setup steps removed |
| `README.md` | inline Python manifest re-hash + `python3 tools/evidence_dimensions.py` recipe | `./target/debug/evidence_dimensions --check-construction-record` and `--check-bundle` (re-hashes manifest members); inline Python removed |
| `tools/cap.sh` | `python3 tools/mem_policy.py check ...` | native `target/{release,debug}/mem_policy check ...`; fail-closed refusal when binary missing; arguments/env/exit classification unchanged |
| `tools/cap_rss.sh` | `python3 tools/mem_policy.py`; `python3 tools/rss_sampler.py sample ...` | native `mem_policy` and native `rss_sampler sample ...`; preflight checks executable; failure messages name native binaries |
| `tools/mem_guard.sh` | `python3 tools/mem_policy.py check ...` | native `target/{release,debug}/mem_policy`; fail-closed refusal when missing |
| `tools/build_sealed_clean_image.sh` | `python3 tools/sealed_clean_image.py build/audit` | `tools/run_native.sh ... sealed_clean_image build/audit` |
| `tools/export_proof_dag.sh` | `python3 tools/proof_dag_build.py ...` | `tools/run_native.sh ... proof_dag_build ...` |
| `tools/xcii323_strict_dryrun.sh` | `python3 tools/strict_endpoint.py --self-test/--target` | `tools/run_native.sh ... strict_endpoint --self-test/--target` |
| `tools/xcii319_try_muladd.sh` | inline Python query extraction | `tools/run_native.sh ... script_support problem-query`; error/exit 2 preserved |
| `tools/sealed_capture.sh` | `python3 tools/library_trust_guard.py`; `python3 tools/attempt_ledger.py init/record/finalize/validate`; inline Python query + 3 CSV lookups | `tools/run_native.sh ... library_trust_guard`; `tools/run_native.sh ... attempt_ledger ...`; `script_support problem-query` and `script_support csv-field` (fallback object, trim/lower preserved) |
| `tools/sealed_capture_binding.sh` | two inline Python heredocs for lookup/extract | shell usage/arg checks retained; executes native `sealed_capture_binding` binary via `tools/run_native.sh` |
| `tools/sealed_readbarrier.sh` | `python3 tools/validate_barrier_manifest.py --nul`; 3 inline Python JSON log operations | native `validate_barrier_manifest --nul`; `script_support barrier-log init/validate/set-exit` (indent=1 sorted JSON, exit status update) |
| `tools/sealed_jail_selftest.sh` | 5 inline Python heredocs | 2 tamper mutations use `script_support json-set --key manifest_sha256 / emitters.arm.sha256`; 3 manifest/attestation decode heredocs remain allowlisted legacy exceptions |
| `tests/cap_defaults.sh` | Python compile syntax loop for 4 ported tools | checks Rust source presence for `src/bin/sealed_bench.rs`, `re_adjudicate.rs`, `bound_observation.rs`, `go_addmulvvw_freeze_gate.rs`; no Python runtime |

## Documented legacy inline-Python exceptions (16 lines, 7 scripts)

`python_runtime_gate` passes with `exceptions=16`; every exception is an inline
helper in a script with no native binary for that exact helper yet:

- `tools/barrier_selfcheck.sh` (6): 2 JSON log inspections, 4 network-isolation
  sockets probes that deliberately use the system Python interpreter inside the
  bwrap view.
- `tools/check_kernel_library.sh` (2): transcript comparison and madd-library
  regeneration comparison.
- `tools/provenance_figures.sh` (1): provenance figure renderer.
- `tools/provenance_profiles.sh` (1): provenance profile block generator.
- `tools/residual_capture.sh` (2): external s2n-bignum `retrieve-problem.py` and
  retrospective prefix extraction.
- `tools/run_traces.sh` (1): external tracer-tools `.bench/.../remove-linenum-dirs.py`.
- `tools/sealed_jail_selftest.sh` (3): manifest decode, guard-manifest decode,
  local attestation.

No direct `.py` tool invocation and no Python-test invocation remains in any
active hook, `tools/*.sh`, `tests/*.sh`, CI workflow or README command; the gate
refuses all of those unconditionally (not allowlistable).
