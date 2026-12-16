# XCII.677 — exposure ledger constructor record and standing rule (T11.109.5)

- **Task:** T11.109.5 — record the p384 human-proof consultation in the exposure ledger and adopt the standing rule against future human-proof consultation.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `97f3699`.
- **Scope:** exposure-ledger additive record, two p384 construction-record notes and evidence-digest refresh, regenerated `hand-choices.csv`, and decision record `0002`. No canonical coverage/evidence ledger cell was hand-edited; no historical receipt was edited; nothing was committed, pushed, tagged, or switched.

## 0. Schema inspection and limit

`research/axis-a/construction-exposure.json` has schema id
`tekmerion.construction-exposure.v1` and the top-level keys `schema`,
`generated_for`, `repository_commit`, `source_receipt`, `sealed_manifest`,
`sealed_manifest_sha256`, `question`, `classes`, `rule`, `targets`, `summary`,
`ruling`, `disclosure`. `targets` is a list of 91 target records; `summary`
counts the target classes and is cross-checked against `targets` by
`tools/research_dashboard.py` (lines 525–549). There is **no JSON-schema
validator and no constructors/decoders section** in the `v1` schema or in any
tool/test; `tools/research_dashboard.py` reads only `targets`, `summary`,
`ruling`, and `disclosure`.

Accordingly the ledger change is **additive**: a clearly labelled top-level
`constructors` list records the `MontShiftCancel` / `decode_mont_shift_cancel`
decoder built with human-proof consultation. No existing target entry, class,
`summary`, `ruling`, or `disclosure` value was changed. The additive section is
outside the original `v1` schema and is not read by the dashboard; this schema
limit is recorded here rather than pretending it was a validated field.
(`research/axis-a/construction-exposure.md` was not edited because it is outside
this task's allowed file set.)

Added record fields:

- `constructor`: `MontShiftCancel`;
- `decoder`: `decode_mont_shift_cancel`, `source`: `src/tools/emit.rs`;
- `targets`: the two x86 p384 tasks;
- `human_proof_consulted`: `yes`, `exposure_class`: `development-exposed`;
- `evidence`: §2 lines 126–142 quote from
  `research/receipts/xcii667-x86-demont-p384.md` and a reading that the decoder
  was built while both human proof files were read read-only;
- `receipt` / `receipt_pointer`: XCII.667, §2 lines 126–142;
- `note`: identifies the additive schema limit and points to decision `0002`.

New `construction-exposure.json` sha256:
`5d26d2e006f540004b0390db682df8716f857ce5b697e3b4bdce6c98caf17221`.

## 1. p384 construction records and hand-choices ledger

Both records
`research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json`
and
`research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json`
now explicitly state in `exposure.reason` and `exposure.human_proof_consultation`
that the decoded shift-cancel decoder (`MontShiftCancel` /
`decode_mont_shift_cancel`) was built with human-proof consultation, while
keeping `human_proof_consulted=yes`, `exposure_class=development-exposed`, and
`independently_constructed=false`. Their `evidence` entry for
`research/axis-a/construction-exposure.json` was refreshed to the new digest
above (otherwise validation would refuse the stale hash).

The derived ledger `research/axis-a/construction-records/hand-choices.csv` was
regenerated through the sanctioned helper
`evidence_dimensions._regenerate_hand_choices_ledger`. Only the two p384
`record_sha256` cells changed; no hand-choice count or item was altered
(counts remain: cmadd 4, p384 0, p384_alt 0, madd 1; total 5). New CSV sha256:
`9859e1aabf003a87d365b7905b7478eddd7868fd3c439c0032dc59d2fa84bbaf`.

## 2. Standing-rule decision record

Added `research/decisions/0002-constructor-development-without-human-proofs.md`.
It states the standing rule: constructors are developed only from failure
output, the private corpus and mutated objects, never from human proofs;
failure/obstruction witnesses (`XCII.630`, `XCII.648`) are the substitute;
XCII.667 is the last consulted case; and any consulted constructor/target is
permanently development-exposed.

## 3. Validation commands and verbatim outputs

```text
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json
construction_record x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT
  path research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json
  sha256 bfc9f4f0173b69483488e3085d62db0c8694f17144ec84bfc39431374fe7505a
  method emitter
  object_sha256 e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f
  statement_frozen_sha256 5f79eed815e5a33414dcd50269054737cdd7d8773b965efe895e41c55d4eafe4
  expected_conclusion_sha256 3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b
  answer_sha256 b9e361d0afeb439df3974385b57ae6940f1b5afa682eb242b5bb42e2d73b7b12
  conclusion_sha256 3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b
  answer_binding differs=false binds=sealed_verdict_answer_sha256
  emitter_reproduces yes
  independently_constructed no construction-record:research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json:method=emitter:not-independently-constructed
  currently_reproducible unknown construction-record:research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json:emitter_reproduces=true;no-current-emission-row
  hand_choices_count 0
  hand_choices_items 6 derived=6 no_longer_needed=0 still_hand_supplied=0
  hand_authored_texts 3 routine_specific=0
  hand_premises 4
  hand_terminal_stitch_facts 2
admitted 1
RC=0

$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json
construction_record x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT
  path research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json
  sha256 bf9e964926ba31828c38f8ebf206b1ec955fb80b3b0a95b34eb1638fca5181d3
  method emitter
  object_sha256 6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014
  statement_frozen_sha256 7b2f4cd0dc1d80c99cec2e2fee3c70cdad82799807c57f7c211fb1bc4ae0a6f8
  expected_conclusion_sha256 5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508
  answer_sha256 c493b8ceffb70fa58030ca505dffa2b8c3560d104b21f3899fb241bb6ddd8488
  conclusion_sha256 5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508
  answer_binding differs=false binds=sealed_verdict_answer_sha256
  emitter_reproduces yes
  independently_constructed no construction-record:research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json:method=emitter:not-independently-constructed
  currently_reproducible unknown construction-record:research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json:emitter_reproduces=true;no-current-emission-row
  hand_choices_count 0
  hand_choices_items 6 derived=6 no_longer_needed=0 still_hand_supplied=0
  hand_authored_texts 3 routine_specific=0
  hand_premises 4
  hand_terminal_stitch_facts 2
admitted 1
RC=0

$ python3 tools/hand_choices.py
hand_choices: research/axis-a/construction-records
x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
x86 demont_p384: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
x86 demont_p384_alt: 0 routine-specific hand-authored texts + 0 still-hand-supplied historical items (6 derived, 0 no longer needed of 6)
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
TOTAL: 5 hand choice(s) across 4 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 29 derived, 5 no longer needed; historical 23 premises + 11 terminal-stitch facts)
RC=0

$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=276/898, unsupported=622; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
RC=0

$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
LINT_RC=0
```

## 4. Changed files

- `research/axis-a/construction-exposure.json` — additive `constructors` record (targets/summary unchanged).
- `research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json` — decoder-consultation note; exposure fields kept; ledger evidence digest refreshed.
- `research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json` — same.
- `research/axis-a/construction-records/hand-choices.csv` — regenerated via sanctioned helper.
- `research/decisions/0002-constructor-development-without-human-proofs.md` — new standing-rule decision record.
- `research/receipts/xcii677-exposure-policy.md` (this receipt).

## 5. Honesty and limits

- The exposure ledger's `v1` schema has no constructor/decoder section and no
  validator for one; the new top-level `constructors` list is additive,
  documented, and ignored by the dashboard. No existing target entry or class
  was changed.
- `research/axis-a/construction-exposure.md` remains at its historical content
  because it was outside the allowed edit set; the JSON is the machine-readable
  ledger updated here.
- The hand-choice count was not reduced or gamed: counts are unchanged (total
  5; p384 rows 0). Only record digests moved after the notes/digest refresh.
- XCII.667's consultation remains permanent exposure; no clean or sealed claim
  is made for the p384 pair.
