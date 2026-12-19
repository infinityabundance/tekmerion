# XCII.767 — T11.119.4 (P0) strict self-containment gate applied to all existing admitted rows

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.119.4 (P0)
- Related: `research/axis-a/answer-self-containment.json`,
  `research/axis-a/self-containment-admission-status.json`,
  `tools/self_containment_status.py`, `tools/evidence_dimensions.py`
  (existing-row status hook), decisions `0015` and `0016`

Repository state recorded with `sh tools/receipt_state.sh` before this receipt
was added:

```text
base=5a8beaae8bad5e6db44f423c88158d63658b5c2a branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Summary

- **New sanctioned strict status tool and gate.** `tools/self_containment_status.py`
  (stdlib only) derives the per-row strict status of all **279** `official_accepted`
  rows in `research/axis-a/coverage.csv` from the committed
  `research/axis-a/answer-self-containment.json` report and committed scanner
  allowlist, and fails closed on missing rows, unclassified rows, summary/row
  disagreement, coverage/allowlist hash drift, or class-count disagreement.
- **Headline.** Official ledger remains **279/898** (no coverage cell edited);
  strict self-containment admission status is
  **246 self-contained accepted + 33 pending repair** (12 distinct unbound
  identifiers, 37 occurrences). Per-row `strict_admission_eligible` is `true`
  for 246 rows and `false` for the 33 pending-repair rows.
- **Gate applies to existing rows.** `require_self_contained(row, ...)` refuses
  pending-repair rows for strict admission/authoritative evidence; existing
  admitted rows are not exempt. Eligibility is derived only from a clean
  `self_contained` status with zero unbound identifiers; no derivation path
  marks an unbound row eligible, and the gate defensively re-checks status,
  classification, eligibility, pending flag, unbound list and count.
- **Evidence-dimensions hook.** `tools/evidence_dimensions.py` now also consults
  the committed strict status for existing accepted tasks in
  `_self_containment_problems`; a task classified pending repair cannot pass
  strict admission even if its bytes were later altered to look self-contained
  (unknown/new tasks remain governed by the live scanner). Official coverage/
  evidence ledger cells were not changed.
- **Derived reporting.** `tools/research_dashboard.py` derives
  `strict_self_containment` from the committed status report and writes the
  strict headline into `research/dashboard.json`, `research/DASHBOARD.md` and the
  generated block in `research/CLAIMS.md` alongside official 279/898;
  `README.md` and `SOUNDNESS.md` current-state wording now states the official
  ledger 279/898, strict 246 self-contained accepted + 33 pending repair
  (12 distinct unbound identifiers, 37 occurrences), and that the fail-closed
  gate applies to existing rows and unbound rows cannot pass strict admission.
  Current-state attempt wording also records the XCII.766 attempt-2
  re-execution after resource fault outcome `capped` at the 6G cgroup RSS cap.
- **Limits.** No coverage/evidence cell was edited, so official coverage stays
  279/898; the 33 pending-repair rows remain in the ledger pending repair/removal
  review; no proof, `.bench` proof file, human-proof or network resource was
  read; pure Python only.

## 2. Files created / modified (bytes + actual SHA-256)

| File | Change | Bytes | SHA-256 |
|---|---|---:|---|
| `tools/self_containment_status.py` | created | 22,461 | `260f6894de202b63328b5a88b9d0b740e1df083c3a0fae5e7db9dff9f082dca3` |
| `tests/test_self_containment_status.py` | created | 14,034 | `fe6b30c9d5b271058cb77ae8beee0c7c0cf81278ada347fb447e7c6973e4c98a` |
| `research/axis-a/self-containment-admission-status.json` | created | 165,427 | `98a4d838d33a3e0faa34ad40087c45775bf810086192822e3731bd6a35b01fa0` |
| `research/axis-a/self-containment-admission-status.md` | created | 54,684 | `ef4837963058d0690ba173948f8b1bec093efd1fed0083f9ac56278a57483761` |
| `tools/evidence_dimensions.py` | modified | 407,616 | `facfab1e2425499e1117d1fdb653fff2711c355df8ead6c71f5dbf329e3b4016` |
| `tools/research_dashboard.py` | modified | 71,337 | `e5a6970ef1c323ee4739d2bcac0530eac31ac5fe5850b30a0221b3476a0f451b` |
| `tools/test_research_dashboard.py` | modified | 14,184 | `f5e1afcd7a614a51f37959367d7be2f54ada09b2496e557bf0cd18aea404c964` |
| `research/DASHBOARD.md` | regenerated via tool | 40,139 | `7e677734641b0ba2a99e9d1dc62abb8716662943573ce113d95f0a43ed866c1d` |
| `research/dashboard.json` | regenerated via tool | 68,755 | `390ea34d2ab4d7bca61768a136f94da58c831eb9da42e2f276881cc75756a3a0` |
| `research/CLAIMS.md` | generated block + current prose | 54,601 | `089c0163487a801dfbb3b0429a42d9dbb08c94dace3cc7db05ba7e56bf1284fe` |
| `README.md` | current-state wording | 118,214 | `309c3c654a77b6db496c17cdbe98878dde4131e7dce89a937f02f03372f5f3d0` |
| `SOUNDNESS.md` | current-state wording | 20,240 | `c4ac45cf1fdfb64c4f64a5ac2f740852bb37503b3531f36cfc96ef35fc34b52c` |

This receipt file itself is the only additional path not in the table (a file
cannot contain its own digest). `research/axis-a/coverage.csv`,
`research/axis-a/coverage-summary.json`, `research/axis-a/evidence-dimensions.csv`,
`research/axis-a/evidence-record-completeness.json` and
`research/axis-a/answer-self-containment.json` were not modified.

## 3. Command outputs (verbatim)

```text
$ python3 tools/self_containment_status.py --write
self_containment_status: wrote research/axis-a/self-containment-admission-status.json (165427 bytes), research/axis-a/self-containment-admission-status.md (54684 bytes); official_accepted=279 self_contained_accepted=246 pending_repair_unbound=33 strict_headline='246 self-contained accepted + 33 pending repair'
rc=0

$ python3 tools/self_containment_status.py --check
self_containment_status: OK official_accepted=279 self_contained_accepted=246 pending_repair_unbound=33 strict_headline='246 self-contained accepted + 33 pending repair'
rc=0

$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (40139 bytes), research/dashboard.json (68755 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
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

### Tests

```text
$ python3 -m unittest tests.test_self_containment_status -v
Ran 8 tests in 0.619s
OK
rc=0

$ python3 tools/test_research_dashboard.py -v
Ran 12 tests in 4.147s
OK
rc=0

$ python3 -m unittest tests.test_answer_self_containment tests.test_self_containment_admission -v
Ran 15 tests in 18.022s
OK
rc=0

$ python3 -m unittest tests.test_current_evidence_certificate_join -v
Ran 5 tests in 0.004s
OK
rc=0
```

### Proof exposure status

```text
$ python3 tools/proof_access.py status
{"counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true}
exposure_log_lines=0
```

### Blob-size check (hard limit 8,388,608 bytes)

```text
largest (407616, 'tools/evidence_dimensions.py') limit 8388608 ok True
```

All created and modified paths are below 8,388,608 bytes; the largest is
`tools/evidence_dimensions.py` at 407,616 bytes.

## 4. Honest limits

- **No coverage edit.** The official coverage ledger stays **279/898**; the 33
  pending-repair rows remain `official_accepted` in `coverage.csv` pending
  repair/removal review, and the strict dimension reports them as ineligible.
- **Strict status is derived from committed inputs.** `self_containment_status.py`
  reads the committed scanner report, coverage ledger and allowlist; it does not
  re-run the scanner. `tools/answer_self_containment.py --check` independently
  passed with the same 279 / 246 / 33 counts.
- **Gate scope.** `require_self_contained` is a row-level gate over the derived
  status row; the evidence-dimensions hook adds the committed-status refusal to
  strict admission for existing tasks while the live byte scanner continues to
  govern new/task byte pairs.
- **No proof access.** No proof file, `.bench` proof file, human proof, kernel,
  cargo, OCaml or network operation was used; the proof exposure log stays at
  0 lines and the tree stays locked.
- **No commit/push performed by this work.** The working tree changes are left
  for the orchestrator to commit and push to `staging`.
