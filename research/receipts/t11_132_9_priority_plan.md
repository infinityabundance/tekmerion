# T11.132.9 — Updated priority plan and measured baseline

- **Task:** T11.132.9 (P1) convert Rust-consolidation leverage into formal
  soundness and coverage progress without opening another major research axis.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `db312e93af6b5778a7baff6befc1cce2f6920f04`.
- **Changes:** prepared for orchestrator verification and publication.
- **Protected paths:** no protected proof/answer path was opened, listed,
  edited or modified; `research/axis-a/proof-consultations.jsonl` remains 0
  lines.

## 1. Measured baseline (unchanged by consolidation)

The baseline is read from the committed `research/DASHBOARD.md` (regenerated
consistently by the native `research_dashboard` tool; no count below is
hand-derived):

| metric | measured value | committed source |
| --- | --- | --- |
| Ledger accepted coverage (Counter 1) | 279 / 898 (31.07%) | `research/DASHBOARD.md`; `research/axis-a/coverage-summary.json`; `research/axis-a/coverage.csv` |
| Strict self-containment admission (existing rows) | 246 self-contained accepted + 33 pending repair | `research/DASHBOARD.md`; `research/axis-a/self-containment-admission-status.json` |
| Post-lock clean-provenance self-contained accepted | 1 (`x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT`) | `research/DASHBOARD.md`; `research/axis-a/clean-provenance-status.json` |
| Unsupported tasks | 619 | `research/DASHBOARD.md`; `research/axis-a/coverage-summary.json` |
| Accepted by architecture | ARM 128 / 463; x86 151 / 435 | `research/DASHBOARD.md`; `research/axis-a/coverage-summary.json` |

The native `doctrine_progress --root . --check` output independently reports
`accepted=279/898 ... strict_self_contained=246 pending_repair=33
clean_provenance=1` (captured in `research/receipts/t11_131_closure.md` and
`research/receipts/t11_131_9_oracle_closure_and_suite_fixes.md`). No coverage
or admission cell changed in this task: this is a planning and blocker-
reconciliation record, not a new mathematical result.

## 2. Resolved T11.131 blockers

The previous T11.132.9 progress listed four active blockers: 55 pending Python
test files, 11 existing Rust tests still spawning `python3`, 16 inline-Python
exceptions (T11.131.8), and unresolved branch-19 binary atoms exceeding the
split limit of 4 (T11.127.1). The first three are resolved by the closed
T11.131.8 and T11.131.9 work:

- Inventory/acceptance reconciliation: 322 rows, 29 ported (12 primary frozen
  reference oracles + 17 frozen support modules), 293 retired, pending 0.
  `port_inventory --check` and `port_acceptance --check` pass
  (`research/receipts/t11_131_closure.md`).
- Python runtime gate: `python_runtime_gate --root . --list-exceptions`
  reports `files=65 lines=11885 exceptions=0`
  (`research/receipts/t11_131_closure.md`).
- Deletion and frozen-oracle closure: 293 non-frozen Python files retired in
  `research/rust-port-deletions.json` / `.md` (content digest
  `f19386af6ddd1258b6c4e7242ac030c1577686f0b94bde4257fe95265a9ef014`); 29
  frozen reference files retained byte-identically in
  `research/rust-oracle-manifest.json`; freeze verification
  `ORACLE_PARITY_FREEZE_OK ... oracles=29 bytes=1687612`
  (`research/receipts/t11_131_9_oracle_closure_and_suite_fixes.md`,
  `research/receipts/t11_131_closure.md`).
- Verification gates: the 47-case recorded-input replay passed 47/47 with 0
  mismatches; the full capped offline Rust suite reported 4361 passed, 0
  failed, 9 ignored (cited from the committed
  `research/receipts/t11_131_9_oracle_closure_and_suite_fixes.md`; not re-run
  in this task); `schema_conformance` reports 52 schemas ok, 0 breaking
  changes (`research/receipts/t11_131_closure.md`).
- Branch-19 offline elimination: T11.135.1 joint binary elimination reaches 0
  bad binary atoms and a divisible constant in every active select-flag split
  case on branch 53, branch 19 and run7, while full modular closure remains
  open because synthetic quotient/remainder atoms remain
  (`research/receipts/t11_135_1-root-elimination.md`, decision 0033).

## 3. Exact remaining blockers and next priority order

1. **T11.135.1 (P0) root/per-split elimination for development
   `tomont_p384` — immediate blocker.** The cap/basis-filter WIP fix is
   committed at `5611422e` (decision 0033: filtered basis admission and
   `fwd_elim_max_added` 32 -> 64). The branch-33 development run recorded in
   `research/receipts/t11_135_1-measurements/branch33_fix_run1_exception.txt`
   ended with the exact failure:

   ```text
   ANSWER_EXCEPTION: Failure("FWD_UNCERTIFIABLE_ATOM: 1 of 1 residual quotient atoms not decidable to 0/1; atoms: &(val sum_s160); first: FWD_UNCERTIFIABLE_ATOM: target is not certified binary (range 4294967295..4294967296)")
   ```

   The same run's diagnosis in
   `research/receipts/t11_135_1-measurements/branch33_fix_dev_run.out` records
   `tree_counters=outer_branches=33 branch_completions=32 split_nodes=41
   max_binary_atoms_per_branch=34`, `verdict_checked=False run_rc=5`; the WIP
   selftest in `branch33_fix_selftest.out` records `checks=285 failures=0`.
   The full `research/receipts/t11_135_1-branch33-fix.md` receipt does not
   exist yet; it remains to be completed and orchestrator re-verification is
   pending. No kernel verdict is claimed.
2. **T11.129 (P0/P1) AI consumer capabilities and service-contract
   extensions**, then the remaining TODO queue. The open T11.129 items in
   `TODO.md` are `T11.129.1`–`T11.129.9` (P0: `.1`, `.2`, `.3`, `.4`, `.5`,
   `.6`, `.9`; P1: `.7`, `.8`). After T11.129, the remaining active queue
   includes `T11.135.4` (P1 branch-tree ETA), `T11.135.5` (P1 preemption
   differential tests and cross-platform honesty), the in-progress
   `T11.134.14` (P0 branch-53 experiment), and the open T11.127/T11.128 and
   earlier review-intake items recorded in `TODO.md`.

Next priority order: **T11.135.1** (development `tomont_p384` closure and
`t11_135_1-branch33-fix` receipt) -> **T11.129** (AI consumer capabilities)
-> remaining TODO queue. No new research axis is opened by this plan.
