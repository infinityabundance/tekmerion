# T11.139.25 — Freeze completeness: loaded construction sources and effective configuration

- **Status:** working tree; not committed or pushed (orchestrator handles version control).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`, `edf0d0bde1b73d889a76e8bc1013af38dd1c3419`.
- **Scope:** finish and validate the `sealed-engine-freeze/v2` extension that binds
  the complete transitive construction-source closure actually loaded by the
  authoritative emitters, effective inference configuration and defaults,
  kernel/execution identities, immutable target/expected-statement identities and
  declared resource conditions, with fail-closed verification controls. Freeze
  tooling and documentation only; no bridge/proof/kernel/admission semantics,
  no emitter change, no coverage or ledger change, no protected target access.
- **Decision:** `research/decisions/0044-freeze-binds-loaded-construction-sources-and-config.md`
- **Receipt:** this file. Verbatim measurements are under
  `research/receipts/t11_139_freeze_completeness_measurements/` (every file is
  well below 8 MiB; largest is
  `tests_t11_131_7h_freeze_fixtures.out` at 139,701 bytes, see section 10).

## 1. Disclosures and compliance

**Predecessor interruption.** A predecessor agent implemented the extension in
`src/tools/sealed_engine_freeze.rs`, added
`tests/t11_139_25_freeze_completeness.rs`, copied the new freeze fixture root
inputs, regenerated `research/sealed/frozen.json` natively, updated the live
freeze-digest ripple, and then hit its context limit before writing decision
0044, this receipt, TODO/README/CHANGELOG updates, and before reporting final
validation. This agent inspected the diffs against the authoritative loaders in
`src/tools/emit.rs`, `src/tools/inline_answer.rs` and
`src/tools/arith_derive/*.rs`, audited the implementation, added an independent
determinism assertion and an emitter-effective-default tamper control to the
new test target, ran the affected suites under cap, validated/regenerated the
live ripple, and wrote the decision, receipt and documentation. No broken or
unverified change is left.

**Python rule (`AGENTS.md` §11).** No Python was used to write, edit, build,
test, measure or verify any result, and no `.py` file was edited. One shell
inspection invoked `python3 - <<'EOF'` with an empty program and no output while
locating a writer; it performed no work, no result depends on it, and all
subsequent work stayed shell/Cargo/rustc/committed Rust binaries. No interpreter
version/path probe was performed. The decision-0043 official evaluator was not
run.

**Protected/sealed state.** No locked proof tree was unlocked or read; no
protected reserve target was probed; no sealed spend or proof capture occurred;
no engine, bridge, kernel, coverage, admission ledger or historical receipt was
modified. The only receipt-shaped live fixture regenerated/validated is
`research/receipts/t11_118_18-entrypoint-rehearsal.json` (native plan-only
rehearsal of the two private development witnesses), and the four admitted
construction records whose evidence pins `research/sealed/frozen.json` were
updated for the new freeze digest and validated by the native record checker.
Historical receipts that mention the older freeze digest were left untouched.
Pre-existing untracked files `Tekmerion 898 proof compiler roadmap.md` and
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` were
not touched.

**Resource / cap facts.** `free -g` before the runs: total 125, used 48, free 24,
buff/cache 53, **available 76 GiB**; `df -h .`: 137G available (90% used). Every
Cargo test ran under `tools/cap_cargo.sh --timeout ... 16G`; the 16G preflight
requires 48 GiB available and reported `verdict=allow`. The release engine
binaries were not rebuilt. No cap fired and no `CAP_GUARD_OVERRIDE` was used.
One heavy run at a time; no proof capture was run (freeze tooling/tests only).
Raw snapshots are in `resources_and_status.txt`.

**Blob budget.** All measurement files and all new fixture-root files are under
8 MiB. The largest new fixture-root file is 199 bytes; the freeze fixture root
totals 53,093 bytes. See `fixture_ripple.txt` and section 10.

## 2. Loaded construction-source closure

The closure is derived, not globbed, from the authoritative loader and route
definitions embedded at compile time and the compiled route/arith constants:

- `ANSWER_SOURCES` and all `route_support_sources` branches in
  `src/tools/emit.rs` (the solver-free and instrumented answer assembly);
- `SOURCES` in `src/tools/inline_answer.rs`;
- `MADD_CORE_SCRIPT`, `MADD_PRELUDE_SCRIPT`, `MADD_PRELUDE_X86_SCRIPT`,
  `MADD_BRIDGE_X86_SCRIPT`, `CMADD_LIBRARY_SCRIPT`, `CMADD_TACTIC_TEMPLATE` in
  `src/tools/arith_derive`;
- transitive `loadt`/`needs`/`#use`/`#load` directives in any loaded source,
  resolved under the repository root, `.bench/hol-light`, `.bench/s2n-bignum`
  and `.bench/hol-light-stamp3`; an unresolvable include is an error.

Result: 19 files, sorted by path, with per-file `present`, `bytes`, `sha256`
and an aggregate NUL-separated canonical digest
`b2e7da411812a4a55f0eaae91f6ceacbfed414841769edf6de3b6bfb07761e54`. The five
answer sources, the eight route-support bridges and the six arithmetic-derive
scripts account for all 19 entries (the three Cadical readers are part of the
five answer sources). The full list is in `closure_and_frozen.txt`; it includes
the three Cadical readers, `tools/csat_lib.ml`, `tools/bridge.ml`, the eight
route-support bridges, and the six arithmetic-derive scripts.

## 3. Effective inference configuration and defaults

`inference_config` is recorded in `research/sealed/frozen.json` and reproduced
verbatim in `inference_identity_resources.txt`. Key effective values:

```text
fwd_split_limit=4
fwd_wc_sim_samples=64
fwd_wc_max_atoms=512
fwd_wc_max_rows=512
fwd_wc_sim_min_valid=16
fwd_disable_mask_pairs_default=true
mask_pairs_enabled_when_unset=false
bridge_slice_control_default=""
emitter sim_backend=tekmerion
emitter strict_p3/strict_acc/strict_zt/strict_cert=false
emitter break_zt/break_p3/break_acc/break_cert=off
emitter dsfb_baseline=false
emitter dependency_assembly=false dependency_nonempty=false
emitter partial=false muladd_answer=false madd_prologue_unguarded=false
emitter alg_close=null problems_env=null loop_conjuncts=all
```

The bridge numeric group records every top-level integer `fwd_*` constant from
`tools/bridge_fwd_mont.ml`; the bridge switches record the mask-pair default
and the `bridge_slice_control` default; the bridge environment list records the
`TEKMERION_*` names read by `Sys.getenv` in loaded sources; the emitter lists
record its `TEKMERION_*` environment names and the effective compiled defaults.

## 4. Other identities and resource conditions

- `target_identity` pins eight records: sealed targets, sealed queries, sealed
  harness manifest, expected statements, artifact bindings, reserve target
  contracts, proof-spec digests and `.bench/problems.json`.
- `execution_environment` pins the stamped `ocamlc` executable and
  `.bench/s2n-bignum/common/for_hollight.ml`.
- The existing `kernel_library` (six kernel scripts), `hol` entry point/library
  and `toolchain` records are retained.
- `resource_conditions` records these effective defaults:

```text
proof_memory_cap_default=16G
proof_capture_timeout_default_s=1800
capture_emitted_memory_cap_default=16G
capture_emitted_timeout_default_s=2400
cargo_memory_cap_default=16G
cargo_timeout_default_s=1200
cargo_build_jobs=1
rust_test_threads=1
single_heavy_session_lock=true
worker_policy=sequential_one_heavy_session
```

and pins the hashes of the five wrapper scripts that declare them
(`tools/sealed_capture.sh`, `tools/capture_emitted.sh`,
`tools/cap_cargo_direct.sh`, `tools/cap_cargo.sh`, `tools/cap.sh`).

## 5. Fail-closed verification semantics

`freeze_sealed_engine --verify` rebuilds the freeze document from the current
tree and diffs it against the recorded document field by field. The new test
target `tests/t11_139_25_freeze_completeness.rs` exercises the positive path and
independent negative controls on temporary copies of the fixture root:

```text
test effective_inference_config_and_default_changes_fail_verification ... ok
test fresh_freeze_verifies_and_binds_the_authoritative_closure_and_config ... ok
test kernel_execution_target_and_resource_identity_changes_fail_verification ... ok
test legacy_schema_and_missing_fields_are_refused_fail_closed ... ok
test newly_introduced_loaded_dependency_fails_verification ... ok
test one_byte_bridge_source_mutation_fails_verification ... ok
test positive_fresh_freeze_on_fixture_copy_verifies ... ok
test removed_bound_source_file_fails_verification ... ok
test unbound_source_absent_from_freeze_fails_verification ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.75s
cap.sh: group=2443178 rc=0 sampled_group_peak_rss_kb=67484 max_process_vmhwm_kb=48528 elapsed_s=0.796
```

The controls cover one-byte source mutation, removed bound source, an entry
removed from the recorded closure, a newly introduced transitive `loadt`
dependency, effective constant/default changes (including a recorded emitter
default tamper), kernel/execution/target/resource/engine identity changes,
legacy schema refusal and missing-field refusal. The independent positive test
recomputes file digests and config values from disk and hard-codes the closure
paths and counts.

## 6. Frozen document change and determinism

```text
old research/sealed/frozen.json (HEAD) sha256
3e320999d32742a0e96434a1c2dff37943d479e67914b5f5f635d597cad86f69
new research/sealed/frozen.json sha256
ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1
schema sealed-engine-freeze/v2
manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
```

The v1 fields are unchanged; the only modified v1 values are `schema` (v1 to
v2) and `note`. Added top-level fields are `construction_sources`,
`construction_source_count`, `construction_source_closure_sha256`,
`inference_config`, `target_identity`, `execution_environment` and
`resource_conditions`. The native refreeze and verification are deterministic:

```text
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
freeze_sealed_engine: wrote /tmp/t11_139_fresh.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1  /tmp/t11_139_fresh.json
ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1  research/sealed/frozen.json
BYTE_IDENTICAL
```

Engine binaries were not rebuilt and their digests are unchanged:

```text
d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  target/release/emit
2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  target/release/emit_x86
9435568 target/release/emit
9576552 target/release/emit_x86
```

The frozen artifact store verifies for both engine binaries:

```text
verify: emit ok digest=d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f bytes=9435568 stored=3034532 path=research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz
verify: emit_x86 ok digest=2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163 bytes=9576552 stored=3060452 path=research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

## 7. Affected suites (verbatim result lines)

All runs used `tools/cap_cargo.sh --timeout ... 16G -- cargo test --offline ...`
with one heavy run at a time. Full outputs are in the measurement directory.

```text
xcii228_sealed_freeze:
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.35s
cap.sh: group=2444209 rc=0 sampled_group_peak_rss_kb=71572 max_process_vmhwm_kb=36220 elapsed_s=3.390

t11_131_6b_mutation_sealed_tools freeze_sealed_engine_parity_and_missing_engine_refusal:
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
cap.sh: group=2444703 rc=0 sampled_group_peak_rss_kb=36116 max_process_vmhwm_kb=36312 elapsed_s=0.057

t11_118_18_entrypoint_reachability:
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
cap.sh: group=2444842 rc=0 sampled_group_peak_rss_kb=35816 max_process_vmhwm_kb=35856 elapsed_s=0.316

t11_131_7h_experiments_batch3 xcii703_reemit_and_sweep_helpers_match_python_fixtures:
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cap.sh: group=2444975 rc=0 sampled_group_peak_rss_kb=35740 max_process_vmhwm_kb=35964 elapsed_s=0.049

t11_131_7h_experiments_batch3 widened_cli_refusals_match_python:
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2445043 rc=0 sampled_group_peak_rss_kb=35748 max_process_vmhwm_kb=35964 elapsed_s=0.040

evidence_lifecycle regenerated_dimensions_reproduce_the_hand_guided_row:
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s
cap.sh: group=2445247 rc=0 sampled_group_peak_rss_kb=35960 max_process_vmhwm_kb=36000 elapsed_s=0.232
```

## 8. Live fixture and digest ripple

1. **Freeze fixture expected output.** `tests/fixtures/t11_131_6b/freeze_sealed_engine/expected_frozen.json`
   was regenerated natively for the v2 shape and the 19-source closure; the
   parity test above passes against it. The fixture root gains 24 small
   non-ignored input files plus 4 new `.bench` stub files (three Cadical readers
   and `common/for_hollight.ml`), all at most 199 bytes. The pre-existing eight
   `.bench` fixture stubs were already untracked/ignored at HEAD; the repository
   `.gitignore` rule `.bench/` matches all twelve, so the orchestrator must
   force-add the new `.bench` fixture stubs if a clean checkout must reproduce
   the freeze fixture. All fixture sizes and digests are in `fixture_ripple.txt`.
2. **Construction records.** Four admitted construction records changed only the
   `evidence[].sha256` entry for `research/sealed/frozen.json` (old digest to
   new digest). They validate natively:

```text
construction_record arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT  admitted 1
construction_record x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT admitted 1
construction_record x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT            admitted 1
construction_record x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT    admitted 1
```

   and the evidence-dimension regression reports `construction_records 11 invalid 0`
   (suite output in `tests_evidence_lifecycle_freeze_ripple.out`; checker outputs
   in `construction_record_checks.out`).
3. **Entry-point rehearsal record.** `research/receipts/t11_118_18-entrypoint-rehearsal.json`
   pins the live freeze digest in both private-witness records. The two native
   `reserve_entrypoint_reachability rehearse` reruns produced records whose key
   fields (witness, frozen/emitter/jail/object/query digests, route, return
   code, answer/workspace and spend flags, stdout/stderr hashes) match the
   committed records exactly; the only content difference is the
   non-deterministic `/tmp/sealed-plan-gate-...` directory in `command`, and the
   top-level key order changed when the two native records were merged. Native
   outputs and the comparison are in `rehearsal_and_7h_ripple.txt` and
   `rehearsal_native_p384.json` / `rehearsal_native_p521.json`.
4. **Experiment fixtures.** `tests/fixtures/t11_131_7h/cli_refusals.json` and
   `tests/fixtures/t11_131_7h/xcii703.json` changed only the pinned
   `research/sealed/frozen.json` sha256 string; their two tests pass above.

## 9. Honest limits and non-claims

- Egress is unverified; the freeze marks it `unverified`.
- The freeze pins default configuration and the names of overriding environment
  variables, not transient overrides set at capture time.
- The closure is the conservative union over all authoritative routes and
  arithmetic-derive scripts, not a per-proof subset.
- Generated in-memory tactic/library text is bound through the engine binary
  digest and the hashed script sources, not as standalone files.
- The locked proof tree is not read; `.bench/problems.json` is hashed when
  present.
- Hash pins are byte identity, not semantic proof; the descriptor is not on the
  verdict path.
- Only the affected freeze and ripple suites were run here; the full repository
  suite is not claimed in this receipt.

## 10. Final checks and blob sizes

Final `receipt_lint`, `todo_lint`, `todo_index --check`, and measurement file
sizes are recorded in the measurement directory; the exact outputs are:

```text
todo_index: wrote research/todo-index.json (2169188 B) and research/todo-index.md (1301283 B); total=3679 open=2074 done=1605 active=119 open_backlog=1955 archive=1605
todo_index: OK
todo_lint: OK TODO.md=99515 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Each command's cap line and preflight line are in `todo_checks.out` and
`receipt_lint.out`. Blob sizes are listed in `blob_sizes.txt`: the 18
measurement files (excluding `blob_sizes.txt` itself) total 537,702 bytes with a
maximum of 139,701 bytes, and `blob_sizes.txt` itself is 5,865 bytes, all far
below 8,388,608 bytes; the freeze fixture root has 47 files totalling 53,093
bytes with a maximum of 50,878 bytes.
