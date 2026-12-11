# XCII.497 — reconcile the pre-existing evidence inconsistencies (T11.89.18 follow-up)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (checked out; nothing committed or pushed)
- **HEAD at start:** `bab6f1e` (`T11.89.18: make supersession machine-readable`)
- **Date:** 2026-12-11
- **Status of this document:** receipt for a development-tool reconciliation. No
  `src/**`, `Cargo.toml`, `README`/`CHANGELOG`/`TODO`, frozen file or evidence
  byte was edited; no historical failure event was deleted; no core digest was
  edited to force a pass.

> **Method.** Python stdlib only. No network, no `cargo`, no HOL. The failure
> store was exercised through its shipped CLI and via `seed_real` in a temporary
> directory. The claim was assessed through the shipped
> `tools/claim_assessment.py` and through the API's `claim.assess`.

---

## 1. Boundary

Changed files (all allowed):

- `dev/failure_store/store.py`
- `dev/test_failure_store.py`
- `dev/test_tekmerion_api.py`
- `research/assessments/claims/x86-bignum-madd-checked.claim.json`
  (single role digest re-bound)
- `research/receipts/xcii497-reconcile-evidence.md` (this file)

`research/failures/**` was **not** touched: the committed events, diagnoses,
links, negative knowledge and `index.json` are unchanged.

---

## 2. Counts are now derived

The committed store is the authority for how many records exist. The tests read
`research/failures/index.json` and compare the API results and `seed_real`
totals against it instead of hardcoding `8`/`6`/`9`.

Committed index (unchanged):

```
events=10 diagnoses=11 links=7 negative=3
links_established=5 links_hypothesis=2
negative_knowledge=3 certified_impossibilities=0 empirical_strategy_failures=3
```

`seed_real` previously rebuilt only 26 of the 31 committed records; it did not
reproduce the two events, two diagnoses and one link added by `1796795`
(`T11.88.6`). `seed_real` now reconstructs all five from their receipts
(`xcii464`, `xcii474`, `xcii482`) so the rebuilt store equals the committed tree
(`added=31`, `index == committed index`).

The expected record total is derived:

```python
expected_records = sum(
    committed_counts[key]
    for key in ("events", "diagnoses", "links", "negative_knowledge")
)  # 10 + 11 + 7 + 3 = 31
```

The withholding test now asserts the current committed state explicitly and
names it in the failure message:

```python
expected_status = "defined-with-pilot-records"
# records == 12, accepted == 12, validator ok/exit 0
```

---

## 3. Claim state: ESTABLISHED (re-bound), with the reason

The construction record changed after the claim was last written:

- Claim last written: `9615203` (`T11.83: add typed claim assessment and residuals`).
- Construction record last changed: `b8a244f`
  (`T11.86.4: rebind the census and record current ARM adjudication`), which
  replaced the historical `observation-refusal` evidence entry with the current
  bound observation and moved `recomputation.recomputed_at` to 2026-12-11.

The claim had bound `dc6b2684…`; the current record hashes to `ea8c849a…`. The
record itself is complete and valid under the shipped authority:
`tools/evidence_dimensions.py --check-construction-record …` returns `rc=0`
(`admitted 1`). Therefore the only difference is the recompute digest, and the
claim was regenerated **from the record** by re-binding that one role digest to
the digest computed from the file (no arbitrary value was typed):

```
$ sha256sum research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
ea8c849a7ec78408ae9dcddfc494c029f1107a883369763a43f0d9dd170a531f  research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json

$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json >/dev/null 2>&1; echo "check-construction-record rc=$?"
check-construction-record rc=0
```

The claim diff is exactly one line (the construction-record role digest):

```
-      "sha256": "dc6b2684f6f88e8199454eb84338062672d57752c7660fdb8c23101c785a1c25",
+      "sha256": "ea8c849a7ec78408ae9dcddfc494c029f1107a883369763a43f0d9dd170a531f",
```

**Note on the shipped tooling.** No claim *writer/builder* is shipped:
`tools/claim_assessment.py` and `tools/tekmerion_api.py` only assess; a search
for a claim-builder/rebind entry point returns nothing. The regeneration is
therefore the single-field re-bind above (digest read from `sha256sum`), followed
by validation through the shipped assessor. This is explicitly the
"record's evidence is complete, only the recompute digest differs" branch.

Result (shipped assessor):

```
$ python3 tools/claim_assessment.py --claim research/assessments/claims/x86-bignum-madd-checked.claim.json
claim x86-bignum-madd-checked
  statement (descriptive, not authority): The x86 BIGNUM_MADD_CORRECT candidate is checked by the sealed kernel.
  target BIGNUM_MADD_CORRECT kind=theorem task=x86.bignum_madd.BIGNUM_MADD_CORRECT
  transition checked
  status ESTABLISHED
  required 2 validated 2
    validated construction_record kind=construction_record supports=checked sha256=ea8c849a7ec78408ae9dcddfc494c029f1107a883369763a43f0d9dd170a531f
    validated evidence_bundle kind=evidence_bundle supports=checked sha256=c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3
  residual 0
  mechanism transition=checked supported=true validated-transitions=checked
  chain construction_record->evidence_bundle status=complete
rc=0
```

API view:

```
status ESTABLISHED
validated ['construction_record', 'evidence_bundle']
residual []
claim.sha256 4db5de249d9baba516d70951cae1c4e480f53f4d15bfe29155d659ac56e713c4
```

The variant-A claim is unaffected and still `UNRESOLVED`, so the x86 task
aggregate remains `mixed` (one established, one unresolved).

---

## 4. Provenance drift is reported distinctly from a missing source

`dev/failure_store/store.py` now separates the two conditions:

- **Missing source** — `verify()` appends a hard problem
  (`event …: provenance source missing: <path>`); the CLI exits 1.
- **Changed source (drift)** — the event keeps its recorded `sha256` and content
  address; `FailureStore.provenance_drift()` returns
  `{event_id, path, recorded, current}` and the CLI prints a
  `PROVENANCE_DRIFT …` line plus `provenance_drift=N (non-fatal …)`. The CLI
  exits 0. Nothing is deleted or rewritten.

For event `c39def44…` the recorded digest is preserved:

- `src/tools/emit.rs` recorded `9b61a4092bf2b24d479dd8582c1f39b1a2c20be964caf0dd775053e19dfe4468`
- current working-tree digest `14641db32f9bea70b9b8178e4861d15268fc778434ebc78471c04101386018bb`

New controls:

- `dev/test_failure_store.py::RealFailureStoreTest::test_provenance_drift_is_named_and_non_fatal`
  asserts the committed `emit.rs` drift is reported with both digests, the event
  retains its recorded digest, and `verify()` stays clean.
- `dev/test_failure_store.py::SyntheticStoreTest::test_changed_source_is_drift_missing_source_is_hard`
  writes a source, changes it (drift, `verify()` clean), then deletes it
  (missing source, `verify()` reports a hard problem and `provenance_drift()` is
  empty).

CLI result:

```
$ python3 dev/failure_store/store.py verify 2>&1 | tail -8
events=10 diagnoses=11 links=7 negative=3 certified_impossibilities=0 logical_refutations=0
PROVENANCE_DRIFT event c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068 src/tools/emit.rs recorded 9b61a4092bf2b24d479dd8582c1f39b1a2c20be964caf0dd775053e19dfe4468 current 14641db32f9bea70b9b8178e4861d15268fc778434ebc78471c04101386018bb
provenance_drift=1 (non-fatal: recorded source changed; event preserved, not rewritten)
ok
```

---

## 5. Test results — before and after

### Before (as reported by XCII.496 and reproduced here)

`dev.test_tekmerion_api` — 5 failures:

```
FAIL: test_established_x86_checked_claim
FAIL: test_x86_task_aggregates_checked_evidence_and_unresolved_claim
FAIL: test_graph
FAIL: test_list_is_deterministic_and_complete
FAIL: test_withholding_defined_no_runs
Ran 27 tests in 2.181s
FAILED (failures=5)
```

`dev.test_failure_store` — 1 failure:

```
FAIL: test_real_records_are_reproducible_and_content_addressed
AssertionError: Items in the second set but not the first:
'5020694644ce42d2d1dcaee143993dd88ef4531f2d1e5c5687aad56ba3a89973'
'c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068'
Ran 15 tests in 0.048s
FAILED (failures=1)
```

`store.py verify` — hard problem for a changed (not missing) source:

```
events=10 diagnoses=11 links=7 negative=3 certified_impossibilities=0 logical_refutations=0
PROBLEM event c39def44e61a0dd28bd82bf1d344f1556de44627e6f35022ebb18e61f6fbb068: provenance digest mismatch for src/tools/emit.rs: recorded 9b61a4092bf2b24d479dd8582c1f39b1a2c20be964caf0dd775053e19dfe4468, actual 14641db32f9bea70b9b8178e4861d15268fc778434ebc78471c04101386018bb
rc=1
```

`tests.test_supersession` was not reported failing in XCII.496; it is included
in the after-run below.

### After

```
$ python3 -m unittest dev.test_tekmerion_api 2>&1 | tail -30
...........................
----------------------------------------------------------------------
Ran 27 tests in 2.594s

OK
```

```
$ python3 -m unittest dev.test_failure_store 2>&1 | tail -20
.................
----------------------------------------------------------------------
Ran 17 tests in 0.082s

OK
```

```
$ python3 -m unittest tests.test_supersession 2>&1 | tail -5
............
----------------------------------------------------------------------
Ran 12 tests in 0.673s

OK
```

Additional regression run (not required, but the claim suite uses the same
evidence):

```
$ python3 -m unittest dev.test_claim_assessment 2>&1 | tail -6
..........
----------------------------------------------------------------------
Ran 10 tests in 0.444s

OK
```

Summary of final counts: API 27/27, failure store 17/17, supersession 12/12,
claim assessment 10/10.

---

## 6. `git status --short`

```
 M dev/failure_store/store.py
 M dev/test_failure_store.py
 M dev/test_tekmerion_api.py
 M research/assessments/claims/x86-bignum-madd-checked.claim.json
?? research/receipts/xcii497-reconcile-evidence.md
```

No commit, tag or push was made.
