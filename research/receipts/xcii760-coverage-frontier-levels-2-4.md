# XCII.760 — T11.118.15 coverage frontier levels 2–4 and metamorphic noninterference

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.118.15 (P1)
- Related: `AGENTS.md` §4/§7b/§8,
  `research/decisions/0020-coverage-frontier-levels-2-4-and-noninterference.md`,
  `research/decisions/0010-raised-memory-cap-16gb.md`,
  `research/decisions/0019-kernel-attempt-budget-and-information-logging.md`
- supersedes: []
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=479e81e4fd223bde68139e92eed2e0b344cba6d4 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

Extended `tools/coverage_frontier.py` deterministically with level-2 generic
structural diagnostic refinement and provenance, the eight-primitive
`bound_derivation` decomposition with parent rollup, an explicit AND/OR
hypergraph plus exact small-budget portfolio optimiser with a labelled
illustrative single-capability over-count example, level-4 heuristic/observed
cost blending only for capabilities with sufficient unambiguous committed
receipt observations, and a generated metamorphic noninterference proof
`research/axis-a/coverage-frontier-metamorphic.json`; regenerated all frontier
and portfolio outputs, extended tests to 18 passing focused tests, and kept
dashboard, marginal-cost, current-evidence and receipt-lint checks green. No
coverage/admission/reserve outcome is claimed or changed; proof exposure
remains 0 lines.

## 2. Files added or modified

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/coverage_frontier.py` | deterministic level-2 diagnostic refinement/provenance, bound_derivation primitive decomposition, AND/OR hypergraph and exact portfolio optimiser, level-4 observed-receipt cost calibration with heuristic fallback, extended graph/portfolio/report/markdown output | 152081 | `21b992a0ea03d3542959c75c9e8edd9027ca958aca117d48e06307972918f67f` |
| `tools/coverage_frontier_metamorphic.py` | temporary-fixture metamorphic noninterference proof generator/`--check` for protected membership mutation | 19964 | `1f91a3684cf1206a20d777a5d5a66252d1f6460b65ffa282b2e0ccfe1a0a146a` |
| `tests/test_coverage_frontier.py` | existing tests retained plus level-2, decomposition, AND/OR optimality vs brute force, calibration provenance/ambiguity, metamorphic, refusal-on-malformed/missing, extended privacy tests | 37791 | `063769ae16b5bb9eeac7a73c250944170d1b1ea94960084ad1de90d2948c9d32` |
| `research/axis-a/coverage-frontier.json` | regenerated frontier report with level-2/3/4 sections and per-obligation refinement provenance | 2672007 | `d70674fefe60efa52ccf879f0bf1a0c4f426c754e7044a2811745f831108b954` |
| `research/axis-a/coverage-frontier.md` | regenerated human-readable frontier report with level-2/3/4 sections | 43941 | `0e2c49264331a69a3a55989e4c9769aea9385fe59145ea9fca147ce094d281d8` |
| `research/axis-a/capability-dependency-graph.json` | regenerated graph with additive primitive nodes/edges and rollup maps; existing capability fields preserved | 357274 | `09fe02f38cb362c097db153da401b1c9a908bee98f48db3e56ec1ef806fc50da` |
| `research/axis-a/capability-portfolio.json` | new structured AND/OR hypergraph and multi-budget portfolio output | 65186 | `dffe8bc053883b8889128b17333b99b937f622386b8128b0b50feb082652527f` |
| `research/axis-a/coverage-frontier-metamorphic.json` | new generated metamorphic noninterference proof with section/output hashes and privacy checks | 6934 | `7e1043cb75e85784110193c51c5d8843e12b68207d37d894968ce6024930041b` |
| `research/decisions/0020-coverage-frontier-levels-2-4-and-noninterference.md` | decision record for levels 2–4 method, calibration limits and noninterference rule | 5283 | `7c007e836233cfba44f8c991b6a1c2b71b34a3ef2656e3df01711ae9559ef5bc` |
| `research/receipts/xcii760-coverage-frontier-levels-2-4.md` | this receipt | — | — |

No coverage ledger, evidence ledger, reserve count, anchored/OTS file, reserve3
anchor file, `TODO.md`, or existing receipt was modified. Existing
`tools/research_dashboard.py`, `tools/marginal_cost.py` and
`tools/current_evidence.py` checks remain green without output refresh.

## 3. Method and results

- **Level 2 diagnostic refinement** reads committed refusal census/result files,
  committed observation refusal records and committed construction records,
  extracts only generic structural signatures (failure kind, parsed shape,
  generic operand traits, requested construct tokens), and emits raw-reason-free
  diagnostics plus source path/field/line provenance. Every refinement record
  carries provenance; observations refusal records affect no unsupported
  obligation; malformed or missing referenced sources are refused.
- **Capability decomposition** maps generic op/family/modulus-structure and
  refusal-signature inputs to eight declared `bound_derivation` primitives:
  `affine_inequality_closure`, `weighted_limb_bounds`,
  `nonlinear_product_envelopes`, `carry_chain_invariants`,
  `quotient_error_bounds`, `nonword_aligned_modulus_folding`,
  `conditional_correction_bounds`, `inductive_range_preservation`. The baseline
  parent membership and `counts.by_capability` remain unchanged; primitive
  incidences are separate and roll up to `bound_derivation`.
- **Level 3** emits one AND route per obligation (no OR alternatives are
  invented; the optimiser supports OR routes and was tested on OR fixtures),
  selects combinations with exact exhaustive search over the 14 required
  selectable items for declared budgets, and records the labelled synthetic
  illustrative over-count example separately from real ledger results.
- **Level 4** verifies SHA-256 of 61 measured receipts indexed by committed
  `marginal-cost.json` (62 entries total; one corrected-by-erratum entry
  excluded), attributes exact-one-accepted-task receipts to capabilities, and
  blends only capabilities with at least five unambiguous samples using a
  declared 600 s/relative-unit comparability scale. All sparse capabilities and
  all primitives keep heuristic labels; shared task-level harness time and
  non-isolation are explicitly recorded as limitations. Sealed-results
  evaluation durations and protected outcome rows are not used for calibration.
- **Metamorphic proof** mutates three protected membership metadata files in
  temporary fixtures with a synthetic sentinel id/shape class while holding
  development inputs fixed. Development classifications, primitive mappings,
  hypergraph requirements, portfolio selections, rankings and full development
  projection hashes are identical; only the protected aggregate changes; the
  synthetic sentinel is absent from development and per-target priority outputs.

Actual counts and proof hashes derived from committed JSON:

```text
COUNTS 898 279 619 619 56 2756
L2 56 3152 10 10
PRIM 614 614 614 3004 0 True
L4 61 62 1 ['semantic_decoding', 'relationship_discovery', 'bound_derivation'] ['arithmetic_recognition', 'modular_reduction', 'invariant_synthesis', 'certificate_construction', 'kernel_closure', 'evidence_admission']
HYPER {'and_routes': 51, 'obligations': 619, 'or_alternative_groups': 0, 'requirement_groups': 51, 'selectable_items': 14}
META True {'all_privacy_checks_pass': True, 'development_outputs_identical': True, 'protected_aggregate_changed': True} ['protected_aggregate'] d185d93158adadbfe845533ea150b4d9f8405326b9708a13f1658441bef02f79 d185d93158adadbfe845533ea150b4d9f8405326b9708a13f1658441bef02f79 7a3458c82e9ed1ecd4ff255dccac250042231c3d60d0ac9cf36896cef1da1188 9de70e1968b915c4a11b6d09f4d3c3e3f45cc469cd77a273c0a6917840e72b57
OUTBASE {'capability-dependency-graph.json': '09fe02f38cb362c097db153da401b1c9a908bee98f48db3e56ec1ef806fc50da', 'capability-portfolio.json': 'dffe8bc053883b8889128b17333b99b937f622386b8128b0b50feb082652527f', 'coverage-frontier.json': 'd70674fefe60efa52ccf879f0bf1a0c4f426c754e7044a2811745f831108b954', 'coverage-frontier.md': '0e2c49264331a69a3a55989e4c9769aea9385fe59145ea9fca147ce094d281d8'}
```

## 4. Verification commands and actual outputs

Focused tests (all existing frontier tests plus new levels tests):

```text
$ python3 -m pytest tests/test_coverage_frontier.py -q
..................                                                                           [100%]
18 passed in 4.65s
```

Existing related tests also run:

```text
$ python3 -m pytest tests/test_marginal_cost.py tests/test_proof_access.py -q
...............                                                                              [100%]
15 passed in 13.67s
```

Generation/check:

```text
$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)
$ python3 tools/coverage_frontier_metamorphic.py --check
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True
```

Repository checks:

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=62 measured_kernel_sessions=2748 measured_elapsed_s=105504.033 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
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

Proof exposure status and log:

```text
$ python3 tools/proof_access.py status | grep -E '"locked"|"content_read"'
  "content_read": false,
  "locked": true,
      "locked": true,
      "locked": true,
      "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Blob-size check over all touched deliverable files (the receipt itself is added
after this check; its size is also below the limit):

```text
$ python3 -c '<size check over the nine files above>'
paths 9 max_bytes 2672007 limit 8388608 all_under_limit True
```

Working-tree status at receipt capture time:

```text
$ git --no-optional-locks status --short
 M research/axis-a/capability-dependency-graph.json
 M research/axis-a/coverage-frontier.json
 M research/axis-a/coverage-frontier.md
 M tests/test_coverage_frontier.py
 M tools/coverage_frontier.py
?? research/axis-a/capability-portfolio.json
?? research/axis-a/coverage-frontier-metamorphic.json
?? research/decisions/0020-coverage-frontier-levels-2-4-and-noninterference.md
?? research/receipts/xcii760-coverage-frontier-levels-2-4.md
?? tools/coverage_frontier_metamorphic.py
```

## 5. Limits and claims

- No coverage count, admission, reserve eligibility/spend, kernel, soundness or
  performance outcome is changed or claimed; official coverage remains
  279/898 accepted and 619 unsupported.
- Heuristic leverage ranking and primitive costs remain heuristic; level-4
  blend is only partially calibrated for three capabilities from shared
  whole-receipt harness elapsed times and is not a capability-isolated cost
  measurement or statistical guarantee.
- Protected membership metadata is aggregate-only and is not an input to
  diagnostic refinement, primitive decomposition, hypergraph requirements,
  cost calibration or rankings; the metamorphic proof checks a synthetic
  sentinel and does not embed real protected target ids.
- No human proof path under `.bench/` was opened, listed or modified; the proof
  exposure log remains 0 lines.
