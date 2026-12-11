# XCII.502 — historical observation validity is separate from current-engine freshness (T11.90.1/.2/.3)

**Branch:** `staging` · **Base:** `deadfc874c81217c5ebe09e81234b020abe932fa` (T11.90 intake)
**Scope:** `tools/evidence_dimensions.py`, `research/axis-a/evidence-dimensions.csv`,
`research/axis-a/current-emission.csv`, `research/receipts/xcii502-evidence-migration.md`.
No `src/**`, no proof bytes, no HOL run, no hand-edited evidence value.

## 0. Boundary, stated first

This receipt separates four things that were previously conflated:

1. **Historical observation validity** — whether a `bound-observation/v1` record is
   internally consistent and its `K_proof`/`K_construction`/`K_observation` reproduce
   from its own recorded bytes.
2. **Current-engine freshness** — whether the engine recorded in that observation is
   still the engine in the current freeze (`engine_freeze_match`). This is a *cell*,
   not a refusal.
3. **Mathematical certificate validity** — unchanged; still the seven `K_proof`
   components.
4. **Current construction reproducibility** — unchanged; still the emission census
   (`currently_reproducible`, source-identity bound).

A version-only freeze bump (`0.4.1 → 0.5.1`) must **not** erase valid historical
mathematical evidence. A *mismatched internal* engine identity is still a refusal.
No new proof is produced and no coverage row is added. `engine_freeze_match = no` means
"the observation recorded an older engine", not "the observation is invalid".

## 1. The change in `recompute_bound_observation`

`recompute_bound_observation` previously appended two hard problems when an
observation's recorded `Cargo.lock` digest or `dependency_closure` differed from the
current freeze. Because 220 of 223 bound observations record the 0.4.1 engine and the
current freeze is 0.5.1, that collapsed every historical key on a full fold.

The two `engine.cargo_lock-disagrees-with-freeze` /
`engine.dependency_closure-disagrees-with-freeze` problems are replaced by a non-fatal
cell. The recorded `Cargo.lock` digest is treated as capture-time provenance: the tool
checks the record's **internal** shape (a present record with a well-formed digest) and
does **not** re-hash the live `Cargo.lock`, which is current engine state. The result is
returned as:

```
recomputed["engine_freeze_match"] = {
    "value": "yes" | "no" | "unknown",
    "recorded_cargo_lock_sha256": ...,
    "current_cargo_lock_sha256": ...,
    "recorded_dependency_closure": ...,
    "current_dependency_closure": ...,
    "cargo_lock_match": bool,
    "dependency_closure_match": bool,
    "reason": ...,
}
```

Kept as hard refusals (internal inconsistency): unreadable/non-dict `engine.doc`
(`engine:doc-unreadable`), missing/malformed recorded digests
(`engine.cargo_lock:digest-unrecorded`, `engine.binaries[i]:digest-unrecorded`),
`recorded-absent`, and `engine:identity-mismatch` / `engine:identity-sha256-missing`.
`engine_live_bytes` is unchanged (per-binary `yes`/`no`/`unknown`, non-fatal).

`K_construction` is still computed from the recorded engine document; `K_observation`
is unaffected. Only the freshness cell changes.

## 2. Table schema

The committed table now uses the generator's full schema plus one freshness cell —
**27 columns** (the 26 generator columns + `engine_freeze_match`):

```
task,evidence_key,evidence_key_reason,
historically_accepted,…,currently_admissible,        (9 dimensions)
…_reason ×9,
construction_policy,admission_policy,reproducibility_policy,policy_differences,assessments,
engine_freeze_match
```

The 6 columns absent from the old 21-column table are
`construction_policy`, `admission_policy`, `reproducibility_policy`,
`policy_differences`, `assessments`, `engine_freeze_match`.

## 3. Dimension split (current-engine cell vs the nine historical dimensions)

Strict admission over the observation directory (re-hashes files only; no proof
inspection):

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
observations 256
admitted 223
refused 33
denominator 223 admitted, 33 refused, of 256 (historical 223/256)
engine_live_bytes mismatch=223 unknown=0 (construction pin retained; not a K_proof input)
engine_freeze_match yes=3 no=220 unknown=0 (current freshness; historical validity unaffected)
```

Before this change the same command admitted **3** and refused **253**
(220 of the refusals were solely the freeze mismatch).

The committed table's new cell:

```
engine_freeze_match: yes=3 no=220 unknown=33
```

(`unknown` = the 33 tasks whose only observation is a recorded refusal.) The nine
historical dimensions are unchanged by the engine split:

```
historically_accepted: yes=256 no=0 unknown=0
valid_proof: yes=256 no=0 unknown=0
currently_reproducible: yes=210 no=46 unknown=0
dependency_closed: yes=256 no=0 unknown=0
artifact_bound: yes=256 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=211
statement_bound: yes=256 no=0 unknown=0
revoked: yes=0 no=256 unknown=0
currently_admissible: yes=256 no=0 unknown=0
```

## 4. New focused tests

Added to the tool self-test (`python3 tools/evidence_dimensions.py --self-test`,
**86 cases**, all pass):

```
self-test ok a current-engine observation reports engine_freeze_match yes
self-test ok a 0.4.1 observation stays historically valid under a 0.5.1 freeze
self-test ok a historical observation reports engine_freeze_match no
self-test ok a version-only freeze change keeps K_construction
self-test ok a version-only freeze change keeps K_observation
self-test ok a version-only freeze change keeps K_proof
self-test ok a mismatched internal engine identity is refused despite the freeze split
self-test ok a missing engine document is refused
self-test ok a missing engine identity_sha256 is refused
```

The source-identity unit tests are unaffected: `python3 tests/test_evidence_source_identity.py`
→ `Ran 7 tests … OK`.

## 5. Full fold

Pre-migration header and row count:

```
$ head -1 /tmp/evidence-dimensions.premigration.csv
task,evidence_key,evidence_key_reason,historically_accepted,valid_proof,currently_reproducible,dependency_closed,artifact_bound,independently_constructed,statement_bound,revoked,currently_admissible,historically_accepted_reason,valid_proof_reason,currently_reproducible_reason,dependency_closed_reason,artifact_bound_reason,independently_constructed_reason,statement_bound_reason,revoked_reason,currently_admissible_reason
$ wc -l /tmp/evidence-dimensions.premigration.csv
257 /tmp/evidence-dimensions.premigration.csv      # 256 data rows, 21 columns
```

The literal brief command with the default audit refuses, because the default
`xcii329` audit's engine identity is stale relative to the 0.5.1 freeze:

```
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations --out /tmp/probe.csv
refusing: engine binding is not fresh: audit engine_sha256=ea4ed837… is stale (current ebc4a97a…)
rc=2
```

The fresh current-identity audit `xcii478` has **identical per-task `answer_sha256`
values** to `xcii329` (0 of 256 differ; only its freeze-level bindings are current), so
using it changes no cell. The full fold was therefore run as:

```
$ python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii478-current-identity-audit.json \
    --bound-observations research/axis-a/observations \
    --out research/axis-a/evidence-dimensions.csv \
    --evidence-keys-out /tmp/xcii502-evidence-keys.csv
wrote research/axis-a/evidence-dimensions.csv
wrote /tmp/xcii502-evidence-keys.csv
rows 256
observation_denominator 223 admitted, 34 refused, of 256 (historical 223/255)
current_emission_rows 256
policy_differences 1 rows 1 negative-preservation
construction_records 1 invalid 0
…
evidence_key: available=222 unavailable=34
proof_key: available=222 unavailable=34
construction_key: available=222 unavailable=34
observation_key: available=222 unavailable=34
collection_key: unknown reason=unavailable-observation-key n=256 type=ordered-log
evidence_key_admitted 222 refused 34
bound_observations: used=222 unavailable=1 current_artifact_superseded=30
bindings: statement=256/256 executable=256/256 certificate=240/256 semantics=256/256 dependencies=256/256 target_manifest=256/256 kernel=222/256 engine=222/256 configuration=222/256 ledger=256/256 observation=256/256 transcript=222/256 verdict=256/256
```

`--evidence-keys-out` was redirected to `/tmp` so that only the allowed files change;
`research/axis-a/evidence-keys.csv` is byte-unchanged.

(The denominator counts unique task directories. `x86.bignum_madd` carries **both** an
`observation.json` and a historical `refusal.json`, so `223 admitted + 34 refused` spans
256 unique directories; the overlap is that one directory.)

**Evidence-key restoration.** The pre-migration table had 223 available keys. The fold
now restores **222** (up from 3 at the collapsed state). The 222 are the 220 observations
that record the 0.4.1 engine plus 2 of the 3 observations that record 0.5.1. The one key
that does *not* return is `x86.bignum_madd.BIGNUM_MADD_CORRECT`; see §8 — its
current-artifact supersession is stale because the current emitter now emits a different
answer, not because of the engine freeze.

## 6. Release build, census, `--check-emission`

```
$ tools/cap.sh 8G -- cargo build --release --offline --bin emit --bin emit_x86
   Compiling tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 18.01s
cap.sh: group=4155761 rc=0 sampled_group_peak_rss_kb=2308312 max_process_vmhwm_kb=2359648
```

The census tool emits with the `target/debug` emitters (`evidence_dimensions.EMITTER`),
so those were also rebuilt from the same source to keep the emitted bytes and the
recorded source identity consistent:

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.03s
cap.sh: group=4156346 rc=0 sampled_group_peak_rss_kb=568652 max_process_vmhwm_kb=397400
```

Census regenerated at the final source revision (256 accepted tasks, `xcii478` audit):

```
$ python3 tools/emission_census.py --tasks-file /tmp/accepted-tasks.txt \
    --audit research/receipts/xcii478-current-identity-audit.json
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/current-emission.csv rows=256
compiler_revision deadfc874c81217c5ebe09e81234b020abe932fa
emitter_source_sha256 cd1492799a23e15983385e951b9ecc5cb38b8db8817a82d7aab8c68c0cc3b625
… (256 task lines)
```

`--check-emission` (the required check). It exits 1 because 46 rows are genuine
emission mismatches, not because of staleness:

```
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
emitter_source_sha256 cd1492799a23e15983385e951b9ecc5cb38b8db8817a82d7aab8c68c0cc3b625
emitter_binary_sha256 arm=013fe67d782d5cc1ca2e00f01033819af8b74ab69be06608661f6a84811ce70c
emitter_binary_sha256 x86=28411ccfa35a02dba84719be5fc865e6308f78a84a896d2277bf15fa57ebb8c0
rows 256
currently_reproducible_yes 210
currently_reproducible_not_yes 46
```

This is the required non-zero result: **210 yes / 46 not yes**, not `0 yes / 256 not`.
All 46 are `current-emission-sha256-mismatch` — the genuine emission mismatches
(44 transplanted + 2 madd, the split recorded at XCII.488).

## 7. `--check-dimensions`

Self-check of the committed table:

```
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 256
dimensions_checked 2304
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
rc=0
```

Against the pre-migration committed table (the decisive preservation check):

```
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv \
      --authoritative-dimensions /tmp/evidence-dimensions.premigration.csv
policy-difference arm.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible yes->no policy=emission-census-v1 regression=True
rows 256
dimensions_checked 2304
policy_differences_recorded 1
allowed_transitions 0
policy_regressions 0
rc=0
```

The single dimension difference is recorded with its policy and its regenerated
reason; `policy_regressions 0` means no negative was erased without a recorded entry.

## 8. The 212 policy differences — computed breakdown

**Method.** Two folds were compared cell-by-cell over the nine dimensions, and the
`policy_differences` entries were parsed as JSON:

* `P` = the pre-T11.89.12 table (`76bdf1f^:research/axis-a/evidence-dimensions.csv`),
  before the one-row x86 update.
* `M` = the current pre-migration table (`/tmp/evidence-dimensions.premigration.csv`,
  21 columns).
* `S` = the fold with the census **as committed** (source identity `45dda7…`, before
  rebinding) — the state the brief describes.
* `F` = the migrated table (census rebound to `cd1492…`).

```
historical 212-class (S vs P)          = 212
    currently_reproducible yes->unknown : 210   (stale emitter source)
    currently_reproducible yes->no      :   1   (arm.bignum_madd; committed census says no)
    currently_admissible   no->yes      :   1   (x86.bignum_madd current-artifact admission)
S vs current pre-migration (S vs M)    = 211
    currently_reproducible yes->unknown : 210
    currently_reproducible yes->no      :   1
migrated vs pre-migration (F vs M)     =   1
    currently_reproducible yes->no      :   1
new columns added                      =   6
```

**Breakdown of the 212** (sum 212):

| category | count | contents |
|---|---:|---|
| (a) historical/carried | **211** | 210 `currently_reproducible yes->unknown` (the committed census's source identity `45dda7…` no longer equals the measured `cd1492…`) + 1 `currently_reproducible yes->no` on `arm.bignum_madd` (the committed table predates the census row that records this emission as `no`) |
| (b) schema projection (new columns) | **0** | the 6 added columns (`construction_policy`, `admission_policy`, `reproducibility_policy`, `policy_differences`, `assessments`, `engine_freeze_match`) add no dimension-value difference |
| (c) new | **1** | `x86.bignum_madd currently_admissible no->yes` — the current-artifact bound observation admitted by T11.89.12 |

In the current tree the (c) promotion is already committed, so the same comparison
against the current pre-migration table yields **211** (the 212 minus the already-applied
x86 admission). After rebinding the census, the migrated table differs from the
pre-migration table by exactly **1** entry — `arm.bignum_madd currently_reproducible
yes->no` — a real change caused by the rebound emission, recorded as a negative→positive-
preservation difference with `policy=emission-census-v1`.

## 9. Files changed and residuals

```
$ git status --short
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M tools/evidence_dimensions.py
?? research/receipts/xcii502-evidence-migration.md
```

Only the allowed files changed. Residuals, recorded rather than papered over:

* **x86 madd evidence key.** The rebound census records the current emitter emitting
  `a4ac6d62…` for `x86.bignum_madd`, while the committed current-artifact observation
  binds `ac6c4c0e…`. The supersession gate therefore no longer matches, so that row's
  `evidence_key` is `unknown` (reason names the certificate mismatch). This is a real
  current-emitter change (the source moved after the census), not a historical-engine
  refusal; 222 of the 223 observation-backed keys are restored. Re-binding it would
  require a fresh emission/verdict and is out of scope ("no new proof").
* **`freeze_authenticity: no`.** Rebuilding `target/release/emit{,_x86}` changed their
  bytes relative to the digests pinned in `research/sealed/frozen.json`, so the
  descriptor's live-byte authenticity reports `no` for those two records. The *recorded*
  engine identity used by `K_construction` is unchanged (the identity is derived from the
  recorded descriptor, and `xcii478` matches it). This is a current-build statement, not
  a historical-validity statement.
* **`tests/evidence_lifecycle.rs::regenerated_dimensions_reproduce_the_hand_guided_row`
  is stale independently of this change.** It still asserts `222 admitted`, `no=45
  unknown=211` and `observation_denominator 222 admitted` — all of which predate the
  223rd observation and the census rebind. It is outside this task's allowed file set and
  was not modified.

**No new proof, verdict, capability or coverage row is claimed.** The migration changes
which fields are *refusals* versus *reported cells*; it does not change any proof byte.
