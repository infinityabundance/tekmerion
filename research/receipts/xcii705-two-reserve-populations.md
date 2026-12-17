# XCII.705 — two complementary protected evaluation populations (T11.112.3)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **State at write time (`tools/receipt_state.sh`):**
  `base=ebcc7bbd37a3742b17386c3f9a476167352b4c3d branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty`
- **Deliverable:** T11.112.3 — design and preregister two distinct protected
  evaluation populations, (A) supported specification shapes
  (reliability/implementation generalisation) and (B) previously unsupported
  shapes (mathematical discovery/algorithmic generalisation), preserving the
  remaining 33 protected reserve tasks and the shape-tested rule; deterministic
  auditable registry/tool, design/preregistration document, tests, no spend.
- **Result in one line:** deterministic registry
  `research/sealed/reserve-populations.json` (schema
  `tekmerion.reserve-populations/v1`, sha256
  `3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329`)
  partitions all **33 remaining** protected reserve ids disjointly and
  exhaustively; current honest classification is **Population A 0/33,
  Population B 33/33** (all 33 shapes unsupported at registration),
  `eligible_A=0`, `eligible_B=0`, `private_dev_witness_ready_B=0`,
  `spendable_total=0`; **no reserve id was spent** and reserve/spent/targets/
  coverage files are unchanged. Population A selects nothing today; Population
  B selection is refused without a separately preregistered protocol and a
  valid non-benchmark private/development same-shape witness (none exists).

## 0. Resources and safety

Resource preflight (verbatim):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          61          31           1          26          63
Swap:            125           8         117
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  112G  92% /mnt/1tb_kingston
$ tools/mem_guard.sh --cap 6G
mem_guard: available_gb=63 full_avg10=0.00 class=custom class_cap_gb=6 recommended_gb=21 chosen_gb=6 verdict=allow reason=ok
```

No network, no kernel/HOL process, and no proof run was used. Static
classification was read from the committed XCII.678 public-statement
classification JSON; `tools/proof_access.py status` and the exposure log confirm
the proof tree stayed locked and content was not read:

```text
$ python3 tools/proof_access.py status | head -40
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  "repo": "/mnt/1tb_kingston/Tekmerion",
  "roots": [
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 362,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/arm/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 2,
      "entries_all_locked": null,
      "exists": true,
      "files": 357,
      "locked": true,
      "mode": "0000",
      "path": ".bench/s2n-bignum/x86/proofs"
    },
    {
      "counts_source": "state-manifest-hint",
      "dirs": 3,
      "entries_all_locked": null,
      "exists": true,
      "files": 674,
      "locked": true,
      "mode": "0000",
      "path": ".bench/ml_files"
    }
  ]
}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

## 1. Registry, partition and current classification

The registry was generated deterministically by `tools/reserve_populations.py`
(no timestamp, no self-hash) and verifies with `--check`:

```text
$ python3 tools/reserve_populations.py --write
wrote research/sealed/reserve-populations.json
registry_sha256 3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329
counts total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
population A count=0
population B count=33
spend_permitted false
$ python3 tools/reserve_populations.py --check
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
```

Derived classification from the registry (verbatim):

```text
classes {'constant_multiply_mod': 2, 'curve_group_point_scalar': 16, 'forward_montgomery_conversion': 3, 'modular_inverse': 1, 'post_quantum_mldsa': 3, 'post_quantum_mlkem': 7, 'variable_length_montgomery_reduction': 1}
partition {'A': 0, 'B': 33, 'total': 33}
counts {'assigned_A': 0, 'assigned_B': 33, 'eligible_A': 0, 'eligible_B': 0, 'private_dev_witness_ready_B': 0, 'reserve_spent_this_operation': 0, 'spendable_total': 0, 'total': 33}
sources {'classification': 'f794402082d7676ddf8dce48d1809a2ed17345f4f759057018e1ec17a63d4b2a', 'reserve': '656c65d939f2285dfcbba7e9a5c725376daa4358d5454fbed3d936149dd5105b', 'spent': '7cd706d5fec353156ee2b76dba6f8b56a8c9c58ca37d938cb82162ad18fadfe3', 'witnesses': 'bc4579d12b08f58bfeec26bc5b272c743c15deb5abad86e60356050ddabc1ebb'}
registry_schema tekmerion.reserve-populations/v1
```

Selection modes (verbatim, no spend):

```text
$ python3 tools/reserve_populations.py --select A; echo "select_A_rc=$?"
population A
registry_sha256 3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329
cap 4 max_targets 4
assigned_ids_sorted
eligible_ids_sorted
selected_task_ids
spend_permitted false
spended false
spend_statement no witness-backed eligible Population A id; select nothing and spend nothing
select_A_rc=0
$ python3 tools/reserve_populations.py --select B; echo "select_B_rc=$?"
selection refused: Population B selection refused: no separately preregistered Population B protocol supplied
select_B_rc=2
```

Population A: assigned 0, eligible 0, selected 0. Population B: assigned 33,
eligible 0, selected 0; selection refused without the separate preregistered
protocol and a private/development same-shape witness.

## 2. Protocol, rule and design documents

- `research/sealed/reserve-populations.md` — full protocol: A/B definitions,
  deterministic assignment, frozen assignment/no silent migration, exact
  eligibility/selection rules, cap 4/ordering/no-retry/no-cherry-pick/no-rerun,
  freeze/hash/OTS-anchor-before-preflight sequence with no post-anchor edit,
  isolation/preflight gates, `emitted`/`kernel_verdict`/`session_count` result
  schema and separate-population reporting (never sum A+B), exposure
  accounting, honest limits, reviewer response.
- `research/decisions/0004-two-protected-evaluation-populations.md` — decision
  record accepting the two-population protocol with no spend.
- `tools/reserve_populations.py` — deterministic registry builder/checker and
  witness-gated selector. It refuses a reserve other than 33 ids, validates
  source digests, refuses tamper/drift, selects A only with a valid same-shape
  witness via `tools/reserve_scope.py`, and refuses B without both a
  preregistered protocol and a valid non-benchmark private/development witness.
  It never writes reserve, spent record, targets or coverage.
- `tests/test_reserve_populations.py` — 9 fixture-only tests covering 33-id
  preservation and wrong-size refusal, disjoint/exhaustive deterministic
  partition, A selection requiring same-shape witness with cap/sorting, B
  refusal without private/dev witness or protocol (including exposed-only,
  `human_proof_consulted=true`, self-referential witness, stale protocol hash),
  no silent migration, tamper/drift rejection, no state mutation, JSON schema
  shape, and the committed registry.

## 3. Tests — verbatim

Targeted tests:

```text
$ python3 tests/test_reserve_populations.py -v
test_committed_registry_preserves_33_with_no_spend (__main__.CommittedReservePopulationTests.test_committed_registry_preserves_33_with_no_spend) ... ok
test_33_remaining_preserved_and_wrong_size_refused (__main__.ReservePopulationFixtureTests.test_33_remaining_preserved_and_wrong_size_refused) ... ok
test_json_schema_shape_and_protocol_fields (__main__.ReservePopulationFixtureTests.test_json_schema_shape_and_protocol_fields) ... ok
test_partition_is_deterministic_and_all_held_without_witness (__main__.ReservePopulationFixtureTests.test_partition_is_deterministic_and_all_held_without_witness) ... ok
test_population_a_selection_requires_same_shape_witness (__main__.ReservePopulationFixtureTests.test_population_a_selection_requires_same_shape_witness) ... ok
test_population_b_refuses_without_private_dev_witness_or_protocol (__main__.ReservePopulationFixtureTests.test_population_b_refuses_without_private_dev_witness_or_protocol) ... ok
test_selection_and_registration_do_not_mutate_state (__main__.ReservePopulationFixtureTests.test_selection_and_registration_do_not_mutate_state) ... ok
test_tamper_and_drift_rejection (__main__.ReservePopulationFixtureTests.test_tamper_and_drift_rejection) ... ok
test_witness_validator_rejects_non_private_and_human_consulted (__main__.ReservePopulationFixtureTests.test_witness_validator_rejects_non_private_and_human_consulted) ... ok

----------------------------------------------------------------------
Ran 9 tests in 0.040s

OK
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
```

Full Python suite under the 6G cap with ledger
`.bench/xcii705/sessions.jsonl` (verbatim, including ResourceWarnings from
existing tests):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii705/sessions.jsonl tools/cap.sh --timeout 900 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
cap.sh: preflight memory available_gb=63 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
./mnt/1tb_kingston/Tekmerion/tests/test_answer_version.py:164: ResourceWarning: unclosed file <_io.TextIOWrapper name='/tmp/tmpzb9k7vgs/versions.json' mode='r' encoding='UTF-8'>
  registry = json.load(open(self.out))
ResourceWarning: Enable tracemalloc to get the object allocation traceback
..../mnt/1tb_kingston/Tekmerion/tests/test_answer_version.py:183: ResourceWarning: unclosed file <_io.TextIOWrapper name='/tmp/tmp9uk_w528/versions.json' mode='r' encoding='UTF-8'>
  record = json.load(open(self.out))["versions"][0]
ResourceWarning: Enable tracemalloc to get the object allocation traceback
./mnt/1tb_kingston/Tekmerion/tests/test_answer_version.py:191: ResourceWarning: unclosed file <_io.TextIOWrapper name='/tmp/tmpzdwsnonr/verdict.txt' mode='w' encoding='utf-8'>
  open(self.transcript, "w", encoding="utf-8").write("no verdict here\n")
ResourceWarning: Enable tracemalloc to get the object allocation traceback
........../mnt/1tb_kingston/Tekmerion/tests/test_answer_version.py:286: ResourceWarning: unclosed file <_io.TextIOWrapper name='/mnt/1tb_kingston/Tekmerion/research/experiments/xcii548/variant-manifest.json' mode='r' encoding='utf-8'>
  self.doc = json.loads(open(MANIFEST, encoding="utf-8").read())
ResourceWarning: Enable tracemalloc to get the object allocation traceback
..............................extract_sealed_queries: wrote /tmp/tmp0kxf7hhg/queries.json (extracted=0, absent=1, targets=1)
.extract_sealed_queries: wrote /tmp/tmpg4njto4m/queries.json (extracted=1, absent=0, targets=1)
..............................................................................................
----------------------------------------------------------------------
Ran 141 tests in 16.443s

OK
cap.sh: group=726418 rc=0 sampled_group_peak_rss_kb=162836 max_process_vmhwm_kb=235032 elapsed_s=16.501
```

Cap ledger record (verbatim):

```json
{"elapsed_s":16.501,"epoch_s":1797481228,"group":726418,"max_process_vmhwm_kb":235032,"rc":0,"sampled_group_peak_rss_kb":162836}
```

One capped harness session ran (`kernel_sessions=1`, elapsed 16.501 s, max
16.501 s, nonzero_rc 0); no cap fired. The receipt's session footer is generated
by `tools/session_budget.py --ledger .bench/xcii705/sessions.jsonl --receipt`.

## 4. Before/after state checks (no spend, no reserve/targets/ledger change)

Reserve, spent record, witness table, classification and targets/coverage were
not modified (`git diff --stat` on them has empty output; digest values match
the pre-task values recorded at the start and the registry pins them):

```text
$ git --no-pager diff --stat -- research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json research/axis-a/coverage.csv research/sealed/targets.json research/sealed/reserve2/targets.json research/sealed/reserve3/targets.json
$ sha256sum research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json research/axis-a/reserve-shape-witnesses.json research/experiments/xcii678/reserve-classification.json research/sealed/reserve-populations.json
656c65d939f2285dfcbba7e9a5c725376daa4358d5454fbed3d936149dd5105b  research/axis-a/sealed-reserve.json
7cd706d5fec353156ee2b76dba6f8b56a8c9c58ca37d938cb82162ad18fadfe3  research/axis-a/sealed-reserve-spent.json
bc4579d12b08f58bfeec26bc5b272c743c15deb5abad86e60356050ddabc1ebb  research/axis-a/reserve-shape-witnesses.json
f794402082d7676ddf8dce48d1809a2ed17345f4f759057018e1ec17a63d4b2a  research/experiments/xcii678/reserve-classification.json
3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329  research/sealed/reserve-populations.json
```

Registry states `reserve_spent=false`, `spent_this_operation=0`,
`targets_json_modified=false`, `spent_record_modified=false`; the protected
reserve still has 33 remaining ids (task-list sha256
`a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a`) and the
spent record still counts 7 cumulatively spent ids (4 reserve1 + 3 reserve2).
No coverage/ledger counts changed.

## 5. Lint, dashboard and marginal-cost checks

TODO T11.112.3 was marked done with its receipt pointer; the dashboard derived
outputs were regenerated from canonical sources (no coverage/ledger change):

```text
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (23114 bytes), research/dashboard.json (39806 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=34 measured_kernel_sessions=2229 measured_elapsed_s=95686.399 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

Receipt lint (verbatim, with this receipt present):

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

Because this receipt adds a `TEKMERION_HARNESS_SESSIONS` footer, the
marginal-cost receipt counts change after the main commit;
`python3 tools/marginal_cost.py` is rerun and its derived outputs are committed
separately, as in XCII.703/704.

## 6. Changed files

New files:

- `tools/reserve_populations.py`
- `research/sealed/reserve-populations.json`
- `research/sealed/reserve-populations.md`
- `research/decisions/0004-two-protected-evaluation-populations.md`
- `tests/test_reserve_populations.py`
- `research/receipts/xcii705-two-reserve-populations.md` (this receipt)

Modified tracked files: `TODO.md` (T11.112.3 checkbox/done note only),
`research/DASHBOARD.md`, `research/dashboard.json` (tool-generated dashboard
refresh after the TODO change; no coverage count change). Derived
`research/axis-a/marginal-cost.{json,md}` will be committed separately after
the main commit.

No production source, emitter, reserve file, spent record, witness table,
classification, targets file, coverage ledger, historical receipt, or proof
tree was modified.

## 7. Honesty and limits

- **Current protected evaluation state is empty on both spendable arms:** all 33
  remaining reserve ids are assigned Population B because none has a valid
  kernel-checked same-shape witness; A is 0/33, B is 33/33, eligible counts are
  0 and spendable total is 0. No reserve id was spent; no supported id was
  fabricated.
- **Population A cannot report reliability/generalisation evidence today.**
  Selection correctly returns nothing; this is a preregistered design, not a
  positive result.
- **Population B cannot demonstrate mathematical discovery today.** No
  non-benchmark private/development same-shape witness exists for any of the 33
  shapes, and no separate Population B protocol exists; B selection refuses.
  The protocol forbids using the reserve target itself as its witness and
  requires `human_proof_consulted=false`; human proofs were never read for this
  classification.
- **Classification is static from public query statements only** (committed
  XCII.678 classification built from `.bench/problems.json` query strings and
  coverage metadata; no human proof or proof tree accessed). The `.ml`/proof
  roots stayed locked and the exposure log stayed at 0 records.
- **No generalisation overstatement:** the two populations are reported
  separately; A and B rates are never summed, held-out reserve results are
  never conflated with development-corpus results, and session counts are
  capped harness sessions (compile/link/kernel/retry), not just verdict
  attempts. The registry is publicly enumerated (not blind).
- **Witness validation** checks cited checked verdict lines, receipt digests
  and source classes; it does not run a fresh kernel. This task ran no kernel.
- **No network** was used; no OTS stamp was created for this design registry.
  The protocol states the future sequence (hash preregistration, OTS anchor
  before preflight and spend, never edit anchored bytes; any change is a new
  freeze), explicitly avoiding a post-anchor hash change.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=1 elapsed_s=16.501 max_session_s=16.501 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
