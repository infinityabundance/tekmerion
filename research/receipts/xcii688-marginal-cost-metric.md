# XCII.688 — marginal engineering cost per accepted theorem (T11.111.3)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / base:** `staging`, HEAD `d14a17c` at dispatch
- **State at write time (`tools/receipt_state.sh`):**

```text
base=d14a17c4d20f6fa88a3f1c4b0f5bf562ad1534e8 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** deterministic, receipt-backed metric/tool and generated
  output for the marginal engineering cost per accepted theorem: new
  mathematical primitives, routine-specific hand-authored texts/decisions,
  measured kernel sessions and elapsed construction time per window/accepted
  row, with explicit missing-data accounting. No commit, push, tag, merge or
  branch switch; no coverage or synthesis claim; no human proof file read; no
  capped command was run and no receipt footer is attached.

## 1. Design

`tools/marginal_cost.py` (stdlib only, deterministic, no network) derives every
value from committed repository bytes read with `git show <ref>:<path>` and
`git ls-tree`; it never reads the working tree, never uses timestamps, and
never accepts a hand-entered measurement.

- **Accepted theorem:** a `research/axis-a/coverage.csv` row with
  `status == official_accepted`.
- **Release snapshots and windows:** every git tag matching `vX.Y.Z` whose tree
  contains `research/axis-a/coverage.csv`, sorted by version, plus `HEAD`.
  Windows are consecutive snapshot pairs `(from, to]`; `accepted_delta` is
  `accepted(to) - accepted(from)`, with added/removed task ids and counts by
  arch, op and family.
- **Measured kernel sessions:** parse committed receipt marker blocks carrying
  `kernel_sessions=<n> elapsed_s=<x> max_session_s=<x> nonzero_rc=<n>`
  (one or more optional-prefixed lines per block). A fenced demo block that
  `cat`s another receipt path and a non-numeric template block are skipped with
  named reasons. A committed erratum that explicitly supersedes a hand-computed
  footer is applied from the erratum's own verbatim correction line, retaining
  both recorded and effective values.
- **Construction-linked cost:** accepted rows whose `construction` field names
  a receipt carrying a measured footer are linked to that receipt; the receipt's
  sessions/elapsed are summed once per distinct receipt and divided by the
  window `accepted_delta`. Rows without measured construction receipt data are
  counted explicitly. A separate broader window figure sums all footer-bearing
  receipts introduced in the window and is labelled `measured-partial`.
- **Routine-specific decisions and hand-authored texts:** read at every snapshot
  from `construction-records/*.construction.json` (and `hand-choices.csv`).
  A routine-specific hand-authored text is a `kind=text` entry with
  `routine_specific=true`, `used_by_emitter=true`, `independently_derived=false`;
  `kind=decision` entries are counted separately and never double-counted.
  Exposure class and `independently_constructed` are reported per record; missing
  exposure is `not-recorded`. At `HEAD` the generated `hand-choices.csv` is
  reconciled by row digest and count fields and the tool fails closed on a
  mismatch.
- **New mathematical primitives:** narrowly defined as named reusable primitive
  declarations in three committed structured inventories:
  `src/tools/arith_derive/pass_close_primitives.rs` (`pub const NAME: &str`),
  `research/axis-a/kernel-lemmas.json` (`lemmas[].id`) and
  `research/axis-a/conservation-lemmas.json` (`lemmas[].name`). Per-window deltas
  record the basis (`count-delta`, `inventory-added`, `inventory-removed`,
  `absent-both`). Committed files under `research/dev-corpus/shared/` are
  reported separately as shared-library file count/delta. This is not a claim
  to count every mathematical lemma; a lemma without a new named declaration in
  those inventories is not counted.
- **Missing data:** never imputed; emitted as `null` plus explicit status and
  reason, with denominators and sample counts alongside every ratio.

Outputs are `research/axis-a/marginal-cost.json`
(`schema=tekmerion.marginal-cost/1`, per-row accepted breakdown, per-window and
per-receipt detail, input paths/refs/sha256) and
`research/axis-a/marginal-cost.md` (the generated table summary).

## 2. Data sources and hashes (sha256)

Primary committed inputs read at `HEAD`:

| path | sha256 |
|---|---|
| `research/axis-a/coverage.csv` | `200b4406db2d49e3f2032bef86bada4a839452e113bdc538395b1e7bfcda8dd4` |
| `research/axis-a/current-emission.csv` | `f855c3fba1bf972faca2baacdab5bb8f4701701c4621ae4f74cf552bbade05b5` |
| `research/axis-a/construction-records/hand-choices.csv` | `4f5ec83d56291c7c1eaac270c9e35d40c223da3d60e9f28e0430271e9a89ba2c` |
| `research/axis-a/kernel-lemmas.json` | `656f14e7e8427d88263be109a876084111d0da81dac8464836c2d409b74ce510` |
| `research/axis-a/conservation-lemmas.json` | `da409901ba5b0c119247790874ff9d26394128dfed08cb124744727cc440d42b` |
| `src/tools/arith_derive/pass_close_primitives.rs` | `753bd7ec21252e74fdc25771f59131759288041c99746c2cbd86ae3cb58d4c1c` |

The generated artifacts and new tool/test files:

| path | sha256 |
|---|---|
| `research/axis-a/marginal-cost.json` | `659645faeae8a4cb3ea3fa596c3f0fe203c1ae16c49be022ffaa7ecee49eac32` |
| `research/axis-a/marginal-cost.md` | `28ca015784ce0d33f405f350ee46ddfd1ba7f9e34641880f4ad2fb1c9db77f1d` |
| `tools/marginal_cost.py` | `fa9a3e4ee901759ecbc60a1616cad484b9a4ee1534cf479e01f8a86203160590` |
| `tests/test_marginal_cost.py` | `c1c58995b518e6792e4cfd97c181f1e21312b5f6f9e57fe2364765c4e8b9d2a7` |

All release-snapshot, construction-record, receipt and shared-library input
paths, refs/commits and full sha256 values are recorded in
`research/axis-a/marginal-cost.json` (`inputs[]`, `snapshots[]`, `receipts[]`).

## 3. Commands and verbatim output

### 3.1 Generation twice (byte-identical)

```text
$ python3 tools/marginal_cost.py
marginal_cost: accepted=279/898 windows=9 measured_receipts=21 measured_kernel_sessions=1704 measured_elapsed_s=76814.452 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=447248
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=36558
$ python3 tools/marginal_cost.py
marginal_cost: accepted=279/898 windows=9 measured_receipts=21 measured_kernel_sessions=1704 measured_elapsed_s=76814.452 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=447248
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=36558
$ sha256sum research/axis-a/marginal-cost.json research/axis-a/marginal-cost.md
659645faeae8a4cb3ea3fa596c3f0fe203c1ae16c49be022ffaa7ecee49eac32  research/axis-a/marginal-cost.json
28ca015784ce0d33f405f350ee46ddfd1ba7f9e34641880f4ad2fb1c9db77f1d  research/axis-a/marginal-cost.md
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=21 measured_kernel_sessions=1704 measured_elapsed_s=76814.452 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

### 3.2 Generated table summary (verbatim from `research/axis-a/marginal-cost.md`)

Current snapshot:

```text
## Current snapshot

- Coverage rows: **898**; accepted: **279**; unsupported: **619**; statuses: {"official_accepted": 279, "unsupported": 619}
- Accepted by arch: {"arm": 128, "x86": 151}
- Accepted by construction kind: {"generated": 235, "transplanted": 44}
- Accepted by provenance: {"mixed": 72, "ported": 78, "structural": 129}
- Accepted by solver: {"solver-assisted": 69, "solver-free": 210}
- Construction receipts referenced: **50** (measured footer: **2**, without: **48**)
- Accepted rows with measured construction receipt: **5**; without: **274**
- Accepted rows with construction record: **7**; without: **272**
- Measured receipt footers: **21**; skipped marker blocks: **2**; kernel sessions: **1704**; elapsed_s: **76814.452**; max_session_s: **249.287**; nonzero_rc: **390**
- Current emission rows: **279**; matches: {"no": 46, "yes": 233}; tasks equal accepted set: **true**
```

Release snapshots:

```text
## Release snapshots

| snapshot | commit | accepted | delta | by arch | math primitives | shared lib files | construction records | routine-specific texts | hand-authored decisions |
|---|---|---|---|---|---|---|---|---|---|
| v0.4.0 | fe74eabaab08bde749ae7d8da4c19edf51f025f7 | 249 | not-recorded | {'arm': 118, 'x86': 131} | 0 | 0 | 0 | 0 | 0 |
| v0.4.1 | d9f3fc8d237031ba485e69fe5e6d5c6af4b1a191 | 247 | -2 | {'arm': 117, 'x86': 130} | 0 | 0 | 0 | 0 | 0 |
| v0.5.0 | 349dac95f55b00c9a7cdf3945bdfc6c3f970fc50 | 256 | 9 | {'arm': 120, 'x86': 136} | 12 | 0 | 1 | 1 | 5 |
| v0.5.1 | 96a85f3acbc2dc1fba099b3f2ed976f36906152b | 256 | 0 | {'arm': 120, 'x86': 136} | 12 | 0 | 1 | 1 | 5 |
| v0.5.2 | 1b0848654eb27c81a599c97a89607f9729bf22a2 | 272 | 16 | {'arm': 128, 'x86': 144} | 12 | 1 | 1 | 1 | 5 |
| v0.5.3 | 63b139e1ba3cb55061f3380886135f22b8dac44c | 274 | 2 | {'arm': 128, 'x86': 146} | 26 | 1 | 1 | 1 | 5 |
| v0.5.4 | e8e44892f3f81e9c74feaa95d5186d4d91e743db | 274 | 0 | {'arm': 128, 'x86': 146} | 26 | 2 | 2 | 5 | 9 |
| v0.5.5 | a7088dd3ac05bae40f6b8e06f364211a722dab45 | 276 | 2 | {'arm': 128, 'x86': 148} | 26 | 2 | 4 | 5 | 9 |
| v0.5.6 | 39b19efd575d3767826b97c580d1e91e6c87b813 | 279 | 3 | {'arm': 128, 'x86': 151} | 26 | 2 | 7 | 5 | 9 |
| HEAD | HEAD | 279 | 0 | {'arm': 128, 'x86': 151} | 26 | 2 | 7 | 5 | 9 |
```

Per-window deltas and marginal cost:

```text
## Per-window deltas and marginal cost

| window | accepted Δ | added | removed | added by arch | added by op | new math primitives Δ | routine texts Δ | routine decisions Δ | measured receipts | all measured sessions | all measured elapsed_s | all sessions / added theorem | construction-linked rows | construction-linked sessions | construction-linked elapsed_s | construction-linked sessions / added theorem |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| v0.4.0..v0.4.1 | -2 | 0 | 2 | {} | {} | 0 | 0 | 0 | 0 | not-recorded | not-recorded | not-recorded | 0 | not-recorded | not-recorded | not-recorded |
| v0.4.1..v0.5.0 | 9 | 9 | 0 | {'arm': 3, 'x86': 6} | {'add': 3, 'madd': 2, 'muladd10': 1, 'sub': 3} | 12 | 1 | 5 | 0 | not-recorded | not-recorded | not-recorded | 0 | not-recorded | not-recorded | not-recorded |
| v0.5.0..v0.5.1 | 0 | 0 | 0 | {} | {} | 0 | 0 | 0 | 0 | not-recorded | not-recorded | not-recorded | 0 | not-recorded | not-recorded | not-recorded |
| v0.5.1..v0.5.2 | 16 | 16 | 0 | {'arm': 8, 'x86': 8} | {'demont': 6, 'mod': 7, 'optneg': 3} | 0 | 0 | 0 | 0 | not-recorded | not-recorded | not-recorded | 0 | not-recorded | not-recorded | not-recorded |
| v0.5.2..v0.5.3 | 2 | 2 | 0 | {'x86': 2} | {'cmadd': 1, 'demont': 1} | 14 | 0 | 0 | 0 | not-recorded | not-recorded | not-recorded | 0 | not-recorded | not-recorded | not-recorded |
| v0.5.3..v0.5.4 | 0 | 0 | 0 | {} | {} | 0 | 4 | 4 | 1 | 73 | 4063.584 | not-recorded | 0 | not-recorded | not-recorded | not-recorded |
| v0.5.4..v0.5.5 | 2 | 2 | 0 | {'x86': 2} | {'demont': 2} | 0 | 0 | 0 | 12 | 1177 | 61837.547 | 588.500000 | 2 | 26 | 424.961 | 13.000000 |
| v0.5.5..v0.5.6 | 3 | 3 | 0 | {'x86': 3} | {'deamont': 3} | 0 | 0 | 0 | 6 | 394 | 10140.236 | 131.333333 | 3 | 32 | 572.434 | 10.666667 |
| v0.5.6..HEAD | 0 | 0 | 0 | {} | {} | 0 | 0 | 0 | 2 | 60 | 773.085 | not-recorded | 0 | not-recorded | not-recorded | not-recorded |
```

Construction records summary:

```text
| task | method | hand choice count | routine-specific texts | decisions | counted text source lines | exposure class | independently constructed | emitter reproduces |
|---|---|---|---|---|---|---|---|---|
| `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` | templated | 4 | 4 | 4 | 4291 | development-exposed | false | true |
| `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | emitter | 0 | 0 | 0 | 0 | development-exposed | false | true |
| `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | emitter | 0 | 0 | 0 | 0 | development-exposed | false | true |
| `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | emitter | 0 | 0 | 0 | 0 | development-exposed | false | true |
| `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | emitter | 0 | 0 | 0 | 0 | development-exposed | false | true |
| `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | emitter | 0 | 0 | 0 | 0 | development-exposed | false | true |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | hand-guided | 1 | 1 | 5 | 394 | not-recorded | false | true |

- Totals: records **7**, hand choices **5**, routine-specific hand-authored texts **5**, routine-specific decisions **9**, still hand supplied **0**.
- `hand-choices.csv` reconciliation: **ok** (7 record sha256 checked; ledger rows 7, sum count 5).
```

Construction-linked marginal cost for the two windows with measured
construction receipts (deserialised fields from the JSON, verbatim):

```text
v0.5.4..v0.5.5 {"elapsed_s": "424.961", "kernel_sessions": 26, "linked_tasks": ["x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT", "x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT"], "marginal_elapsed_s_per_additional_accepted_theorem": {"denominator": 2, "denominator_field": "accepted_delta", "numerator": "424.961", "numerator_field": "construction_linked_elapsed_s", "reason": null, "status": "derived", "value": "212.480500"}, "marginal_kernel_sessions_per_additional_accepted_theorem": {"denominator": 2, "denominator_field": "accepted_delta", "numerator": 26, "numerator_field": "construction_linked_kernel_sessions", "reason": null, "status": "derived", "value": "13.000000"}, "measured_receipts": ["research/receipts/xcii668-p384-admission.md"]}
v0.5.5..v0.5.6 {"elapsed_s": "572.434", "kernel_sessions": 32, "linked_tasks": ["x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT", "x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT", "x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT"], "marginal_elapsed_s_per_additional_accepted_theorem": {"denominator": 3, "denominator_field": "accepted_delta", "numerator": "572.434", "numerator_field": "construction_linked_elapsed_s", "reason": null, "status": "derived", "value": "190.811333"}, "marginal_kernel_sessions_per_additional_accepted_theorem": {"denominator": 3, "denominator_field": "accepted_delta", "numerator": 32, "numerator_field": "construction_linked_kernel_sessions", "reason": null, "status": "derived", "value": "10.666667"}, "measured_receipts": ["research/receipts/xcii682-deamont-admission.md"]}
```

Skipped marker blocks and applied correction (verbatim from the generated
Markdown):

```text
- `research/receipts/xcii654-freeze-harness.md` line 276: demo-or-quoted-other-receipt (sha256 `943c2807c708874f735cd0c24c0b244cd894bfa357a753fa168a3de0af7c08e8`)
- `research/receipts/xcii654b-session-budget-erratum.md` line 23: non-numeric-template (sha256 `431734f8234a378bb9ec85ebb00dcedb0eb3d7fed12d765d6bba244f3be79a1b`)
- `research/receipts/xcii680-reserve2-kernel-check.md` effective `kernel_sessions=15 elapsed_s=356.592 max_session_s=61.217 nonzero_rc=6` from `research/receipts/xcii683-reserve2-ledger-erratum.md` (sha256 `154ade34942334134c3aafdc426c228252120ad4ed9689a5325ad63292e95b93`)
```

## 4. Tests and validation

New tests in `tests/test_marginal_cost.py` (7 tests): footer parser for numeric,
labelled, template, demo/fenced and other-receipt blocks; committed erratum
correction parsing; temp-git-repo end-to-end derivation with a changed accepted
row/primitive/shared-file/record/footer proving values are derived rather than
hand-entered; determinism and missing-data accounting; fail-closed digest
mismatch; committed-artifact freshness (`--check`); and reconciliation with
coverage/emission/receipt sums.

Verbatim outputs:

```text
$ python3 -m unittest tests.test_marginal_cost -v
test_bad_hand_choices_digest_fails_closed (tests.test_marginal_cost.FixtureRepoTests.test_bad_hand_choices_digest_fails_closed) ... ok
test_fixture_metric_is_derived_not_hand_entered (tests.test_marginal_cost.FixtureRepoTests.test_fixture_metric_is_derived_not_hand_entered) ... ok
test_committed_erratum_correction_is_parsed_not_hardcoded (tests.test_marginal_cost.FooterParserTests.test_committed_erratum_correction_is_parsed_not_hardcoded) ... ok
test_numeric_and_labeled_lines_are_summed (tests.test_marginal_cost.FooterParserTests.test_numeric_and_labeled_lines_are_summed) ... ok
test_template_and_demo_blocks_are_explicitly_skipped (tests.test_marginal_cost.FooterParserTests.test_template_and_demo_blocks_are_explicitly_skipped) ... ok
test_committed_artifacts_are_fresh_and_deterministic (tests.test_marginal_cost.RepoArtifactTests.test_committed_artifacts_are_fresh_and_deterministic) ... ok
test_committed_metric_reconciles_with_coverage_and_ledgers (tests.test_marginal_cost.RepoArtifactTests.test_committed_metric_reconciles_with_coverage_and_ledgers) ... ok

----------------------------------------------------------------------
Ran 7 tests in 7.860s

OK
```

```text
$ python3 -m unittest discover -s tests -p 'test_*.py'
Ran 117 tests in 17.031s

OK
```

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

```text
$ python3 tools/proof_access.py status | grep -E '"locked"|"content_read"|"files"|"exposure_log"' | head -10
"content_read": false,
    "files": 1393
  "exposure_log": "research/axis-a/proof-consultations.jsonl",
  "locked": true,
      "files": 362,
      "locked": true,
      "files": 357,
      "locked": true,
      "files": 674,
      "locked": true,
exposure_lines=0
```

No cargo or HOL command was run; no Python file under `src/` or Cargo metadata
was touched.

## 5. Changed files

New files only (no existing tracked file was modified):

- `tools/marginal_cost.py`
- `tests/test_marginal_cost.py`
- `research/axis-a/marginal-cost.json`
- `research/axis-a/marginal-cost.md`
- `research/receipts/xcii688-marginal-cost-metric.md`

No commit, push, tag or branch change was made; no `TODO.md`, historical
receipt, decision record, canonical coverage/evidence ledger cell, `README.md`
or `CHANGELOG.md` was modified.

## 6. Limits

- Derived metric only: no coverage, synthesis, admission or soundness claim.
- Session footers were introduced at XCII.654; windows before instrumentation,
  and any window without footer-bearing receipts, are explicitly `not-recorded`
  with reasons; no historical elapsed time is invented.
- XCII.680's recorded footer was hand-computed; the effective values used are
  the verbatim correction in committed XCII.683 (`kernel_sessions=15
  elapsed_s=356.592`), with the recorded values retained in the JSON.
- Only 21 receipts have parseable footers; 2 marker blocks are skipped
  (`xcii654` demo block, `xcii654b` template).
- Construction-linked marginal cost is a small sample: only 5 of 279 accepted
  rows point at a measured construction receipt; 274 are counted unmeasured.
  The broader window total is labelled `measured-partial` because receipts
  without footers are not included and receipts cover experiments, tests and
  releases as well as construction.
- Only 7 of 279 accepted rows have committed construction records; the
  remaining 272 have no hand-authored text/decision inventory, and one of the 7
  records has no exposure class (`not-recorded`).
- "New mathematical primitives" counts named declarations in three committed
  structured inventories only (and shared-library file count separately); it is
  not a complete count of every lemma proved, and a lemma added without a new
  named declaration is not counted.
- Receipts are attributed to windows by their first-add commit's earliest
  enclosing release-tag boundary; work can span commits, and release snapshots
  are tag trees plus HEAD.
- Determinism was verified twice for the committed outputs; `HEAD` input
  entries record `ref=HEAD` and content sha256 without a commit hash so the
  output does not churn when the commit carrying it is created.
