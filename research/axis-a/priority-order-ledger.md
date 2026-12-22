# T11.121.9 revised priority order and continuous foundations

- **Task:** `T11.121.9`
- **Schema:** `tekmerion.priority-order-ledger/1`
- **Mathematical verdict first:** Get the mathematical verdict first and optimise memory afterwards; never confuse resource failure with mathematical failure.
- **Resource failure is not mathematical failure:** A resource-limited run that reaches no verdict is no_verdict_resource, not a mathematical refutation or failure of the target.

## Priority order

1. **Production snapshots** (`production-snapshots`) — status: `prototype-blocked`
   - tasks: `T11.121.8`, `T11.119.9`, `T11.120.9`
   - evidence: `research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md`, `src/tools/math_state_snapshot.rs`, `research/receipts/xcii757-math-state-snapshots-with-trust-fence.md`
   - blocker: Prototype restore/cold ratio is approximately 0.99 (no speedup yet) and there is no HOL kernel-state serialization; production integration remains open.
2. **Certified canonicalisation** (`certified-canonicalisation`) — status: `prototype`
   - tasks: `T11.118.11`, `T11.118.12`
   - evidence: `research/receipts/t11_118_canonicalisation_wiring_and_worker_scaling.md`, `src/tools/canonical_equivalence.rs`, `tests/t11_118_11_canonical_equivalence.rs`
   - blocker: Proof-preserving canonical equivalence recognition is a prototype and is not claimed as a general semantic equivalence proof; hash/content identity never implies semantic equality.
3. **Bounded-live-state construction** (`bounded-live-state-construction`) — status: `implemented-native-prototype`
   - tasks: `T11.121.4`, `T11.122.3`, `T11.123.4`, `T11.123.10`, `T11.123.11`
   - evidence: `research/receipts/t11_123_memory_foundations.md`, `research/receipts/t11_123_memory_efficiency_part2.md`, `src/tools/memory_efficiency/mod.rs`, `tests/t11_123_memory_efficiency.rs`, `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`
   - blocker: Native Rust DAG/liveness/scheduler/space-certificate mechanisms are measured on matched native obligations; emitted HOL Light/OCaml script order is not integrated and no HOL memory improvement is claimed.
4. **Repair the 33 pending rows** (`repair-33-pending-rows`) — status: `open-with-ledger`
   - tasks: `T11.120.6`, `T11.134`
   - evidence: `research/axis-a/self-containment-pending-repair.md`, `research/axis-a/self-containment-pending-repair.json`, `src/tools/pending_repair_ledger.rs`, `research/receipts/xcii768-self-containment-pending-repair-ledger.md`
   - blocker: 33 pending-repair rows remain unbound (12 distinct unbound identifiers); repair requires sanctioned evidence repair, not a coverage-cell edit.
5. **Certified generalisation** (`certified-generalisation`) — status: `prototype`
   - tasks: `T11.113.4`, `T11.118.13`, `T11.121.4`
   - evidence: `research/receipts/xcii729-width-generic-instantiation.md`, `research/receipts/xcii712-amontsqr-production-generalisation.md`, `research/receipts/xcii544-exit-generalisation.md`
   - blocker: Width-generic and production-generalisation evidence exists for selected routes, but no 898-task certified generalisation is established; 619 tasks remain unsupported.
6. **Integrated bound synthesis** (`integrated-bound-synthesis`) — status: `prototype`
   - tasks: `T11.123.10`, `T11.126`, `T11.121.4`
   - evidence: `src/tools/linear_bound_cert.rs`, `research/receipts/xcii756-linear-bound-cert.md`, `research/receipts/t11_123_memory_foundations.md`
   - blocker: Bound certificates and modeled space certificates are native prototypes; they are not yet attached to emitted HOL Light proofs or the production emitter.
7. **Dependency-directed invalidation** (`dependency-directed-invalidation`) — status: `prototype`
   - tasks: `T11.126`, `T11.118`
   - evidence: `src/tools/dependency_closure.rs`, `research/receipts/xcii532-dependency-closure.md`, `research/receipts/xcii255-madd-dependency-replay.md`, `src/tools/incremental_dsfb_bench.rs`, `research/receipts/xcii734-incremental-dsfb.md`
   - blocker: Dependency closure and incremental DSFB prototype measurements exist; production-emitter dependency-directed invalidation remains open.
8. **DSFB production integration** (`dsfb-production-integration`) — status: `prototype`
   - tasks: `T11.121.9`, `T11.126`
   - evidence: `src/tools/dev_dsfb_discovery_discovery.rs`, `research/receipts/xcii744-dsfb-discovery.md`, `research/receipts/xcii498-dsfb-discovery.md`, `research/receipts/xcii289-madd-dsfb-ablation.md`
   - blocker: Residual-directed discovery has evidence on development fixtures; autonomous close and causal advantage are not established and it is not production-integrated across 898 obligations.
9. **Capability-portfolio execution** (`capability-portfolio-execution`) — status: `prototype`
   - tasks: `T11.126`, `T11.130`
   - evidence: `research/axis-a/capability-portfolio.json`, `src/tools/coverage_frontier.rs`, `research/receipts/xcii760-coverage-frontier-levels-2-4.md`, `research/receipts/xcii499-capability-hypergraph.md`
   - blocker: The capability hypergraph/portfolio is computed over committed coverage; execution of a portfolio still requires per-obligation construction and independent admission.

## Continuous foundations

- **G3 executable refinement (continuous)** (`g3-executable-refinement`) — status: `continuous-open-refinement`
   - tasks: `T11.121.9`
   - evidence: `research/receipts/xcii627-rust-refinement.md`, `tests/xcii627_refinement.rs`, `research/receipts/xcii696-rust-refinement-progress.md`, `research/receipts/xcii673-release-0.5.5-prep.md`
   - blocker: Executable-refinement evidence and refinement tests exist, but a formal Rust-checker refinement proof remains conditional/open; no formal verification of the Rust checker is claimed.
- **Independent adjudication (continuous)** (`independent-adjudication`) — status: `continuous-gate`
   - tasks: `T11.121.9`
   - evidence: `src/tools/evidence_adjudication.rs`, `research/decisions/0016-self-containment-admission-condition.md`, `research/axis-a/self-containment-admission-status.json`, `research/receipts/xcii93-adjudication.md`, `research/receipts/xcii762-engine-result-prediction-and-calibration.md`
   - blocker: Independent adjudication remains a non-negotiable gate for every verdict; efficiency or resource outcomes cannot replace it.

- **Ledger digest (SHA-256):** `cb4aa54eda288a6ae8b41b4a3e5ab2d4224efa26d5c1c58fed63f4fdf6e563f8`
