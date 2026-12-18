# XCII.726 — Refresh XCII.708 report for current committed `emit.rs`

T11.117.1 (P0).  This receipt records the fix of the failing
`tests.test_xcii708_report` by refreshing the committed deterministic XCII.708
report (`research/experiments/xcii708/report.{json,md}`) through its sanctioned
generator (`research/experiments/xcii708/report.py`).  The report was stale
against the current committed `src/tools/emit.rs` (changed by T11.115.3
commit `1cf8a206`).  Only the audit-measured `emit.rs` line/byte counts changed;
all measured scaling, preloaded-image, prototype, proof-block and boundary
fields are unchanged.  No test was weakened or deleted, no frozen number was
hand-edited, and no `src/**` file changed.  No coverage, reserve, synthesis or
kernel-proof claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, refresh commit `6f254a38`
  (`6f254a38a01359ef43f584abb5e69ffb76717778`)
- supersedes: []
- superseded_by: null
- Task: T11.117.1 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.117.1,
  `research/receipts/xcii708-rsa-compact-certificate-plan.md`,
  decision `0006-compact-certificates-and-module-boundary.md`,
  `tools/arith_boundary.py` / `tools/arith_boundary_baseline.json`

Repository state line generated with `tools/receipt_state.sh` after the refresh
commit and before this receipt was added:

```text
base=6f254a38a01359ef43f584abb5e69ffb76717778 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Failure cause and exact refresh diff

`python3 -m unittest tests.test_xcii708_report -v` failed only
`test_report_reproduces_deterministically`: `report.py --check` reported
`MISMATCH` for `report.json` and `report.md`.  The generator recomputes the
`arith_boundary` section from the current committed `src/tools/emit.rs`; that
file changed after the last report render (last report commit `e426bc76`;
`emit.rs` changed in `1cf8a206` with +43/-43 lines in the emitter diff).  The
committed report still carried the older `emit.rs` size while the current
emitter has 44,844 lines / 2,036,693 bytes.

The freshly rendered report differs only in those two measured counts:

```text
 research/experiments/xcii708/report.json | 4 ++--
 research/experiments/xcii708/report.md   | 2 +-
 2 files changed, 3 insertions(+), 3 deletions(-)
```

```diff
--- a/research/experiments/xcii708/report.json
+++ b/research/experiments/xcii708/report.json
@@ -84,8 +84,8 @@
     "emit": {
-      "bytes": 2035782,
-      "lines": 44823,
+      "bytes": 2036693,
+      "lines": 44844,
       "macro_rules": 0,
       "path": "src/tools/emit.rs",
       "proof_string_blocks": 82,
--- a/research/experiments/xcii708/report.md
+++ b/research/experiments/xcii708/report.md
@@ -82,7 +82,7 @@
-`src/tools/emit.rs`: lines `44823`, bytes `2035782`, raw string blocks `211` (`446107` B), opaque proof-string blocks `82` (`385893` B), `macro_rules!` `0`.
+`src/tools/emit.rs`: lines `44844`, bytes `2036693`, raw string blocks `211` (`446107` B), opaque proof-string blocks `82` (`385893` B), `macro_rules!` `0`.
```

Raw blocks (`211` / `446,107` B), opaque proof-string blocks (`82` /
`385,893` B) and `macro_rules!` (`0`) are unchanged, and
`tools/arith_boundary.py --check` reports `check=ok` with `refusals=0`
(`delta_lines=487 delta_bytes=19323` vs the amended baseline).  No other
section of the report changed.

## 2. Sanctioned refresh and verification

The report was regenerated with the sanctioned generator (not hand-edited) and
then checked:

```console
$ python3 research/experiments/xcii708/report.py
report: wrote /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
$ python3 research/experiments/xcii708/report.py --check
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
```

Focused test (actual output):

```console
$ python3 -m unittest tests.test_xcii708_report -v
test_boundary_audit_is_clean (tests.test_xcii708_report.Xcii708ReportTests.test_boundary_audit_is_clean) ... ok
test_measured_scaling_values_match_xcii695 (tests.test_xcii708_report.Xcii708ReportTests.test_measured_scaling_values_match_xcii695) ... ok
test_no_invented_rsa_memory_claim (tests.test_xcii708_report.Xcii708ReportTests.test_no_invented_rsa_memory_claim) ... ok
test_preloaded_image_is_wall_time_only (tests.test_xcii708_report.Xcii708ReportTests.test_preloaded_image_is_wall_time_only) ... ok
test_prototype_counts_and_scope (tests.test_xcii708_report.Xcii708ReportTests.test_prototype_counts_and_scope) ... ok
test_report_reproduces_deterministically (tests.test_xcii708_report.Xcii708ReportTests.test_report_reproduces_deterministically) ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.647s

OK
```

Resource record before the heavy run (`free -g`, `df -h .`; 66 GB available ≥
3 × 16 GB = 48 GB preflight, 102 GB disk free):

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          58          15           0          48          66
Swap:           125           4         121
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  102G  92% /mnt/1tb_kingston
```

Full Python suite, one heavy process through the capped wrapper with a session
ledger (rc=0):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11_117_1/sessions.jsonl tools/cap.sh --timeout 1200 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
cap.sh: preflight memory available_gb=66 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
...
Ran 250 tests in 26.301s

OK (skipped=1)
...
cap.sh: group=997260 rc=0 sampled_group_peak_rss_kb=229748 max_process_vmhwm_kb=239876 elapsed_s=26.386
```

Ledger record:

```json
{"elapsed_s":26.386,"epoch_s":1797608690,"group":997260,"max_process_vmhwm_kb":239876,"rc":0,"sampled_group_peak_rss_kb":229748}
```

`tests.test_xcii708_report` passes 6/6; full suite has 0 failures (1 skipped)
and rc=0 under the 16G cap.  No cap fired; `.bench/` artefacts remain
git-ignored.

## 3. Files changed

Refresh commit `6f254a38` (only these two files):

| path | change | sha256 |
|---|---|---|
| `research/experiments/xcii708/report.json` | refreshed deterministic report (`emit` lines/bytes) | `64c9a98ab5b313ee53ed2deda1f24a14b171e4e0034ead47c0452b527e0d63b9` |
| `research/experiments/xcii708/report.md` | refreshed deterministic report (`emit` lines/bytes) | `b4c3a58bc7565ad0b606459f11427a33ede380f8ce3b8c11bb195ac5af727838` |

Receipt commit (this receipt, TODO, and derived dashboard, with the marginal
cost refreshed in a follow-up commit per the repository convention):

| path | change |
|---|---|
| `research/receipts/xcii726-xcii708-report-refresh.md` | this receipt |
| `TODO.md` | T11.117.1 marked done with evidence note |
| `research/DASHBOARD.md`, `research/dashboard.json` | derived dashboard refresh from canonical sources |
| `research/axis-a/marginal-cost.json`, `research/axis-a/marginal-cost.md` | separate follow-up marginal-cost refresh commit |

No `src/**` file changed (no refreeze/identity protocol triggered):

```console
$ git --no-pager diff --name-only 64d63b26 6f254a38 -- src | wc -l
0
```

No test file was modified, no frozen number was hand-edited, and no unrelated
code or data was touched.

## 4. Verification of derived metadata (pre-commit)

Receipt lint and dashboard check on the working tree after updating TODO and
regenerating the dashboard:

```console
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

The marginal-cost refresh is a separate follow-up commit after this receipt
commit (same convention as XCII.721/XCII.724/XCII.725), then
`python3 tools/marginal_cost.py --check` is re-run.

Blob-size check over the paths added or modified by this task (limit
8,388,608 bytes; all far below the limit):

```console
$ git ls-files -s -- TODO.md research/DASHBOARD.md research/dashboard.json research/receipts/xcii726-xcii708-report-refresh.md | awk '{print $2}' | git cat-file --batch-check='%(objectsize) %(objectname)' | sort -rn
1959938 fc5fc59d16c9dfbdb25e3bb82fc2fc91d8da31a4
66696 32f3b86f80242aef5c7d912f8156a2ba2a8dfa43
41161 f91713999a72a5bd4c6a740dc2729db186d14f7f
9541 6c0a8c9bc44449e30b18c318c7aad7f404c3a0ad
```

Largest blob `TODO.md` 1,959,938 B < 8,388,608 B; the refreshed report blobs
are 19,633 B (`report.json`) and 6,253 B (`report.md`), also far below the
limit.

## 5. Proof exposure and limits

- No proof file path (`.bench/s2n-bignum/*/proofs`, `.bench/ml_files`,
  `.bench/toplevel-thms/*.ml`) was read, written or listed; no HOL/kernel
  proof ran.
- `research/axis-a/proof-consultations.jsonl` remains 0 lines.
- This is a deterministic documentation/report refresh only: it fixes the
  stale `emit.rs` line/byte audit values in the XCII.708 report so the
  committed report reproduces from current committed inputs.  It adds no new
  measurement, no proof, no coverage/admission/reserve claim, and no engine
  change.
- The pre-existing dashboard drift at base commit `64d63b26` (dashboard out of
  date relative to canonical `TODO.md`) was resolved by the sanctioned
  `tools/research_dashboard.py` regeneration; the refresh content is derived
  solely from canonical repository sources.
- No reserve work was started; T11.117.2+ remain untouched.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=1 elapsed_s=26.386 max_session_s=26.386 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
