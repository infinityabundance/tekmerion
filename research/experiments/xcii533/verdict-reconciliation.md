# XCII.533 verdict reconciliation (T11.92.2 / .4 / .5 / .13)

Date: 2026-12-12. Branch: `staging` (no commit, no push). Generated from the
two committed manifests; no HOL run and no kernel re-execution was required.

This record reconciles the five contradictory schedule rows between the
XCII.464 development population and the XCII.533 held-out run, and classifies
every XCII.464 row by the evidence that actually supports its status.

## Sources

| item | value |
| --- | --- |
| old_manifest | `research/experiments/xcii464/variant-manifest.json` |
| old_manifest_sha256 | `8663d2f9a01b84b972ee6edc320f9c267654385a44006aa52ba7a04f8c555449` |
| new_manifest | `research/experiments/xcii533/variant-manifest.json` |
| new_manifest_sha256 | `ff011a80d296b516e2b1577fad2f98b5d9503dcb844f30f8da06d4754cdd9b3e` |
| standard_answer_sha256 | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |

## 1. Criteria

- **per-variant-verdict-recorded** — a per-variant ===VERDICT=== transcript binding status=checked, hyp=0, frees=0, axiom_mask=1,2,3 and the row object_sha256, with the transcript path and digest recorded.
- **transferred-from-standard-answer** — no per-variant verdict line; the recorded checked status was inferred because answer_sha256 equals the standard answer digest.
- **unrecorded** — neither a per-variant verdict line nor a standard-answer transfer.

A row is `per-variant-verdict-recorded` only when a real `===VERDICT===`
transcript binds `status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`
and the row’s own `object_sha256`. A shared answer digest is not a verdict.

## 2. Five contradictory schedule pairs

The mapping is derived from equal `object_sha256` values, not from a supplied table.

| new idx | old idx | object_sha256 | old answer | new answer | old recorded | old evidence | new status | corrected old-row status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 000 | 006 | `35b7a6f113200cec6427c54175ce7968b85f7afee803f48ef7d32fdc54f77a1b` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | no verdict line; no transcript candidate; answer == standard | tactic-failed | emitted-unchecked (transferred) |
| 002 | 005 | `bace43e425981a3e79a6acff2bd6f3725a0dfee3690cbc705058e889b8b95a16` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | no verdict line; no transcript candidate; answer == standard | tactic-failed | emitted-unchecked (transferred) |
| 006 | 009 | `779de6f0c90f190f1cb69073f4feb4b3c72adf77a0cfa56df53296b63a0f0839` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | no verdict line; no transcript candidate; answer == standard | tactic-failed | emitted-unchecked (transferred) |
| 009 | 004 | `88b5970966ce872403f890f7b7f2304a03dee4eef9f30aae9914b865291b326e` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | no verdict line; no transcript candidate; answer == standard | tactic-failed | emitted-unchecked (transferred) |
| 010 | 010 | `3a59e42063bbc0ad074c91a12b6cd2b099c53193d452bd937ef44cee30d21ffa` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | checked | no verdict line; no transcript candidate; answer == standard | tactic-failed | emitted-unchecked (transferred) |

For all five pairs both sides’ answer digests equal the standard answer
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`. The old `checked` status therefore
rested on answer-digest identity, not on an executable-specific verdict. The new
XCII.533 run shows the same object fails the tactic (`closed=false`, no verdict),
so neither side has a checked verdict for these five objects.

## 3. Classification of all 150 XCII.464 rows

| class | count |
| --- | --- |
| per-variant-verdict-recorded | 123 |
| transferred-from-standard-answer | 27 |
| unrecorded | 0 |
| total | 150 |

| operator | per-variant-verdict-recorded | transferred-from-standard-answer | unrecorded | total |
| --- | --- | --- | --- | --- |
| register_permutation | 50 | 0 | 0 | 50 |
| schedule_reordering | 23 | 27 | 0 | 50 |
| instruction_substitution | 50 | 0 | 0 | 50 |

### Transferred rows

- `schedule_reordering`: 001, 003, 004, 005, 006, 007, 008, 009, 010, 011, 012, 013, 014, 015, 022, 023, 024, 025, 028, 042, 043, 044, 045, 046, 047, 048, 049 (27 rows)

Every per-variant-verdict-recorded row carries a `verdict_source` transcript path
and transcript digest in the JSON `rows` array; the transferred rows carry `null`.

## 4. Consequence

The honest development-population checked count is **123** rows with a real
per-variant verdict (register 50, schedule 23, substitution 50), not 150. The 27
schedule rows whose answer equals the standard answer are
`emitted-unchecked (transferred)`. See `variant-manifest-errata.md`.
