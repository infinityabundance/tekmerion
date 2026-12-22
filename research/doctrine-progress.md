# Doctrine progress toward 898/898 (tracked, generated)

> Generated deterministically by `src/bin/doctrine_progress.rs` from committed reports and measurement receipts. Do not hand-edit. Run `target/debug/doctrine_progress` to regenerate and `target/debug/doctrine_progress --check` to test freshness.

**Scope:** Read-only deterministic derivation from committed reports and measurement receipts; no coverage, reserve, admission, kernel, soundness or memory-gate verdict is changed; no generated axis-a file or historical receipt is modified.

## Strict coverage progress toward 898/898

| metric | value | source |
|---|---:|---|
| Official accepted coverage | **279 / 898** (31.07%) | `research/axis-a/coverage-summary.json` |
| Unsupported remaining | **619** | `research/axis-a/coverage-summary.json` |
| Recorded official failures / superseded | 0 / 0 | `research/axis-a/coverage-summary.json` |
| By architecture | arm 128/463; x86 151/435 | `research/axis-a/coverage-summary.json` |
| Strict self-containment admission | 246 self-contained accepted + 33 pending repair (eligible 246, ineligible 33, distinct unbound identifiers 12, occurrences 37) | `research/axis-a/self-containment-admission-status.json` |
| Third headline: post-lock clean-provenance self-contained | **1** (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT); separate from historical acceptance and strict self-containment; independent-construction claim: False | `research/axis-a/clean-provenance-status.json` |
| Zero-proof-consultation constraint | proof-consultations log lines: **0** | `research/axis-a/proof-consultations.jsonl` |

Coverage and strict admission are separate dimensions; this report adds no accepted row and changes no coverage cell. The non-negotiable objective is 898/898; current official acceptance is 279/898.

## Memory-efficiency ladder (anchored to completed runs)

Pinned pre-programme completed witness baseline: **404,275,200 B** (`research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json`, sha256 `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`, verified=True).

Completed kernel-checked witness runs recorded in the integration receipts:

| run | checked | whole-capture cgroup (B) | ratio to pinned | runtime-stage (B) | compile policy | source |
|---|---:|---:|---:|---:|---|---|
| `t11_126_12_current_witness_fix` | True | 333,594,624 | 1.211876x | 271,958,016 | `_,linscan=1,nodynlink=1,compact=1` | `research/receipts/t11_126_12-measurements/t11_126_12_summary.json#after_fix_matched_pair.current_witness` |
| `t11_126_14_dev_real_p384` | True | 348,102,656 | 1.161368x | 328,368,128 | `_,linscan=1,nodynlink=1,compact=1` | `research/receipts/t11_126_14-measurements/dev_real_p384_summary.json` |

Best completed whole-capture value: **333,594,624 B** (`t11_126_12_current_witness_fix`), raw ratio **1.211876x** to the pinned baseline (raw reduction fraction 0.174833).

| ladder rung | required <= (B) | best completed (B) | met | gap (B) |
|---:|---:|---:|---|---:|
| 5x | 80,855,040 | 333,594,624 | False | 252,739,584 |
| 10x | 40,427,520 | 333,594,624 | False | 293,167,104 |
| 25x | 16,171,008 | 333,594,624 | False | 317,423,616 |
| 50x | 8,085,504 | 333,594,624 | False | 325,509,120 |
| 100x | 4,042,752 | 333,594,624 | False | 329,551,872 |

Any ladder rung met: **False**. Gate-verified pinned reduction: **False**.

- Raw whole-capture ratios compare completed kernel-checked runs to the pinned baseline, which carries no recorded compile policy; the permanent-pin gate is not_comparable on compile policy, so these are not gate-verified reductions.
- The runtime-stage value is the supplemental sampled memory.current maximum after the build boundary; it is not a whole-capture or permanent-pin pass.
- No ladder rung (5x/10x/25x/50x/100x) is met by the completed checked witness runs.

## Failed-construction scaling, restore and transactions

Failed-construction benchmark (`research/receipts/t11_126_6-measurements/failed_construction_benchmark.json`): gate_passed=True, errors=0, kernel_fp_unchanged=True.

| N | live delta (B) | peak sampled live (B) | max RSS (kB) | elapsed (s) | case alloc (B) |
|---:|---:|---:|---:|---:|---:|
| 1 | 64 | 52,816,400 | 132,440 | 0.106061 | 2,168,784 |
| 10 | 64 | 52,816,400 | 132,440 | 0.604119 | 21,192,408 |
| 100 | 64 | 52,981,832 | 132,440 | 0.869043 | 211,410,720 |
| 1000 | 64 | 54,584,512 | 132,440 | 3.471785 | 2,113,664,408 |
| 10000 | 64 | 69,991,728 | 132,452 | 29.412947 | 21,136,216,256 |

- Post-full-GC live-delta slope: **0.000000 B/failure** (R² 1.000000); min/max live delta 64/64 B.
- Mixed drop control: max delta 96 B, slope 0.000000 B/step.
- Mixed retain at N=10000: retained 5000 theorems / 425000 tree nodes, legitimate growth 10,800,064 B (2160.0128 B/theorem).
- Restore: 100/100 verified, max abs delta 352 B, mean restore 0.094795 s, final snapshot verified 1.

Mathematical transaction prototype and real-report ingest:

| transaction property | measured value |
|---|---|
| Rollback live slopes | bytes 0.0, nodes 0.0 |
| Deduplicated obstruction ledger | 11111 occurrences -> 1 record(s), 733 B total, max record 733 B (bound 1048576 B) |
| Snapshot isolation | committed unchanged=True, survived rollback=True, tx1_sees_tx2=False, tx2_sees_tx1=False, shared base 49/49 |
| Snapshot restore | 100/100 verified, final_delta_nodes=0, max_abs_delta_nodes=0, slope=0.0 |
| Verified commit rejection | 5/5 rejected, committed unchanged=True |
| Bounded cache / weak interning | entries 64/64, bytes 5440/65536, evictions 1936, interner live 64 -> 0 after clear |
| Real T11.126.6 report ingest | cases 14, committed 9, rejected 0, failure events 22321, max abandoned delta 336 B, restore 100/100 |

## Compact evidence storage savings

| corpus | entries | input (B) | stored total (B) | overall ratio | object compression | dedup saved raw (B) | within commit limit | source |
|---|---:|---:|---:|---:|---:|---:|---|---|
| receipts | 32 | 50,524,301 | 2,405,024 | 21.007816x | 23.761471x | 1,966,080 | True | `research/receipts/t11_126_7-measurements/stats_receipts.json` |
| huge | 1 | 192,182,696 | 4,183,070 | 45.942979x | 47.216203x | 0 | True | `research/receipts/t11_126_7-measurements/stats_huge.json` |

## Gates and decision status

Pinned baseline: **404,275,200 B**, sha256 `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`, verified=True.

| gate | scope | mode | overall | comparable | compile policy | key metric | source sha256 |
|---|---|---|---|---|---|---|---|
| `gate_old_fix_vs_current_witness_fix_overall` | overall | matched_policy_pair | **fail** | True | matched | 268271616 -> 333594624 (ratio 1.243496, status fail) | `7c658511339e76a38d164d2b1a6f3a83a85beaff20cbeab085f28824f74f52fb` |
| `gate_old_fix_vs_current_witness_fix_runtime_stage` | runtime_stage | matched_policy_pair | **pass** | True | matched | 267190272 -> 271958016 (ratio 1.017844, status pass) | `b8dc57d40e7da9f61a38f16e503b311c414035386e0cb57184140a71803b4f68` |
| `gate_old_linscan_vs_current_linscan_runtime_stage_missing` | runtime_stage | matched_policy_pair | **not_comparable** | False | matched | None -> None (ratio None, status not_comparable) | `c2a3691b9eba770155978f78c2a830b74f23a237688842699c6c9ed779800251` |
| `gate_pinned_vs_current_witness_fix` | overall | permanent_pin | **not_comparable** | False | mismatch_recorded_vs_unrecorded | 404275200 -> 333594624 (ratio 0.825167, status not_comparable) | `0c5a262d1fec66c6e72dce0dfff9563ec78168da6a5b0b40112d79e38dc08613` |
| `gate_pinned_vs_current_witness_fix_runtime_stage` | runtime_stage | permanent_pin | **not_comparable** | False | mismatch_recorded_vs_unrecorded | None -> 271958016 (ratio None, status not_comparable) | `04bda712a6829de30feac732b92114c4cbd83fb76a4a33f3db790c4b2352cb21` |

Matched-pair compile policy: old=`_,linscan=1,nodynlink=1,compact=1`; current=`_,linscan=1,nodynlink=1,compact=1`; T11.126.14 current=`_,linscan=1,nodynlink=1,compact=1`.

- `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`: status = Proposed for repository-owner acceptance (T11.122.1 implementation; pending orchestrator verification and publication)
- `research/decisions/0029-runtime-stage-cgroup-gate.md`: status = Accepted (T11.126.13 implementation decision under the repository-owner review brief, 2026-12-20)

Runtime-stage gate: the runtime-stage scope is supplemental and the overall permanent-pin gate remains authoritative.

## Open blockers

- **fwd_mont_branch_19_residual_binary_atoms** (`open`): bridge entry 19, done 18, residual binary atoms 12 (split limit 4); peak cgroup 1,233,027,072 B; checked=False, run_rc=5. Sources: `research/receipts/t11_126_10-measurements/target_900_summary.json`, `research/receipts/t11_126_10-measurements/target_900_refusal_lines.txt`
- **sub_gigabyte_completed_proof_target** (`not_met`, met=False): observed peak cgroup 1,233,027,072 B vs threshold 1,073,741,824 B; completed kernel verdict=False. Sources: `research/receipts/t11_126_10-measurements/target_900_summary.json`, `research/receipts/t11_126_10-measurements/target_900_refusal_lines.txt`
- **unsupported_coverage_rows** (`open`): 619 of 898 tasks remain unsupported. Source: `research/axis-a/coverage-summary.json`
- **strict_admission_pending_repair** (`open`): 33 accepted rows need unbound-identifier repair; strict self-contained accepted=246. Source: `research/axis-a/self-containment-admission-status.json`

## Doctrine invariants

| id | invariant | status | tracked metric | next action |
|---|---|---|---|---|
| I1 | Never compute twice what can be snapshotted. | **prototype** | `transactions.snapshot_isolation, transactions.restore, failed_construction.restore` | Wire layered snapshots/restore into the production construction path with the decision-0017 trust fence (no theorem-value marshaling) and matched-policy measurements. |
| I2 | Never solve twice what can be canonicalised. | **prototype** | `compact_evidence.receipts, compact_evidence.huge, transactions.snapshot_isolation` | Complete T11.118.11 certified proof-preserving canonicalisation/equivalence recognition and measure correspondence-checking cost; keep canonical identity distinct from semantic equality. |
| I3 | Never prove individually what can be generalised. | **prototype** | `open_blockers.fwd_mont_branch_19, coverage.unsupported` | Capture the 19th-branch state and extend the bounded generic binary-force/carry/CG-rounding closure within explicit caps; generalise by certified primitives rather than routine-specific text. |
| I4 | Never reconstruct what can be incrementally extended. | **prototype** | `failed_construction.scaling, transactions.verified_commit` | Port incremental exact RREF/nullspace/residual propagation from the prototype into the production arithmetic-derive path and measure matched sealed captures. |
| I5 | Never expand what can be represented compactly. | **prototype** | `compact_evidence.receipts.overall_ratio, compact_evidence.huge.overall_ratio, transactions.failure_rollback.uniform_obstruction` | Move compact bounded certificates/obstruction records and content-addressed evidence into production use; keep every committed blob below the 8 MiB limit. |
| I6 | Never retain what is mathematically dead. | **prototype** | `failed_construction.scaling.slope_bytes_per_failure, transactions.failure_rollback, failed_construction.restore` | Extend the implemented attempt-scoped bridge cache clearing and measured abandoned-state drop to emitter liveness/dead-fact elimination (T11.123.4/.9) under matched measurements. |
| I7 | Never search blindly where an exact obstruction can guide discovery. | **prototype** | `open_blockers.fwd_mont_branch_19, strict_admissions.proof_consultation_log_lines` | Use exact obstruction witnesses to reject irrelevant candidate rows and guide the 19th-branch closure; keep fail-closed caps and zero human-proof consultation. |

## Nine architectural multipliers

| id | multiplier | status | mechanisms | evidence | observed in | open requirement / next action |
|---|---|---|---|---|---|---|
| M1 | snapshots | **prototype** | `src/tools/math_state_snapshot.rs`, `src/tools/mathematical_transaction.rs`, `src/tools/failed_construction_benchmark.rs` | `research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md`, `research/receipts/t11_126_6-failed-construction-scaling.md`, `research/receipts/t11_126_4-mathematical-transactions.md` | `transactions.restore, transactions.snapshot_isolation, failed_construction.restore` | Production-wire layered snapshots/restore with trust-fence verification before obligations. |
| M2 | canonicalisation | **prototype** | `src/tools/linear_bound_cert.rs`, `tools/sparse_linear_cert.rs`, `tools/incremental_dsfb.rs`, `src/tools/evidence_store.rs` | `research/receipts/xcii756-linear-bound-cert.md`, `research/receipts/xcii733-adaptive-sparse-linear-certificate.md`, `research/receipts/xcii734-incremental-dsfb.md`, `research/receipts/t11_126_7-compact-evidence-infrastructure.md` | `compact_evidence, transactions.snapshot_isolation` | Complete T11.118.11 certified canonicalisation and proof-preserving equivalence recognition with correspondence-cost metrics. |
| M3 | generalisation | **prototype** | `tools/bridge_fwd_mont.ml`, `tools/bridge.ml`, `src/tools/coverage_frontier.rs` | `research/receipts/t11_126_10-fwd-integrality-aggregate.md`, `research/receipts/xcii729-width-generic-instantiation.md`, `research/axis-a/coverage-frontier.md` | `open_blockers.fwd_mont_branch_19, coverage` | Generalise the bounded certificate/carry closure to the 19th branch and width-parametric constructors (T11.118.13). |
| M4 | hash-consing | **prototype** | `src/tools/mathematical_transaction.rs`, `src/tools/evidence_store.rs`, `src/tools/math_state_snapshot.rs` | `research/receipts/t11_126_4-mathematical-transactions.md`, `research/receipts/t11_126_7-compact-evidence-infrastructure.md`, `research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md` | `transactions.bounded_cache, compact_evidence.receipts` | Carry weak interning/content addressing into the shared construction representation without assuming hash identity implies semantic equivalence. |
| M5 | liveness | **prototype** | `src/tools/mathematical_transaction.rs`, `src/tools/failed_construction_benchmark.rs`, `tools/bridge.ml`, `tools/bridge_fwd_mont.ml`, `src/tools/memory_ledger.rs` | `research/receipts/t11_126_6-failed-construction-scaling.md`, `research/receipts/t11_126_14-bridge-cache-retention.md`, `research/receipts/t11_126_4-mathematical-transactions.md` | `failed_construction.scaling, transactions.failure_rollback, gates` | Implement emitter last-use dead-fact dropping and pebbling-aware scheduling (T11.123.4/.11); the bridge attempt-scoped cleanup is already source-wired. |
| M6 | incremental computation | **prototype** | `tools/incremental_dsfb.rs`, `src/tools/incremental_dsfb_bench.rs`, `src/tools/mathematical_transaction.rs`, `src/tools/lemma_cache.rs` | `research/receipts/xcii734-incremental-dsfb.md`, `research/receipts/t11_126_4-mathematical-transactions.md` | `failed_construction, transactions.verified_commit` | Integrate the incremental exact engine into production construction and measure matched end-to-end runs. |
| M7 | DSFB | **prototype** | `tools/incremental_dsfb.rs`, `src/tools/linear_bound_cert.rs`, `src/tools/failure_memory.rs`, `src/tools/coverage_frontier.rs` | `research/receipts/xcii734-incremental-dsfb.md`, `research/receipts/t11_126_4-mathematical-transactions.md`, `research/16-DSFB-FRONTIER-2026-12.md` | `transactions.failure_rollback.uniform_obstruction, strict_admissions.proof_consultation_log_lines` | Advance obstruction-indexed discovery toward a kernel-checked development close with a measured causal ablation; do not claim autonomy. |
| M8 | dependency-directed invalidation | **prototype** | `src/tools/mathematical_transaction.rs`, `tools/incremental_dsfb.rs`, `src/tools/lemma_cache.rs`, `src/tools/failure_store.rs` | `research/receipts/t11_126_4-mathematical-transactions.md`, `research/receipts/xcii734-incremental-dsfb.md` | `transactions.failure_rollback, transactions.snapshot_isolation, failed_construction.scaling` | Wire dependency-directed invalidation into the shared construction context and proof/certificate replay (T11.118.16, T11.124.9). |
| M9 | memory-aware planning | **prototype** | `src/tools/memory_ledger.rs`, `tools/cap.sh`, `tools/cap_rss.sh`, `src/tools/mem_policy.rs`, `src/tools/mathematical_transaction.rs`, `src/tools/tomont_memory_diagnosis.rs` | `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md`, `research/decisions/0029-runtime-stage-cgroup-gate.md`, `research/receipts/t11_126_5-measurement-taxonomy.md`, `research/receipts/t11_126_13-runtime-stage-cgroup-gate.md`, `research/receipts/t11_126_4-mathematical-transactions.md` | `memory_ladder, gates_and_decisions, transactions.admission` | Turn the implemented measurement taxonomy/gates into a predictive planner J(d)=alpha*T+beta*M_peak+gamma*A+delta*S subject to identical assurance. |

## Strict admissions translation and next actions

Target total 898; official accepted 279 (31.07%); unsupported 619; strict self-contained accepted 246; pending repair 33; clean-provenance headline 1; proof-consultations log lines 0; independent-construction claim False.

Non-negotiable constraints:

- Coverage changes only through official-evaluator acceptance and the committed admission path.
- Every admitted answer remains bound to statement, artifact, dependency closure and provenance.
- Human proof consultation remains zero (proof-consultations log must stay 0 lines).
- Memory efficiency is not a substitute for a kernel-checked verdict and never weakens sealed noninterference.
- Generated coverage/admission ledgers and historical receipts are not edited by optimisation work.

| id | next action | tracks | admission effect |
|---|---|---|---|
| N1 | Close the open forward-Montgomery branch with a generic bounded certificate and evaluate only through the official/kernel path; no coverage credit before a checked verdict and admission. | `open_blockers.fwd_mont_branch_19_residual_binary_atoms` | Potential constructor capability; strict admission requires official evaluator OK plus provenance/self-containment. |
| N2 | Promote incremental, transaction/snapshot, canonical-certificate and compact-evidence prototypes into the production construction path and report matched-policy measurements. | `memory_ladder`, `transactions`, `compact_evidence` | Improves construction cost/memory per obligation; can accelerate future admissions but adds zero accepted rows by itself. |
| N3 | Repair the pending strict self-containment gaps through a sanctioned repair path without editing the 279-row historical ledger. | `coverage.strict_admission.pending_repair_unbound` | Can increase strict self-contained admission within the existing accepted count; no coverage cell is mutated. |
| N4 | Grow the separate post-lock clean-provenance self-contained headline via clean constructions; keep it separate from historical acceptance and make no independent-construction claim. | `coverage.clean_provenance` | Strengthens provenance assurance for future rows; never substituted for the 279/898 historical headline. |
| N5 | Meet the sub-gigabyte completed-proof target with a checked development verdict and matched-policy evidence before any sealed/reserve planning. | `open_blockers.sub_gigabyte_completed_proof_target`, `memory_ladder` | Memory frontier progress only; admission still requires the full assurance path. |

## Sources

- `research/axis-a/clean-provenance-status.json` (24,584 B, `ff83129f9faeea4091ef2a31f1ca94ec7c7d6a5c854cd198e164308c16bb8465`)
- `research/axis-a/coverage-summary.json` (4,099 B, `f09628d9894a4347da937249f6d1f572feabb48b77f12a30bf8d8accd85092c7`)
- `research/axis-a/proof-consultations.jsonl` (0 B, `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`)
- `research/axis-a/self-containment-admission-status.json` (165,427 B, `98a4d838d33a3e0faa34ad40087c45775bf810086192822e3731bd6a35b01fa0`)
- `research/decisions/0027-memory-accounting-model-and-exclusive-host-mode.md` (18,806 B, `19c6a2a5fb6af5198d2f56b731f465f9a6d5b816acecd54b997faf00289634cc`)
- `research/decisions/0029-runtime-stage-cgroup-gate.md` (8,627 B, `5b370f81115304d25d6e026308d051d2fa44e88c19d742d85ad72f97271ee211`)
- `research/receipts/t11_124_3-measurements/dev_real_p384_old_matched.json` (2,111,016 B, `bcb203564e959445e0d87353e164e11502a53bdc07cc9ecf8d9ad27ea531875a`)
- `research/receipts/t11_126_10-measurements/target_900_refusal_lines.txt` (192 B, `bfb1ba1c0936de4055884f3e90efaacd13c3630357a3d402c5aecd304340368d`)
- `research/receipts/t11_126_10-measurements/target_900_summary.json` (4,572 B, `364aa46b7f01a909f320579afd87277b50909c841152b162ab22059ca9c46eb1`)
- `research/receipts/t11_126_12-measurements/t11_126_12_summary.json` (20,373 B, `9efc4bfe535b0ea678f6852a1b5d40d73e44e6f96a0755e6ad030594e22d4ca5`)
- `research/receipts/t11_126_13-measurements/t11_126_13_gate_summary.json` (20,002 B, `f060bf6d733edfd9d62b5e80e56770d0a276c70bd669e16252755a724362ca58`)
- `research/receipts/t11_126_14-measurements/dev_real_p384_summary.json` (4,124 B, `34d454e45c045bd9e165278b8365c59b249853e958ded5770142e230b86c7770`)
- `research/receipts/t11_126_4-measurements/bench.json` (6,511 B, `f5fb8647253131ff12aa5164b7dcf3a643aa4a0c94265b47597d64f5b5f34960`)
- `research/receipts/t11_126_4-measurements/ingest.json` (1,399 B, `6f27cfc91c458fa09655dc744eec6adbe6fa746dbf075a12517e777455c9bad4`)
- `research/receipts/t11_126_5-measurements/t11_126_5_summary.json` (21,894 B, `97d935ece7c5f6dcfa344419f3eba79e06d3f9237080bbec584c798cb7ace50f`)
- `research/receipts/t11_126_6-measurements/failed_construction_benchmark.json` (73,687 B, `ee4f8995463281a442ac35d09f6696d07a2a967b25e501f551ea4b7b9b7c71bd`)
- `research/receipts/t11_126_7-measurements/stats_huge.json` (830 B, `429b9720a41b270005ed68eb0ee531650e7e620b9f552860b532a69c546567c6`)
- `research/receipts/t11_126_7-measurements/stats_receipts.json` (1,385 B, `fcdc6bde0ccf0e46727c9352a9eefdab22b1137c691e472c481c3fca1edd865d`)

