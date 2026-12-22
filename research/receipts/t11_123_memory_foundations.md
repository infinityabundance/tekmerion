# T11.123 — Native memory-efficiency foundations receipt (.3/.4/.10/.11/.15/.16/.17)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `87173e3eab864c9b5fd07c9d2d7b7b5d2790a263`.
- **Date:** 2026-12-22.
- **Scope:** Rust-native implementation, benchmark, tests and honest status for T11.123.3, .4, .10, .11, .15, .16 and .17. **Not on the verdict path**; no HOL Light/OCaml build, no proof build, no protected path read, no network dependency added.
- **Protected paths:** `.bench/s2n-bignum/*/proofs`, `.bench/ml_files`, `.bench/toplevel-thms/*.ml`, answer texts were never opened. `research/axis-a/proof-consultations.jsonl` remains 0 lines. `tools/bridge_fwd_mont.ml` and active T11.135.1 root-elimination files were not touched. No `.py` file was created, edited, renamed or deleted.
- **Limitations first:** all peak-live, sharing, snapshot, space-certificate and scaling numbers below are exact structural/owned-byte accounting under the declared Rust-native model. They are **not** process RSS, **not** HOL Light checker memory, and **not** emitted-answer improvements. T11.123.5–.9 and .12–.14 are partial/blocked as recorded in §6 and in `research/receipts/t11_123_17-literature-ledger.md`.

## 1. Changed / added files

Tracked modifications:

- `TODO.md` — honest progress/blocker note under T11.123; all checkboxes remain open (no item marked done).
- `src/tools/mod.rs` — registers `pub mod memory_efficiency;` (additive).
- `tests/t11_134_8_support/schema_baseline.json` — regenerated with the additive schema `schemas/tekmerion.memory-efficiency.v1.json` (`65` schemas, `breaking=0`).

Added:

- `src/tools/memory_efficiency/mod.rs` — module wiring, re-exports, report digest verification, CLI `run_cli`.
- `src/tools/memory_efficiency/dag.rs` — T11.123.3 canonical persistent DAG, bounded interner, compaction, certified transforms, COW state, compact snapshot, accounting, `WeakInterner` adapter.
- `src/tools/memory_efficiency/liveness.rs` — T11.123.4 liveness/replay/cache/arena; T11.123.11 Sethi–Ullman/greedy/exact-small scheduler; T11.123.10 certificates; T11.123.16 constructor/regression gates + recorded-anchor ladder.
- `src/tools/memory_efficiency/bench.rs` — T11.123.15 deterministic scaling corpus and Markdown renderer.
- `src/bin/memory_efficiency.rs` — CLI entry point.
- `schemas/tekmerion.memory-efficiency.v1.json` — output contract `tekmerion.memory-efficiency/1`.
- `tests/t11_123_memory_efficiency.rs` — 13 integration/unit tests for .3/.4/.10/.11/.15/.16/.17 and CLI fail-closed behavior.
- `research/receipts/t11_123_17-literature-ledger.md` — verified literature note, failed-fetch record, ordered task ledger.
- `research/receipts/t11_123_memory_foundations.md` — this receipt.
- `research/receipts/t11_123_measurements/` — raw small outputs:
  - `memory_efficiency_report.json` (46,838 B; sha256 `e2548a2dc9b52b0a2b2d76862decfcd9da031d3805c8d3aeb88f5850d1534435`)
  - `memory_efficiency_report.md` (24,235 B; sha256 `5b2786889dc44d0c2f05c3003fed376eea693c958074a86a43add90712813846`)
  - `build_memory_efficiency.txt` (58,334 B)
  - `determinism_check.txt` (887 B)
  - `free_before_build.txt`
  - `tests_t11_123_memory_efficiency.txt`, `schema_conformance.json`, `git_status.txt`, `proof_consultations_check.txt` (final validation outputs; see §5).

## 2. Implemented mechanisms (native Rust)

### T11.123.3 — Persistent canonical immutable mathematical DAG

- Compact typed identifier `NodeId(u32)` (`size_of::<NodeId>() == 4`), immutable arena nodes, content digest over `(kind, op, label, child digests)` domain-separated with SHA-256.
- Hash-consing via a content-keyed table with a declared bounded capacity (FIFO oldest eviction; zero bound refused). Eviction never invalidates existing node ids; `compact(roots)` reclaims orphaned arena nodes and rebuilds the table. Exact structural equality uses node-id identity as a fast path, then compares kind/op/label/children recursively (digest difference is a fast reject only).
- Copy-on-write `PersistentState` (`Rc<BTreeMap<String, NodeId>>`); clone shares storage until mutation.
- Compact binary snapshot (`TMEMDAG1` v1) with explicit node records, child references, optional state bindings, strict bounds/UTF-8/reference checks and SHA-256 trailer; malformed/truncated/tampered/trailing inputs refused.
- Semantic equivalence is never inferred from hash equality: `EquivalenceClaim` verifies claimed digests and then accepts distinct nodes only with a validated `TransformationCert` (`AddCommute`, `MulCommute`, `AddZeroLeft/Right`, `MulOneLeft/Right`, `NegNeg`, `EqSym`, `AddAssocRight`). Tests cover tampered description, forged digest, hash-collision claim without certificate, wrong rule, unrelated output, and valid certificates.
- Existing-file integration: `replicate_into_weak_interner` maps a canonical subgraph into `tools/mathematical_transaction.rs`'s existing `WeakInterner`/`Rc<MathNode>` representation; test asserts `total_created == unique_nodes` and `total_reused == intern_hits`.

**Measured (from `memory_efficiency_report.json`):**

| Fixture | unique_nodes | expanded_nodes | stored_bytes | expanded_bytes | sharing_ratio (ppm) | snapshot_bytes |
|---|---:|---:|---:|---:|---:|---:|
| shared binary layer DAG (depth 10) | 11 | 2047 | 1,759 | 317,279 | 180,374,644 | 412 |
| expanded distinct-label baseline tree (depth 7) | 255 | 255 | 40,676 | 40,676 | 1,000,000 | 8,341 |

Bounded interning/compaction fixture: 256 transient nodes with table bound 16 → table entries 16, 240 table evictions, 256 arena nodes / 40,082 B before compaction; `compact(&[last])` → 1 node / 157 B after compaction, 255 orphan nodes removed. State snapshot 424 B; roundtrip ok.

### T11.123.4 — Mathematical liveness and bounded-live-state

- `last(v) = max_{u: v in deps(u)} position(u)`, extended to `n-1` for outputs (outputs retained to schedule end).
- `M_peak = max_t sum_{v live at t} size(v)` with live set computed from positions and `last_use`; minimum live frontier over internal cuts; `replay_streaming` retains only live values and frees after each last-use step (errors if a dependency was already reclaimed); reports reclamation events and final retained bytes.
- `BoundedRetentionCache` (entry + byte bounds, eviction, refusal of oversized entries), `PhaseArena` (bounded phase scope with refusal and close/reclaim), tested for bounds and fail-closed refusal.

**Measured (`peak_live_bytes` is planned/scheduled order; `naive` retains all nonzero allocated bytes):**

| Workload | nodes | edges | peak_live_bytes | naive_retained_bytes | peak_reduction_ppm | frontier_min_bytes | scheduler |
|---|---:|---:|---:|---:|---:|---:|---|
| chain_64 | 64 | 63 | 512 | 16,384 | 968,750 | 256 | sethi_ullman |
| balanced_tree_d6 | 127 | 126 | 2,048 | 32,512 | 937,007 | 256 | sethi_ullman |
| diamond | 4 | 4 | 1,536 | 2,048 | 250,000 | 512 | exact |
| shared_fanout_8 | 10 | 16 | 2,304 | 2,560 | 100,000 | 256 | sethi_ullman |
| unbalanced_branches | 7 | 6 | 2,048 | 4,288 | 522,388 | 1,024 | exact |

Unit tests also assert chain_64-style formulas on a 4-node chain: `last_use=[1,2,3,3]`, peak 200 (2 × 100 B), frontier minimum 100, naive 400, replay reclamations 4, final retained 0.

### T11.123.10 — Space certificates (native/prototype, not emitted-proof wired)

- `derive_space_certificate`: validates declared bounds cover observed peak-live count, max node size, and node/operation count (fail-closed `constructor-bound-exceeded`); models `certified_bound = peak_live_bytes + one_max_node_descriptor`, admission requires `measured_peak <= certified_bound`; reports tightness ppm and `within_2x`.
- `derive_declared_space_certificate`: conservative `peak_live_nodes * declared_node_term_size_bound + one workspace`; used to report tightness loss honestly.
- `admit_space_certificate` refuses any measurement above the certified bound (`space-admission-refused`).

**Measured:**

| Workload | measured_peak_bytes | certified_bound_bytes | tightness | within_2x | admissible / admission |
|---|---:|---:|---:|---|---|
| chain_64_size512 | 1,024 | 1,536 | 0.666666 | true | true / ok |
| balanced_tree_d5_size512 | 3,584 | 4,096 | 0.875000 | true | true / ok |
| diamond_size512 | 1,536 | 2,048 | 0.750000 | true | true / ok |
| shared_fanout_8_size512 | 4,608 | 5,120 | 0.900000 | true | true / ok |
| **looser** chain_64 with declared 4× node-size bound | 1,024 | 6,144 | **0.166666** | **false** | true / ok |

Honest note: the loose case is intentionally reported as failing the 2× tightness target while still admissible (`measured <= certified`). This is a modeled certificate for the exact-accounting model, not a process-RSS or HOL checker bound; it is not yet attached to emitted proofs.

### T11.123.11 — Pebbling / memory-aware scheduling (Rust DAG path)

- Deterministic `sethi_ullman_order` (documented limitation: Sethi–Ullman does not exploit common subexpressions/general DAGs directly), `greedy_ready_order`, and exact branch-and-bound for graphs with ≤9 nodes (search budget 200,000; returns `None` beyond limit/budget); `schedule_order` evaluates candidates and picks strict minimum peak with deterministic preference `exact > sethi_ullman > greedy > declaration`.
- Integrated into the Rust DAG planning/replay path via `plan_dag_evaluation(dag, roots)`: builds `DepGraph` from a canonical DAG, schedules, maps back to `NodeId` orders, analyzes liveness and replays with reclamation.

**Measured:** `unbalanced_branches` declaration peak 2,112 B → exact scheduled 2,048 B (reduction 30,303 ppm). Canonical DAG `unbalanced_canonical_dag`: declaration order `[0,1,2,3,4,5,6,7]` peak 1,493 B → planned order `[2,3,4,5,6,0,1,7]` peak 1,334 B (reduction 106,496 ppm, method `exact`). Chain/tree/diamond fixtures show 0 reduction (already good), as expected.

Blocked/not claimed: emitted OCaml-script order integration requires touching the T11.123.9 active WIP (`tools/bridge_fwd_mont.ml`) and refreeze/re-emission authorization; not performed.

### T11.123.15 — Deterministic memory-scaling benchmark

- Native corpus spans: limb widths `[1,2,4,8,16,32]`; instruction/node counts `[8,16,32,64,128]`; relationship/edge counts (16 fan-in rows, width 1..16); expression depth `[4,8,12,16]` shared stored vs expanded tree (superlinear); coefficient bit lengths `[32,64,128,256,512]` using exact `2^bits - 1` decimal labels; sparse/dense structural system `24x24` with `nnz_per_row` `[2,4,8,12,24]`; nonlinear obligation degree `[2,3,4,5,6]`; inductive obligation depth `[4,8,16,32]`.
- Deterministic exact accounting only (no timestamps/timings/hostname); report self-digest `sha256` over canonical JSON excluding the digest field; repeat runs byte-identical; committed JSON/Markdown reports under `research/receipts/t11_123_measurements/`; tests regenerate/check both files and digest.
- Scaling slope classification uses both endpoint slope and local-slope ratio to avoid misclassifying affine-with-intercept series as sublinear. Results: all linear-shaped series classify `approximately_linear` (local slope ratios ~0.96–1.01), `expression_depth_expanded_tree` classifies `superlinear` (local-slope ratio 256,000,000 ppm; expanded_nodes 31 → 131,071 while stored nodes 5 → 17 / stored_bytes 793 → 2,731 for shared depth 4 → 16), and `sparse_dense_system` classifies `sublinear_or_saturating` (local-slope ratio 83,333 ppm) under the structural dependency peak metric.

Note: sparse/dense structural rows are dependency-DAG representations, not an arithmetic solver benchmark. Existing `sparse_linear_bench` / `tiered_exact_arith_bench` and receipts `xcii733`/`xcii737` cover the arithmetic paths and were not duplicated.

### T11.123.16 — Constructor bounds, anchors and gates

- `ConstructorBounds::declared_bound_bytes = max_live_values × node_term_size_bound × max_instructions` with checked multiplication and fail-closed overflow/zero refusal.
- `check_constructor_gate` checks observed live values, node size, operations, and measured peak against declared bounds; pass example declared 131,072 B / measured 2,048 B passes; measured 131,073 B fails with `measured-peak-exceeds-declared-constructor-bound`; observed live 5 > declared 4 fails with `observed-live-values-exceed-declared-constructor-bound`.
- `check_regression_gate` fails only when current peak is **more than double** baseline (exactly 2× passes; 2×+1 fails with `peak-more-than-doubled`; zero baseline refused).
- Anchored ladder multipliers `[2,5,10,25,50,100]`, loaded only from actually recorded receipt files via the existing Python-compatible loose JSON reader (the receipt files contain Python `Infinity` in unrelated `goal_hash` fields):
  - `t11_123_1 dev_real_p384 recorded run`: `research/receipts/t11_123_1-measurements/dev_real_p384.json`, `parsed.rss_summary.max_peak_bytes = 397,303,808` B, sha256 `2d2c3ae3fdf9062ce741215907524c19733f5a96091a276e56d27dfcd06e336d`; rungs 2×=794,607,616; 5×=1,986,519,040; 10×=3,973,038,080; 25×=9,932,595,200; 50×=19,865,190,400; 100×=39,730,380,800.
  - `t11_123_9 dev_real_p384_final recorded run`: `research/receipts/t11_123_9-measurements/dev_real_p384_final.json`, `parsed.rss_summary.max_peak_bytes = 454,541,312` B, sha256 `e0a9e60deddef2a19456938eabce917e00dbdfa4e1c133ea8e344a4804551820`; rungs 2×=909,082,624; 5×=2,272,706,560; 10×=4,545,413,120; 25×=11,363,532,800; 50×=22,727,065,600; 100×=45,454,131,200.
  - No baseline was invented.

### T11.123.17 — Literature and ledger

`research/receipts/t11_123_17-literature-ledger.md` records verified sources (fetched/scraped status per item), failed accesses (two Wikipedia HTTP 404s, one non-theorem-proving redirect, two arXiv queries returning 0 results), and the ordered ledger for T11.123.3–.17. Every required topic is present.

## 3. Commands and raw outputs (verbatim decisive lines)

### 3.1 `free -g` before final build

`research/receipts/t11_123_measurements/free_before_build.txt`:

```text
              total        used        free      shared  buff/cache   available
Mem:             125          22         102           0           1         102
Swap:            125          42          82
```

Available 102 GiB ≥ 3 × 8 GiB cap; allowed.

### 3.2 Build (capped)

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo build --offline -j1 --bin memory_efficiency
```

Decisive output (full log in `research/receipts/t11_123_measurements/build_memory_efficiency.txt`):

```text
warning: `tekmerion` (lib) generated 231 warnings (run `cargo fix --lib -p tekmerion` to apply 117 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 28.83s
cap.sh: group=2981891 rc=0 sampled_group_peak_rss_kb=3380116 max_process_vmhwm_kb=3491872 elapsed_s=28.892
```

### 3.3 Deterministic benchmark invocation (verified twice internally)

```sh
tools/cap.sh --timeout 300 4G -- ./target/debug/memory_efficiency \
  --root . --verify-determinism \
  --out research/receipts/t11_123_measurements/memory_efficiency_report.json \
  --markdown research/receipts/t11_123_measurements/memory_efficiency_report.md
```

```text
cap.sh: preflight memory available_gb=107 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
memory_efficiency: determinism ok digest=ee5739ebd0f9c4a70622426dc4e5b20a4354785cef4e0e86a48ccb3848d411b2
memory_efficiency: wrote research/receipts/t11_123_measurements/memory_efficiency_report.json digest=ee5739ebd0f9c4a70622426dc4e5b20a4354785cef4e0e86a48ccb3848d411b2
memory_efficiency: wrote research/receipts/t11_123_measurements/memory_efficiency_report.md (24235 bytes)
cap.sh: group=2984284 rc=0 sampled_group_peak_rss_kb=24732 max_process_vmhwm_kb=24732 elapsed_s=0.580
```

`--verify-determinism` executes the full report twice and requires byte-identical canonical JSON; the test suite additionally asserts two runs produce identical JSON and identical self-digest. Report digest `ee5739ebd0f9c4a70622426dc4e5b20a4354785cef4e0e86a48ccb3848d411b2`; JSON sha256 `e2548a2dc9b52b0a2b2d76862decfcd9da031d3805c8d3aeb88f5850d1534435`; Markdown sha256 `5b2786889dc44d0c2f05c3003fed376eea693c958074a86a43add90712813846`.

### 3.4 Tests and schema conformance

See §5 for the final verbatim test and schema outputs saved under `research/receipts/t11_123_measurements/`.

## 4. Measurement methodology (honest statement)

- **Accounting:** exact deterministic owned-byte accounting on reachable unique nodes: `size_of::<NodeData>() + op.capacity() + label.capacity() + children.capacity() * size_of::<NodeId>()`. Expanded baseline sums the same per-node bytes over the fully expanded tree. Excludes allocator metadata, `HashMap` bucket overhead, and process RSS; this is stated in the report's methodology section.
- **Modeled vs measured:** DAG/liveness/snapshot/sharing/certificate values are measured under that exact accounting model. Space certificates are modeled upper bounds in the same model (`peak_live + one max-node descriptor`); no HOL Light or OS RSS measurement is claimed.
- **No timing claims:** no wall-clock latency is included; slopes are structural byte/unit slopes and growth classifications, not measured runtime asymptotics.
- **Determinism:** no timestamps, hostnames or random values; canonical JSON is sorted-key; report digest covers the report excluding the digest field.

## 5. Final validation outputs

### 5.1 `cargo test --offline -j1 --test t11_123_memory_efficiency` (capped)

```sh
tools/cap.sh --timeout 900 8G -- env \
  CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 \
  CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --test t11_123_memory_efficiency
```

Verbatim result (full log `research/receipts/t11_123_measurements/tests_t11_123_memory_efficiency.txt`):

```text
running 13 tests
test t11_123_4_bounded_cache_and_phase_arena_are_bounded ... ok
test t11_123_4_liveness_formula_and_streaming_reclamation ... ok
test t11_123_3_tampered_and_colliding_descriptions_are_not_equivalent ... ok
test t11_123_3_hash_consing_sharing_accounting_and_compact_ids ... ok
test t11_123_3_integrates_with_existing_weak_interner ... ok
test t11_123_11_scheduler_reduces_peak_and_integrates_with_dag_planning ... ok
test t11_123_3_persistent_state_cow_and_compact_snapshot_roundtrip ... ok
test t11_123_3_bounded_interning_and_gc_prevent_unbounded_retention ... ok
test t11_123_17_literature_ledger_and_receipt_exist_with_verified_sources ... ok
test t11_123_10_space_certificate_admission_and_tightness ... ok
test t11_123_16_constructor_bounds_ladder_and_regression_gates ... ok
test t11_123_15_benchmark_is_deterministic_and_matches_committed_receipt ... ok
test t11_123_cli_outputs_deterministic_json_and_refuses_bad_args ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.86s

cap.sh: group=2997963 rc=0 sampled_group_peak_rss_kb=87188 max_process_vmhwm_kb=45528 elapsed_s=1.229
```

### 5.2 `./target/debug/schema_conformance --root . --json`

Full JSON saved at `research/receipts/t11_123_measurements/schema_conformance.json` (17,329 B). Decisive fields:

```text
schema = tekmerion.schema-conformance/1
ok = true
schema_count = 65
breaking_changes = 0
additive_changes = 0
errors = []
has new schema tekmerion.memory-efficiency.v1.json = true
```

### 5.3 Targeted existing tests affected by schema baseline / module registration

```sh
tools/cap.sh --timeout 900 8G -- env ... cargo test --offline -j1 \
  --test t11_134_8_hardening_schema_lifecycle \
  t11_134_9_schema_conformance_repo_passes_and_detects_invalid_contracts
tools/cap.sh --timeout 900 8G -- env ... cargo test --offline -j1 \
  --test t11_131_9_port_parity \
  real_matrix_matches_inventory_acceptance_oracles_benchmark_and_schema
```

```text
test t11_134_9_schema_conformance_repo_passes_and_detects_invalid_contracts ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.06s
cap.sh: group=2998522 rc=0 sampled_group_peak_rss_kb=35304 max_process_vmhwm_kb=35304 elapsed_s=0.504
```

```text
test real_matrix_matches_inventory_acceptance_oracles_benchmark_and_schema ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 14.18s
cap.sh: group=2998692 rc=0 sampled_group_peak_rss_kb=61816 max_process_vmhwm_kb=35696 elapsed_s=14.534
```

### 5.4 Protected-path, `.py`, dependency and blob-size checks

`research/receipts/t11_123_measurements/proof_consultations_check.txt` (verbatim):

```text
$ git status --porcelain -- *.py
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ git diff --stat
 TODO.md                                      | 17 +++++++++++++++++
 src/tools/mod.rs                             |  1 +
 tests/t11_134_8_support/schema_baseline.json |  2 +-
 3 files changed, 19 insertions(+), 1 deletion(-)
$ git diff --cached --stat
$ find research/receipts/t11_123_measurements -type f -size +8388608c
$ perl check py files
```

- `git status --porcelain -- '*.py'` is empty; no `.py` file was created/edited/renamed/deleted.
- `research/axis-a/proof-consultations.jsonl` has 0 lines.
- `Cargo.toml` / `Cargo.lock` unchanged; no new dependency.
- No committed/added evidence blob exceeds 8,388,608 bytes (largest raw output here is 59,434 B).
- `tools/bridge_fwd_mont.ml`, `src/native/*`, and active T11.135.1 root-elimination files are unchanged (not in `git diff`/untracked list).
- Worktree status: modified `TODO.md`, `src/tools/mod.rs` and `tests/t11_134_8_support/schema_baseline.json`; new `schemas/tekmerion.memory-efficiency.v1.json`, `src/bin/memory_efficiency.rs`, `src/tools/memory_efficiency/`, `tests/t11_123_memory_efficiency.rs`, `research/receipts/t11_123_17-literature-ledger.md`, `research/receipts/t11_123_memory_foundations.md`, and `research/receipts/t11_123_measurements/`.

## 6. Honest status for the remaining items

| Item | Status | Exact reason / blocker |
|---|---|---|
| T11.123.5 Compact exact arithmetic | partial — existing work reused, not duplicated | `sparse_linear_bench`, `tiered_exact_arith_bench`, `arith_derive/linear_certificate.rs`, `arith_derive/compact_certificate.rs` and receipts `xcii733`/`xcii737` exist; this brief adds only structural sparse/dense dependency scaling and does not claim a new arithmetic kernel. |
| T11.123.6 Symbolic expression explosion | partial | Native DAG sharing/depth scaling measured; no emitter symbolic-expression fix. |
| T11.123.7 Proof construction/certificate replay | partial | Native streaming replay and structural certificates only; no HOL proof replay redesign. |
| T11.123.8 Profile HOL Light | exact-blocker | Requires authorized stock HOL Light/OCaml profiling run not performed in this brief; existing Stage 0 receipt `t11_123_1-tomont-memory-diagnosis.md` stands. |
| T11.123.9 Emitter bounded-live-state/sharing/arithmetic | blocked — active WIP | `tools/bridge_fwd_mont.ml` and T11.135.1 root-elimination files must not be touched; no refreeze/re-emission. Existing receipt `t11_123_9-fwd-linear-certificate.md` stands. |
| T11.123.12 Reflective arithmetic in stock HOL Light | exact-blocker | Requires formal HOL soundness proof + stock-HOL integration/resources; verified prior art arXiv:2305.02521; not attempted. |
| T11.123.13 Second memory kernel with maximal sharing | partial / exact-blocker | Inspected `src/native/check.rs` / `src/native/mod.rs`: existing five-rule bit-vector checker (`refl,sym,trans,congr,bitblast`, RUP LRAT). No maximal-sharing second kernel or agreement suite was feasible here; requires trusted-base decision and HOL execution/agreement tests. No kernel claimed. |
| T11.123.14 Beat human proofs on cost | exact-blocker | Protected upstream proofs were never opened; `proof-consultations.jsonl` 0 lines; requires authorized Decision-0002-compliant jailed resource comparison. |
