# Semantic certificates — provenance

These are dumps from the Rust probes, not hand-authored results.

| file | probe | what it records |
|---|---|---|
| `derivation-record.txt` | `tests/xcii184_representation.rs` (real `madd` slice) | the `DerivationRecord` dump: relabelling, `step_check`, `inner_check`, `carrier_check`, `carrier_combination`, `construction` |
| `domain-partition.txt` | `tests/xcii184_representation.rs` | the partition test outcomes; the partition concludes only with a valid `NonOverlapCertificate` (semantics in `research/receipts/xcii184-representation.md:24-54`) |
| `solver-report.txt` | `tests/xcii183_solver_completeness.rs` | the six solver behaviours: greedy/Bareiss path, `ObstructionCertificate`, `UnsupportedAlgebraicShape`, determinism, budget exhaustion |

Commands (run one at a time through `tools/cap.sh 12G`):

```sh
tools/cap.sh 12G -- cargo test --offline --test xcii183_solver_completeness -- --nocapture --test-threads=1
tools/cap.sh 12G -- cargo test --offline --test xcii184_representation -- --nocapture --test-threads=1
```

A `Candidate` or an `Obstruction` is a proposal, not a kernel verdict. The kernel
result is in `discovery/final-proof.md` and `results/capture.json`.
