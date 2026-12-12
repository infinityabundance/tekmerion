# XCII.464 variant-manifest errata (T11.92.2)

Status: this file corrects the historical claim in
`research/experiments/xcii464/variant-manifest.json`
(sha256 `8663d2f9a01b84b972ee6edc320f9c267654385a44006aa52ba7a04f8c555449`).
The original JSON is **not** edited. This errata and
`variant-manifest-reconciled.json` supersede its `kernel_status` interpretation.

## What was wrong

The original manifest records `kernel_status: "checked"` for all 150 rows. For
27 schedule rows that status was not executable-specific. Those rows carry no
per-variant `===VERDICT===` transcript; their `checked` status was transferred
from the shared standard answer digest

```
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
```

(the `ac6c4c0e…` group). An answer digest identical to the standard answer is
not a proof about the variant executable, so it cannot support `checked`.

## Honest development-population checked count

| class | rows |
| --- | --- |
| `per-variant-verdict-recorded` (a real `===VERDICT===` line binding this object) | **123** |
| `transferred-from-standard-answer` (`emitted-unchecked (transferred)`) | 27 |
| `unrecorded` | 0 |
| total | 150 |

By operator: register permutation 50 recorded, schedule reordering 23 recorded /
27 transferred, instruction substitution 50 recorded. The honest checked count
is **123**, not 150.

Transferred rows (`schedule_reordering`):
`001, 003, 004, 005, 006, 007, 008, 009, 010, 011, 012, 013, 014, 015, 022,
023, 024, 025, 028, 042, 043, 044, 045, 046, 047, 048, 049`.

Five of these are the contradictory pairs from the held-out run (old index
006/005/009/004/010 match new 000/002/006/009/010 by object digest); the new run
shows those objects fail the tactic, so no checked verdict exists for them.

## Reconciled manifest

`variant-manifest-reconciled.json` is produced by the fixed
`tools/variant_manifest.py`. The tool now marks a row `checked` only when a
per-variant verdict supplies `status=checked`, `hyp=0`, `frees=0`,
`axiom_mask=1,2,3` and the row's own `object_sha256`, and it emits
`verdict_source` (transcript path plus transcript digest) per row. It no longer
infers `checked` from an answer digest shared with the standard. Its checked
count is **123**, with 27 `emitted-unchecked`.

The reconciled file was generated with `--refresh-answers` because the
schedule/substitution answer bytes under `.bench` drifted after the original
manifest was written (documented in `research/receipts/xcii533-heldout-seed.md`
§1); answer digests in the reconciled file are therefore recomputed from current
bytes. The set of 27 transferred rows is unchanged, because transcript presence
does not depend on the answer bytes.

Full per-row classification, with evidence and counts, is in
`research/experiments/xcii533/verdict-reconciliation.json` / `.md`.
