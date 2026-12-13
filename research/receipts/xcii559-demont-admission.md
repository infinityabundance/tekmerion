# XCII.559 — ARM `demont_p256` / `demont_sm2` through the official evidence pipeline

Task: **T11.95.3**. Take the two kernel-checked ARM de-Montgomery theorems
(`arm.bignum_demont_p256`, `arm.bignum_demont_sm2`) through the official evidence
pipeline (`tools/evidence_dimensions.py`) and report whether the coverage ledger
moves.

Base: `staging` @ `260db2e` · branch **not** switched · commit **not** created.
Date: 2026-12-12.

**Result in one line.** Both targets now have a strict-admissible
`bound-observation/v1` record and the observation population moves
**223/256 → 225/258**. The **coverage ledger does not move: 256/898 stays
256/898**, because `coverage.csv` `official_accepted` counts an `OK` verdict in a
frozen official-eval receipt, and these targets have none (they were sealed-census
refusals). The checked verdict is a real but **different evidence class**; the
ledger was not forced.

Resources before the two kernel runs (`free -g`): `Mem 125 total / 97 available`.
One HOL process at a time; each run `tools/cap.sh --timeout 600 3G`; peak group
RSS ≈ 188 MB, far under the 3 G cap. `free -g` after the runs: 98 GB available.

---

## 1. What an accepted row requires (from the tool, before changing anything)

`tools/evidence_dimensions.py` builds the 27-column table from
`research/axis-a/coverage.csv` rows whose `status == "official_accepted"`
(`main()`, the `accepted = [row for row in coverage if row["status"] ==
"official_accepted"]` gate). For such a row the reviewer's conjunction
`currently_admissible` is `yes` only when every conjunct is `yes`. The full
required set, each derived by a named function:

| requirement | dimension | source / gate in the tool |
|---|---|---|
| ledger row is `official_accepted` | (population gate) | `coverage.csv`; `main()` selects only accepted rows |
| official `OK` verdict | `historically_accepted` | an `OK` line in a file listed in `VERDICT_RECEIPTS`; `official_ok_rows()` |
| dependency-closed replay | `dependency_closed`, `valid_proof` | a `PASS` row in `research/receipts/xcii25-dependency-closed-replay.json` with mask `[1,2,3]`, `nhyps=0`, `nfrees=0`; `dependency_dimension()`, `valid_proof` |
| artifact binding | `artifact_bound` | `artifact-bindings.csv` `object_sha256` equals the live object's sha256; `artifact_binding()` |
| expected statement | `statement_bound` | `expected-statements.csv` row with `statement_source` + `derivation` and a well-formed `expected_statement_sha256`; `statement_dimension()` |
| bound observation | strict layer | `bound-observation/v1`: seven `K_proof` components, two `K_construction` inputs, two `K_observation` inputs re-hashed from bytes, all three keys reproduce; `recompute_bound_observation()`, `--admit-observation` |
| kernel / engine identities | `K_proof` components | `kernel.identity_sha256`, `engine.identity_sha256` recomputed from the record's docs (`--admit-strict`) |
| construction record (if present) | `independently_constructed`; additive | validated record in `construction-records/`; to admit, it must also be bound by a recomputed observation (`construction_record_bound`) |
| not revoked | `revoked` | `no` if the task is not `superseded` in the replayed lifecycle stream |

`currently_admissible = valid_proof ∧ artifact_bound ∧ statement_bound ∧
dependencies_valid ∧ not_revoked` (∧ `construction_record_bound` when a
construction record exists). An `unknown` conjunct never yields `yes`.

A `bound-observation/v1` record alone **does not** create a ledger row or an
official-eval acceptance: `--admit-strict DIR` admits observations into the
observation population, while the 27-column fold is gated on the ledger status.

## 2. New official inputs (all digests derived, none hand-typed)

Both targets are absent from `expected-statements.csv`, `artifact-bindings.csv`
and `observations/` at the base commit (TODO T11.95.3 recorded exactly this).
Two fresh standard-path captures were run (one HOL process each), then the
per-task inputs were appended **programmatically** from the shipped captures:

- `expected-statements.csv` — the expected conclusion digest is the value the
  standard capture derived in-unit from the specified query
  (`expected_statement_source=sealed-manifest (conclusion derived in capture)`),
  read back from the fresh `manifest.txt`; the query bytes are byte-identical to
  the sealed population-2 query.
- `artifact-bindings.csv` — `object_sha256` is `sha256sum` of the live object,
  cross-checked equal to the manifest's `object=` digest.

Added rows (exact):

```
arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT,.bench/problems.json#arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.query,f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc,...
arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT,.bench/problems.json#arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT.query,ed04e9e978a07bd8e4af94712a9ab293be7074c41e23b8a36da4abd5b49e1f38,...

arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT,.bench/s2n-bignum/arm/p256/bignum_demont_p256.o,0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808,sha256sum .bench/s2n-bignum/arm/p256/bignum_demont_p256.o
arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT,.bench/s2n-bignum/arm/sm2/bignum_demont_sm2.o,eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b,sha256sum .bench/s2n-bignum/arm/sm2/bignum_demont_sm2.o
```

The two `bound-observation/v1` records (`research/axis-a/observations/
arm__bignum_demont_{p256,sm2}__…/observation.json`, byte-identical
`bound-observation.json`) were rebuilt by
`tools/bound_observation_from_capture.py` from the fresh capture bytes:
artifact, statement file, certificate, semantics, dependency closure, frozen
target manifest, engine binaries, HOL entry/library/scripts, the capture log, and
the certificate binding are all re-hashed or recomputed by the shipped helpers.

Recorded identities:

| field | p256 | sm2 |
|---|---|---|
| artifact | `0083e990…f09a9808` | `eb49bce1…7659d42b` |
| statement file | `03917cf5…aab668f` | `818bfdee…2ee1f9aaf` |
| expected statement | `f90aded4…9a2c6dfc` | `ed04e9e9…b49e1f38` |
| certificate (answer) | `f9e95c24…9d0790638` | `43e574f7…1c247bf7` |
| semantics | `4e08e32c…aa0a5d0` | `4e08e32c…aa0a5d0` |
| dependencies (mask `[1,2,3]`, hyp 0, frees 0) | `c81b4f0e…819d0b7` | `c81b4f0e…819d0b7` |
| target manifest | `4437f90f…d0908605` | `4437f90f…d0908605` |
| engine | `08fe44da…5ab71f9` | `71706ad9…2551773` |
| kernel | `102e5c21…6d73f2` | `47fc7790…07515e` |
| configuration | `bf2de2e2…7896a5` | `bf2de2e2…7896a5` |
| transcript sha256 | `353f9e84…c43cff75` | `e4901399…eb586bff` |
| K_proof | `29fab678…e0c36c` | `638cd1c1…df7a6` |
| K_construction | `a351d94a…3244af9` | `c1a2c013…129ad3` |
| K_observation | `f1ec264d…cfd8f01` | `e23a7f0b…00a91f5` |

## 3. The captures (verbatim key lines)

Each capture is one HOL run under `tools/cap.sh --timeout 600 3G`, full log under
`.bench/xcii559/`. p256 used the checked candidate `.bench/xcii554/p256.tactic`,
sm2 `.bench/xcii558/sm2.tactic`; the object and query came from the sealed
population-2 manifest via `tools/sealed_capture.sh` defaults.

p256 (`.bench/xcii559/p256.run.log`):

```
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P256_CORRECT conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808
===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808
CheckedVerdict theorem=BIGNUM_DEMONT_P256_CORRECT conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc answer_sha256=f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
cap.sh: group=2051959 rc=0 sampled_group_peak_rss_kb=39652 max_process_vmhwm_kb=6268
```

sm2 (`.bench/xcii559/sm2.run.log`):

```
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_SM2_CORRECT conclusion_sha256=ed04e9e978a07bd8e4af94712a9ab293be7074c41e23b8a36da4abd5b49e1f38 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b
===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=ed04e9e978a07bd8e4af94712a9ab293be7074c41e23b8a36da4abd5b49e1f38 object_sha256=eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b
CheckedVerdict theorem=BIGNUM_DEMONT_SM2_CORRECT conclusion_sha256=ed04e9e978a07bd8e4af94712a9ab293be7074c41e23b8a36da4abd5b49e1f38 answer_sha256=43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7 object_sha256=eb49bce11592f805957a03dabc2d00aa9dd17a06c0c85a17eddfbdfd7659d42b hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
cap.sh: group=2054022 rc=0 sampled_group_peak_rss_kb=39712 max_process_vmhwm_kb=6216
```

The peak RSS lines are the inner kernel runs; the outer `cap.sh` wrapper around
each whole capture reported its own line, also `rc=0`. Neither run was capped.

## 4. Admission path (verbatim)

Per record (`--admit-observation`, both `rc=0`):

```
bound_observation arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
  K_proof 29fab6785f8df30c8bd65217fa6d079f4648b6a41380eeab0e0ca2aa0be0c36c
  K_construction a351d94a474327b736f8f2c5ff9ddd235b16b582b77d8143a38a44dff3244af9
  K_observation f1ec264d5fce8fe858dc8d29acfcf23884b48762374379bb18427f93fcfd8f01
  engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
  engine_freeze_match yes cargo_lock=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3/ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3
admitted 1

bound_observation arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
  K_proof 638cd1c13811f8c4084235e9997ab749ee1106a472dcb3b0e2df6ed7151df7a6
  K_construction c1a2c0133c20fbd9441baefb27be2e15dcbb3ebf2fd60e7b00dffe95df129ad3
  K_observation e23a7f0b47d8dedd763a03380200f30d792c9be5202a95990cf57112c00a91f5
  engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
  engine_freeze_match yes cargo_lock=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3/ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3
admitted 1
```

Directory-wide (`--admit-strict research/axis-a/observations`, `rc=0`):

```
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 258
admitted 225
  admit arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
  admit arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
refused 33
denominator 225 admitted, 33 refused, of 258 (historical 225/258)
engine_live_bytes mismatch=223 unknown=0 (construction pin retained; not a K_proof input)
engine_freeze_match yes=5 no=220 unknown=0 (current freshness; historical validity unaffected)
```

So the **observation** population moved 223/256 → 225/258. The 33 refusals are
pre-existing recorded capture refusals; neither demont record is among them.

## 5. The fold (verbatim)

The production resolver mode (`--require-resolver`, the default) refused before
writing, on a **pre-existing** condition unrelated to this task: the committed
audit `research/receipts/xcii329-accepted-identity-audit.json` names an engine
identity (`ea4ed837…`) that no longer matches the current freeze
(`ebc4a97a…`). Regenerating that audit is outside this task's write scope, so the
fold was run in the documented historical mode to a scratch path:

```
python3 tools/evidence_dimensions.py --historical-audit \
  --bound-observations research/axis-a/observations \
  --out /tmp/xcii559-ed.csv --evidence-keys-out /tmp/xcii559-ek.csv
```

Verbatim summary:

```
wrote /tmp/xcii559-ed.csv
wrote /tmp/xcii559-ek.csv
rows 256
observation_denominator 225 admitted, 34 refused, of 258 (historical 225/257)
historically_accepted: yes=256 no=0 unknown=0
valid_proof: yes=256 no=0 unknown=0
dependency_closed: yes=256 no=0 unknown=0
currently_admissible: yes=256 no=0 unknown=0
bound_observations: used=223 unavailable=0 current_artifact_superseded=31
```

`rows 256`: the fold contains one row per `official_accepted` ledger row and
**no demont row**, even though both demont observations now pass strict
admission. `bound_observations: used=223` — the two new records are valid but the
fold never reaches them because there is no accepted row to attach them to. The
27-column `research/axis-a/evidence-dimensions.csv` was therefore left at 256
rows (it is generated by the tool, not hand-edited, and the tool cannot add a
non-`official_accepted` task).

## 6. Consistency checks (verbatim)

`--check-dimensions` (regenerated vs. committed table) — `rc=0`:

```
rows 256
dimensions_checked 2304
policy_differences_recorded 210
allowed_transitions 0
policy_regressions 0
```

The 210 recorded differences are all `currently_reproducible yes→unknown` under
`policy=emission-census-v1` with `regression=False`: the committed table's
emission census is stale relative to the current emitter source, so the
historical fold honestly reports `unknown`. No negative-preservation violation.

`--check-emission research/axis-a/current-emission.csv` — `rc=1`, **pre-existing**
and independent of this change (no demont row is in that census):

```
emitter_source_sha256 4b9ba8048a87da3ae5559df8392e7ea3e1224c62c5fd2ed4297b0e13ab0e2f2a
rows 256
currently_reproducible_yes 0
currently_reproducible_not_yes 256
```

The current source identity differs from the recorded census; this is the same
drift that makes the committed audit stale, not a consequence of adding the two
demont observation directories.

## 7. Exposure disclosure (required)

Both targets are **development-exposed**: their hand-proof accumulator ranges
were compared during development (`research/axis-a/construction-exposure.json`;
XCII.552 §2, XCII.554 §1, XCII.558 §1). This is a research-integrity label, not an
admission rule — it is disclosed here and does not itself block admission. The
x86 `demont` rows were **not** touched: their exposure is `unknown`.

## 8. Coverage result and the blocking rule

**Coverage does not move: `coverage.csv` stays 256 `official_accepted` /
642 `unsupported` (of 898).** `git status` shows `coverage.csv` unmodified.

The blocking rule is an evidence class, stated precisely:

1. The 27-column fold is populated **only** from `coverage.csv` rows with
   `status == "official_accepted"` (`main()`). The two demont rows are
   `unsupported`, so they are never folded.
2. `official_accepted` in this ledger means an `OK` verdict in a frozen
   official-eval receipt (`official_ok_rows()` over `VERDICT_RECEIPTS`). No
   `xciiNN-official-eval-*.csv` names either demont task — they were refused by
   the sealed census. A standard-path `CheckedVerdict` is a **different, stronger
   proof but not an official-eval acceptance**.
3. `valid_proof` additionally requires a `PASS` row in
   `xcii25-dependency-closed-replay.json`; that replay has 256 rows and none is a
   demont task (`dependency_dimension` would return `unknown`, reason
   `no-replay-row`). Producing such a row is a separate HOL replay outside this
   task's write scope and HOL budget.

Therefore a hand-edit of the ledger status to `official_accepted` would be a
false claim: the same fold would then record `historically_accepted=no`
(no official `OK` row), `valid_proof=no` (no accepted replay row) and
`dependency_closed=unknown` (`no-replay-row`), so `currently_admissible=no`. The
number was not forced. The honest outcome is: **two development-exposed
kernel-checked theorems, strictly admitted as bound observations
(223/256 → 225/258), but not admitted as official benchmark rows.** This is
consistent with TODO T11.95.16 ("coverage stays 256/898; `demont_p256` is not
counted as a benchmark admission unless strict admission succeeds") — strict
admission of the *observation* succeeded; strict admission to the *ledger*, which
needs an official-eval `OK` and a dependency-closed replay, did not and cannot
from the inputs available.

## 9. What was touched

Allowed writes only:

```
 M research/axis-a/artifact-bindings.csv      (+2 rows)
 M research/axis-a/expected-statements.csv    (+2 rows)
?? research/axis-a/observations/arm__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/
?? research/axis-a/observations/arm__bignum_demont_sm2__BIGNUM_DEMONT_SM2_CORRECT/
 M research/receipts/xcii559-demont-admission.md   (this record)
```

Not touched: `TODO.md`, `src/**`, `Cargo.*`, `coverage.csv`,
`evidence-dimensions.csv`, `.bench/s2n-bignum/**/proofs/**`, `.bench/ml_files/**`,
`proofs/**`, the sealed input manifests. Scratch under `.bench/xcii559/` is
git-ignored and uncommitted.

`git status --short` at the end (before this receipt was written):

```
 M research/axis-a/artifact-bindings.csv
 M research/axis-a/expected-statements.csv
?? research/axis-a/observations/arm__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/
?? research/axis-a/observations/arm__bignum_demont_sm2__BIGNUM_DEMONT_SM2_CORRECT/
```

No commit was created and no branch was switched.

## Appendix — exact command lines

```
# capture (one HOL process each, capped 3G / 600 s)
tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT --arch arm \
  --statement research/sealed/population2/queries/arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
  --library-dir .bench/xcii34/gen --answer .bench/xcii554/p256.tactic \
  --cap 3G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii559/capture-p256

tools/cap.sh --timeout 600 3G -- tools/sealed_capture.sh \
  --task arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT --arch arm \
  --statement research/sealed/population2/queries/arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT.txt \
  --library-dir .bench/xcii34/gen --answer .bench/xcii558/sm2.tactic \
  --cap 3G --timeout 600 --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii559/capture-sm2

# bound observations (forensic rebuild from the capture bytes)
python3 tools/bound_observation_from_capture.py --task <TASK> \
  --capture-workdir .bench/xcii559/capture-<p256|sm2> \
  --capture-log .bench/xcii559/<p256|sm2>.run.log \
  --observation-dir research/axis-a/observations/<dir> \
  --adjudicator target/debug/adjudicate --object <live object> \
  --statement <sealed query> --answer .bench/xcii559/capture-<...>/answer.fed \
  --also-observation-json

# admission and fold
python3 tools/evidence_dimensions.py --admit-observation <record>/observation.json
python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
python3 tools/evidence_dimensions.py --historical-audit \
  --bound-observations research/axis-a/observations \
  --out /tmp/xcii559-ed.csv --evidence-keys-out /tmp/xcii559-ek.csv
python3 tools/evidence_dimensions.py --check-dimensions /tmp/xcii559-ed.csv
python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
```

---

## Addendum (T11.96 / XCII.563) — corrected split reporting and the refusal count

This section is **append-only**; it does not rewrite the 2026-12-12 body. At the
time of writing, this record reported a single observation ratio (225/258). That
ratio mixed two evidence classes and is **superseded** by the split below. It
also predates `demont_p521`, which XCII.561 admitted, so it is now three
population-2 theorems, not two.

Corrected reporting (the numbers this record states from now on):

| population | admitted | refused | denominator |
|---|---|---|---|
| benchmark rows (`official_accepted`) | **223** | **33** | **256** |
| population-2 Montgomery theorems (development-exposed) | **3** | **0** | **3** |
| combined observation directories | 226 | 33 | 259 |

The population-2 theorems are `arm.bignum_demont_p256` (XCII.559),
`arm.bignum_demont_sm2` (XCII.559) and `arm.bignum_demont_p521` (XCII.561). They
are strictly admitted as bound observations but are **not** benchmark rows; they
must not be folded into the 223/256 benchmark ratio.

The earlier `225 admitted, 34 refused, of 258` fold line and the
`225 admitted, 33 refused, of 258` strict line disagreed on the refused count at
the same denominator. The explanatory row was
`x86__bignum_madd__BIGNUM_MADD_CORRECT`: it carries both a current
`observation.json` and a historical, **superseded** `refusal.json`
(`reason=no-audited-answer-identity`, see its `SUPERSEDED.md`). The fold's
`observation_denominator` counted the directory in both admitted and refused;
the directory-wide strict scan counts it once as an observation. Counting a
refusal only when the directory has no observation removes the phantom refusal,
and both paths now report `33 refused`. Details, diffs and tests:
`research/receipts/xcii563-observation-hygiene.md`.
