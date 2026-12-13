# XCII.566 — coverage integration of the two ARM Montgomery reductions (T11.96.7, final step)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `7bfc89d` (not switched; no commit, no push).
- **Deliverable:** integrate `arm.bignum_demont_p256` and `arm.bignum_demont_sm2`
  into the 898-task benchmark ledger through the shipped mechanisms, using the
  XCII.564 official `OK` verdicts and the XCII.565 dependency-closed replay rows,
  and refresh the provenance audit and emission census.
- **Result in one line:** coverage is now **258 / 898**; the canonical resolver
  fold at the refreshed identity audit reports `currently_admissible: yes=258
  no=0 unknown=0`, with both Montgomery rows `currently_admissible=yes`.
- **Exposure disclosure (required):** both targets are **development-exposed**
  (their hand-proof accumulator ranges were compared during development —
  `research/axis-a/construction-exposure.json`; XCII.552 §2, XCII.558 §1,
  XCII.559 §7). This label travels with the observations and is not an admission
  rule; it is disclosed here because the rows now enter the benchmark ledger.

## 0. Resource record

Before any command:

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          31          67           0          26          93
```

≥ 24 GB available. No HOL run was needed or performed. All `cargo` ran through
`tools/cap.sh --timeout 2400 8G`. The debug emitter postdates every `src/**/*.rs`
and `Cargo.toml`/`Cargo.lock` (newest source `src/tools/emit.rs` 01:11:39, emitter
`target/debug/emit` 01:16:20), so no rebuild was required:

```console
$ sha256sum target/debug/emit target/debug/emit_x86
f8f43a11cb5167aa9cb949ef69c8eec955251f5dd44d263a7a5025967a57887e  target/debug/emit
ad31f68189375bc1c8356c4bbb80b82578389d8293ad79148b668da38c8571c6  target/debug/emit_x86
```

The freeze engine identity is derived from the recorded
`research/sealed/frozen.json` descriptor (release binaries), not from the live
release bytes, so a stale `target/release/emit` does not affect the audit (the
fold reports the byte mismatch separately and does not refuse).

## 1. The official and replay inputs (already in place)

- `research/receipts/xcii564-official-eval-demont.csv`

  ```console
  $ cat research/receipts/xcii564-official-eval-demont.csv
  Problem,Verdict
  arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT,OK
  arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT,OK
  ```

- `research/receipts/xcii25-dependency-closed-replay.json` now has **258** rows;
  both demont rows are `PASS 1,2,3`, `nhyps=0`, `nfrees=0`.

## 2. What changed

`git --no-pager diff --stat` (before this receipt):

```console
 research/axis-a/coverage-summary.json          |  14 +-
 research/axis-a/coverage.csv                   |   4 +-
 research/axis-a/current-emission.csv           | 512 ++++++++++++++++++++++----------------------
 research/axis-a/evidence-dimensions.csv        |   2 +
 research/axis-a/evidence-keys.csv              | 514 +++++++++++++++++++++++----------------------
 research/receipts/xcii22-provenance-audit.json |   2 +-
 tests/axis_a_ledger.rs                         |  53 +++--
 tools/evidence_dimensions.py                   |   1 +
```

### 2.1 `tools/evidence_dimensions.py` — the shipped verdict-receipt list

One line, nothing else:

```diff
     "xcii16-official-eval-modp.csv",
+    "xcii564-official-eval-demont.csv",
     "xcii17-official-eval-montgomery.csv",
```

### 2.2 `tests/axis_a_ledger.rs` — the mirrored assertions, moved in step

- the verdict-receipt union gains `xcii564-official-eval-demont.csv`;
  `csv_ok.len()` and `ledger_ok.len()` go `256 -> 258`;
- the summary agreement (`coverage-summary.json`) goes `256 -> 258`;
- the solver-free set gains the two demont ids (their applied tactics invoke no
  `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC`; reproduced
  emitter bytes contain only `ARITH_TAC`/`REAL_INTEGER_TAC`/`BOUNDER_TAC` and the
  accumulator machinery), and the labelled total goes `256 -> 258`;
- the measured provenance population goes from 255 to 257 and `ported` from
  `72` to `74`;
- the construction census `generated` goes `211 -> 213` and its total
  `255 -> 257`.

### 2.3 `research/receipts/xcii22-provenance-audit.json` — append-only rows

Two rows are appended; every pre-existing task row is preserved **byte-for-byte**
(verified: the file is exactly
`json.dumps(obj, separators=(",", ":"), sort_keys=True) + "\n"`, and a diff of the
256 old rows against the new file shows **0 changed rows**). The token numbers are
measured, not typed, with `.bench/verify-xcii65/measure.py` (the faithful
re-implementation of `src/tools/provenance.rs` validated in XCII.41/65) on the
exact audited answer bytes against the task's own upstream proof:

```console
$ sha256sum .bench/xcii566/p256.partial.txt .bench/xcii566/sm2.partial.txt
f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638  .bench/xcii566/p256.partial.txt
43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7  .bench/xcii566/sm2.partial.txt
$ python3 .bench/verify-xcii65/measure.py .bench/xcii566/p256.partial.txt .bench/s2n-bignum/arm/proofs/bignum_demont_p256.ml
body=213 token_run=160 token_lcs=212 token_coverage=0.751174 lcs_coverage=0.995305
$ python3 .bench/verify-xcii65/measure.py .bench/xcii566/sm2.partial.txt .bench/s2n-bignum/arm/proofs/bignum_demont_sm2.ml
body=213 token_run=160 token_lcs=212 token_coverage=0.751174 lcs_coverage=0.995305
```

`classify_coverage(0.995305)` is `ported` (≥ 0.99), which is the recorded class.
The `inference_profiles` block is regenerated by the shipped
`tools/provenance_profiles.sh --write` (it adds the two tasks to `unmeasured` and
updates the coverage counters), and `--check` is fresh:

```console
$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 228 unmeasured, 257 accepted)
```

The audit `counts` block (`mixed 67 / ported 71 / structural 116`) is the
historical XCII.22 snapshot and is left untouched; `inference_profiles.coverage`
is the regenerated live image.

### 2.4 `research/axis-a/coverage.csv` — the two rows (lines 70 and 74)

```diff
-"arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT","arm","demont","p256","unsupported","","",""
+"arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT","arm","demont","p256","official_accepted","solver-free","ported","generated:research/receipts/xcii558-montgomery-family.md"
-"arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT","arm","demont","sm2","unsupported","","",""
+"arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT","arm","demont","sm2","official_accepted","solver-free","ported","generated:research/receipts/xcii558-montgomery-family.md"
```

Each field:

- `status = official_accepted` — `official_ok_rows()` now sees the XCII.564 `OK`
  rows (this receipt-list edit); the ledger gate and `valid_proof` then agree.
- `solver = solver-free` — the emitted tactic contains no
  `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` (grep of the
  reproduced answer bytes), which is the ledger's documented solver-free
  criterion.
- `provenance = ported` — measured `lcs_coverage = 0.995305` against the task's
  own upstream proof (§2.3), i.e. the token-level detector's `ported` band.
- `construction = generated:research/receipts/xcii558-montgomery-family.md` — the
  answers are built by the general Montgomery-reduction constructor, recorded by
  XCII.552 (p256) and extended across the family in XCII.558. The replay
  (`xcii565`) and official verdict (`xcii564`) are cited in §1 and in this
  receipt, not in the single-value construction cell.

### 2.5 Refresh of the stale census and identity bindings

- `research/axis-a/current-emission.csv` — all 256 non-demont accepted rows
  re-emitted with the current debug emitter via `tools/emission_census.py`
  (`--tasks-file` of the 256 rows, `--audit` the refreshed identity audit). Only
  `emitter_source_sha256` changed, `f384396c… -> 68424d08…`; `matches` stays
  **210 yes / 46 no**. The two demont rows have no census row: their audited
  identity is the *partial* tactic (`--mode partial`, `f9e95c24…`/`43e574f7…`),
  while `emission_census.py` invokes `--mode answer` and cannot supply the
  `--object`. No census row was invented; they read `currently_reproducible=unknown`.
- `research/axis-a/evidence-dimensions.csv` / `evidence-keys.csv` — written by the
  shipped fold (§3). The existing 256 dimension rows are unchanged (the file gains
  exactly the two new rows); in `evidence-keys.csv` the only changed existing
  column is `ledger`, the replay digest `149980ff… -> 42b3f7ab…` (the XCII.565
  replay growth), plus the two new rows.
- `research/axis-a/coverage-summary.json` — regenerated from `coverage.csv` by
  `.bench/xcii566/gen_summary.py` (never hand-typed): `official_accepted 258`,
  `unsupported 640`, `provenance 117/74/67`, `construction 214/44`.

## 3. The fold and the exact stale input

### 3.1 Default resolver — stale committed identity audit

The committed `research/receipts/xcii329-accepted-identity-audit.json` still binds
the pre-XCII.565 replay. It is outside this brief's allowed-writes list, so it was
**not overwritten**. The default canonical invocation therefore refuses, verbatim:

```console
$ python3 tools/evidence_dimensions.py
refusing: audit replay_sha256=149980ff92b0321126350ee4f6d35a9e7ecd8c3e67263542e7f7924c9d3a51e3 is stale (current 42b3f7ab01f593b9a972f4ec44a87305da05217b5296010ea725192a5c5c9e50)
```

That is the exact stale input: `xcii329-accepted-identity-audit.json` records
`replay_sha256 = 149980ff…`; the current XCII.25 replay hashes to `42b3f7ab…`.

### 3.2 Refreshed identity audit (shipped resolver) — canonical fold

A fresh audit was produced by the shipped resolver into git-ignored scratch:

```console
$ python3 tools/current_evidence.py --out .bench/xcii566/accepted-identity-audit.json
ACCEPTED_TASKS 258
RESOLVED_IDENTITIES 258
MISSING 0
ledger_sha256 42b3f7ab01f593b9a972f4ec44a87305da05217b5296010ea725192a5c5c9e50
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 ebc4a97aaee736bc0910b4b43e30943cb5b1e9638a9a0f461ef48514d6f5bfe5
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

Passing that audit to the same canonical resolver (default `--require-resolver`),
with the bound observations the committed table was built from:

```console
$ python3 tools/evidence_dimensions.py \
    --audit .bench/xcii566/accepted-identity-audit.json \
    --bound-observations research/axis-a/observations
  bound-observation unavailable arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT: components-disagree:certificate
  bound-observation unavailable arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT: components-disagree:certificate
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 258
observation_denominator 226 admitted, 33 refused, of 259 (benchmark 225/258, extra 1/1)
current_emission_rows 256
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=258 no=0 unknown=0
valid_proof: yes=258 no=0 unknown=0
currently_reproducible: yes=210 no=46 unknown=2
dependency_closed: yes=258 no=0 unknown=0
artifact_bound: yes=258 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=213
statement_bound: yes=258 no=0 unknown=0
revoked: yes=0 no=258 unknown=0
currently_admissible: yes=258 no=0 unknown=0
evidence_key: available=223 unavailable=35
proof_key: available=223 unavailable=35
construction_key: available=223 unavailable=35
observation_key: available=223 unavailable=35
collection_key: unknown reason=unavailable-observation-key n=258 type=ordered-log
evidence_key_admitted 223 refused 35
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 17 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=223 unavailable=2 current_artifact_superseded=31
freeze_authenticity: no
bindings: statement=258/258 executable=258/258 certificate=241/258 semantics=258/258 dependencies=258/258 target_manifest=258/258 kernel=223/258 engine=223/258 configuration=223/258 ledger=258/258 observation=258/258 transcript=223/258 verdict=258/258
```

The two new rows in the committed table:

| task | historical | valid_proof | reproducible | dependencies | artifact | statement | revoked | **admissible** |
|---|---|---|---|---|---|---|---|---|
| `arm.bignum_demont_p256…` | yes | yes | unknown | yes | yes | yes | no | **yes** |
| `arm.bignum_demont_sm2…` | yes | yes | unknown | yes | yes | yes | no | **yes** |

`currently_reproducible=unknown` for the two rows is the honest absence of an
`emission_path`-valid census row (§2.5). The bound observations are not folded
because their sealed-capture certificate differs from the (absent) census
certificate; they are reported as `components-disagree:certificate`, not silently
dropped. `currently_admissible` does not depend on either, so it is `yes` from the
five historical conjuncts.

### 3.3 `--check-emission`

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
...
emitter_source_sha256 68424d088a1bc3ce7739cdc9a8387a49f73b37fdb8b4551eec7740afff482131
emitter_binary_sha256 arm=f8f43a11cb5167aa9cb949ef69c8eec955251f5dd44d263a7a5025967a57887e
emitter_binary_sha256 x86=ad31f68189375bc1c8356c4bbb80b82578389d8293ad79148b668da38c8571c6
rows 256
currently_reproducible_yes 210
currently_reproducible_not_yes 46
```

rc=1: the 46 recorded `matches=no` rows are the pre-existing emitter-vs-audited
identity split; no row is `stale-emitter-source` any more.

### 3.4 `--check-dimensions`

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 258
dimensions_checked 2322
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

Against the pre-change committed table the same check reported `rows 256 /
policy_differences_recorded 0 / policy_regressions 0`, i.e. the new rows add no
dimension regression.

## 4. Coverage line

```console
$ python3 -c "import csv; r=list(csv.DictReader(open('research/axis-a/coverage.csv'))); print(sum(1 for x in r if x['status']=='official_accepted'), 'of', len(r))"
258 of 898
```

**258 / 898** (ARM accepted 122 / 463; x86 136 / 435), **640 unsupported**, **0
failures**, **0 superseded**. Both `arm.bignum_demont_p256` and
`arm.bignum_demont_sm2` are `currently_admissible=yes`.

## 5. Tests

- `cargo test --offline --test xcii30_identity` — **2 passed**. The replay set
  equals the audit set at **258**, and every replayed task's `answer_sha256`
  equals the audit's, including the two new rows.
- `cargo test --offline --test axis_a_ledger` — **6 passed, 1 failed**. The one
  failure is `accepted_rows_carry_a_derived_construction_and_the_headline_excludes_ports`
  at its final README assertion (`README must state … "115 / 898"`). This is
  **pre-existing at HEAD**: `HEAD:tests/axis_a_ledger.rs` asserts
  `readme.contains("115 / 898")`, while `HEAD:README.md` contains no `"115 / 898"`
  (it states `117 / 898`). `README.md` is outside the allowed writes, so it was
  not edited. The counts in that test that this task does touch (generated
  `211 -> 213`, population `255 -> 257`) pass.
- `cargo test --offline --test admissibility_guard` — **2 passed**; the production
  table's task set equals the 258 accepted coverage rows and every
  `currently_admissible=yes` row satisfies all five conjuncts.
- `cargo test --offline --test provenance_span` — **11 passed**, including
  `profile_comparison_is_recorded_for_every_accepted_task` and
  `profile_block_matches_fresh_generation_when_measurements_are_present`.

Collateral, **outside the allowed writes** (reported, not fixed): tests that
hard-code the old population fail on the legitimate growth to 258 —
`tests/evidence_lifecycle.rs` (`currently_admissible: yes=255`, denominator
`of 259 (benchmark 223/256, extra 3/3)`, and the stale-census
`currently_reproducible` counts) and `tests/test_dependency_closure.py`
(`authoritative-table:rows=258:expected=256`). Their asserted numbers must be
moved in the same step by a task that owns those files.

## 6. What was touched

```console
$ git --no-optional-locks status --short
 M research/axis-a/coverage-summary.json
 M research/axis-a/coverage.csv
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/evidence-keys.csv
 M research/receipts/xcii22-provenance-audit.json
 M tests/axis_a_ledger.rs
 M tools/evidence_dimensions.py
?? research/receipts/xcii566-coverage-integration.md
```

Scratch (git-ignored, uncommitted): `.bench/xcii566/` (append script, summary
generator, refreshed identity audit, fold logs, emitted answers) and the existing
`.bench/xcii349/` emission outputs. Not touched: `TODO.md`, `src/**`, `Cargo.*`,
the sealed inputs, `proofs/**`, `.bench/s2n-bignum/**/proofs/**`, and the
committed `research/receipts/xcii329-accepted-identity-audit.json` (left stale;
see §3.1).

No commit was created and no branch was switched.
