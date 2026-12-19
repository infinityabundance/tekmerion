# XCII.768 — T11.119.5 (P0) pending-repair ledger for the 33 unbound accepted rows

- **Date:** 2026-12-19
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Task:** T11.119.5 (P0)
- **Related:** `tools/pending_repair_ledger.py`,
  `research/axis-a/self-containment-pending-repair.json`,
  `research/axis-a/self-containment-pending-repair.md`,
  `research/axis-a/answer-self-containment.json`,
  `research/axis-a/self-containment-admission-status.json`,
  `research/axis-a/evidence-refusals.csv`, decisions `0015` and `0016`

Repository state recorded with `sh tools/receipt_state.sh` immediately before
this receipt was added:

```text
base=5ffc03514144e818524c9689b75bf73b4c70a81d branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Summary

- **New deterministic pending-repair ledger tool and report.**
  `tools/pending_repair_ledger.py` (stdlib only, offline) derives the 33
  pending-repair rows from the committed `official_accepted` rows in
  `research/axis-a/coverage.csv`, the committed scanner report
  `research/axis-a/answer-self-containment.json` plus a live scan of every
  pending `answer.fed`/`statement.txt`, the committed strict status report, the
  committed helper metadata in `research/axis-a/evidence-refusals.csv`, and a
  read-only source scan of `src/tools/emit.rs` and `src/tools/shift_ir.rs`.
  It generates `research/axis-a/self-containment-pending-repair.json` and
  `.md` deterministically via `--write`/`--check`.
- **Derived shape matches the committed audit and fails closed on disagreement.**
  The ledger asserts **33 pending rows**, **12 distinct unbound identifiers**,
  **37 occurrences**, **`mmlemma` 3 rows** and **`swlemma` 5 rows**; any
  disagreement among coverage, scanner report, live scan, answer hashes/sizes,
  strict status report, evidence-refusals manifest, allowlist or summary fails
  closed with exit code 2.
- **Per-row ledger fields.** Every row records task/arch/base/theorem, answer
  path/bytes/sha256, query path/sha256, unbound identifiers with occurrences and
  all stripped-code line numbers, `strict_status = pending_repair_unbound`,
  `strict_admission_eligible = false`, `pending_repair = true`,
  `repair_status = pending_repair`, evidence/receipt references, and required
  template changes with exact source file, symbol, declaration span and
  template occurrence lines. Candidate emitter origins and known history are
  recorded; no answer body is copied into the report.
- **Repair planner and raw-edit refusal.** The report includes the sanctioned
  workflow (emitter/template change -> sanctioned regeneration -> official
  evaluator and dependency-closed/sealed replay/admission -> sanctioned
  evidence/coverage update), the exact blocker list, shared template/name
  groups, and a dry-run plan that verifies coverage.csv and all 33 answer hashes
  are unchanged. `refuse_raw_mutation`, `verify_dry_run_plan` and
  `require_sanctioned_repair` refuse raw mutations and unsanctioned
  repaired/self-contained transitions.
- **Shared groups.** Derived name groups include `mmlemma` 3 rows, `swlemma` 5
  rows, `BIGNUM_FROMBEBYTES_4_CORRECT` 4, `BIGNUM_FROMBEBYTES_6_CORRECT` 4,
  `BIGNUM_FROMLEBYTES_4_CORRECT` 4, `BIGNUM_FROMLEBYTES_6_CORRECT` 4,
  `BIGNUM_FROM_MEMORY_LT_P521` 2, `WORD_NEGMODINV_SEED_LEMMA_16` 2, `lemma1` 2,
  `lemma2` 1, `p256k1redlemma` 2, `ADK_36_TAC` 1. The shared template groups
  include the 16-row `byte_order_derive` group, 3 single-row ARM p384
  `mmlemma` template groups, 5 single-row x86 p384 `swlemma` template groups,
  and the 1-row `shift_small_shr_tactic` group carrying both `lemma1` and
  `lemma2`.
- **Honest blocker.** The templates are ported from earlier consulted-proof
  work; all helpers are classified `forbidden/target-local` in
  `research/axis-a/evidence-refusals.csv` (receipt XCII.364 §10, decision
  0015). Actual repair requires a `src/**` emitter/template change under the
  identity/refreeze protocol plus a fresh emission, official evaluator,
  dependency-closed/sealed replay and sanctioned admission. That regeneration
  was not performed in this pure-Python task, and no repair is faked.
- **No raw edits and no coverage change.** `research/axis-a/coverage.csv`,
  `research/axis-a/coverage-summary.json`, evidence ledgers, the scanner/status
  reports and every `answer.fed`/`statement.txt` were not modified; the
  official ledger remains **279/898** and the 33 rows remain marked pending
  repair.

## 2. Files created (bytes + actual SHA-256)

| File | Change | Bytes | SHA-256 |
|---|---|---:|---|
| `tools/pending_repair_ledger.py` | created | 79,967 | `46d4731c8705da25b089904e95f688f383b538c85e986f8dd9f279d120e5b015` |
| `tests/test_pending_repair_ledger.py` | created | 21,310 | `ade264179c89ec7b640487c60ede1543bbaa7b8e0b609f972ae746e0a9774361` |
| `research/axis-a/self-containment-pending-repair.json` | created via tool | 248,930 | `bdb8a216074a868e163ee7f655da1360432baa6ec903c5fc9bf9200ade880be3` |
| `research/axis-a/self-containment-pending-repair.md` | created via tool | 52,135 | `105fdba707a64c2dff38cd04c64b1dcd37f06c351866b8ae6f98bfb57eda151d` |
| `research/receipts/xcii768-self-containment-pending-repair-ledger.md` | created | (this file) | (this file) |

This receipt is the only additional path not in the table (a file cannot contain
its own digest). No existing tracked file was modified; `TODO.md` is owned by
the orchestrator and was not touched. The tool ran `git status`-read-only-style
checks only through the repository; no git commit/push/reset/checkout/branch/tag
or merge was run by this task.

## 3. Command outputs (verbatim)

Pending-repair report write and check:

```text
$ python3 tools/pending_repair_ledger.py --write
pending_repair_ledger: wrote research/axis-a/self-containment-pending-repair.json (248930 bytes), research/axis-a/self-containment-pending-repair.md (52135 bytes); pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=279/898
rc=0

$ python3 tools/pending_repair_ledger.py --check
pending_repair_ledger: OK pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=279/898 dry_run_unchanged=true
rc=0
```

Targeted ledger tests:

```text
$ python3 -m unittest tests.test_pending_repair_ledger -v
test_deterministic_write_check_and_drift (tests.test_pending_repair_ledger.PendingRepairLedgerTests.test_deterministic_write_check_and_drift) ... ok
test_exact_counts_and_shared_name_groups (tests.test_pending_repair_ledger.PendingRepairLedgerTests.test_exact_counts_and_shared_name_groups) ... ok
test_mismatch_and_missing_inputs_fail_closed (tests.test_pending_repair_ledger.PendingRepairLedgerTests.test_mismatch_and_missing_inputs_fail_closed) ... ok
test_no_mutation_of_coverage_evidence_answer_inputs (tests.test_pending_repair_ledger.PendingRepairLedgerTests.test_no_mutation_of_coverage_evidence_answer_inputs) ... ok
test_per_row_required_fields_and_ineligibility (tests.test_pending_repair_ledger.PendingRepairLedgerTests.test_per_row_required_fields_and_ineligibility) ... ok
test_raw_edit_refusal_and_dry_run_hash_guard (tests.test_pending_repair_ledger.PendingRepairLedgerTests.test_raw_edit_refusal_and_dry_run_hash_guard) ... ok
test_repair_groups_and_provenance_mapping (tests.test_pending_repair_ledger.PendingRepairLedgerTests.test_repair_groups_and_provenance_mapping) ... ok

----------------------------------------------------------------------
Ran 7 tests in 3.441s

OK
rc=0
```

Existing self-containment tests (regression):

```text
$ python3 -m unittest tests.test_answer_self_containment tests.test_self_containment_admission tests.test_self_containment_status -v
... (23 tests) ...
----------------------------------------------------------------------
Ran 23 tests in 18.625s

OK
```

Required checks:

```text
$ python3 tools/answer_self_containment.py --check
answer_self_containment: OK accepted=279 self_contained=246 unbound_rows=33 distinct_unbound=12
rc=0

$ python3 tools/self_containment_status.py --check
self_containment_status: OK official_accepted=279 self_contained_accepted=246 pending_repair_unbound=33 strict_headline='246 self-contained accepted + 33 pending repair'
rc=0

$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0

$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=10 measured_receipts=63 measured_kernel_sessions=2795 measured_elapsed_s=106201.075 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
rc=0

$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
rc=0

$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc=0
```

Proof exposure status (no proof file opened or listed):

```text
$ python3 tools/proof_access.py status
{
  "content_read": false,
  "counts": {
    "dirs": 7,
    "files": 1393
  },
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
  ...
}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Blob-size check (hard limit 8,388,608 bytes):

```text
248930 research/axis-a/self-containment-pending-repair.json limit 8388608 ok 1
79967 tools/pending_repair_ledger.py limit 8388608 ok 1
52135 research/axis-a/self-containment-pending-repair.md limit 8388608 ok 1
21310 tests/test_pending_repair_ledger.py limit 8388608 ok 1
```

## 4. Honest limits

- **No raw answer or ledger edit.** All 33 pending rows remain
  `official_accepted` in `research/axis-a/coverage.csv` and official coverage
  remains **279/898**; the pending-repair ledger reports them as
  `pending_repair_unbound` with `strict_admission_eligible=false` and
  `repair_status=pending_repair`. No coverage cell, evidence ledger,
  `answer.fed` or `statement.txt` was modified.
- **No fake repair.** The report is a ledger, group/provenance map and
  sanctioned repair plan only. The blockers are explicit: the emitter/template
  sources are ported from consulted-proof work (helpers classified
  `forbidden/target-local`), changing `src/tools/emit.rs` or
  `src/tools/shift_ir.rs` requires the identity/refreeze protocol and a fresh
  emission, and regeneration requires the official evaluator plus
  dependency-closed/sealed replay and sanctioned admission. None of those
  commands was run here.
- **Provenance scope.** Candidate template lines come from a read-only scan of
  current `src/tools/emit.rs` and `src/tools/shift_ir.rs`. Known initial
  emitter commit/lines for `mmlemma`/`swlemma` are cited from committed receipt
  XCII.747 and decision 0015. Upstream defining-file/commit metadata comes from
  committed `research/axis-a/evidence-refusals.csv`; those proof files were not
  read, and the report records that explicitly. Other identifiers' initial
  emitter-introduction commits are not traced in existing receipts and are
  recorded as such.
- **Pure Python.** The tool uses only the Python standard library and the
  committed Python scanner module; no HOL, cargo, OCaml, kernel or network
  operation was run. Available memory was 84 GiB at task start and no heavy
  capped command was needed.
- **No commit/push.** The four new files and this receipt are left in the
  working tree for the orchestrator to commit and push to `staging`.
