# T11.118.16 — Production integration and shared typed construction context

- **Task:** T11.118.16 (P0)
- **Branch:** `staging`
- **Base commit:** `751f42d2`
- **Date:** 2026-12-23
- **Scope:** shared typed Rust construction context, consumer wiring, tests,
  production-entrypoint demonstration, measurements and TODO progress note.
  No Python was invoked, no `.py` file was edited, no OCaml bridge or
  protected/sealed path was edited, no dependency was added, nothing was
  committed or pushed.

## 1. What was implemented

### 1.1 Shared typed construction context

`src/tools/construction_context.rs` (new, standard-library only so the crate
and the standalone `tools/` binaries can include the same file via `#[path]`)
defines `ConstructionContext`, which owns:

- **Canonical semantics** (`CanonicalSemantics`): knowledge mode
  (`development`/`production`/`sealed`) plus content-addressed canonical
  key/value entries; conflicting re-registration refused; deterministic
  SHA-256 fingerprint and canonical serialisation.
- **Exact workspace** (`ExactWorkspace`): typed `Int(i128)`,
  normalised `Rational { numerator, denominator }` and canonical exact `Text`
  entries; conflicting or malformed insertion refused; deterministic
  fingerprint.
- **Dependency graph** (`DependencyGraph`): monotone acyclic content-addressed
  node graph (nodes may depend only on already-registered nodes), duplicate
  conflict and missing-dependency refusals, deterministic topological order.
- **Residual state** (`ResidualState`): typed residual obligations with
  `Open`/`Discharged`/`Residual` transitions, duplicate/missing/transition
  conflicts refused, deterministic fingerprint.
- **Permitted cache capabilities** (`PermittedCacheCapabilities`,
  `CacheCapability`, `CapabilityGrant`): empty by default, explicit permit/
  revoke, typed fail-closed `require_capability(capability, consumer)`. A
  missing capability returns `ConstructionCapabilityRefused` and records no
  grant; grants have a private field so consumers cannot forge one.

`ContextRefusal` carries stable refusal codes for every refusal path
(`ConstructionCapabilityRefused`, `ConstructionSemanticConflict`,
`ConstructionWorkspaceConflict`, `ConstructionWorkspaceMissing`,
`ConstructionWorkspaceTypeMismatch`, `ConstructionDependencyConflict`,
`ConstructionMissingDependency`, `ConstructionDuplicateResidual`,
`ConstructionMissingResidual`, `ConstructionResidualStateConflict`,
`ConstructionContextEmptyKey`).

### 1.2 Consumers wired through the shared context

- **Product-lattice adapter** (`src/tools/arith_derive/product_lattice_bridge.rs`):
  new `build_construction_in_context(&mut ConstructionContext, operation, contract)`.
  It requires `CacheCapability::ProductLatticeRecognition`, records canonical
  recognition/contract semantics, exact lattice sizes/counts, recognition/
  contract/construction dependency nodes, and contract obligations in the
  residual state (discharged on lowering, residual on a lowering refusal).
  Existing `build_construction_for` now routes through a fresh development
  context; no routine, modulus, register or literal is special-cased.
  `src/tools/emit.rs::mont_product_lattice_preflight` now creates the context
  and calls this method; `--lattice-preflight` is still additive (flag absent
  changes no emitted/stdout byte) and the strict line now includes deterministic
  context fields.
  `src/tools/product_lattice_wiring.rs` lowers every recognised fixture through
  the context and records per-row and total context metrics.
- **Adaptive exact solver** (`src/tools/arith_derive/solve.rs`):
  new `solve_complete_in_context(&mut ConstructionContext, target, columns,
  budget)`. It requires `CacheCapability::AdaptiveExactSolve`, records
  content-addressed target/column semantics, exact counts and step count,
  target/columns/result dependency nodes and a per-run residual obligation
  (discharged for `Solved`/`ProvenInconsistent`, residual otherwise). The
  existing `solve_complete` delegates through a fresh development context.
- **Standalone adaptive exact solver** (`tools/sparse_linear_cert.rs`):
  includes the shared context via `#[path = "../src/tools/construction_context.rs"]`
  and exposes `solve_system_in_context(&mut ConstructionContext, ...)`;
  `solve_system` delegates through a fresh development context. It records
  content-addressed target/facts semantics, sparse dimensions/limits, a
  target/facts -> result dependency chain and a residual obligation
  (discharged only for an exactly replayed scaled solution; residual for typed
  refusals).
- **Standalone incremental DSFB (residual-directed discovery)** (`tools/incremental_dsfb.rs`): includes the
  shared context via `#[path]` and exposes `run_with_mode_in_context(...)`;
  `run_with_mode` delegates through a fresh development context. It records
  base target/facts/candidate/schedule semantics, dimension/step-cap exact
  values, base/candidates -> result dependency nodes and a residual obligation
  (discharged only when an exact certificate is extracted; residual for
  refusals/open outcomes). No atom name is special-cased.

No new standalone prototype was created; the new module is the shared context
consumed by existing production/crate and `tools/` paths.

## 2. Fresh-implementation production-entrypoint demonstration

Both fixture objects/queries are committed under
`tests/fixtures/t11_118_16/arm/` (all well under 8 MB). The accepted fixture is
the unfamiliar 9-limb `p521` fold-rotate implementation (not in the
product-lattice dev corpus and not used by the T11.118.9 fixtures). The refused
fixture is a fresh derived variant of the same source with the final `[z]`
result stores replaced by `nop`:

```text
cp .bench/s2n-bignum/arm/p521/bignum_montmul_p521_alt.S /tmp/fresh_p521_nostore.S
sed -i -E 's/^([[:space:]]*)(stp|str)([[:space:]]+.*\[z[^]]*\].*)$/\1nop/' /tmp/fresh_p521_nostore.S
tools/cap.sh --timeout 120 4G -- clang --target=aarch64-linux-gnu \
  -I .bench/s2n-bignum/include -c /tmp/fresh_p521_nostore.S -o /tmp/fresh_p521_nostore.o
```

Fixture hashes:

```text
1cd84573f352945bbc61c3f82b897a1797af90e5384ecc467f0a10e92a104d49  tests/fixtures/t11_118_16/arm/bignum_montmul_p521_alt.o
9b572f8e6a3f88cd34925a30e06da5fcf826bc07e4592ac5a39fe6c0eb3f9b3d  tests/fixtures/t11_118_16/arm/bignum_montmul_p521_nostore.o
627bca9048a379a065a28b7ca9e06e4b3c9588741dcc736ccc8adefe04bd1eac  tests/fixtures/t11_118_16/arm/query_montmul_p521_alt.txt
627bca9048a379a065a28b7ca9e06e4b3c9588741dcc736ccc8adefe04bd1eac  tests/fixtures/t11_118_16/arm/query_montmul_p521_nostore.txt
```

### 2.1 Accepted fresh implementation through the exact production entry point

Command and verbatim output (`target/debug/emit`, the production ARM entry
point):

```text
$ target/debug/emit --task arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT --query tests/fixtures/t11_118_16/arm/query_montmul_p521_alt.txt --object tests/fixtures/t11_118_16/arm/bignum_montmul_p521_alt.o --theorem BIGNUM_MONTMUL_P521_ALT_CORRECT --dev-object-root tests/fixtures/t11_118_16/arm --plan-only --lattice-preflight
ROUTE_SELECTION basis=conclusion class=montgomery
ROUTE_REASON reason=montgomery idiom=montgomery-fold-rotate op=mul almost=false product=8..341 reduction=342..363 correction=364..373 rotation=Some(374)..Some(384) selects=0 interface="2^521*h + l = x*y; (x*y) MOD p = (h+l) MOD p; z = rot55((h+l) MOD p) = 2^-576*x*y (mod p)"
LATTICE_PREFLIGHT arch=arm task=arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT op=montmul basis=decoded-plan lattice_kind=rectangular sizes=9,9 contract_guard=guarded contract_equality=canonical contract_correction=conditional-subtract obligations=guarded,canonical,bounds,correction local_ir=true quotient_ir=true correction_branches=2 context_digest=c273e5b97fe20a94fff7c939e1ecb284dc669c3559cdaaf4683ad2fc3a7b09c8 context_nodes=3 context_edges=2 context_semantics=13 context_workspace=7 context_residual_open=0 context_residual_discharged=4 context_capabilities=product-lattice-recognition context_bytes=3885
PLAN_ONLY arch=arm task=arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT op=montmul out=unwritten
rc=0
```

The context checked and recorded the fresh construction: 3 dependency nodes,
2 edges, 13 canonical-semantics entries, 7 exact-workspace entries, 4
obligations discharged, 0 open/residual, 3885 canonical JSON bytes.

### 2.2 Fresh defective implementation typed refusal through the same entry point

```text
$ target/debug/emit --task arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT --query tests/fixtures/t11_118_16/arm/query_montmul_p521_nostore.txt --object tests/fixtures/t11_118_16/arm/bignum_montmul_p521_nostore.o --theorem BIGNUM_MONTMUL_P521_ALT_CORRECT --dev-object-root tests/fixtures/t11_118_16/arm --plan-only --lattice-preflight
ROUTE_REASON reason=montgomery-no-result-store op=montmul limbs=9
REFUSED by structure: "arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT" (montmul) is a Montgomery statement whose decoded plan has no sound close (reason=montgomery-no-result-store)
rc=1
```

This is the typed refusal outcome required by the acceptance criterion, produced
by a fresh/unfamiliar implementation through the exact production entry point
with no new routine-specific proof text.

### 2.3 Kernel-verdict status (honest)

**No kernel verdict was produced or claimed.** The accepted fresh path above is
a validated plan-only production-entrypoint construction with context checks,
not a kernel-checked proof. A kernel check of the emitted accepted tactic would
require generating and replaying the full multi-million-character emitted tactic
under the stamped HOL Light capture driver (`tools/capture_emitted.sh`); it was
not run in this task and therefore no `status=checked` verdict is asserted. The
acceptance criterion is met through the typed-refusal path (2.2) together with
the context-validated accepted path (2.1); no kernel success is claimed.

## 3. Deterministic measurements

The integration test computes these numbers from committed fixtures and the
actual production binary; the verbatim measurement line is:

```text
T11_118_16_MEASUREMENT {"schema":"tekmerion.construction-context-measurement/v1","task":"T11.118.16","product_lattice":{"fixtures":23,"recognized":9,"refused":14,"wired":9,"context_nodes":27,"context_edges":18,"context_semantics_entries":117,"context_workspace_entries":61,"context_residual_discharged":36,"context_canonical_json_bytes":34652,"context_canonical_json_bytes_per_wired":3850},"fresh_implementation":{"accepted":1,"refused":1,"object_sha256":"1cd84573f352945bbc61c3f82b897a1797af90e5384ecc467f0a10e92a104d49","query_sha256":"627bca9048a379a065a28b7ca9e06e4b3c9588741dcc736ccc8adefe04bd1eac","refused_object_sha256":"9b572f8e6a3f88cd34925a30e06da5fcf826bc07e4592ac5a39fe6c0eb3f9b3d","refused_query_sha256":"627bca9048a379a065a28b7ca9e06e4b3c9588741dcc736ccc8adefe04bd1eac","accepted_context_digest":"c273e5b97fe20a94fff7c939e1ecb284dc669c3559cdaaf4683ad2fc3a7b09c8","accepted_context_bytes":3885,"refused_reason":"montgomery-no-result-store"}}
```

Interpretation (all derived from the line above, not typed by hand):

- **Accepted coverage:** product-lattice dev corpus 9/23 fixtures recognised and
  all 9 lowered through the shared context (14/23 preserve typed recogniser
  refusals); fresh production path 1 accepted + 1 typed refusal.
- **Marginal context cost (structural):** across the 9 context-wired
  constructions: 27 dependency nodes (3 each), 18 edges (2 each), 117
  canonical-semantics entries, 61 exact-workspace entries, 36 discharged
  residual obligations (4 each); canonical context JSON 34,652 bytes total,
  3,850 bytes per wired construction. The fresh accepted construction is 3,885
  canonical JSON bytes. Wall/RSS cost of the end-to-end test binary is in §4
  (0.84 s, sampled group peak 202,252 kB); the context bookkeeping itself is
  deterministic and allocation-bounded to these entries.

## 4. Validation — actual commands and verbatim outputs

### 4.1 Host preflight

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          36          84           0           5          88
Swap:           125         104          21
```

`MemAvailable` is 88 GB, above the 48 GB requirement for a 16G cap.

### 4.2 New integration tests

```text
$ tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_118_16_construction_context -- --nocapture
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=88 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
    Finished `test` profile [optimized] target(s) in 0.02s
running 5 tests
test adaptive_exact_solver_consumer_records_context_and_refuses_without_capability ... ok
test context_owns_typed_state_with_deterministic_serialisation ... ok
test product_lattice_consumer_records_context_and_refuses_without_capability ... ok
test production_entrypoint_accepts_fresh_implementation_and_types_fresh_refusal ... T11_118_16_MEASUREMENT {...}
test standalone_tools_consume_the_shared_context ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.84s
cap.sh: group=1084189 rc=0 sampled_group_peak_rss_kb=202252 max_process_vmhwm_kb=165388 elapsed_s=0.880
```

(The full measurement line is in §3; the test output here elides only that
already-quoted long line for readability.)

The test covers: context ownership and deterministic serialisation; typed
capability refusal and no-grant-on-refusal; conflicting re-registration
refusals; product-lattice consumer integration; adaptive-exact-solver consumer
integration including residual marking; standalone `tools/sparse_linear_cert.rs`
and `tools/incremental_dsfb.rs` consumer tests compiled and executed via
`rustc --test`; and the fresh production-entrypoint accepted/refused
demonstration with additivity check.

### 4.3 Existing T11.118.9 wiring suite

```text
$ tools/cap_cargo.sh --timeout 600 16G -- cargo test --offline --test t11_118_9_product_lattice_wiring
cap.sh: preflight memory available_gb=88 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
    Finished `test` profile [optimized] target(s) in 0.02s
running 7 tests
test adapter_maps_shape_only_and_refuses_mismatch_or_malformed_reports ... ok
test decoded_adapter_recognizes_pure_product_and_lowers_through_shared_contract ... ok
test production_emitter_mont_route_uses_lattice_adapter_and_contract ... ok
test v4_derivation_rules_fail_closed_and_validate_shared_contract ... ok
test v4_emission_and_eligibility_validate_against_shared_mont_output_contract ... ok
test v4_typed_report_derives_supported_contracts_and_refuses_uncovered_class ... ok
test wiring_report_lowers_every_recognized_fixture_and_preserves_refusals ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.76s
cap.sh: group=1084060 rc=0 sampled_group_peak_rss_kb=209292 max_process_vmhwm_kb=175828 elapsed_s=0.802
```

### 4.4 Standalone tool unit tests (built-in context consumer tests included)

```text
$ tools/cap.sh --timeout 300 8G -- rustc --edition 2021 --test tools/sparse_linear_cert.rs -o /tmp/sparse_linear_cert_test && /tmp/sparse_linear_cert_test
cap.sh: preflight memory available_gb=89 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=1083023 rc=0 sampled_group_peak_rss_kb=98312 max_process_vmhwm_kb=107848 elapsed_s=0.379
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ tools/cap.sh --timeout 300 8G -- rustc --edition 2021 --test tools/incremental_dsfb.rs -o /tmp/incremental_dsfb_test && /tmp/incremental_dsfb_test
cap.sh: preflight memory available_gb=89 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=1083137 rc=0 sampled_group_peak_rss_kb=102136 max_process_vmhwm_kb=106800 elapsed_s=0.406
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### 4.5 TODO size and lint

```text
$ wc -c TODO.md
99997 TODO.md

$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99997 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

`research/todo-index.{json,md}` was regenerated with `target/debug/todo_index --root .`.

## 5. Changed files

```text
M  TODO.md
M  research/todo-index.json
M  research/todo-index.md
M  src/tools/mod.rs
M  src/tools/emit.rs
M  src/tools/arith_derive/product_lattice_bridge.rs
M  src/tools/arith_derive/solve.rs
M  src/tools/product_lattice_wiring.rs
M  tools/incremental_dsfb.rs
M  tools/sparse_linear_cert.rs
A  src/tools/construction_context.rs
A  tests/t11_118_16_construction_context.rs
A  tests/fixtures/t11_118_16/arm/query_montmul_p521_alt.txt
A  tests/fixtures/t11_118_16/arm/query_montmul_p521_nostore.txt
A  tests/fixtures/t11_118_16/arm/bignum_montmul_p521_alt.o
A  tests/fixtures/t11_118_16/arm/bignum_montmul_p521_nostore.o
A  research/receipts/t11_118_16_construction_context.md
```

File hashes / sizes (bytes):

```text
95e2040959c894d68f5448964ef5234151847f1c8d13c40466844875d5189cc5  src/tools/construction_context.rs (46492 bytes)
993d76eea5a5bedb3cbaca9a63f3250bca6b8b46656f1974eaf70e045f81302c  tests/t11_118_16_construction_context.rs (19926 bytes)
1cd84573f352945bbc61c3f82b897a1797af90e5384ecc467f0a10e92a104d49  tests/fixtures/t11_118_16/arm/bignum_montmul_p521_alt.o (2736 bytes)
9b572f8e6a3f88cd34925a30e06da5fcf826bc07e4592ac5a39fe6c0eb3f9b3d  tests/fixtures/t11_118_16/arm/bignum_montmul_p521_nostore.o (2424 bytes)
627bca9048a379a065a28b7ca9e06e4b3c9588741dcc736ccc8adefe04bd1eac  tests/fixtures/t11_118_16/arm/query_montmul_p521_alt.txt (1152 bytes)
627bca9048a379a065a28b7ca9e06e4b3c9588741dcc736ccc8adefe04bd1eac  tests/fixtures/t11_118_16/arm/query_montmul_p521_nostore.txt (1152 bytes)
556ab23b7ff3d10aa2dedbec3906ca397df853f1cb2621a689e749d5ce21d2d3  src/tools/arith_derive/product_lattice_bridge.rs
bc06403c035512c8e66a75791933c3632de8c5dd92de89026432e3d94a1aa30f  src/tools/arith_derive/solve.rs
553547b8e26069426453a047de516a41069265ee20414e60ea031a365eae4246  src/tools/emit.rs
0a08af2d81b84d071d634008938cedc164b1bd8dea8c773ab735ce7efbdb846b  src/tools/mod.rs
4c07e2e5f4af1436dd40678ea86e50e894b0450202a405eab84884c57b9d4538  src/tools/product_lattice_wiring.rs
0a3dd5c510c882e4868a4a04fe2dbadbe5100ac35518a48bcd83521be081c884  tools/incremental_dsfb.rs
ba6cd136876d2f86ccff1698c0cc5702fb3f2a72fe750ebdd80ea8b53f847d54  tools/sparse_linear_cert.rs
```

## 6. Remaining limitations and exact blockers (honest)

- **No kernel verdict claimed.** The accepted fresh p521 path is a
  production-entrypoint plan with shared-context validation; no kernel-checked
  theorem was produced. The kernel-check path would require the full stamped
  HOL Light capture of the emitted multi-million-character tactic and was not
  run in this task. The acceptance criterion is met by the fresh typed refusal
  (§2.2) plus the context-validated accepted path (§2.1).
- **Existing mixed product/reduction recognition blocker (from T11.118.9):** the
  assembly-source product-lattice recogniser requires a pure product phase;
  interleaved Montgomery routines still lower from the emitter's decoded plan
  (`basis=decoded-plan`), and no target/modulus/routine literal participates in
  that fallback.
- **Caches / snapshot / canonicalisation consumers:** `CacheCapability` currently
  exposes typed capability tokens for snapshot/lemma/instruction-simulation
  caches and canonical semantics, and the shared context owns canonical
  semantics/workspace/graph/residual state; this item wires the product-lattice
  adapter, the adaptive exact solver (crate and standalone tool) and incremental
  DSFB as consumers, but does not claim to have converted the snapshot or cache
  modules themselves into context consumers. That remains open follow-up work.
- **Fixture provenance:** the two fresh `.o` fixtures are derived from
  `.bench/s2n-bignum/arm/p521/bignum_montmul_p521_alt.S` (the refused variant
  replaces the final `[z]` stores with `nop` as recorded in §2); the query files
  are the corresponding committed p521 query copied into the fixture directory.

No commit or push was performed; all edits are left in the working tree for the
orchestrator.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
