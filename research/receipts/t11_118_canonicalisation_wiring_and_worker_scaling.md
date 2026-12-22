# T11.118 native progress — product-lattice wiring, certified canonicalisation, worker scaling and entry-point reachability

- **Task:** T11.118 open items `.9`, `.11`, `.12`, `.18` (substantive native Rust progress); honest status for `.13`, `.16`, `.19`, `.20`, `.21`
- **Branch:** `staging`
- **Base commit:** `6380c68fa8f9eb7f4597e895b8f4ba315882fffd`
- **Scope:** native Rust tools/tests/schemas/receipts only; no Python file was created, edited, renamed or deleted; no dependency changes; no proof/HOL build; no reserve spend; no protected target probed.
- **Raw measurement directory:** `research/receipts/t11_118-measurements/`

## 0. Process rule (T11.118.9)

The rule “no new standalone prototype until it is wired into a production/shared
construction path and demonstrably useful” is recorded in
`research/decisions/0036-no-new-standalone-prototype-until-wired.md` and carried
by the wiring report (`rule` field) and its test (`tests/t11_118_9_product_lattice_wiring.rs`).

## 1. T11.118.9 — product-lattice wiring and typed v4 contract derivation

### Implemented

- `src/tools/arith_derive/product_lattice_bridge.rs`: typed adapter from the
  standalone recogniser result to `ProductLatticeRecognition`, mapping only
  rectangular → `MontOperation::MontMul` and square → `MontOperation::MontSqr`,
  preserving recogniser refusal codes/details, refusing malformed reports and
  operation mismatch (`LatticeOperationMismatch`), and lowering recognised
  lattices through `MontConstructionCore` into shared `/local`/quotient/
  correction relations.
- `src/tools/product_lattice_wiring.rs` +
  `src/bin/product_lattice_wiring.rs`: deterministic report schema
  `tekmerion.product-lattice-wiring/v1` over `research/dev-corpus/product-lattice`.
  It scans committed `.S` fixtures, lowers every recognised lattice through the
  adapter, and preserves refusals verbatim. No routine, modulus, register or
  literal is special-cased.
- `src/tools/arith_derive/v4_contract.rs`, `src/tools/v4_mont_contract.rs` +
  `src/bin/v4_mont_contract.rs`: additive typed derivation of the v4 public
  contract fields into shared `MontOutputContract`/`MontOperation` data, schema
  `tekmerion.v4-mont-contract/v1`. Frozen `reserve_v4_metadata` /
  `reserve_populations` emission bytes are untouched.
- `schemas/tekmerion.product-lattice-wiring.v1.json`,
  `schemas/tekmerion.v4-mont-contract.v1.json`,
  updated additive baseline `tests/t11_134_8_support/schema_baseline.json`.

### Measured actual output

From `research/receipts/t11_118-measurements/product_lattice_wiring.json`:

```text
counts {'fixtures': 23, 'recognized': 9, 'refused': 14, 'wired': 9, 'operations': {'montmul': 7, 'montsqr': 2}}
```

From `research/receipts/t11_118-measurements/v4_mont_contract.json`:

```text
counts {'derived_validated': 3, 'obligations': {'bounds': 3, 'canonical': 3, 'unguarded': 3}, 'refused': 2, 'total': 33, 'v4_supported': 5}
```

The two `refused` v4 rows are the `constant_multiply_mod` rows
(`x86.bignum_cmul_p384` and `x86.bignum_cmul_p521`), typed as
`V4NoMontgomeryOperation` because the seven named Montgomery operations have no
constant-multiply operator. The three validated rows are the forward
`tomont` contracts, derived with `guard=unguarded`, `equality=canonical`,
`correction=none`, obligations `unguarded/canonical/bounds`.

The report determinism and refusal-preservation checks are in
`tests/t11_118_9_product_lattice_wiring.rs`; all 4 tests pass.

### Exact integration and blockers

- **Emitter route integration (partial):** the recognition adapter is now wired
  into the shared `MontConstructionCore` construction path and exercised on the
  23 committed product-lattice fixtures. The production emitter's
  `montmul`/`montsqr` selector (`montgomery_operation` /
  `shape::classify_montmul`) still consumes the decoded object shape, whereas
  `product_lattice` decodes assembly source (`decode_text`). There is no shared
  decoded-program adapter between the ELF/object decoder and
  `product_lattice::DecodedProgram`; changing the existing emitter route would
  also risk altering frozen-oracle replay outputs. **Blocker:** build the shared
  decoded-program/source adapter and prove no frozen-output change before
  switching selection. The adapter and report are deliberately separate so the
  production path can consume them when that adapter exists.
- **v4 eligibility (additive only):** frozen `reserve_v4_metadata` /
  `reserve_populations` outputs are oracle-parity compared and therefore were
  not changed. The shared derivation is exposed as a separate report/schema for
  gates to consume; the exact blocker is that freezing the emission requires the
  frozen oracle replay contract to be re-versioned deliberately.
- **OCaml bridge files (blocked):** `tools/bridge_fwd_mont.ml` and
  `tools/bridge_cmul.ml` were not touched because active T11.135.1
  root-elimination work is in flight. Plan: keep deliberate separation while
  that work is open; after it lands, migrate both bridges to consume the shared
  `MontOutputContract`/typed roles, prove byte-identical or intentionally
  re-recorded emission, and add parity tests before any regression.
- The adapter is a typed construction/obligation layer, not a kernel proof and
  not a row-speed claim.

## 2. T11.118.11 — certified canonicalisation and proof-preserving equivalence

### Implemented

`src/tools/canonical_equivalence.rs` + `src/bin/canonical_equivalence.rs`
(schema `tekmerion.canonical-equivalence/v1`) adds certificate-carrying canonical
forms for:

- **Machine semantics / register names / commuting instructions:** alpha-renaming
  of decoded general registers preserving width tags, schedule normalisation on
  original decoded steps, reordering validation, deterministic canonical
  metadata (input addresses are dropped), and an x86 state-transition
  certificate replayed from the canonical sequence.
- **Algebraic expressions:** S-expression AST normalisation with flattening,
  canonical sorting, zero/one identity removal and double-negation removal.
  Every step is a declared rewrite rule; the certificate replays the path, rule
  side condition and sort permutation.
- **Relational systems / weighted sums/products/carries / residues:** canonical
  relation-set sort/deduplication plus exact canonical linear-equation renderings
  and modular residue-identity lowering through the existing `ModularCongruence`.
- **Bounds:** exact canonical closed intervals (`Const(5)` and `Between(5,5)`
  canonicalise equal; invalid intervals refuse).
- **Residual-directed discovery (DSFB) obstruction spaces/certificates and
  construction graphs:** exact obstruction witnesses replayed with `satisfies`
  and `classify_obstruction`, and label-preserving construction-graph
  canonicalisation with replayed node mapping.
- **Sealed knowledge-policy fencing:** `KnowledgePolicyFence` loads the committed
  `research/sealed/math-state-snapshot-policy.json` and
  `research/sealed/acceleration-policy.json`, validates exact
  `{mode, policy_digest}` policy objects for development/production/sealed modes,
  reuses the existing `Prohibited` scanner and refuses prohibited tokens/flags.
  `fenced_canonicalize_*` wrappers validate policy and input before rewrite; the
  report and emit preflight use the fence. Bare `canonicalize_*` functions are
  documented as pure structural helpers.
- **Production emit preflight (additive):** `emit`/`emit_x86` accept
  `--canonical-preflight`; when absent there is no change to emitted bytes.
  When present it validates policy, fences query/tactic text and canonicalises an
  algebraic postcondition if present, printing one `CANONICAL_PREFLIGHT` line.
  A new test runs an actual `emit --plan-only` with and without the flag and
  verifies that stripping the extra line gives identical route/plan output; the
  existing `tools_emit` suite passes 18/18.
- Schemas: `schemas/tekmerion.canonical-equivalence.v1.json`.

### Measured actual output

From `research/receipts/t11_118-measurements/canonical_equivalence.json`:

```text
machine equivalent_under_register_rename_and_commutation: True
machine a_fingerprint: 985015e2672d2d217d567d3f8b8b08959e4a8422f77c545f493eb6fd2c9addd8
machine a_transition_sha256: d11d7a3b54c77c327ef813ed8ef1657d2b64edf48a0e379d75484103ffa16400
algebraic equivalent: True; rewrite_steps: 2
algebraic render: "(* (+ y z) x)" (both inputs)
structural_reuse: unique_nodes=5 expanded_nodes=10 intern_hits=5 intern_misses=5
structure_reuse sharing_ratio_ppm=2000000 stored_bytes=764 expanded_bytes=1528
correspondence_cost: checks=2000 elapsed_micros=25401 checks_per_second_milli=78737057
relational equivalent: True; residue_direction_distinct: True
bounds const_interval_equivalent: True; const_render: "[5]"
obstruction present: True; class=missing-machine-state-relation
construction_graph isomorphic_canonical_equal: True; nodes=3 edges=2
policy_fence prohibited_probe_refused: True; development_policy_valid: True; sealed_policy_valid: True
```

The full report file is the raw source for these values. Timing fields are real
samples and vary per run; the structural fields are deterministic (tested after
masking timing fields).

`tests/t11_118_11_canonical_equivalence.rs` contains 8 passing tests covering
equivalent inputs, non-equivalent inputs, tampered certificates, malformed
inputs, policy fence refusals (unknown/invalid/prohibited), reuse/correspondence
measurements and the additive emit flag.

### Limitations

- The algebraic normal form covers associativity, commutativity, zero/one
  identities and double negation; it is not distributivity or full equality
  saturation.
- Construction-graph canonicalisation is label-preserving with an original-id
  tie-break for fully symmetric nodes, not automorphism-invariant.
- Canonicalisation is a recognition/preflight layer and does not replace kernel
  adjudication. Equivalence is validated by certificate replay, never hash
  equality alone.

## 3. T11.118.12 — per-worker memory recalibration and core scaling

### Implemented

- `src/tools/sealed_clean_capture.rs`: `DEFAULT_PER_WORKER_MEMORY_GB = 1`,
  `DEFAULT_PER_WORKER_MEMORY_MARGIN_MB = 512`, `available_cores()`, legacy
  `compute_worker_plan` kept for exact recorded function parity, and new
  `compute_worker_plan_with_cores` that scales `max_workers` by available cores
  under the existing memory budget and fail-closed host preflights.
- `src/tools/sealed_clean_batch.rs` and
  `src/tools/sealed_clean_parallel_selftest.rs`: default per-worker reservation
  changed to the measured reservation, `--available-cores` added, plan output
  carries `available_cores`/`core_workers`; isolation and fail-closed aggregate
  checks are unchanged.
- `tests/t11_118_12_worker_scaling.rs` (4 tests pass): legacy fixture parity
  unchanged; core/budget/request/hard caps; fail-closed memory and argument
  refusals; aggregate `max_workers * per_worker <= memory_budget` property.
- `tests/t11_131_6g_sealed_clean_redteam.rs` plan fixture updated deliberately:
  `plan_ok` passes `--available-cores 8` and
  `tests/fixtures/t11_131_6g/batch/expected.json` records the new deterministic
  plan; `fixture_summary.json` total bytes updated to match. The recorded
  `functions_expected.json` cases are unchanged and pass.
- `src/tools/mem_policy.rs` was inspected and left unchanged; it implements
  host-level reserve/PSI/cgroup policy, not a per-worker default.

### Real bounded parallel selftest (actual run)

Command (bounded 4 workers, 8G aggregate budget, 1G per worker, 4 cores, under
`tools/cap.sh 8G` with the repository build/test env):

```text
tools/cap.sh --timeout 900 8G -- ./target/debug/sealed_clean_parallel_selftest \
  --image-dir .bench/sealed-clean/arm/image \
  --workdir .bench/t111118/parallel_selftest \
  --cap 8G --timeout 300 --memory-budget-gb 8 --per-worker-memory-gb 1 \
  --heavy-cap-gb 8 --workers 4 --available-cores 4
```

Actual cap summary (`research/receipts/t11_118-measurements/parallel_selftest_cap.txt`):

```text
cap.sh: preflight memory available_gb=104 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=3647662 rc=0 sampled_group_peak_rss_kb=1071760 max_process_vmhwm_kb=216204 elapsed_s=35.318
```

Actual selftest output (`research/receipts/t11_118-measurements/parallel_selftest.txt`,
report copied to `parallel_selftest_report.json`):

```text
sealed_clean_parallel_selftest: checks=23 failures=0
SELFTEST_CHECK name=server_ready_bounded_worker_config ok=yes
  worker_plan: available_gb=105, available_cores=4, per_worker_gb=1, memory_budget_gb=8,
  budget_workers=8, memory_safe_workers=35, core_workers=4, max_workers=4
  ready: max_workers=4 memory_budget_mb=8192 per_worker_memory_mb=1024
SELFTEST_CHECK name=serial_reference_checked ok=yes serial_wall_s=1.716893 sum_child_wall_s=1.707947
SELFTEST_CHECK name=parallel_batch_matches_serial_content_and_order ok=yes
  serial_digest=75975945ba503142864c1f1a980dcfa8d964c61ab22b552f5b8a6a9e0865499e
  parallel_digest=75975945ba503142864c1f1a980dcfa8d964c61ab22b552f5b8a6a9e0865499e
  parallel_wall_s=0.444872 speedup_serial_over_parallel=3.859
SELFTEST_CHECK name=parallel_batch_was_actually_concurrent_and_bounded ok=yes
  max_workers=4 max_active=4 interval_overlap=4
SELFTEST_CHECK name=parallel_results_parent_unchanged_and_scratch_purged ok=yes job_count=8
SELFTEST_CHECK name=parallel_isolation_fds_group_rlimit_and_distinct_pids ok=yes
  expected_rlimit_as_bytes=1073741824 (8 children)
SELFTEST_CHECK name=per_worker_memory_cap_enforced_in_child ok=yes
  alloc_target_bytes=1610612736 rlimit_as_bytes=1073741824 transcript="PLUGIN_ALLOC_BLOCKED exn=Out of memory"
SELFTEST_CHECK name=parallel_batch_repeat_digest_identical ok=yes
SELFTEST_CHECK name=no_cross_worker_definition_sentinel_or_scratch_leak ok=yes
SEALED_CLEAN_PARALLEL_SELFTEST_OK
```

Measured peak summary: sampled group peak RSS is 1,071,760 kB (about 1.02 GiB)
for the 4-worker run, with maximum per-process VmHWM 216,204 kB and a per-worker
RLIMIT_AS of 1,073,741,824 bytes enforced in every child; serial wall 1.716893 s
and parallel wall 0.444872 s (speedup 3.859). Scope is the existing bounded
selftest workload (`job_count=8`) against the existing arm image; this is not a
full production multi-core sweep.

## 4. T11.118.18 — eligibility requires exact frozen production entry-point reachability

### Implemented

`src/tools/reserve_entrypoint_reachability.rs` +
`src/bin/reserve_entrypoint_reachability.rs` implements the additive rule
(report schema `tekmerion.reserve-entrypoint-reachability/v1`): a v4-supported
contract is eligible only when a same-shape **private** development witness is
demonstrated through the exact frozen chain
`sealed_spend_gate::evaluate_plan_only_target -> tools/sealed_jail.sh --plan-only`
with the frozen emitter SHA-256 pinned in `research/sealed/frozen.json`.
Exposed-only witnesses, construction machinery alone, malformed/tampered
rehearsal records, non-dev paths and `.ml`/proof paths are refused. The
committed rehearsal evidence is
`research/receipts/t11_118_18-entrypoint-rehearsal.json` (2,169 bytes, sha256
`73a795e036a0dd59e12b50c3cfac7ebabf01bd8fb8ec829030f5c221ebd0ad15`), generated
with `reserve_entrypoint_reachability rehearse` for
`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` using only private
dev-corpus inputs and `--plan-only`; the record states
`answer_written=false`, `workdir_entries=[]`, `protected_target_probed=false`,
`reserve_spend_applied=false`, `returncode=0`, observed/expected route
`forward-mont`.

Actual audit output (`research/receipts/t11_118-measurements/reserve_entrypoint_reachability.json`):

```text
counts {'eligible': 1, 'private_witness_only': 5, 'targets_total': 33, 'targets_v4_supported': 5}
eligible row: arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
  eligible=true exact_entrypoint_reachability=true private_witness_only=true
  old_rule_would_accept=true
  rehearsed_entrypoint_tasks=['arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT']
  reason: eligible: private dev witness demonstrated through the exact frozen production entry point; no protected target probed and no spend applied
top-level: private_witness_only=true protected_targets_probed=false reserve_spend_applied=false
```

Only the arm p384 contract is eligible with the single committed rehearsal; the
x86 p384 contract remains ineligible with reason
`no entrypoint rehearsal record`. The additive tool leaves frozen
`reserve_scope` / `reserve_v4_metadata` / `reserve_populations` JSON emission
untouched; gates can consume this report schema as an extra precondition.

`tests/t11_118_18_entrypoint_reachability.rs`: 4 tests pass, covering positive
reachability, no-rehearsal refusal, an exposed-only synthetic witness document,
28 separate tamper mutations (schema, task, shape, arch, op, route, pins,
paths, digests, returncode, answer/workdir/probe/spend flags and command),
and refusal of protected-target/non-private rehearsal attempts without spawning.

## 5. T11.118.13 / .16 / .19 / .20 / .21 — honest status (no fake completion)

- **T11.118.13 — compositional width-parametric proof construction:** not
  started in this worktree because active T11.135.1 OCaml root-elimination work
  constrains the HOL/OCaml surface and proof builds are forbidden here. No
  width-parametric lemma was claimed or produced. Next step: after the active
  T11.135.1 work lands, delegate a width-parametric constructor conversion with
  explicit `tools/cap.sh` memory/time budget and kernel-checked evidence.
- **T11.118.16 — production integration and shared typed construction
  context:** partial. The product-lattice adapter now enters the shared
  `MontConstructionCore`, v4 fields have a shared typed derivation report, and
  canonical preflight is additively wired into `emit`/`emit_x86`. The shared
  typed construction context with its own canonical semantics/workspace/
  dependency graph/residual state is not complete; exact blockers are the
  decoded-program adapter for the existing emitter route and frozen-oracle
  parity constraints on `reserve_v4_metadata`. No end-to-end kernel-checked
  fresh-implementation acceptance claim is made.
- **T11.118.19 — production convergence priorities:** not started; no protected
  evaluation, no cmul production-path change, no memory-layout or lifecycle
  measurements were performed. Named blocker: sequential orchestration and
  dependence on active T11.135.1 work; no prototype-only claim is made.
- **T11.118.20 — cross-family transfer and compounding knowledge:** not started;
  no preregistered fresh-population experiment was run (no protected targets
  probed; no reserve spend). Next step: preregister a private-population protocol
  before any evaluation.
- **T11.118.21 — remaining T11.116/T11.117 queue:** not started; items remain
  open in `TODO.md`; no fake completion.

## 6. Validation commands and actual outputs

All build/test commands ran through `tools/cap.sh` with the repository env and
`-j1`; `free -g` before build is saved at
`research/receipts/t11_118-measurements/free_g.txt`:

```text
total        used        free      shared  buff/cache   available
Mem:             125          19         100           0           6         105
Swap:            125          48          77
```

- **Build (cap.sh 8G, timeout 2400):** rc=0; `build_final.txt` records the full
  build log and cap summary.
- **New tests:** `tests_t11_118.txt` records
  `t11_118_11 canonical_equivalence 8 passed`,
  `t11_118_12 worker_scaling 4 passed`,
  `t11_118_18 entrypoint_reachability 4 passed`,
  `t11_118_9 product_lattice_wiring 4 passed` (20 passed, 0 failed).
- **Affected existing tests:** `tests_existing.txt` records
  `t111_118_3_tomont_routing 4 passed`,
  `t11_123_memory_efficiency 13 passed`,
  `t11_131_7c_arithmetic_lattice_policy_tools 9 passed`,
  `t11_134_8_hardening_schema_lifecycle 7 passed`,
  `tools_emit 18 passed`.
- **Sealed-clean redteam fixture suite:** `tests_t11_131_6g.txt` records
  `9 passed; 0 failed`, including the updated deterministic plan fixture.
- **Frozen oracle freeze guard:** `oracle_verify_freeze.txt` actual final line:

```text
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
```

- **Frozen oracle parity replay (47-case differential replay):**
  `oracle_parity_replay.json` summary:

```text
cases_total=47 cases_passed=47 cases_failed=0 byte_identical_cases=45 decision_canonical_cases=2 reserve_pair_cases=35 reserve_pair_valid=7 reserve_pair_refused=28 mismatches=0
```

- **Port parity:** `port_parity_check.txt`:

```text
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
```

- **Schema conformance:** `schema_conformance.json`:

```text
ok=true schema_count=70 breaking_changes=0 additive_changes=0 errors=[]
```

- **Protected path / Python checks:** `git_status_py.txt` is empty;
  `proof_consultations_lines.txt` reports `0` lines for
  `research/axis-a/proof-consultations.jsonl`.
- **Receipt lint:** actual final line (`receipt_lint.txt`): `receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts` (exit 0).
- **TODO progress note:** added under T11.118 in `TODO.md`; checkboxes remain open.

## 7. Changed paths

```text
M src/tools/arith_derive/mod.rs
M src/tools/emit.rs
M src/tools/mod.rs
M src/tools/sealed_clean_batch.rs
M src/tools/sealed_clean_capture.rs
M src/tools/sealed_clean_parallel_selftest.rs
M tests/fixtures/t11_131_6g/batch/expected.json
M tests/fixtures/t11_131_6g/fixture_summary.json
M tests/t11_131_6g_sealed_clean_redteam.rs
M tests/t11_134_8_support/schema_baseline.json
A research/decisions/0036-no-new-standalone-prototype-until-wired.md
A research/receipts/t11_118_canonicalisation_wiring_and_worker_scaling.md
A research/receipts/t11_118_18-entrypoint-rehearsal.json
A research/receipts/t11_118-measurements/...
A schemas/tekmerion.canonical-equivalence.v1.json
A schemas/tekmerion.product-lattice-wiring.v1.json
A schemas/tekmerion.reserve-entrypoint-reachability.v1.json
A schemas/tekmerion.reserve-entrypoint-rehearsal.v1.json
A schemas/tekmerion.v4-mont-contract.v1.json
A src/bin/canonical_equivalence.rs
A src/bin/product_lattice_wiring.rs
A src/bin/reserve_entrypoint_reachability.rs
A src/bin/v4_mont_contract.rs
A src/tools/arith_derive/product_lattice_bridge.rs
A src/tools/arith_derive/v4_contract.rs
A src/tools/canonical_equivalence.rs
A src/tools/product_lattice_wiring.rs
A src/tools/reserve_entrypoint_reachability.rs
A src/tools/v4_mont_contract.rs
A tests/t11_118_9_product_lattice_wiring.rs
A tests/t11_118_11_canonical_equivalence.rs
A tests/t11_118_12_worker_scaling.rs
A tests/t11_118_18_entrypoint_reachability.rs
```

No `.py` file was touched; `Cargo.toml`/`Cargo.lock` are unchanged; no
protected path was opened, listed or modified; `tools/bridge_fwd_mont.ml`,
`tools/bridge_cmul.ml` and active OCaml T11.135.1 files were not modified.
