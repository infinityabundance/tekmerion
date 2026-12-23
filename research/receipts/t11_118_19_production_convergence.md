# T11.118.19 — Production convergence priorities from XCII.739–746

- **Task:** T11.118.19 (P1)
- **Branch:** `staging` (working tree edits only; no commit, no push)
- **Base commit:** `a04ee000`
- **Date:** 2026-12-23
- **Scope:** concrete production-path integrations and deterministic
  measurements for the nine convergence sub-priorities, plus exact named
  blockers where integration is not complete. No Python was invoked, no `.py`
  file was edited, no protected/sealed path was read or probed, no OCaml bridge
  WIP (`tools/bridge_fwd_mont.ml` or other WIP) was edited, no dependency was
  added, and nothing was committed or pushed.

## Preflight

```text
$ free -g; df -h . | tail -1
               total        used        free      shared  buff/cache   available
Mem:             125          46          75           0           4          79
Swap:            125         117           7
/dev/nvme0n1p1  1.3T  1.3T   21G  99% /mnt/1tb_kingston
```

`MemAvailable` 79 GiB ≥ 48 GiB required by the 3× rule for the 16 GiB cap;
21 GiB free on the project volume (≥ 3 GiB). Every heavy build/test ran alone
through `tools/cap_cargo.sh --timeout … 16G -- cargo … --offline` with `-j 1`
for multi-target invocations.

## Sub-priority ledger

### 1. Integrate the adaptive exact solver into actual arithmetic generation

**Status: done integration (accumulator arithmetic-generation path); emitter-wide
persistent context remains open.**

- `src/tools/emit.rs` `accumulator_driver` now creates a
  `ConstructionContext::development_with(&[CacheCapability::AdaptiveExactSolve])`
  and calls `arith_derive::accumulator_certificate_in_context`, so the
  production arithmetic-generation path owns a typed context rather than a
  throwaway one. `TEKMERION_CERT_TRACE` now prints the context summary digest,
  dependency nodes/edges, semantics/workspace entries and discharged residuals;
  default stdout and emitted bytes are unchanged.
- `src/tools/arith_derive/accumulator.rs` adds
  `accumulator_certificate_in_context` and
  `accumulator_solve_report_in_context` with typed
  `AccumulatorContextRefusal` (`code()` stable). The context records
  content-addressed relation/target/component semantics, a dependency chain
  (`madd-relations`, `accumulator-target`, `accumulator-components`,
  `accumulator-certificate`), and a residual obligation discharged only after
  the combination replays exactly. The linear-certificate path records exact
  elimination/fill-in counts; the fallback runs the existing
  `solve_complete_in_context`, so the adaptive exact solver's own context record
  is completed inside the same production context. Missing capability fails
  closed (`ConstructionCapabilityRefused`).
- Produced by `tests/t11_118_19_production_convergence.rs`
  `adaptive_solver_is_wired_into_arithmetic_generation_through_the_shared_context`
  on the decoded ARM `madd` slice:

```text
T11_118_19_ADAPTIVE path=LinearCertificate semantics_entries=5 workspace_entries=3 dependency_nodes=4 dependency_edges=1 residual_discharged=2 residual_open=0 residual_residual=0 digest=9a45490799c04cc7f2aaacd8572b1069b9ecec11c31ee5dc74eb5a7859bbcdb1
```

- The same test forces the non-linear-fragment fallback (a `Z[B]` column) in a
  fresh context: `report.path != SolvePath::LinearCertificate`,
  `accumulator.solve.path = solve-complete-fallback`, `solve.steps:` workspace
  entries present, residuals open/residual both 0; and a context without the
  capability refuses with `ConstructionCapabilityRefused` and records no
  dependency nodes.
- **Blocker (not prototype-only; production path wired, not yet emitter-wide):**
  the context is currently created per `accumulator_driver` call. A single
  persistent context shared across every emitter constructor/route is not yet
  threaded through `emit.rs`; doing so requires restructuring the emitter
  call chain beyond the accumulator consumer. No emitted-byte or kernel-verdict
  claim is made.

### 2. Integrate sealed acceleration with cold/warm semantic equivalence/policy compliance

**Status: done integration of policy/mode checks and cold/warm equivalence in
the firing-control report; not a HOL kernel path.**

- `src/tools/acceleration_policy.rs::disassemble_and_simulate` now loads and
  validates the committed policy and requested mode before any cached/uncached
  simulation: missing policy refuses `policy-missing`, a mode not in the policy
  refuses `firing-mode-not-permitted`, an invalid policy refuses
  `firing-policy-invalid` (all fail-closed before simulation).
- The firing-control report records `policy_compliant`, `policy_sha256`,
  `policy_modes`, and a `cold_warm_equivalence` object
  (`cold`/`warm` descriptions, `rows`, `cached_equals_uncached_rows`,
  `all_cold_warm_semantically_equal`); `summary` records `policy_compliant` and
  `cold_warm_semantically_equivalent`. `summary`/stdout values otherwise
  unchanged.
- `tests/t11_131_7c/acceleration_policy/expected_firing_report.json` refreshed
  deterministically with the newly added fields only; `expected_firing_stdout.txt`
  unchanged (`acceleration_policy: firing_control rows=2 matching=2
  verdict_identical=True matches_committed=True`).
- Verified by `sealed_acceleration_firing_control_checks_policy_and_cold_warm_equivalence`:
  committed policy permits `sealed`, `policy_compliant=true`, 64-hex policy
  digest, 2/2 rows with `cached_equals_uncached` and
  `cached_replay_equals_uncached`, `all_cold_warm_semantically_equal=true`,
  `verdict_identical=true`, `matches_committed_report=true`; a policy-free root
  refuses `policy-missing`.
- **Blocker:** `src/tools/acceleration_policy.rs` remains documented
  "Not on the verdict path" (line 5). This is isolated effect-level cache firing
  control; no HOL kernel run, no kernel-speedup/admission claim.

### 3. Add executable soundness G3 coverage for new arithmetic/acceptance paths

**Status: done executable coverage; formal refinement remains open.**

- `src/tools/checker_refinement.rs` adds `g3_acceptance_obligations()` and
  `g3_acceptance_section()`, and `build_report()` adds top-level
  `g3_acceptance_coverage` (optional additive property in
  `schemas/tekmerion.checker-refinement.v1.json`, not added to `required`).
- Ten executable obligations exercise authoritative replay boundaries:
  `G3.ACC.01/.02` accumulator certificate replay + tamper refusal,
  `G3.LIN.01/.02` exact linear-certificate in-span/out-of-span,
  `G3.DSFB.01/.02` DSFB (residual-directed discovery) candidate certification + unsound candidate refusal,
  `G3.COMPACT.01/.02` compact arithmetic certificate check + boundary tamper
  refusal, `G3.CMUL.01/.02` full-reduction cmul parse acceptance + product-bound
  guard refusal.
- Test output:

```text
T11_118_19_G3 count=10 passed=10 all_passed=true formal_refinement_status=open
```

- **Blocker:** `formal_proof_blocker.status` remains `open`;
  executable obligations do not close the Lean/HOL formal refinement proof.

### 4. Certified DSFB (residual-directed discovery) candidate generation from admissible semantics

**Status: done integration of certified candidate generation and discovery from
admissible semantics; automatic extraction from raw decoded assembly remains
open.**

- `src/tools/arith_derive/relationship_discovery.rs` adds
  `MachineSemantics::generate_candidates()`,
  `MachineSemantics::discover_from_semantics(...)`, and free function
  `generate_candidates_from_semantics(&MachineSemantics) -> Vec<RelationshipCandidate>`,
  plus `discover_relationships_from_semantics[_with_budgets]`.
- The generator is structural/faithful only: it derives unit, equality, carry
  bound (requiring an explicit nonnegativity witness), congruence (requiring an
  explicit quotient witness) and affine-conservation candidates from the
  admissible semantics; four-atom/unrepresentable facts are skipped rather than
  guessed. Every generated candidate is independently certified by
  `MachineSemantics::verify_candidate`.
- `src/tools/arith_derive/defect.rs` adds
  `AlgebraicResidual::discover_relationships_from_semantics` (and fact-set /
  residual variants); `arith_derive/mod.rs` re-exports the new functions.
- Test output on the committed fixture semantics:

```text
T11_118_19_DSFB generated_candidates=5 candidate_classes=["Equality { left: \"x\", right: \"y\" }", "Equality { left: \"y\", right: \"z\" }", "CarryBound { atom: \"a\", upper: Fraction { num: ExactInt { negative: false, limbs: [15] }, den: ExactInt { negative: false, limbs: [1] } }, residue_atom: \"b\" }", "Congruence { x: \"m\", y: \"n\", modulus: Fraction { num: ExactInt { negative: false, limbs: [11] }, den: ExactInt { negative: false, limbs: [1] } }, quotient_atom: Some(\"q\") }", "Unit { atom: Some(\"w\") }"]
T11_118_19_DSFB discovered_relationships=2 closed=true
```

- All 5 generated candidates verify `Certified`; the four-atom fact is skipped;
  residual-directed discovery closes `x - z = 0` with 2 relationships and
  exact/carry/witness verification evidence.
- **Blocker:** automatic derivation of `MachineSemantics` directly from raw
  decoded machine-code relations (rather than from an admitted semantics set)
  is not implemented; the standalone `tools/incremental_dsfb.rs` engine remains
  a separate path (untouched here). No atom name is special-cased.

### 5. Full modular cmul production path

**Status: production object-driven path works for ARM and x86 and refuses a
product-bound guard; task-id registry routing was subsequently enabled (see
follow-up `research/receipts/t11_118_19_cmul_registration.md`); no HOL
kernel close.**

- Object-driven production entry (`emit` / `emit_x86` with explicit `--op cmul`,
  `--object`, `--query`, `--theorem`, `--dev-object-root`, `--plan-only`)
  routes both architectures through the constructed full-reduction query:

```text
T11_118_19_CMUL_TASK arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT: ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod limbs=6 last=110
PLAN_ONLY arch=arm task=P_CMUL_DEV_N6_CORRECT op=cmul out=unwritten
T11_118_19_CMUL_TASK x86.bignum_cmul_x86_n6.P_CMUL_X86_N6_CORRECT: ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod-x86 limbs=6 last=117
PLAN_ONLY arch=x86 task=P_CMUL_X86_N6_CORRECT op=cmul out=unwritten
```

- A product-bound guard (`a < 2 EXP 384`) is refused by the same production
  query parser/route:

```text
constant-multiply-mod query requires full-reduction guard `a < p_cmul_dev_n6`; found []
rc=1
```

- Committed inputs hashed: ARM object `1d3ee9e61a6d47bbb0516d6a66d9cfd17230f88974ae7f1b7f654aa47accabdb`,
  ARM query `000ccd0822010a00b067ef571e9b4c03ce4db37937d1be72e10eb202894ceb08`,
  x86 object `d8b2e960b7f7f2a585832ba3253b191fa5c59e5fbb06d239f99f340f88b46c78`,
  x86 query `447cfc09214566d5fd587e714189c061a4cefdb8354f64d13c0af47fb10dc327`.
- **Blocker (task-id registry) — superseded 2026-12-23:** the review overruled
  this blocker; `cmul` is registered generically in `BIGNUM_OPS` in the
  follow-up receipt, which refreshes the affected fixtures via written
  `fixture_refresh` reasons and rehearses ARM/x86 through the plan-only spend
  command. The original blocker text is kept for provenance: adding `"cmul"` to `BIGNUM_OPS`
  (`src/tools/emit.rs` around line 40226) would admit the 7 ARM `cmul` rows in
  `research/axis-a/coverage.csv` (changing `arm_registry_coverage` recognised
  counts 300/463 → 307/463 and the `rate_confidence_report` committed
  counts/fixtures), and would make the sealed ARM `cmul` task id constructible
  through `op_of` (the registry deliberately keeps it unconstructible). That
  broadening is not enabled; the object-driven path with explicit `--op cmul`
  is the real production route and is checked here. Rebuilt
  `arm_registry_coverage` fixture `tests/fixtures/t11_131_6a/arm_registry_coverage/expected.json`
  was refreshed for `registry_source_sha256` only (current `emit.rs` hash
  `455b99c2…`); counts unchanged. `research/axis-a/arm-registry-coverage.json`
  itself was already stale at HEAD (`registry_source_sha256` `5a0bd739…` while
  HEAD `emit.rs` hashes `553547b8…`) and is left untouched to avoid a
  rate-confidence fixture cascade; its 300/463 and missing-163 counts are
  unchanged.
- **Blocker (kernel close):** `tools/bridge_cmul.ml` was not edited and no HOL
  build/kernel check was run; a kernel-checked cmul theorem is not claimed.

### 6. Memory-layout integration with matched peak-memory reductions

**Status: measured compiler layout policy integration and matched reduction;
Rust data-layout integration into the solver/verdict path remains a named
blocker.**

- `src/tools/tomont_memory_diagnosis.rs::COMPILE_OCAMLPARAM` is
  `_,linscan=1,nodynlink=1,compact=1`; `apply_compile_memory_policy` appends it
  to the compile environment (`verbose=1` → `verbose=1,_,linscan=1,nodynlink=1,compact=1`,
  checked in the test).
- Matched clean compile-probe numbers loaded from the committed receipt
  `research/receipts/t11_126_12-measurements/compile_probe_summary.json`:

```text
T11_118_19_MEMORY_LAYOUT {"policy":"_,linscan=1,nodynlink=1,compact=1","clean_new_base_peak_bytes":345411584,"clean_new_fix_peak_bytes":330047488,"delta_bytes":15364096,"reduction_ppm":44480,"rust_data_layout_blocker":"tools/tiered_exact_arith.rs and memory_efficiency::arithmetic layouts remain off the production solver/verdict path; integrating layout selection into arith_derive::linear_certificate/solve requires re-validating certificate parity and matched RSS."}
```

  `reduction_ppm` is derived by integer arithmetic from the committed peaks:
  `15364096 * 1_000_000 / 345411584 = 44480`. (The summary JSON stores peaks and
  delta only, not ppm.)
- **Blocker:** Rust data-layout/representation integration into the production
  `arith_derive` solver/verdict path is not complete:
  `tools/tiered_exact_arith.rs` is an isolated standalone prototype
  (header lines 17–20: "isolated prototype under `tools/`") and
  `src/tools/memory_efficiency/arithmetic.rs` is documented "Not on the verdict
  path" (line 3). Wiring layout selection into `arith_derive::linear_certificate`
  / `solve` would require re-validating certificate parity and matched RSS;
  not claimed here. The active OCaml bridge WIP was not touched.

### 7. Full lifecycle benchmarking on real machine-code obligations

**Status: measured in-process lifecycle on a committed real machine-code
object; no kernel adjudication stage.**

- Benchmark test
  `full_lifecycle_benchmark_on_real_machine_code_obligation` runs the production
  decoder, query parser, instruction-effect derivation, and
  `emit::build_arm_with_spec` on committed
  `research/dev-corpus/cmul/bignum_cmul_dev_n6.o` (968 bytes) and
  `query_cmul_dev_n6.txt` (775 bytes) with allocation counters and VmHWM.
- Measured output (wall time and RSS are machine-dependent; structural counts
  and hashes are deterministic):

```text
T11_118_19_LIFECYCLE {"alloc_bytes":221836,"allocations":4568,"arch":"arm","deallocations":3205,"instructions":111,"limits":"In-process production decode/semantics/build measurement on a committed private machine-code object; no HOL kernel run or kernel-speedup claim. Wall time is machine-dependent.","obligation":"arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT","process_peak_rss_kb":9156,"query_sha256":"000ccd0822010a00b067ef571e9b4c03ce4db37937d1be72e10eb202894ceb08","real_machine_code_object_sha256":"1d3ee9e61a6d47bbb0516d6a66d9cfd17230f88974ae7f1b7f654aa47accabdb","schema":"tekmerion.t11-118-19-lifecycle-benchmark/v1","semantic_steps":111,"stages":[… decode 111 machine instructions … proof_emit op=cmul digits=6 tactic_bytes=834 route_contains=BRIDGE_CMUL_TAC …],"tactic_bytes":834,"tactic_sha256":"8dd539b984ba40c45fb92d9c8d386b8511e4476285b39ef4e52fa09e4a722718","task_id":"T11.118.19","total_wall_s":0.191902345,"unsupported_steps":0}
```

  Stage structure: `environment_init`, `input_validation`, `decode`
  (1604 allocations / 60082 bytes), `semantics_normalise`,
  `relationships_construct_canonicalise` (111 decoded, 0 unsupported),
  `proof_emit` (2365 allocations / 142464 bytes), three
  `not_applicable` stages (`certificate_eliminate_reconstruct`,
  `obstruction_discovery_search`, `kernel_init_adjudicate`), and
  `evidence_serialise_replay`.
- **Blocker:** the decoded cmul route has no external solver stage and no HOL
  kernel run was executed, so kernel init/adjudication is explicitly
  `not_applicable`; no kernel lifecycle time is claimed.

### 8. Further protected evaluation only after private production-path validation

**Status: named blocker; not performed and not probed.**

- Only committed private rehearsal artifacts were checked:
  `research/receipts/t11_118_18-entrypoint-rehearsal.json` records
  `protected_target_probed=false`, `answer_written=false`,
  `reserve_spend_applied=false` for its records. No protected target was opened,
  probed or spent.
- **Blocker:** protected evaluation requires the completed private
  production-path validation/preregistration prerequisite; this task did not
  probe protected targets and makes no spend or evaluation claim.

### 9. Sustained coverage progression toward 898/898

**Status: baseline measured, unchanged; named blockers.**

- Committed `research/axis-a/coverage-summary.json`:

```text
T11_118_19_COVERAGE {"official_accepted":279,"total":898,"new_admissions":0,"protected_target_evaluation":"blocked: private production-path validation/rehearsal prerequisite only; no protected target was probed and no spend was performed","remaining_coverage_blockers":"no new kernel-checked admission; montmul dev widths n4..n9 and madd n4 remain drifted/re-fused in the committed census (T11.137.3); cmul kernel close requires an HOL build not performed here"}
```

- **Blockers:** no new kernel-checked admission was produced; montmul dev widths
  n4..n9 and madd n4 remain drifted/re-fused in the committed census
  (T11.137.3); cmul kernel close requires an HOL build not performed here.
  Coverage remains 279/898 as committed.

## Tests run (verbatim commands and results)

All heavy commands were run alone under `tools/cap_cargo.sh` after the preflight
above.

| Command | Result |
| --- | --- |
| `tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --no-run --test t11_118_19_production_convergence` | compiled (rc=0; `cap.sh: group=1920597 rc=0 sampled_group_peak_rss_kb=8684136 max_process_vmhwm_kb=8666396 elapsed_s=354.110`) |
| `tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_118_19_production_convergence -- --nocapture --test-threads=1` | **8 passed; 0 failed** (`cap.sh: group=1950824 rc=0 sampled_group_peak_rss_kb=8625488 max_process_vmhwm_kb=8605224 elapsed_s=350.936`) |
| `tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j 1 --lib -- --test-threads=1` | **1372 passed; 0 failed** (elapsed_s=4.327) |
| `tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j 1 --test t11_131_8d_python_test_batch -- --test-threads=1` | **194 passed; 0 failed** (elapsed_s=40.370) |
| `tools/cap_cargo.sh --timeout 2400 16G -- cargo test --offline -j 1 --test t11_118_16_construction_context --test t11_118_9_product_lattice_wiring --test t11_118_11_canonical_equivalence --test t11_128_refinement --test t11_134_8_hardening_schema_lifecycle --test t11_131_6a_corpus_sealed_tools --test t11_131_7b_report_benchmark_tools --test tools_arith_derive --test xcii229_accumulator_certificate -- --test-threads=1` | t11_118_11 **8 passed**; t11_118_16 **5 passed**; t11_118_9 **7 passed**; t11_128_refinement **4 passed**; t11_134_8 later **7 passed**; tools_arith_derive **186 passed**; xcii229 **7 passed**; t11_131_6a **19 passed, 1 failed (pre-existing)**; t11_131_7b **4 passed, 1 failed (pre-existing)** |
| `tools/cap_cargo.sh --timeout 2400 16G -- cargo test --offline -j 1 --test obstruction_relationships --test xcii220_accumulator --test xcii222_accumulator_algebra -- --test-threads=1` | obstruction_relationships **14 passed**; xcii220 **2 passed**; xcii222 **4 passed** (all 0 failed) |
| `tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j 1 --test t11_131_7c_arithmetic_lattice_policy_tools -- --test-threads=1` | **8 passed, 1 failed (pre-existing)** |

### Pre-existing failures observed (not introduced by this task)

1. `tests/t11_131_7c_arithmetic_lattice_policy_tools.rs::sparse_linear_bench_stub_parity_and_refusals`:
   fixture `tests/fixtures/t11_131_7c/sparse_linear_bench/expected_report.json`
   expects `tool_sha256` `d9cb892ba4631168aae9b3fe8970895866036f40e72d0d4a98d8df36b3d7588c`
   for `tools/sparse_linear_cert.rs`, while the committed file hashes
   `ba6cd136876d2f86ccff1698c0cc5702fb3f2a72fe750ebdd80ea8b53f847d54`.
   `tools/sparse_linear_cert.rs` is untouched by this task; the fixture was
   already stale at `a04ee000`.
2. `tests/t11_131_6a_corpus_sealed_tools.rs::build_preregistration_reserve2_reserve3_hash_parity_and_refusal`:
   reserve3 preregistration output is
   `preregistration_sha256 2550c2b86b7b795f396a4d7f7433383ef1422c2b85a673dcd86069ecc19b3fa3`
   while the test records `740e1a2ee85c9d26fe7884d346ccc2fee1a284e2108a38838edd7e2ede7e4513`.
   The generated document hashes the gitignored `.bench/problems.json` and
   `target/release/guard` / `target/release/adjudicate`; those host artifacts
   differ on this machine. Untouched by this task (no protected/sealed path
   edited).
3. `tests/t11_131_7b_report_benchmark_tools.rs::incremental_dsfb_bench_structural_parity_and_refusals`:
   fixture `tests/fixtures/t11_131_7b/incremental_dsfb_bench/expected_report.json`
   expects `tool_sha256` `1d5e2c53be9cf56d4257a3295b7e87baf69560bbb2c0e9edf6eadfd77f8dca31`
   for `tools/incremental_dsfb.rs`, while the committed file hashes
   `0a3dd5c510c882e4868a4a04fe2dbadbe5100ac35518a48bcd83521be081c884`.
   `tools/incremental_dsfb.rs` is untouched by this task; the fixture was
   already stale at `a04ee000`.

## Changed files (working tree; not committed/pushed)

- `src/tools/arith_derive/accumulator.rs` — context-aware accumulator
  certificate/solve report; typed `AccumulatorContextRefusal`; residual and
  dependency recording; adaptive solver fallback in shared context.
- `src/tools/arith_derive/relationship_discovery.rs` — faithful candidate
  generation from admissible `MachineSemantics`; residual-directed discovery
  from generated candidates; budgets variants.
- `src/tools/arith_derive/defect.rs` — `AlgebraicResidual` discovery from
  admissible semantics (and fact-set/residual helpers).
- `src/tools/arith_derive/mod.rs` — re-exports.
- `src/tools/emit.rs` — accumulator arithmetic generation constructs and uses
  the shared context; trace prints context summary. (`cmul` was **not** added
  to `BIGNUM_OPS` in this commit; see the blocker in §5 and its superseding
  follow-up receipt `t11_118_19_cmul_registration.md`.)
- `src/tools/acceleration_policy.rs` — firing-control policy/mode validation and
  cold/warm semantic equivalence fields.
- `src/tools/checker_refinement.rs` — ten executable G3 acceptance obligations
  and `g3_acceptance_coverage` report section.
- `schemas/tekmerion.checker-refinement.v1.json` — optional additive
  `g3_acceptance_coverage` property.
- `tests/t11_118_19_production_convergence.rs` (new) — 8 integration/measurement
  tests covering all nine sub-priorities.
- `tests/fixtures/t11_131_6a/arm_registry_coverage/expected.json` — refreshed
  `registry_source_sha256` only (counts/hashes of coverage unchanged).
- `tests/fixtures/t11_131_7c/acceleration_policy/expected_firing_report.json` —
  refreshed with the additive policy/cold-warm fields (stdout unchanged).
- `research/receipts/t11_118_19_production_convergence.md` (this receipt).

No commit or push was performed; the untracked
`Tekmerion 898 proof compiler roadmap.md` was present before this task and was
not touched.

## Review correction — 2026-12-23 intake

The `cmul` task-id registry blocker recorded in §5 is **overruled**. Required
follow-up: register `cmul` in `BIGNUM_OPS`, refresh the affected fixture with a
written `fixture_refresh` reason, and rehearse through the real spend command
without any protected spend; update docs where the blocker is stated. This note
supersedes the blocker's disposition, not the recorded measurements.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
