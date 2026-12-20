# Post-lock clean-provenance self-contained headline (T11.120.5)

Deterministic output of `tools/clean_provenance_status.py --write`; do not hand-edit.

This is a **separate third headline** over the 279 official accepted rows. It is not the 279/898 historical accepted count, not the 246 strict self-contained accepted (+33 pending repair) status, and not an independent-construction claim.

- headline: **1 post-lock clean-provenance self-contained accepted row(s) (demo.a.CLEAN)**
- rule id: `post-lock-clean-provenance-self-contained-accepted`
- rule: A row counts for the third headline iff it is official_accepted in research/axis-a/coverage.csv; its committed construction-receipt commit is strictly after the decision-0002 lock commit timestamp (2026-12-16T10:42:19Z, commit 84b59dba7e3a9e0da6092d7e91d288789f340dd4); its origin exposure summary and every origin/template exposure class are exactly post-lock-no-human-proof-recorded (no consulted-proof-derived, mixed, pre-lock-* or unknown-needs-review class; every matched template records human_proof_consulted beginning with 'no'); any committed construction record must record human_proof_consulted beginning with 'no' and must not be unknown (a reserve-spent/public-diagnostic development-exposed label with human_proof_consulted=no is recorded as a caveat, not treated as human-proof consultation); and its answer is strictly self-contained (scanner status self_contained, strict_admission_eligible=true, zero unbound identifiers). Post-lock rows with consulted/mixed/unknown provenance or unbound answers are excluded.
- lock decision: `research/decisions/0002-lock.md` commit `84b59dba7e3a9e0da6092d7e91d288789f340dd4` (2026-12-16T10:42:19Z)
- locked rule: locked rule text

## Counts

- official accepted rows: **3**
- strict self-contained accepted: **2**
- strict pending repair: **1**
- post-lock rows (exact commit boundary): **2**
- included third-headline rows: **1**
- excluded post-lock rows: **1**
- calendar-day sensitivity (2026-12-16): post-lock rows **3**, included **1**, excluded **2**
- classified unmatched rows from template provenance: **2** (unresolved **1**)

## Included rows (goal metric to grow)

| task | arch | construction receipt | build date | origin exposure | row construction exposure | construction record exposure / human proof | self-contained | answer sha256 |
|---|---|---|---|---|---|---|---|---|
| `demo.a.CLEAN` | x86 | `research/receipts/demo.a.CLEAN.md` | 2026-12-16 | `post-lock-no-human-proof-recorded` | `candidate-clean` | `development-exposed` / `no (public diagnostic)` | `self_contained` | `bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb` |

## Excluded post-lock rows

| task | origin exposure | construction exposure | self-contained | exclusion reasons |
|---|---|---|---|---|
| `demo.b.CONSULTED` | `consulted-proof-derived` | `candidate-clean` | `self_contained` | origin exposure summary is 'consulted-proof-derived', not 'post-lock-no-human-proof-recorded'; origin exposure classes are ['consulted-proof-derived'], not exclusively 'post-lock-no-human-proof-recorded'; provenance includes consulted-proof-derived |

## Lock-boundary sensitivity

The primary boundary is the exact decision-0002 commit timestamp (2026-12-16T10:42:19Z). If the boundary were instead the calendar date 2026-12-16 (>=00:00Z), the same included row remains and the two pre-timestamp consulted-proof-derived rows on that date are still excluded (consulted provenance).

Calendar-date excluded rows:

| task | origin exposure | exclusion reasons |
|---|---|---|
| `demo.b.CONSULTED` | `consulted-proof-derived` | origin exposure summary is 'consulted-proof-derived', not 'post-lock-no-human-proof-recorded'; origin exposure classes are ['consulted-proof-derived'], not exclusively 'post-lock-no-human-proof-recorded'; provenance includes consulted-proof-derived |
| `demo.c.PRELOCK` | `post-lock-no-human-proof-recorded` | template tag 'tplmissing' is missing from the template map; self_contained_status is 'not_self_contained', not 'self_contained'; strict_admission_eligible is False, not True; unbound identifiers: ['foo']; scanner status is 'unbound', not 'self_contained'; scanner reports unbound identifiers: ['foo'] |

## Sources

- `research/axis-a/coverage.csv` (`1dab8e03392fa589f1a91226b33bae3aa4291b1116182770014841bf39292696`)
- `research/axis-a/template-provenance-rows.json` (`8857f2041e76244c55e726bd16f3434aa9d74bc2e280837fd82fbf1f57c582fd`)
- `research/axis-a/template-provenance.json` (`0bfc94913d1af525f8fb35c17ea28ccbaf18d4aa3251c997a0909781e13ea8fc`)
- `research/axis-a/answer-self-containment.json` (`4186484e21ee2c66aaafc908209260e2ddc8a46806f38e108c07570c49ced82a`)
- `research/axis-a/self-containment-admission-status.json` (`1fb964bcae0bce9ea25267d779eb27c2133a621dc12d6ed76145abf13fec2828`)
- `research/decisions/0002-lock.md` (`481d51b4825dd4f50a616ca8c1c2376276a9ee1a8706371355542d645308e6be`)
- `research/construction/demo.a.json` (`30a514e667cfcd46059371705513cf1b3ef5369c593eef3d8e9226c31b48e3ca`)

