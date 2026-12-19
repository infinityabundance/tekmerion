# XCII.751 — T11.118.6 exclude spent and voided ids from eligibility and selection

T11.118.6 (P0). This receipt records the spent-ledger classification and the
corrected v4 eligibility report/selection so a currently spent id (including an
attempt-history spend) is never reported as currently eligible or selected. A
voided attempt restored the target to the active reserve until attempt 2 spent
it again; the live state therefore reports the target as `spent_excluded`, and
the archived pre-attempt-2 snapshot reports it as `voided_but_restored`.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.118.6 (P0)
- Related: `research/receipts/xcii720-cmul-real-witnesses.md` (prior
  `v4_eligible=5` count over the 33-id contract universe),
  `research/receipts/xcii728-reserve3-cold-spend.md` (attempt-1 spend),
  `research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md` (void and
  attempt-2 spend), `AGENTS.md` §4/§7b.
- supersedes: [] (xcii720 is not edited: its bytes are pinned by two witness
  `verdict_receipt_sha256` entries; the correction is recorded here)
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=eb5ce394415ac8087a2a222710a65b39bd411980 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Semantics implemented

`tools/reserve_populations.py` now has `analyze_spent_ledger` /
`current_spent_ids` and `load_ledger_analysis`:

- current spent ids are the keys of the `spent` mapping **union** the targets of
  `attempts` entries whose `status == "spent"` (fail-closed union; an
  attempt-history spend is excluded even if absent from the spent map);
- a target voided with `returned_to_active_reserve: true` is
  `voided_but_restored` only while it is not in the current spent set; once a
  later attempt spends it, it is `spent_excluded` while the void and both
  attempt records stay in history;
- `load_spent` validates active-reserve disjointness against the full current
  spent set, not only the spent map keys;
- `select_population` excludes all current spent ids and requires live
  active-reserve membership; it reports `spent_excluded_ids_sorted` and
  `voided_but_restored_ids_sorted` and never selects a spent id.

`rederive_v4_eligibility` (schema
`tekmerion.reserve-v4-rederivation/v2`) classifies each row over the frozen
33-id v4 contract universe against the live (or snapshotted) active reserve and
spent ledger. `v4_eligible` is now **current** eligibility
(`in_active_reserve` and not `currently_spent`); the structural witness match
is preserved as `v4_witness_eligible`. Rows carry `in_active_reserve`,
`currently_spent`, `spent_excluded`, `voided_but_restored`,
`eligibility_state` and `eligibility_reason`. Top-level lists distinguish
`eligible_in_active_reserve_ids_sorted`, `spent_excluded_ids_sorted`,
`voided_but_restored_ids_sorted`, plus `v4_witness_eligible_ids_sorted`,
`voided_history_ids_sorted`, `current_spent_ids_sorted` and `attempt_history`.
New optional `--spent-snapshot` (and `spent_snapshot=`) supports historical
ledger snapshots paired with `--reserve-snapshot`.

The historical report `research/sealed/reserve-populations-v4-eligibility.json`
is unchanged byte-for-byte (`e57c3c55...`) because attempt 2's anchored
preregistration pins it. The corrected report is a new versioned output
`research/sealed/reserve-populations-v4-eligibility-v2.json`
(`50,779 B`, sha256 `db90feebc70d43863f77a889e905b108df418007cbf6024f161d3a6b0f901f78`).

## 2. Re-run v4 eligibility report (actual output)

```text
$ python3 tools/reserve_populations.py --rederive-v4-report research/sealed/reserve-populations-v4-eligibility-v2.json
wrote research/sealed/reserve-populations-v4-eligibility-v2.json
witnesses_sha256 c36143af32a6d68981954e7260d5c0c7e8c7d84de8752f9efdcb86d2e463ebfe
counts total=33 v4_eligible=4 v4_ineligible=29 v4_witness_eligible=5 eligible_in_active_reserve=4 spent_excluded=1 voided_but_restored=0 v3_eligible_previously=5 still_v4_eligible=4 now_v4_ineligible=1 reserve_spent_this_operation=0
previously_v3_eligible arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT v4_eligible=false state=spent_excluded reason=excluded: currently spent (active spent ledger); witness rule: 1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
previously_v3_eligible arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT v4_eligible=true state=eligible_in_active_reserve reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
previously_v3_eligible x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT v4_eligible=true state=eligible_in_active_reserve reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for constant_multiply_mod
previously_v3_eligible x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT v4_eligible=true state=eligible_in_active_reserve reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for constant_multiply_mod
previously_v3_eligible x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT v4_eligible=true state=eligible_in_active_reserve reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
```

Historical snapshots and live selection (actual output):

```text
$ python3 - <<'PY'
import sys
sys.path.insert(0, 'tools')
import reserve_populations as rp
for label, res, spent in [
    ('live', None, None),
    ('v5_void_restored', 'research/axis-a/sealed-reserve-v5.json', 'research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json'),
    ('v4_post_attempt1', 'research/axis-a/sealed-reserve-v4.json', 'research/axis-a/sealed-reserve-spent-reserve3-attempt1.json'),
]:
    r = rp.rederive_v4_eligibility(reserve_snapshot=res, spent_snapshot=spent)
    c = r['counts']
    print(label, f"total={c['total']} v4_witness_eligible={c['v4_witness_eligible']} v4_eligible={c['v4_eligible']} eligible_in_active_reserve={c['eligible_in_active_reserve']} spent_excluded={c['spent_excluded']} voided_but_restored={c['voided_but_restored']} current_spent={c['currently_spent_total']}")
PY
live total=33 v4_witness_eligible=5 v4_eligible=4 eligible_in_active_reserve=4 spent_excluded=1 voided_but_restored=0 current_spent=8
v5_void_restored total=33 v4_witness_eligible=5 v4_eligible=5 eligible_in_active_reserve=5 spent_excluded=0 voided_but_restored=1 current_spent=7
v4_post_attempt1 total=33 v4_witness_eligible=5 v4_eligible=4 eligible_in_active_reserve=4 spent_excluded=1 voided_but_restored=0 current_spent=8

$ python3 tools/reserve_populations.py --select A --registry research/sealed/reserve-populations-v3.json
population A
registry_sha256 8d55918b8cda419e45e756b6842d715b6e9389e53b421d534eb7f237f9eef08d
cap 4 max_targets 4
assigned_ids_sorted arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT,x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
eligible_ids_sorted arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT,x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
selected_task_ids arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT,x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
spend_permitted true
spended false
spend_statement 4 witness-backed Population A id(s) selected; no spend occurs in select mode and a preregistered run is still required
```

## 3. Tests

- New `tests/test_t11_118_6_spent_eligibility.py` (8 tests): live spent/void/
  attempt-history semantics, archived void-restored snapshot (target active and
  `voided_but_restored`), archived post-attempt-1 snapshot (target
  `spent_excluded`), attempt-spent target without spent-map entry, live
  re-derivation states/counts, deterministic v2 report matching, and historical
  v3 selection never selecting the spent id.
- Two new fixture tests in `tests/test_reserve_populations.py` (10 new tests
  total): spent-map and attempt-history spent exclusion in selection, live
  active-reserve membership, and void-restored target treated as active and
  eligible. Existing v4 re-derivation expectations updated to the current
  semantics; old anchored report sha pinned and unchanged.

```text
$ python3 -m unittest tests.test_t11_118_6_spent_eligibility -v
Ran 8 tests in 0.017s
OK

$ python3 -m unittest tests.test_reserve_populations -v
Ran 21 tests in 0.100s
OK

$ python3 -m unittest tests.test_reserve_populations tests.test_t11_118_6_spent_eligibility tests.test_reserve_scope tests.test_t11_118_5_void_attempt2 tests.test_coverage_frontier
Ran 57 tests in 0.987s
OK
```

## 4. Checks and derived outputs

Actual outputs:

```text
$ python3 tools/reserve_populations.py --check --registry research/sealed/reserve-populations.json
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --check --registry research/sealed/reserve-populations-v2.json
schema tekmerion.reserve-populations/v2
check: OK total=33 assigned_A=3 assigned_B=30 eligible_A=3 eligible_B=0 spendable_total=3 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --check --registry research/sealed/reserve-populations-v3.json
schema tekmerion.reserve-populations/v3
check: OK total=33 assigned_A=5 assigned_B=28 eligible_A=5 eligible_B=0 spendable_total=5 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --check --registry research/sealed/reserve-populations-v4.json
schema tekmerion.reserve-populations/v4
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
$ python3 tools/reserve_v4_metadata.py --check
check: OK contracts and witness v4 metadata match deterministic derivation

$ python3 tools/coverage_frontier.py
coverage_frontier: wrote research/axis-a/coverage-frontier.json research/axis-a/coverage-frontier.md research/axis-a/capability-dependency-graph.json
coverage_frontier: total=898 accepted=279 unsupported=619 classified=619 capabilities=9
coverage_frontier: top_leverage=bound_derivation score=47.238889 direct=614
$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)

$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (39539 bytes), research/dashboard.json (66856 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=60 measured_kernel_sessions=2737 measured_elapsed_s=105424.339 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md

$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0

$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0

$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Blob-size check on the staged files (`git ls-files -s -- <changed> | awk ... |
git cat-file --batch-check='%(objectsize) %(objectname) %(rest)' | sort -rn`):
largest staged blob is the pre-existing `TODO.md` at `2,003,496` B; the new
report is `50,779` B and every changed/new blob is below the `8,388,608` B
limit (`all_under_limit True`).

`tools/coverage_frontier.py` gained the new report path in
`POPULATION_FILES`, so the derived `coverage-frontier.json`/`.md` record the
corrected report alongside the historical one; no coverage count changed
(279/898 accepted, 619 unsupported).

## 5. Scope, limits and honesty

- No reserve target was selected or spent by this task; the active reserve stays
  32 ids (`8341623d...`), the spent ledger stays 8 current spent ids
  (`bedc2b83...`, voids/attempts history retained).
- The old report `research/sealed/reserve-populations-v4-eligibility.json`
  (`e57c3c55...`) and `xcii720-cmul-real-witnesses.md` (`fd98fc5c...`) are
  byte-unchanged; editing xcii720 would invalidate the two cmul witnesses that
  pin its digest, so the correction is recorded only here.
- No proof file, proof tree, `.bench/s2n-bignum/*/proofs`,
  `.bench/ml_files` or `.bench/toplevel-thms/*.ml` was accessed or hashed;
  `research/axis-a/proof-consultations.jsonl` remains 0 lines.
- No `src/**` change, no refreeze, no coverage/admission/synthesis claim.
  T11.118.7+ was not started.
