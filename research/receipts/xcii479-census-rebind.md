# XCII.479 — censused re-bind, construction-evidence retirement, and fold gate

**Task:** P0.4 / T11.86.4.1
**Repo:** `/mnt/1tb_kingston/Tekmerion`
**Branch:** `staging` (HEAD `a4650a5ac11774c35411138a63c15cafa51cb2f5`, "T11.88.8")
**Date:** 2026-12-11
**Status:** Steps A and B **complete**. Step C (committed fold write) **not written**: the
fold shows an evidence-identity collapse that is not one of the three permitted
explanations, so the committed table was left in place (see §C.4). The subagent left the tree uncommitted; the orchestrator committed it afterwards in `b8a244f`.

---

## 0. Resource precheck

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          75          44           0           5          50
Swap:            125          86          38
```

Available RAM (50 GB) is well above `3 × 8 GB`, so the 8 GB cap is safe.

---

## A. Full census re-bind (done)

### A.1 Accepted task list

`research/axis-a/coverage.csv` (`status == official_accepted`) and the `tasks` of
`research/receipts/xcii478-current-identity-audit.json` are the same 256 tasks
(asserted equal before writing the list).

```
$ python3 - <<'PY'
import csv,json
cov=list(csv.DictReader(open('research/axis-a/coverage.csv')))
tasks=sorted(r['task'] for r in cov if r['status']=='official_accepted')
audit={t['task'] for t in json.load(open('research/receipts/xcii478-current-identity-audit.json'))['tasks']}
assert set(tasks)==audit, 'mismatch'
open('/tmp/tasks.txt','w').write('\n'.join(tasks)+'\n')
print('wrote /tmp/tasks.txt',len(tasks))
PY
wrote /tmp/tasks.txt 256
```

### A.2 Census command (verbatim)

```
$ tools/cap.sh 8G -- python3 tools/emission_census.py \
    --tasks-file /tmp/tasks.txt \
    --audit research/receipts/xcii478-current-identity-audit.json \
    > /tmp/census-committed.log 2>&1
RC=0
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/current-emission.csv rows=256
compiler_revision a4650a5ac11774c35411138a63c15cafa51cb2f5
cap.sh: group=3248347 rc=0 sampled_group_peak_rss_kb=211628 max_process_vmhwm_kb=187420
```

No task refused to emit (`refusals []`); all 256 rows were rewritten from measured
bytes. Post-run check: **0** rows carry a stale emitter digest.

### A.3 Emitter digests (current binaries, all 256 rows)

| arch | emitter | rows |
|---|---|---|
| arm | `target/debug/emit` = `3c3805760544c94cad4fc7a3437f1b48c058533fbdde3e8cafe60ecfa8d682f4` | 120 |
| x86 | `target/debug/emit_x86` = `ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283` | 136 |

### A.4 Match summary

```
matches Counter({'yes': 210, 'no': 46})
```

The 46 non-matching rows are **44 `transplanted:` coverage rows** plus the two
`bignum_madd` rows:

| task | emitted | audited | note |
|---|---|---|---|
| `arm.bignum_madd.BIGNUM_MADD_CORRECT` | `3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f` | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` | **new** at arm emitter `3c380576…`; the row was `yes` under the stale emitter `c31578c0…` |
| `x86.bignum_madd.BIGNUM_MADD_CORRECT` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278` | known; the construction record binds the current emission `ac6c4c0e…` (XCII.478) |

The 44 `transplanted:` rows (all `matches=no`; full emitted/audit digests are in
`research/axis-a/current-emission.csv`):

- **arm (22):** `arm.bignum_modadd`, `arm.bignum_moddouble`, `arm.bignum_modoptneg`,
  `arm.bignum_modsub`, `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT`,
  `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT`,
  `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT`,
  `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT`,
  `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT`,
  `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT`,
  `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT`,
  `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT`,
  `arm.bignum_mul_4_8`, `arm.bignum_mul_6_12`, `arm.bignum_mul_p256k1_alt`,
  `arm.bignum_mul_p521_alt`, `arm.bignum_optneg_p256`, `arm.bignum_optneg_p384`,
  `arm.bignum_optneg_p521`, `arm.bignum_sqr_p256k1_alt`, `arm.bignum_sqr_p521_alt`,
  `arm.word_negmodinv`
- **x86 (22):** `x86.bignum_modadd`, `x86.bignum_moddouble`, `x86.bignum_modoptneg`,
  `x86.bignum_modsub`, `x86.bignum_montmul_p256`,
  `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT`,
  `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT`,
  `x86.bignum_montmul_p384`,
  `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT`,
  `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT`,
  `x86.bignum_montmul_p521`,
  `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT`,
  `x86.bignum_montsqr_p256`, `x86.bignum_montsqr_p256_alt`,
  `x86.bignum_montsqr_p384`, `x86.bignum_montsqr_p384_alt`,
  `x86.bignum_montsqr_p521`, `x86.bignum_montsqr_p521_alt`,
  `x86.bignum_optneg_p256`, `x86.bignum_optneg_p384`, `x86.bignum_optneg_p521`,
  `x86.word_negmodinv`

Committed census sha256: `1da997fd939807a66ba26aae2965e5becc5a184e76d0fe89729e3c1b430ee5f5`.

---

## B. Retire the stale construction evidence (done)

### B.1 General tool capability

`tools/evidence_dimensions.py --recompute-construction-record` now accepts

```
--retire-evidence PATH --replacement PATH --reason TEXT
```

It finds the single `evidence` entry whose recorded `path` equals `PATH`, replaces it
in place with `{"kind": "observation", "path": REPLACEMENT, "sha256": <recomputed>,
"role": TEXT}`, and refuses (rc=2, record byte-identical) when `PATH` is absent, when
`REPLACEMENT` is missing, or when `TEXT` is empty. The replacement digest is computed
from bytes; nothing is typed. Documented in the module usage and the function
docstring. Existing defaults and behaviour are unchanged.

### B.2 Recompute command (verbatim)

```
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py \
    --recompute-construction-record \
    research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json \
    --verdict .bench/xcii439/verdict.txt \
    --answer .bench/xcii438/x86.emitter.answer \
    --retire-evidence research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json \
    --replacement research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json \
    --reason "the observation path now admits; the historical refusal is superseded (XCII.478)" \
    --attach-evidence research/evidence/x86.bignum_madd research/evidence/x86.bignum_madd/MANIFEST.json
recompute: wrote research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  task x86.bignum_madd.BIGNUM_MADD_CORRECT
  emitter_reproduces true
  hand_choices_count 1 = 1 routine-specific hand-authored text(s) + 0 still_hand_supplied of 18 historical items (derived=13, no_longer_needed=5)
  hand_authored_text PASS_CLOSE_TACTIC source=src/tools/arith_derive/pass_close.rs lines=712 keyed_on=VarArith::Madd routine_specific=true
  verdict_answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  evidence_bundle research/evidence/x86.bignum_madd/MANIFEST.json sha256=c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3 files=6
  wrote research/axis-a/construction-records/hand-choices.csv
  wrote research/axis-a/evidence-dimensions.csv (x86.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible no->no)
cap.sh: group=3260281 rc=0 sampled_group_peak_rss_kb=32956 max_process_vmhwm_kb=34668
```

The sealed verdict used is the one the record already names (`.bench/xcii439/verdict.txt`,
`CheckedVerdict … conclusion_sha256=00dd0e49… answer_sha256=ac6c4c0e…`); the answer is
`.bench/xcii438/x86.emitter.answer` (`ac6c4c0e…`). A second recompute with
`--classification research/receipts/xcii438-emitter-closing.md` restored the record's
`recomputation.classification_source` (the first pass had defaulted it empty when reusing
the existing `hand_choices.items`); the item states and evidence list were identical.

### B.3 New evidence entry (evidence[4])

```json
{
  "kind": "observation",
  "path": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json",
  "sha256": "8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284",
  "role": "the observation path now admits; the historical refusal is superseded (XCII.478)"
}
```

`refusal.json` is no longer cited (the only diff in the record besides the evidence slot
is `recomputation.recomputed_at: 2026-12-10 → 2026-12-11`; the `evidence_bundle` was
re-attached byte-identically).

### B.4 Record validation and ledger rows

```
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --check-construction-record \
    research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  independently_constructed no construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:method=hand-guided:not-independently-constructed
  currently_reproducible no construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:emitter_reproduces=true:emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927:audited=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278:exact-audited-answer-not-re-emitted
  hand_choices_items 18 derived=13 no_longer_needed=5 still_hand_supplied=0
admitted 1
```

`hand-choices.csv` row:

```
x86.bignum_madd.BIGNUM_MADD_CORRECT,true,1,12,6,13,5,0,1,18,ea8c849a7ec78408ae9dcddfc494c029f1107a883369763a43f0d9dd170a531f
```

`independently_constructed` is `no`, not `unknown`.

---

## C. Fold gate — **not written** (unexplained evidence-identity regression)

### C.1 The literal brief command, run to `/tmp` first

```
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii478-current-identity-audit.json \
    --out /tmp/evidence-dimensions-literal.csv \
    --evidence-keys-out /tmp/evidence-keys-literal.csv > /tmp/fold-literal.log 2>&1
RC=0
rows 256
observation_denominator 223 admitted, 33 refused, of 256 (historical 223/256)
current_emission_rows 256
policy_differences 1 rows 1 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=256 no=0 unknown=0
valid_proof: yes=256 no=0 unknown=0
currently_reproducible: yes=210 no=46 unknown=0
dependency_closed: yes=256 no=0 unknown=0
artifact_bound: yes=256 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=211
statement_bound: yes=256 no=0 unknown=0
revoked: yes=0 no=256 unknown=0
currently_admissible: yes=255 no=1 unknown=0
evidence_key: available=0 unavailable=256
proof_key: available=0 unavailable=256
construction_key: available=0 unavailable=256
observation_key: available=0 unavailable=256
collection_key: unknown reason=unavailable-observation-key n=256 type=ordered-log
evidence_key_admitted 0 refused 256
statement_unknown 0: -
certificate_unavailable 46 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=0 unavailable=0 current_artifact_superseded=0
freeze_authenticity: yes
bindings: statement=256/256 executable=256/256 certificate=210/256 semantics=256/256 dependencies=256/256 target_manifest=256/256 kernel=0/256 engine=0/256 configuration=0/256 ledger=256/256 observation=256/256 transcript=0/256 verdict=256/256
```

The literal command does **not** pass `--bound-observations`, so `kernel`/`engine`/
`configuration` are never supplied and **all 256 evidence keys go unavailable**
(committed table: 222 available). That is a regression of a derived identity column,
not a dimension the brief permits.

### C.2 The semantically complete fold (with the observations directory)

```
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii478-current-identity-audit.json \
    --bound-observations research/axis-a/observations \
    --out /tmp/evidence-dimensions.csv \
    --evidence-keys-out /tmp/evidence-keys.csv > /tmp/fold-trial2.log 2>&1
RC=0
rows 256
observation_denominator 223 admitted, 33 refused, of 256 (historical 223/256)
current_emission_rows 256
policy_differences 2 rows 2 negative-preservation
construction_records 1 invalid 0
currently_reproducible: yes=210 no=46 unknown=0
independently_constructed: yes=0 no=45 unknown=211
currently_admissible: yes=256 no=0 unknown=0
evidence_key: available=2 unavailable=254
collection_key: unknown reason=unavailable-observation-key n=256 type=ordered-log
evidence_key_admitted 2 refused 254
certificate_unavailable 45 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=2 unavailable=221 current_artifact_superseded=1
freeze_authenticity: yes
bindings: statement=256/256 executable=256/256 certificate=211/256 semantics=256/256 dependencies=256/256 target_manifest=256/256 kernel=2/256 engine=2/256 configuration=2/256 ledger=256/256 observation=256/256 transcript=2/256 verdict=256/256
```

### C.3 Before/after counts

| dimension | committed table | literal fold | bound-observation fold |
|---|---|---|---|
| `currently_reproducible` yes/no/unknown | 211 / 45 / 0 | 210 / 46 / 0 | 210 / 46 / 0 |
| `independently_constructed` yes/no/unknown | 0 / 45 / 211 | 0 / 45 / 211 | 0 / 45 / 211 |
| `currently_admissible` yes/no/unknown | 255 / 1 / 0 | 255 / 1 / 0 | 256 / 0 / 0 |
| certificate binding (`bindings: certificate=`) | 211/256 | 210/256 | 211/256 |
| evidence keys available | 222/256 | 0/256 | 2/256 |

The committed table's certificate count is derived from its own 256 rows (211 rows
with `matches=yes`). The committed side ledger `research/axis-a/evidence-keys.csv` is
itself stale (255 rows, 240 certificate components, 222 proof keys) relative to the
256-row dimensions table; that discrepancy predates this session and was not edited.
The fold rewrites that side ledger as well, which is a second reason the literal
command's `/tmp` keys output is not a drop-in replacement.

Changed dimension rows:

- `arm.bignum_madd.BIGNUM_MADD_CORRECT` — `currently_reproducible yes → no`
  (emitted `3bee1769…` vs audited `f6397ed4…` at arm emitter `3c380576…`). Permitted
  cause (i): a refreshed emitter digest measured a different current emission. The
  generated `policy_differences` entry records it as a negative-preservation regression
  (`policy=emission-census-v1`); `--check-dimensions` accepts it (rc 0).
- `x86.bignum_madd.BIGNUM_MADD_CORRECT` — in the bound-observation fold,
  `currently_admissible no → yes`, because the admitted observation binds the
  construction record and the current certificate supersedes the unreproduced audit
  identity. Permitted cause (ii). The literal fold leaves it `no` only because it does
  not load the observation.
- **222 evidence-key rows go `set → unavailable`** in the literal fold, and **220 rows**
  in the bound-observation fold (222 → 2). This is **not** explained by (i), (ii), or
  (iii). It is the stop condition.

### C.4 Root cause of the evidence-key collapse (pre-existing, not caused by this task)

- The committed evidence table was last written at `6545dda` ("T11.72.7", 2026-12-10
  16:32), when `Cargo.lock` was `d363bbf70e8b50a8dab7ed1ef72337e9420deaf09cf9c417572d7d1409c9e05a`.
- `96a85f3` ("T11.85", 2026-12-10 18:30) changed `Cargo.lock` to
  `ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3`. The diff is
  **only** the package version `tekmerion 0.4.1 → 0.5.1`; no dependency version changed.
- 221 of 223 `observation.json` records still record `engine.doc.cargo_lock =
  d363bbf…` and `dependency_closure … tekmerion 0.4.1`. The current `frozen.json`
  records `ceea1699…` and `tekmerion 0.5.1`, so `recompute_bound_observation` rejects
  them (`engine.cargo_lock-disagrees-with-freeze`), and their keys disappear from the
  fold. Only 2 records (the freshly re-captured x86-madd observation and one other)
  match the current freeze.
- A release-only version bump therefore invalidates the historical bound-observation
  engine provenance even though the proof bytes are unchanged. Re-binding those
  observations is a separate observation-ledger task, not a census fold, and would
  touch evidence outside this brief's allowed files. Reverting `Cargo.lock` is also out
  of scope.

Because the fold cannot preserve the 222 evidence keys and also demotes
`arm.bignum_madd`, the gating rule ("proceed only if every change is explainable by (i)
refreshed emitter digests, (ii) the x86 current-artifact supersession, or (iii) the
retired refusal evidence") fails. **The committed `evidence-dimensions.csv` was not
overwritten.** The only change written through the tool is the x86 row reason from the
Step-B recompute (`currently_reproducible` stayed `no`).

### C.5 x86 madd row (committed table after Step B)

```
x86.bignum_madd.BIGNUM_MADD_CORRECT
  currently_reproducible   no   (current-emission-sha256-mismatch: emitted=ac6c4c0e… audited=1e78c583…)
  independently_constructed no  (construction-record: method=hand-guided)
  currently_admissible      no  (strict bound observation not folded into this table)
```

The bound-observation fold would set `currently_admissible yes`; that is the correct
supersession outcome and is ready once the evidence-key regression is resolved.

---

## D. Controls (verbatim, as required)

```
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 256
dimensions_checked 2304
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
rc=0
```

Meaningful preservation checks against the trial folds:

```
$ python3 tools/evidence_dimensions.py \
    --authoritative-dimensions research/axis-a/evidence-dimensions.csv \
    --check-dimensions /tmp/evidence-dimensions-literal.csv
policy-difference arm.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible yes->no policy=emission-census-v1 regression=True
rows 256
dimensions_checked 2304
policy_differences_recorded 1
allowed_transitions 0
policy_regressions 0
rc=0

$ python3 tools/evidence_dimensions.py \
    --authoritative-dimensions research/axis-a/evidence-dimensions.csv \
    --check-dimensions /tmp/evidence-dimensions-bound.csv
policy-difference arm.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible yes->no policy=emission-census-v1 regression=True
policy-difference x86.bignum_madd.BIGNUM_MADD_CORRECT currently_admissible no->yes policy=reviewer-conjunction-v1 regression=True
rows 256
dimensions_checked 2304
policy_differences_recorded 2
allowed_transitions 0
policy_regressions 0
rc=0
```

```
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
rows 256
currently_reproducible_yes 210
currently_reproducible_not_yes 46
rc=1
```

`--check-emission` is rc=1 because 46 rows honestly differ from the audited identity
(44 transplanted + the two madd rows); it is not a tooling error. See §A.4.

```
$ python3 tools/evidence_dimensions.py --verify-authenticity research/axis-a/evidence-dimensions.csv
rows 256
authenticity_artifact: yes=256 no=0 unknown=0
authenticity_statement: yes=0 no=0 unknown=256
authenticity_certificate: yes=256 no=0 unknown=0
authenticity: yes=0 no=0 unknown=256
rc=1

$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
inventory_policy undeclared
inventory_scope no policy declared: validating the recorded artifacts is not proof that the inventory is complete
rc=0

$ python3 tools/evidence_dimensions.py --verify-authenticity research/receipts/xcii478-current-identity-audit.json
authenticity: frozen descriptor has no valid target manifest digest (`manifest_sha256`, the SHA-256 of research/sealed/targets.json)
rc=2
```

The table's statement bytes are unrecorded (`path-unrecorded`), which is a pre-existing
condition, not introduced here; artifact and certificate bytes authenticate yes=256/256.
The xcii478 audit is a current-identity audit, not a frozen descriptor, so
`--verify-authenticity` refuses it by design.

---

## E. `git status --short`

```
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/observations/index.json
 M research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/capture.log.gz
 M research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json
 D research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json
 M research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/run/manifest.txt
 M research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/run/sealed.ml
 M tools/evidence_dimensions.py
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/emit.log
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/emitted.answer
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/run/manifest.attempt1.txt
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/verdict.transcript.gz
?? research/receipts/xcii478-current-identity-audit.json
?? research/receipts/xcii478-fresh-current-identity.md
?? tools/emission_census.py
```

The observation-directory changes above predate this session (the previous subagent's
fresh x86 capture); this session changed only `tools/evidence_dimensions.py`,
`current-emission.csv`, the x86 construction record + `hand-choices.csv`, one reason
cell of `evidence-dimensions.csv`, and added this receipt. Nothing was committed or
pushed.

---

## F. Honest boundary and what would unblock the table write

1. **Census (complete):** all 256 accepted rows now carry the current emitter digests
   and measured emissions. 210 re-emit the audited identity; 46 do not (44 transplanted,
   `arm.bignum_madd`, `x86.bignum_madd`). `arm.bignum_madd` is a genuine new measurement
   at the current arm emitter, not a stale-digest artifact.
2. **Construction record (complete):** the x86 record cites the admitted bound
   observation instead of the removed `refusal.json`, validates, and derives
   `independently_constructed = no`.
3. **Table write (blocked):** the full fold cannot preserve the 222 evidence keys
   because 221 bound observations record `Cargo.lock d363bbf…` / `tekmerion 0.4.1`,
   while the current freeze is `ceea1699…` / `tekmerion 0.5.1`. Unblocking requires one
   of: (a) a separate task to re-adjudicate/re-capture the 221 observations against the
   current freeze (touches the observation ledger), or (b) an explicit decision record
   that accepts `evidence_key = unavailable` for those rows and the `arm.bignum_madd`
   demotion. Neither is authorised by this brief.
4. `--check-emission` cannot return 0 while 46 rows honestly differ; the brief's
   acceptance line is reported here as rc=1 with the full reason set rather than
   coerced.

## Commit evidence

The census/construction-record changes and this receipt were committed in
`b8a244f` (`T11.86.4: rebind the census and record current ARM adjudication`).
The note above about the uncommitted tree describes the working state at the time of writing.
