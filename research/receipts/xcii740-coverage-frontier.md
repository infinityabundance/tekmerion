# XCII.740 — T11.116.25 coverage frontier, capability dependency graph and leverage scheduling

Task: **T11.116.25 (P1)**. Deterministic planning/diagnostic report over
public/committed metadata only. It makes **no coverage, reserve, admission,
kernel, HOL or soundness claim** and opens no human proof file.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.116.25 (P1), under `AGENTS.md` §4/§7a/§7b
- Related: `research/axis-a/coverage.csv`, `research/axis-a/coverage-summary.json`,
  `research/axis-a/current-emission.csv`, `tools/coverage_lattice.py`,
  `research/sealed/reserve-populations*`, `research/experiments/xcii678/reserve-classification.json`,
  `research/axis-a/evidence-refusals.csv`,
  `research/axis-a/evidence-record-completeness.json`, `tools/research_dashboard.py`,
  `tools/marginal_cost.py`, `tools/receipt_lint.py`.

Repository state line generated with `tools/receipt_state.sh` after the
implementation/TODO/dashboard commits and before this receipt was added:

```text
base=bd39be551a52a34595e479b26a74a9599f290ce9 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Deliverables

| path | role | sha256 |
|---|---|---|
| `tools/coverage_frontier.py` | deterministic frontier/capability-graph/leverage generator with fail-closed proof-open audit hook and `--check` | `f519fd607a22438c5ac9e882daddc7d64d8afc31faa00570704c8769dbd17004` |
| `tests/test_coverage_frontier.py` | 11 deterministic tests: counts/reconciliation, classification completeness, graph referential integrity, leverage recomputation/labels, refusal/auxiliary metadata, protected aggregate-only isolation, proof guard, byte-identical rebuild and drift detection, refusal on mismatched expectation | `5c06a42fb29478d91a6f04e17e647d36c70838f57a2b4fd3ffa616feae036ab1` |
| `research/axis-a/coverage-frontier.json` | machine-readable report: inputs, definitions, counts, leverage, graph, per-obligation classification, auxiliary metadata, caveats | `42b24576ea52b9aa5e7eb5f28d9aa85dd9b8f23d624ef68685afac68fe650a25` |
| `research/axis-a/coverage-frontier.md` | generated human report | `4c0b954529d0e54056734e17b843300fb5a9d5908857f09b4639606b1e7f7782` |
| `research/axis-a/capability-dependency-graph.json` | standalone deterministic graph: capability nodes, declared prerequisite edges, capability-to-obligation edges | `82fdf0c1dd23f300cf4c502c533837f447017ceb357d5379ca3d781ad4fc8d27` |
| `TODO.md` | T11.116.25 marked done | (committed with dashboard refresh) |
| `research/DASHBOARD.md`, `research/dashboard.json` | refreshed after TODO mark | (committed with TODO mark) |

No change to `coverage.csv`, `coverage-summary.json`, `current-emission.csv`,
any reserve file, any proof/evidence authority, `src/**` or a frozen artifact.

## 2. Method and labelled limits

- Every one of the **619** current `status=unsupported` rows
  (`coverage.csv`: 898 total = 279 `official_accepted` + 619 `unsupported`) is
  classified by a non-empty set of missing capabilities derived from:
  1. the declared `op`/`family` mapping in `tools/coverage_lattice.py`, mapped
     through a documented legacy-to-frontier table in
     `tools/coverage_frontier.py`;
  2. committed public refusal classifications where present (56 rows:
     `close=35`, `parse=2`, `registry=12`, `structure=7`), unioned into the
     missing-capability set.
- Declared capability vocabulary (9): `semantic_decoding`,
  `arithmetic_recognition`, `relationship_discovery`, `bound_derivation`,
  `modular_reduction`, `invariant_synthesis`, `certificate_construction`,
  `kernel_closure`, `evidence_admission`.
- Counts by capability (overlapping because one obligation can require several
  capabilities; measured from the public ledger/report):
  `bound_derivation=614` (arm 333, x86 281),
  `relationship_discovery=535` (arm 286, x86 249),
  `modular_reduction=497` (arm 262, x86 235),
  `arithmetic_recognition=478` (arm 273, x86 205),
  `certificate_construction=268` (arm 143, x86 125),
  `invariant_synthesis=265` (arm 140, x86 125),
  `semantic_decoding=99` (arm 55, x86 44),
  `evidence_admission=0`, `kernel_closure=0` direct unsupported-ledger rows
  (their auxiliary public evidence blockers are reported separately:
  `evidence_admission=231`, `kernel_closure=33`, `certificate_construction=15`).
- Leverage formula:
  `leverage(c) = sum_{t in blocked(c)} w_t * DeltaP_t(c) / estimated_cost(c)`.
  Every parameter is labelled heuristic, not measured and not a guarantee:
  `w_t=1.0` (`heuristic_uniform_not_measured`);
  `DeltaP_t(c)=1/|missing_capabilities(t)|`
  (`heuristic_equal_share_not_measured`); costs are authored relative effort
  units (`heuristic_relative_cost_not_measured`).
- Top heuristic leverage entries (report): `bound_derivation` 47.238889
  (direct 614), `relationship_discovery` 30.387500 (direct 535),
  `modular_reduction` 26.754167 (direct 497), `arithmetic_recognition`
  21.643333 (direct 478), `certificate_construction` 14.466667 (direct 268),
  `semantic_decoding` 12.983333 (direct 99), `invariant_synthesis` 11.333333
  (direct 265), `evidence_admission` 0 and `kernel_closure` 0 direct.
- The graph's prerequisite edges are **declared, not measured**; transitive
  shared counts overlap and do not sum to a total.
- **Protected-target / indirect-hint controls:** reserve/protected metadata
  (`sealed-reserve*`, `reserve-populations*`, XCII.678 classification,
  target contracts, construction exposure, allowlist) is reported only as
  aggregate per-file snapshots. Protected membership and shape class are not
  used for capability assignment, heuristic weights, costs or ranking
  priority; no protected target id is emitted in the leverage ranking. Any
  overlap with public ledger rows is aggregate-level and must not be read as a
  constructor-development target hint.
- **Proof exposure:** the tool installs a fail-closed Python audit hook that
  refuses `.ml` and forbidden proof paths. `proof-consultations.jsonl` remains
  0 lines; no `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
  `.bench/toplevel-thms/*.ml` path was opened or read.

## 3. Deterministic and test output (verbatim)

```text
$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)
```

```text
$ python3 -m unittest tests.test_coverage_frontier -v
test_committed_files_exist_and_check_passes (tests.test_coverage_frontier.CoverageFrontierTests.test_committed_files_exist_and_check_passes) ... ok
test_counts_match_obligations_and_graph (tests.test_coverage_frontier.CoverageFrontierTests.test_counts_match_obligations_and_graph) ... ok
test_counts_reconcile_current_ledger (tests.test_coverage_frontier.CoverageFrontierTests.test_counts_reconcile_current_ledger) ... ok
test_every_obligation_is_classified_once (tests.test_coverage_frontier.CoverageFrontierTests.test_every_obligation_is_classified_once) ... ok
test_leverage_recomputes_from_formula_and_labels (tests.test_coverage_frontier.CoverageFrontierTests.test_leverage_recomputes_from_formula_and_labels) ... ok
test_mismatched_expectation_is_refused (tests.test_coverage_frontier.CoverageFrontierTests.test_mismatched_expectation_is_refused) ... ok
test_proof_exposure_zero_and_no_forbidden_inputs (tests.test_coverage_frontier.CoverageFrontierTests.test_proof_exposure_zero_and_no_forbidden_inputs) ... ok
test_proof_guard_fails_closed (tests.test_coverage_frontier.CoverageFrontierTests.test_proof_guard_fails_closed) ... ok
test_protected_population_is_aggregate_only (tests.test_coverage_frontier.CoverageFrontierTests.test_protected_population_is_aggregate_only) ... ok
test_rebuild_is_byte_identical_on_temp_tree (tests.test_coverage_frontier.CoverageFrontierTests.test_rebuild_is_byte_identical_on_temp_tree) ... ok
test_refusal_overlay_and_auxiliary_metadata (tests.test_coverage_frontier.CoverageFrontierTests.test_refusal_overlay_and_auxiliary_metadata) ... ok

----------------------------------------------------------------------
Ran 11 tests in 0.331s

OK
```

## 4. Dashboard, marginal-cost, receipt lint and proof-log checks (verbatim)

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

```text
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=59 measured_kernel_sessions=2700 measured_elapsed_s=104837.710 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 5. Blob-size check (staged/committed implementation paths; all < 8,388,608 bytes)

```text
$ git ls-files -s -- tools/coverage_frontier.py tests/test_coverage_frontier.py research/axis-a/coverage-frontier.json research/axis-a/coverage-frontier.md research/axis-a/capability-dependency-graph.json | awk '{print $2}' | git cat-file --batch-check='%(objectsize)' | sort -rn
651453
172818
57180
17333
14451
```

## 6. Limits

- The report is a planning artefact, not a proof, evaluation or admission
  result. Missing-capability assignment and prerequisite edges are declared
  public-metadata mappings, not measured causal facts.
- The leverage model is heuristic only: uniform target weight, equal-share
  probability allocation and authored relative costs. It is not calibrated,
  not a success probability and not a guarantee that implementing a capability
  closes any obligation.
- Counts by capability overlap; transitive shared counts are a declared
  closure over overlapping sets and do not sum to a total.
- Kernel closure and evidence admission have zero direct unsupported-ledger
  obligations in current public metadata; their counts are auxiliary evidence
  metadata only.
- No heavy build/proof command was run, so no `tools/cap.sh` 16G run or session
  footer is recorded in this receipt. No coverage, reserve, admission, kernel,
  soundness or performance claim is made.
