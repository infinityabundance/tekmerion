# XCII.406 — the evidence ledger is consistent at 256 rows

**Status.** **Positive result (bookkeeping).** The 256th accepted row,
`x86.bignum_madd.BIGNUM_MADD_CORRECT`, now has a row in
`research/axis-a/evidence-dimensions.csv`, and the two consistency tests that
pinned the prior 255-row population were updated with a comment naming the row
and citing XCII.403. The row's dimensions are stated honestly: the sealed
`CheckedVerdict` supports `valid_proof`, `dependency_closed`, `artifact_bound`
and `statement_bound`; the construction is hand-guided (not independent); the
live emitter does not yet reproduce it; and no strict observation record exists
yet, so the composite key and current admissibility stay unavailable.

**Scope.** `x86.bignum_madd` only. This receipt does not add an observation
record, does not touch the emitter route, and does not recompute the prior
measurements. The prior 255-row denominators stay 255.

**Date.** 9 December 2026. **Queue item.** T11.66.2b (P0).

## 1. The evidence-dimensions row (all 21 columns)

Inserted in sorted position (after `x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT`,
before `x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT`), CRLF preserved. The
file now has 256 data rows + header.

| # | column | value |
|---|---|---|
| 1 | `task` | `x86.bignum_madd.BIGNUM_MADD_CORRECT` |
| 2 | `evidence_key` | `unknown` |
| 3 | `evidence_key_reason` | `no-bound-observation: the sealed CheckedVerdict (XCII.403) binds the artifact, statement and certificate, but no K_observation record exists yet (T11.66.2), so the composite key is unavailable` |
| 4 | `historically_accepted` | `yes` |
| 5 | `valid_proof` | `yes` |
| 6 | `currently_reproducible` | `no` |
| 7 | `dependency_closed` | `yes` |
| 8 | `artifact_bound` | `yes` |
| 9 | `independently_constructed` | `no` |
| 10 | `statement_bound` | `yes` |
| 11 | `revoked` | `no` |
| 12 | `currently_admissible` | `no` |
| 13 | `historically_accepted_reason` | `sealed CheckedVerdict in XCII.403: \`sealed: ADMITTED: kernel rc=0, adjudicator rc=0\`, theorem=BIGNUM_MADD_CORRECT` |
| 14 | `valid_proof_reason` | `sealed CheckedVerdict conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f, hyp=0, frees=0, axiom_mask=[1,2,3] (XCII.403)` |
| 15 | `currently_reproducible_reason` | `no: the live emitter does not yet emit a candidate the sealed path accepts (T11.66.3b); current-emission.csv has no row for this task` |
| 16 | `dependency_closed_reason` | `sealed verdict reports hyp=0, frees=0, axiom_mask=[1,2,3] (XCII.403)` |
| 17 | `artifact_bound_reason` | `object .bench/s2n-bignum/x86/generic/bignum_madd.o sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 (artifact-bindings.csv; XCII.403)` |
| 18 | `independently_constructed_reason` | `hand-guided/templated: the construction is the committed capture harness tools/x86_madd_exit.capture.ml with twelve premises chosen by hand; not emitter-generated and not an independent synthesis (XCII.403)` |
| 19 | `statement_bound_reason` | `expected conclusion 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f derived from the benchmark query; frozen statement sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18 (expected-statements.csv; XCII.403)` |
| 20 | `revoked_reason` | `not-revoked` |
| 21 | `currently_admissible_reason` | `no strict bound observation record exists yet (T11.66.2); admission needs a recomputed K_observation, and the absence of a record is not a revocation` |

Grounds, each checked against a committed file:

* `artifact_bound`: `sha256sum .bench/s2n-bignum/x86/generic/bignum_madd.o` =
  `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80`, matching
  `research/axis-a/artifact-bindings.csv` and XCII.403.
* `statement_bound`: `research/axis-a/expected-statements.csv` records
  `00dd0e49…` derived from the benchmark query (statement file `2d220a28…`).
* `valid_proof` / `dependency_closed`: XCII.403's `CheckedVerdict`
  (`theorem=BIGNUM_MADD_CORRECT`, `conclusion_sha256=00dd0e49…`, `hyp=0`,
  `frees=0`, `mask=[1,2,3]`, `sealed: ADMITTED: kernel rc=0, adjudicator rc=0`).
* `currently_reproducible`: no: T11.66.3b records that the live route reaches
  marker 203 and fails with `seqapply: Length mismatch`; `current-emission.csv`
  has no row for this task.
* `independently_constructed`: no: the construction is the committed harness
  `tools/x86_madd_exit.capture.ml`, with the twelve premises chosen by hand
  (XCII.403 §1).
* `currently_admissible`: no: `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/`
  holds only `refusal.json` (`status=refused`,
  `reason=no-audited-answer-identity`); the strict admission path needs a
  recomputed `K_observation`.

`evidence_key` is `unknown` for the same reason: the seven `K_proof`
components are not assembled into a bound observation. This is the same
sentinel form already used by rows such as `x86.word_negmodinv`.

## 2. Test changes

### `tests/axis_a_ledger.rs`

* Added `const SEALED_256` with a doc comment naming `x86.bignum_madd` and
  citing `research/receipts/xcii403-madd-closure.md`.
* `accepted_count_matches_the_verdict_csvs`:
  `ledger_ok.len()` 255 → **256**, with the XCII.403 comment; the superseded
  set is now empty (`expected_superseded = BTreeSet::new()`), because XCII.403
  reinstated the x86 row. The “exactly N rows” form is kept.
* `machine_readable_summary_agrees`: summary `accepted` 255 → **256**,
  `superseded` 1 → **0**, matching the already-correct
  `coverage-summary.json`.
* `every_accepted_task_carries_a_solver_label`: added
  `x86.bignum_madd.BIGNUM_MADD_CORRECT` to the solver-free set (XCII.403), and
  the labelled total 255 → **256**.
* `accepted_rows_declare_provenance_from_the_xcii22_audit`: the provenance
  counts stay **116 structural / 72 ported / 67 mixed = 255**, and the
  XCII.22 task-for-task comparison stays on the prior population, by excluding
  the sealed 256th row. This follows `research/CLAIMS.md`, which keeps the
  255-scoped measurements and documents the 256th separately. The supersession
  check now derives `current_superseded = events − reinstated` (the historical
  XCII.81 event remains in `supersession-events.json` but no longer describes
  current status), and asserts that the reinstated row is accepted.
* `accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports`:
  the construction census stays **211 generated / 44 transplanted / 0
  unrecorded** over the prior 255 rows and adds an explicit
  `generated + transplanted + unrecorded == 255` assertion. The sealed row's
  construction *form* is still validated for every accepted row. The README
  `115 / 898` headline assertion is unchanged. (The README has no `116 / 898`
  or `212`; folding the sealed row into these aggregates would require a README
  edit, which is outside this task.)

### `tests/xcii218_sealed_targets.rs`

* `accepted` 255 → **256** with the XCII.403 comment; the invalid-target
  message and the module doc comment updated to 256; the test is renamed
  `no_sealed_target_is_in_the_256`. The 12 sealed targets in
  `research/sealed/targets.json` do **not** include `x86.bignum_madd`, so the
  per-target “not accepted” loop still holds.

No assertion was weakened: counts remain exact equalities; the only scoping
change is explicit (the prior 255-row measurements) and the sealed row is
validated in the same loops.

## 3. Table decisions (each candidate surveyed)

| table | decision | why |
|---|---|---|
| `research/axis-a/expected-statements.csv` | **no action** | already has the `x86.bignum_madd` row (257 lines = header + 256). |
| `research/axis-a/artifact-bindings.csv` | **no action** | already has the `x86.bignum_madd` row (257 lines). |
| `research/axis-a/coverage-lattice.csv` | **no action** | it is the blocked/unsupported lattice, not an accepted-set census; commit `0f0c06b` already removed the `x86.bignum_madd` blocked row. |
| `research/axis-a/structural-baseline.csv` | **note only** | a 255-row *measurement* of route/class; inventing a measured class for the sealed, hand-guided row would be a fabricated number. Kept scoped to the prior population. |
| `research/axis-a/current-emission.csv` | **note only** | a 255-row census of the live emitter; there is no accepted live emission for `x86.bignum_madd` until T11.66.3b, so a row would fabricate `matches=yes`. |
| `research/axis-a/evidence-keys.csv` | **note only** | 255 rows of recomputed keys; no bound observation exists for the 256th, so the keys cannot be computed. |
| `research/sealed/strata.json`, `research/sealed/targets.json` | **note only; not touched** | `research/sealed/**` is out of scope by the brief. They are a sealed measurement and the 12-target manifest; the manifest does not select `x86.bignum_madd`. |
| `research/receipts/supersession-events.json` | **note only; not touched** | it still records the historical XCII.81 supersession. The file is outside this task's write set, so the test now derives current status as `events − reinstated`. Consequence: `tools/evidence_dimensions.py` still refuses to regenerate any table while `event_tasks & accepted_tasks` is non-empty (line 4239–4244). This is a recorded follow-up, not a silent reclassification. |
| `README.md` | **no action; not writable** | prose; the historical 255 paragraph is retained and a T11.65 update already states 256/898 (28.50%) and 187 of 256 solver-free. The `readme_release_identity` test still parses the old table total and fails (see §4). |
| `research/CLAIMS.md`, `research/axis-a/coverage.csv`, `coverage-summary.json` | **already correct; not touched** | CLAIMS already carries 256 and the 255-scoped caveat; the coverage files already report 256 accepted / 0 superseded. |

## 4. Test results (exact)

Resource check before the runs: `free -g` → `available 59` GB (≥ 3 × 8G).
Every run went through `tools/cap.sh 8G`; the heaviest group peak was
≈ 116 MB.

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --no-fail-fast \
    --test axis_a_ledger --test xcii218_sealed_targets
     Running tests/axis_a_ledger.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/xcii218_sealed_targets.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.16s
cap.sh: group=392039 rc=0 sampled_group_peak_rss_kb=115548 max_process_vmhwm_kb=111252
```

```
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --no-fail-fast \
    --test admissibility_guard --test readme_release_identity --test portability_scan
     Running tests/admissibility_guard.rs
test result: ok. 2 passed; 0 failed; ... finished in 0.00s
     Running tests/portability_scan.rs
test result: FAILED. 1 passed; 1 failed; ...
     Running tests/readme_release_identity.rs
test result: FAILED. 1 passed; 1 failed; ...
```

The baseline 9 failures in 5 binaries are resolved as follows:

| binary | before | after | status |
|---|---|---|---|
| `axis_a_ledger` | 5 failed | **0 failed** | fixed (row + 256 counts/scoping) |
| `xcii218_sealed_targets` | 1 failed | **0 failed** | fixed (256) |
| `admissibility_guard` | 1 failed | **0 failed** | fixed by the evidence row (exact task-set equality) |
| `readme_release_identity` | 1 failed | 1 failed | **pre-existing, outside write set.** `readme_ledger_counts_equal_coverage_csv` (`tests/readme_release_identity.rs:167`): `README Total accepted must equal coverage.csv accepted (256)` — `left: 255`, `right: 256`. The README table still says 255 (its T11.65 paragraph says 256); README is not in this task's write set and the brief says README prose needs no row. |
| `portability_scan` | 1 failed | 1 failed | **pre-existing, must-not-touch.** `repository_executable_files_carry_no_absolute_paths` (`tests/portability_scan.rs:87`) reports `/mnt/` in `tools/arm_montredc_pass.capture.ml` and `tools/x86_madd_exit.capture.ml`, both committed capture harnesses the brief forbids changing. |

## 5. Admission denominators

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 222
admitted 222
refused 0
engine_live_bytes mismatch=222 unknown=0 (construction pin retained; not a K_proof input)
```

```
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
refusing: engine binding is not fresh: audit engine_sha256=72dd940b069133a657270f35c9032e3395e9845c756581e38a46efba5bb31cb3 is stale (current ea4ed837217270a882985ccc0f6dcab099562499794b9e5fcbe11eb0503b2180)
exit 2
```

The non-historical `--bound-observations` run refuses before it prints a
denominator, because the built engine no longer matches the audit's
`engine_sha256`. That is an environment/binding drift, not a change in this
task.

The observation population is still the **prior 255 accepted rows**, so the
honest denominator is **222 / 255**, not 222 / 256:

* `research/axis-a/observations` has 256 task directories: **222**
  `observation.json`, **34** `refusal.json`.
* One refusal is `x86__bignum_madd__BIGNUM_MADD_CORRECT`
  (`no-audited-answer-identity`) — the 256th row, which is outside the
  denominator.
* The other 33 refusals are prior accepted tasks: **222 + 33 = 255**.

A historical-mode generation (to `/tmp`, so no repo file is written) also
refuses, at the supersession guard, and is recorded as the follow-up in §3:

```
$ python3 tools/evidence_dimensions.py --historical-audit --out /tmp/xcii406-dim.csv \
    --evidence-keys-out /tmp/xcii406-keys.csv --bound-observations research/axis-a/observations
refusing: a superseded task is also marked accepted
exit 1
```

## 6. Files and commit

Changed:

* `research/axis-a/evidence-dimensions.csv` — the row in §1 (256 data rows).
* `tests/axis_a_ledger.rs` — 256 counts, solver set, prior-population scoping,
  reinstatement reconciliation.
* `tests/xcii218_sealed_targets.rs` — 255 → 256 with the XCII.403 comment.
* `research/receipts/xcii406-ledger-256.md` — this receipt.
* `TODO.md` — T11.66.2b marked done.

Commit: `T11.66.2b: make the evidence ledger consistent at 256 rows`,
pushed to `origin/staging`.

## 7. What is claimed, and what is not

**Claimed.** `evidence-dimensions.csv` has 256 data rows and contains one row
per `official_accepted` ledger task (the `admissibility_guard` exact-set check
passes). The 256th row's dimensions are stated with their receipts. The two
named consistency tests and the admissibility guard pass at 256. The prior
255-row measurements (provenance 116/72/67, construction 211/44/0, the
222/255 observation denominator) are explicitly left scoped to 255.

**Not claimed.** No bound observation record, no `K_observation`, no
`currently_admissible = yes`, no independent construction, and no live
emitter reproduction for the 256th row. The supersession event file and the
README ledger table were not changed; both are outside this task's write set,
and the remaining two test failures are reported above with their exact
assertions.
