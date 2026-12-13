# XCII.563 — observation hygiene: required exposure, qualified identity, split reporting

Task: **T11.96.1–T11.96.5**. Fix the `bound-observation/v1` exposure and identity
defects, document the null audit-field semantics, split the observation reporting,
and explain/fix the `34 refused` vs `33 refused` discrepancy.

Base: `staging` @ `2d59868` · branch **not** switched · commit **not** created ·
**no HOL run**.

**Result in one line.** `exposure` is now required and validated; the three
Montgomery records carry `development-exposed` + the exposure ledger and are
labelled `sealed-capture-adjudication/dev-exposed`; the reporting is split into
**223/256 benchmark rows** and **3/3 population-2 Montgomery theorems**; and the
fold's phantom `34th` refusal is explained (a superseded refusal beside a current
observation) and fixed to `33` with a test.

Resources before the work (`free -g`): `Mem 125 total / 99 available`; after the
runs: `76 free / 98 available`. No cap was needed; every command is a small
Python read/hash, never a proof build.

---

## 1. `exposure` is a required field (`bound-observation/v1`)

`tools/evidence_dimensions.py` now defines

```
BOUND_OBSERVATION_EXPOSURES = ("development-exposed", "clean-object", "unknown")
```

and refuses a record whose `exposure` is missing (`exposure:missing`) or outside
the set (`exposure:invalid`); a present `exposure_record` must be a non-empty
path. `tools/bound_observation_from_capture.py` requires `--exposure` (choices
above) and `--exposure-record`, and writes both fields into the record.

**Migration boundary (explicit, not silent).** The 256 `official_accepted`
benchmark observations predate this field and this brief may not rewrite them
(`FORBIDDEN: the other observations' contents`), so they are grandfathered:
`recompute_bound_observation` enforces the requirement for any task that is
**not** a benchmark row, and always refuses an *invalid* value even on a legacy
row. The requirement is therefore live for the sealed-population observations it
was introduced for and for every record the updated builder writes. Backfilling
`exposure` across the 256 benchmark rows is a separate task outside this write
scope.

Verbatim self-test cases:

```
self-test ok a bound observation without exposure is refused
self-test ok an invalid exposure value is refused
```

## 2. The three Montgomery records carry the exposure

Each of

- `research/axis-a/observations/arm__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/`
- `research/axis-a/observations/arm__bignum_demont_sm2__BIGNUM_DEMONT_SM2_CORRECT/`
- `research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/`

now carries, in both byte-identical `observation.json` and
`bound-observation.json`:

```json
"exposure": "development-exposed",
"exposure_record": "research/axis-a/construction-exposure.json",
```

The classification is the one already recorded in
`research/axis-a/construction-exposure.json` (`human_proof_consulted: yes`,
`exposure_class: development-exposed`); it is cited, not retyped.

The records were **not** rebuilt with `bound_observation_from_capture.py`.
Regenerating would re-hash the *live* engine binaries, and the live adjudicator
already differs from the captured one

```
recorded target/debug/adjudicate bytes=136905400
live     target/debug/adjudicate bytes=137395768
```

so a rebuild would move `K_construction` and `K_observation` for reasons unrelated
to this task. The metadata was added in place with the shipped helpers
(`current_evidence.observation_identity`, `compute_*_key`, and
`recompute_bound_observation` for verification); every evidence byte is
unchanged.

### Digest / key movement (reported, not silent)

Adding `exposure`/`exposure_record` changes **no** digest and **no** key: those
fields are not inputs to any identity. The identity rename in §3 is the only
move, and it touches only the observation layer (`observation.sha256` and
`K_observation`). `K_proof` and `K_construction` are byte-identical before and
after.

**Stop-condition note.** The brief says to stop and report if a rebuild moves a
K-key. This is the one K movement in the task, it is **not** a builder
regeneration (which would additionally move `K_construction` on the live
adjudicator drift above), and it is **required** by T11.96.2: `observation.identity`
is a hashed observation field, so qualifying it necessarily moves
`observation.sha256` and `K_observation`. It is reported here in full instead of
silently replacing evidence. Leaving the label unchanged would fail T11.96.2
("no record says sealed for an exposed target").

| record | `observation.sha256` old → new | `K_proof` | `K_construction` | `K_observation` old → new |
|---|---|---|---|---|
| p256 | `de1f28bb…c7d8b8` → `a19d4130…b0e4ec` | `29fab678…e0c36c` (same) | `a351d94a…244af9` (same) | `f1ec264d…fd8f01` → `1e7014cb…1101df` |
| sm2 | `a62e77da…1b892e` → `e89d76c2…916ea7` | `638cd1c1…1df7a6` (same) | `c1a2c013…129ad3` (same) | `e23a7f0b…0a91f5` → `a53aeebb…995fbf` |
| p521 | `f0674fdd…9c0c26` → `f6c53988…9a4a36` | `84d7df65…b9b070` (same) | `f39cf39e…fea2dc` (same) | `7d8e7d42…555d50` → `3e2c4354…4a1657` |

Full replacement values:

```
p256 K_observation 1e7014cbcb33ef6d52f6c8920661078b84ef3b857b00c50f0d9da650901101df
sm2  K_observation a53aeebbb6a279f3bbd5e242f0184188340fb0e0f78ff1c32c6891caef995fbf
p521 K_observation 3e2c43545bd10a1c764dc95cceffd7c6e188f8af3bf650c5a5f83166bf4a1657
```

Each record still admits:

```
bound_observation arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
  K_proof 29fab6785f8df30c8bd65217fa6d079f4648b6a41380eeab0e0ca2aa0be0c36c
  K_construction a351d94a474327b736f8f2c5ff9ddd235b16b582b77d8143a38a44dff3244af9
  K_observation 1e7014cbcb33ef6d52f6c8920661078b84ef3b857b00c50f0d9da650901101df
  engine_live_bytes engine.binaries[0]=no,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
  engine_freeze_match yes cargo_lock=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3/ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3
admitted 1
```

(`engine.binaries[0]=no` is the live adjudicator drift above; it is reported as
current-engine freshness and is not a `K_proof` input, so it does not refuse.)

## 3. The identity is qualified for exposed targets

A `sealed-capture-adjudication` identity is now allowed only when
`exposure == clean-object`. A `development-exposed` target must say
`sealed-capture-adjudication/dev-exposed`; an `unknown` target must say
`sealed-capture-adjudication/unknown`. Any other pairing is refused
(`identity:sealed-capture-adjudication-with-exposure:…`,
`identity:…:expected:…`).

The builder derives the identity from `--exposure`, and all three records now
carry `"identity": "sealed-capture-adjudication/dev-exposed"`. Verbatim tests:

```
self-test ok a sealed identity with a development-exposed target is refused
self-test ok a qualified dev-exposed identity passes the exposure rule
self-test ok a clean-object target may keep the sealed identity
```

The schema text (`tools/evidence_dimensions.py` module docstring) records the
rule and its migration boundary; no consumer matched on the old literal except
the builder and the test fixture, both updated. `tools/re_adjudicate.py` still
writes the unqualified label and no exposure; it is outside this brief's allowed
writes and is named as a follow-up below.

## 4. Null audit fields mean "not applicable for this class"

The schema docstring now states that a null
`audit_identity_split.historical_audit_answer_sha256` or
`audit_identity_split.replay_answer_sha256` means **not applicable for this
record's class** — the sealed capture adjudicated an emitter-only answer, so the
historical-harness answer row does not exist for it. It is **not** missing
evidence and is never back-filled with a fabricated digest. The records were left
unchanged in this respect (both fields remain `null`).

## 5. Split reporting

The only honest aggregate is two classes, not one ratio:

| population | admitted | refused | denominator |
|---|---|---|---|
| benchmark rows (`official_accepted`) | **223** | **33** | **256** |
| population-2 Montgomery theorems (development-exposed) | **3** | **0** | **3** |
| combined | 226 | 33 | 259 |

`observation_denominator` now takes the benchmark task set and reports the split.
Verbatim historical fold (with bound observations):

```
rows 256
observation_denominator 226 admitted, 33 refused, of 259 (benchmark 223/256, extra 3/3)
bound_observations: used=223 unavailable=0 current_artifact_superseded=31
```

`bound_observations: used=223` shows the three Montgomery observations are valid
but are not benchmark rows, so they never enter the benchmark ratio. Verbatim
directory-wide strict admission:

```
observations 259
admitted 226
refused 33
denominator 226 admitted, 33 refused, of 259 (benchmark 223/256, extra 3/3)
  admit arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
  admit arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT
  admit arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT
```

The `226` is `223 benchmark + 3 population-2`; it must never be quoted as
`226/259` on its own.

## 6. The `34 refused` vs `33 refused` discrepancy

**Explanatory row:** `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT`.
It carries both a current `observation.json` (the observation path admits) and a
**historical, superseded** `refusal.json`:

```json
{"observation": null, "reason": "no-audited-answer-identity", "status": "refused", "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"}
```

Its `SUPERSEDED.md` states the refusal is preserved as provenance and is
superseded by `observation.json`; it must not be read as the current state.

**Cause.** The fold's `observation_denominator` incremented `refused` whenever a
`refusal.json` existed, even beside an observation, so it counted this directory
as both admitted and refused (`denominator 259`, `refused 34`). The
directory-wide strict scan tests the observation first and uses `elif` for the
refusal, so it counted the directory once (`refused 33`). The denominator `259`
was identical; only the refusal count differed.

**Fix.** `observation_denominator` now counts a directory's *current* state: an
observation, else a refusal. A refusal beside a current observation is superseded
and is not a current refusal. This is a real defect (the code contradicted its own
docstring "carry only a `refusal.json`"), so it is fixed with a test rather than
merely documented. Verbatim tests:

```
self-test ok a superseded refusal beside an observation is not a current refusal
self-test ok the denominator splits benchmark rows from extra observations
```

## 7. Verification summary (verbatim)

```
self-test ok: 93 cases
```

`--admit-strict research/axis-a/observations` → rc=0, `226 admitted, 33 refused,
of 259 (benchmark 223/256, extra 3/3)` (shown in §5).

`--historical-audit --bound-observations research/axis-a/observations` → rc=0,
`observation_denominator 226 admitted, 33 refused, of 259 (benchmark 223/256,
extra 3/3)`, `bound_observations: used=223 unavailable=0` (shown in §5).

`--admit-observation` on each of the three records → `admitted 1`, rc=0 (§2).

## 8. Scope and follow-ups

- **No evidence bytes changed.** Only `exposure`, `exposure_record`,
  `observation.identity`, `observation.sha256` and `keys.K_observation` changed in
  the three records; `K_proof`, `K_construction`, the artifact, statement,
  certificate, semantics, dependencies, manifests, engine/kernel docs and
  transcript are untouched. `observation.json` and `bound-observation.json` remain
  byte-identical per directory.
- **The 256 benchmark records are grandfathered** for `exposure` (see §1). A
  future task should backfill a classified `exposure` for them; it is outside this
  brief's allowed writes.
- **`tests/evidence_lifecycle.rs`** — the denominator expectation in
  `regenerated_dimensions_reproduce_the_hand_guided_row` is updated to the split.
  That test also asserts a **pre-existing, unrelated** emission figure
  (`currently_reproducible: yes=0 no=45 unknown=211`); the current fold reports
  `no=46 unknown=210` because the emission census is stale relative to the current
  emitter source. That is not caused by this task and is not fixed here (the
  brief says not to fix unrelated broken tests).
- **`tools/re_adjudicate.py`** still emits the unqualified identity and no
  exposure. Future non-benchmark captures through it would be refused by the new
  requirement. It is outside this brief's allowed writes; this is the next fix.
- **No HOL run, no `TODO.md`/`src/**`/`Cargo.*`/proof change, no commit.**

## 9. What was touched

```
 M research/axis-a/observations/arm__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/{observation,bound-observation}.json
 M research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/{observation,bound-observation}.json
 M research/axis-a/observations/arm__bignum_demont_sm2__BIGNUM_DEMONT_SM2_CORRECT/{observation,bound-observation}.json
 M tests/evidence_lifecycle.rs                 (denominator expectation updated to the split)
 M tools/bound_observation_from_capture.py     (required --exposure, identity from exposure)
 M tools/evidence_dimensions.py                (schema/validation/reporting)
 M research/receipts/xcii559-demont-admission.md   (append-only addendum)
?? research/receipts/xcii563-observation-hygiene.md (this record)
```

`TODO.md` is modified in the working tree but **not** by this task (pre-existing).

`git status --short` at the end:

```
 M TODO.md
 M research/axis-a/observations/arm__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/bound-observation.json
 M research/axis-a/observations/arm__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/observation.json
 M research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/bound-observation.json
 M research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/observation.json
 M research/axis-a/observations/arm__bignum_demont_sm2__BIGNUM_DEMONT_SM2_CORRECT/bound-observation.json
 M research/axis-a/observations/arm__bignum_demont_sm2__BIGNUM_DEMONT_SM2_CORRECT/observation.json
 M research/receipts/xcii559-demont-admission.md
 M tests/evidence_lifecycle.rs
 M tools/bound_observation_from_capture.py
 M tools/evidence_dimensions.py
?? research/receipts/xcii563-observation-hygiene.md
```

No commit was created and no branch was switched.

## Appendix — exact command lines

```
free -g

python3 -m py_compile tools/evidence_dimensions.py tools/bound_observation_from_capture.py
python3 tools/evidence_dimensions.py --self-test

python3 tools/evidence_dimensions.py --admit-observation research/axis-a/observations/arm__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/observation.json
python3 tools/evidence_dimensions.py --admit-observation research/axis-a/observations/arm__bignum_demont_sm2__BIGNUM_DEMONT_SM2_CORRECT/observation.json
python3 tools/evidence_dimensions.py --admit-observation research/axis-a/observations/arm__bignum_demont_p521__BIGNUM_DEMONT_P521_CORRECT/observation.json

python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
python3 tools/evidence_dimensions.py --historical-audit \
  --bound-observations research/axis-a/observations \
  --out /tmp/t1196-ed-bound.csv --evidence-keys-out /tmp/t1196-ek-bound.csv
```
