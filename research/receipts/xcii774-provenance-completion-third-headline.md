# XCII.774 — T11.120.4 + T11.120.5 provenance completion and third headline

- **Date:** 2026-12-19
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Tasks:** T11.120.4 (P0) classify the 171 unmatched rows from git history; T11.120.5 (P0) publish the third headline
- **Base state line** (`git --no-optional-locks status --short --branch` before work):
  `## staging...origin/staging [ahead 310]`; HEAD `a7e58a66f55114421223f80546566b59869ad745`
  (`T11.120.1: final attempt-2 memory run at host-safe cap with RSS sampling`)
- **Result in one line:** All **171** unmatched rows are now explicitly classified
  from their committed construction receipt, source route and read-only git
  history (**24 consulted-proof-derived**, **147 pre-lock-unknown**, all **171
  pre-lock**, **0 unresolved**, **0 remaining `unknown-needs-review`**), all 108
  existing template matches are unchanged, and a separate third headline is
  published: **1 post-lock clean-provenance self-contained accepted row**
  (`x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT`), separate from
  the 279/898 historical ledger, the 246 self-contained accepted + 33 pending
  repair strict status, and any independent-construction claim (none). No proof
  file was read; the exposure log remains 0 lines; no coverage/admission/answer
  ledger was edited.

## 1. T11.120.4 — unmatched-row classification

`tools/template_provenance.py` now classifies every row without a scanned
template match from:

1. its committed `coverage.csv` construction receipt (`generated:<receipt>` /
   `transplanted:<receipt>`), with the receipt's introducing commit and full
   ISO commit timestamp from read-only `git log --reverse --diff-filter=A`;
2. its route, source file(s) and route-introducing token from a deterministic
   route map, with the introducing commit/date from read-only
   `git log --reverse -S <token> -- <source files>`;
3. the committed construction-exposure ledger and disclosed-development
   allowlist for row construction-exposure overrides (never inferred).

Each unmatched row now records `origin_classification` with status, route id,
source files, introducing token/commit/date/subject/method, build receipt and
commit/date, lock relation, exposure class, human-proof finding, evidence paths
and notes; `origin_resolution`, construction receipt fields and (for all rows)
the construction-receipt lock relation are also recorded. Genuine unresolved
rows would stay `unknown-needs-review` with an explicit reason; none remain.

Classification breakdown (actual committed counts):

```text
accepted_rows=279 rows_matched=108 rows_classified=171 rows_unresolved=0
unmatched_by_exposure: consulted-proof-derived=24 pre-lock-unknown=147
unmatched_by_lock: pre-lock=171 post-lock=0
all_rows_by_origin_resolution: matched-template=108 classified-from-construction-receipt=171
all_rows_by_construction_lock_relation: pre-lock=276 post-lock=3
rows_by_template_origin_exposure_summary:
  consulted-proof-derived=107 mixed=5 post-lock-no-human-proof-recorded=1
  pre-lock-local-source=1 pre-lock-unknown=165
rows_by_template_origin_exposure_class:
  consulted-proof-derived=111 post-lock-no-human-proof-recorded=3
  pre-lock-local-source=2 pre-lock-unknown=168
rows_by_row_construction_exposure_class: development-exposed=118 unknown=161
```

Exposure classes assigned for the 171 (all explicitly reasoned; no guessing):

- **24 consulted-proof-derived** — committed receipts/ledgers explicitly record
  human-proof consultation/porting:
  XCII.9 p521 triple seed lemma ported verbatim (2 rows);
  XCII.33 p521 tolebytes reuses upstream residue argument (2);
  XCII.35 `word_negmodinv` port of upstream argument (2);
  XCII.36 six `optneg` closes port of upstream argument (6);
  XCII.65 `shl_small` constructed with disclosed target-proof consultation (2);
  XCII.67 `shr_small` upstream human proof read (2);
  XCII.85 ARM `bignum_add` ARM generic slice read (1);
  XCII.558/561/583 ARM `demont` targets recorded development-exposed with
  `human_proof_consulted=yes` (4);
  XCII.591 `optneg` rows using the XCII.36 ported route (3).
- **147 pre-lock-unknown** — pre-lock construction routes with no committed
  receipt deciding human-proof exposure and no withholding protocol before
  decision 0002; the exact reason is recorded per row and they are not described
  as clean. Within these, 5 XCII.591 disclosed-dev rows (x86 `demont_sm2` and
  four x86 `mod` rows) keep row construction exposure
  `development-exposed` from the disclosed-development allowlist while their
  origin human-proof exposure remains unknown.
- **0 unresolved / 0 remaining `unknown-needs-review`.**

The lock rule boundary is the decision-0002 record introducing commit
`84b59dba7e3a9e0da6092d7e91d288789f340dd4` at `2026-12-16T10:42:19Z`
(`research/decisions/0002-constructor-development-without-human-proofs.md`:
XCII.667 is the last consulted case; pre-lock has no withholding record).

## 2. T11.120.5 — third headline

New deterministic tool `tools/clean_provenance_status.py` writes
`research/axis-a/clean-provenance-status.{json,md}` (and `--check` verifies
byte freshness/drift) from the committed classified row view, template map,
coverage ledger, scanner report, strict self-containment status and construction
records.

Published rule (`post-lock-clean-provenance-self-contained-accepted`): a row
counts iff it is `official_accepted`; its committed construction-receipt commit
is strictly after the decision-0002 lock commit timestamp
(`2026-12-16T10:42:19Z`); its origin exposure summary and every origin/template
exposure class are exactly `post-lock-no-human-proof-recorded` (no
consulted-proof-derived, mixed, pre-lock-* or unknown-needs-review class; every
matched template records `human_proof_consulted` beginning with `no`); any
construction record records `human_proof_consulted` beginning with `no` and is
not unknown; and the answer is strictly self-contained
(`self_contained_status=self_contained`, `strict_admission_eligible=true`, zero
unbound identifiers).

Actual counts and rows:

```text
official_accepted=279 strict_self_contained=246 strict_pending_repair=33
post_lock_rows_exact_boundary=3 included=1 excluded=2
headline: 1 post-lock clean-provenance self-contained accepted row(s)
  (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)
included: x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT
  receipt=xcii682-deamont-admission.md (commit af06842d3b425d2c98b9c52627e0b28a94d550be,
  2026-12-16T14:17:28Z); origin=post-lock-no-human-proof-recorded;
  construction record exposure=development-exposed with human_proof_consulted=no
  (reserve-spent/public-diagnostic sense; XCII.681 §10: no human proof file read);
  self_contained; strict_admission_eligible=true; answer
  45fb36228b4f1b49a816267edc1c1f1ad0f40b3e5627c5f76051272e23ad77a2
excluded post-lock rows:
  x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT — origin mixed
    (consulted-proof-derived MONT_SHIFT_CANCEL_LEMMAS/SIMULATION + post-lock)
  x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT — same
calendar-day sensitivity (2026-12-16): 5 post-lock-day rows, 1 included, 4 excluded
  (adds pre-timestamp x86.bignum_demont_p384 and _alt, consulted-proof-derived).
```

The third headline is surfaced as a separate metric row in
`research/DASHBOARD.md`, `research/dashboard.json` and the generated metrics
block of `research/CLAIMS.md`, and in scoped `README.md` / `SOUNDNESS.md`
paragraphs; it is marked as the goal metric to grow and performs no independent
construction claim.

## 3. Files changed / new (generated outputs via their tools)

- `tools/template_provenance.py` — unmatched-row route classification,
  git-history commits, lock boundary, construction exposure overrides, updated
  reports/CLI counts.
- `research/axis-a/template-provenance.json/.md` and
  `research/axis-a/template-provenance-rows.json/.md` — regenerated; 81
  templates/8 related groups/108 template matches unchanged; 171 rows
  classified; 0 unresolved.
- `tools/clean_provenance_status.py` (new), `research/axis-a/clean-provenance-status.{json,md}` (new).
- `tools/research_dashboard.py` — validates and surfaces the third headline;
  `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`
  regenerated; `tools/test_research_dashboard.py` updated.
- `tests/test_template_provenance.py` updated; `tests/test_clean_provenance_status.py` (new).
- `research/axis-a/construction-records/*.construction.json` (7) and
  `hand-choices.csv` — regenerated by `template_provenance.py --write` because
  the map SHA-256 changed; only the generated tag/record digests moved.
- `research/axis-a/coverage-frontier.{json,md}` and
  `coverage-frontier-metamorphic.json` — regenerated by their tools because
  construction-record digests changed; checks pass.
- `README.md`, `SOUNDNESS.md` — scoped third-headline/template-provenance text.
- `research/receipts/xcii774-provenance-completion-third-headline.md` (this receipt).

No `coverage.csv`, `coverage-summary.json`, `evidence-dimensions.csv`,
`answer-self-containment.json`, `self-containment-admission-status.*`,
`expected-statements.csv`, `artifact-bindings.csv`, observations, proofs or
historical receipts/experiments were modified. `TODO.md` was not touched.

## 4. Verification commands and actual outputs

### Start/end status

```text
$ git --no-optional-locks status --short --branch   # at start
## staging...origin/staging [ahead 310]

$ git --no-pager log -1 --format='%H %cI %s'        # at start
a7e58a66f55114421223f80546566b59869ad745 2026-12-19T11:07:09Z T11.120.1: final attempt-2 memory run at host-safe cap with RSS sampling
```

End status (actual; receipt itself is the new untracked receipt file):

```text
$ git --no-optional-locks status --short --branch
## staging...origin/staging [ahead 310]
 M README.md
 M SOUNDNESS.md
 M research/CLAIMS.md
 M research/DASHBOARD.md
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT.construction.json
 M research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
 M research/axis-a/coverage-frontier-metamorphic.json
 M research/axis-a/coverage-frontier.json
 M research/axis-a/coverage-frontier.md
 M research/axis-a/template-provenance-rows.json
 M research/axis-a/template-provenance-rows.md
 M research/axis-a/template-provenance.json
 M research/axis-a/template-provenance.md
 M research/dashboard.json
 M tests/test_template_provenance.py
 M tools/research_dashboard.py
 M tools/template_provenance.py
 M tools/test_research_dashboard.py
?? research/axis-a/clean-provenance-status.json
?? research/axis-a/clean-provenance-status.md
?? research/receipts/xcii774-provenance-completion-third-headline.md
?? tests/test_clean_provenance_status.py
?? tools/clean_provenance_status.py
```

### Provenance and third-headline determinism

```text
$ python3 tools/template_provenance.py --check
template_provenance: OK templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=279 rows_matched=108 rows_classified=171 rows_unresolved=0 tags=ok schema=ok records=ok census=ok
$ python3 tools/template_provenance.py --check   # twice: byte-identical output, rc=0/0

$ python3 tools/clean_provenance_status.py --write
clean_provenance_status: wrote research/axis-a/clean-provenance-status.json (24584 bytes), research/axis-a/clean-provenance-status.md (13101 bytes); official_accepted=279 strict_self_contained=246 included=1 post_lock_rows=3 excluded=2 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
$ python3 tools/clean_provenance_status.py --check
clean_provenance_status: OK official_accepted=279 strict_self_contained=246 included=1 post_lock_rows=3 excluded=2 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
# --write twice and --check twice: byte-identical reports, rc=0
79cd0d0bdbf6c040504acbc23bc8ed64d2ddca740ac255b5c90d29fd9787801e  research/axis-a/clean-provenance-status.json
b25eec27b1c337437b94111db51eeccaff5d4ff6b226b30a95a6e8b85ef5cb19  research/axis-a/clean-provenance-status.md
```

### Tests

```text
$ python3 -m unittest tests.test_template_provenance tests.test_clean_provenance_status tests.test_self_containment_status tests.test_answer_self_containment tests.test_self_containment_admission tools.test_research_dashboard -v
Ran 49 tests in 49.735s
OK

$ python3 -m unittest tests.test_coverage_frontier tests.test_marginal_cost tests.test_performance_ambitions_report -v
Ran 38 tests in 18.757s
OK
```

### Derived reports, lint, proof exposure

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)
$ python3 tools/coverage_frontier_metamorphic.py --check
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=10 measured_receipts=63 measured_kernel_sessions=2795 measured_elapsed_s=106201.075 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap
$ python3 tools/self_containment_status.py --check
self_containment_status: OK official_accepted=279 self_contained_accepted=246 pending_repair_unbound=33 strict_headline='246 self-contained accepted + 33 pending repair'
$ python3 tools/pending_repair_ledger.py --check
pending_repair_ledger: OK pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=279/898 dry_run_unchanged=true
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

### File sizes and digests (< 8 MiB limit, 8,388,608 B)

All changed/new blobs are below 8 MiB; largest changed/new is
`research/axis-a/coverage-frontier.json` at 2,672,248 B. Key digests:

```text
149640 debd82f020df85476f3c65646aa604106b96d2123c4eab83f9aa6d0350ccf97c tools/template_provenance.py
 28595 3476eac6cb09c204e260d67b65fe6e95de4ab4a8a36545d14bff20fb2729d3c8 tools/clean_provenance_status.py
 78034 c40c24a1f2311bba8d5b3ca63d586a832409c0b1c4e1a8e81942490003e342bb tools/research_dashboard.py
 15969 084ad0c5ec46df4ef9f62da98aced7bbb6a4064269aa8b6390bd30379348e093 tests/test_template_provenance.py
 11085 75547f1ca25d5cc0292a9dbaf507c0a444a2eccfc2aaa4dd339aaf671b67014f tests/test_clean_provenance_status.py
 16666 b38aa787b664bf0fa14140ee9d0b3a8e5b381df8dbc0f6ecde4fb509c4b885c9 tools/test_research_dashboard.py
204449 a68dfd53c941346f21f1677d5146cdd47ccc6cc672812466b74c65eef57177cf research/axis-a/template-provenance.json
113934 96e0b3dfb43c01ed714a516a42d66cc4397310325c860c8b409f3b35add4496c research/axis-a/template-provenance.md
867903 89855b2cb395fe15d95bab15b98563c42467f5efcd1ab4b1d8d761ce8ef065cf research/axis-a/template-provenance-rows.json
163318 fce5c05932e3d64aabca9a97f116b1590f636eaf0ff162bd86a262783ef6bfd2 research/axis-a/template-provenance-rows.md
 24584 79cd0d0bdbf6c040504acbc23bc8ed64d2ddca740ac255b5c90d29fd9787801e research/axis-a/clean-provenance-status.json
 13101 b25eec27b1c337437b94111db51eeccaff5d4ff6b226b30a95a6e8b85ef5cb19 research/axis-a/clean-provenance-status.md
 50786 67d6e2b67d65e531a1e952e13495f46b9ddb2a1ad4852febdfc91a3899404d1e research/DASHBOARD.md
 85592 b02e80aaaeb8f0ba4601e0fcbaaf39040cf3efdb0ac4d192580fb3d1f22c334f research/dashboard.json
 56338 40dcf339db7f303937bdf4cf5acf38827e83642659ce037e2abc43386c88182f research/CLAIMS.md
```

## 5. Honest limits

- **The 147 pre-lock-unknown rows are not clean.** Their construction routes are
  identified with commits/dates, but no committed receipt decides whether a
  human proof was read before the lock, and pre-decision-0002 there was no
  withholding record; they are recorded as exposure unknown, not as clean.
- **The third headline is not independence or sealed status.** The single
  included row uses post-lock clean templates and a self-contained answer, but
  its construction record keeps the reserve-spent/public-diagnostic
  `development-exposed` label (with `human_proof_consulted=no`) and no
  independent-construction claim is made. The headline is a separate goal
  metric over the existing 279 accepted rows, not new coverage.
- **Token-provenance similarity is not consultation.** Some receipts record
  `ported`/`mixed` token-LCS classes without an explicit human-proof reading
  record; the classification follows explicit committed statements, ledgers and
  git history rather than inferring consultation from token overlap.
- **No heavy process, no proof access.** All commands were offline Python reads
  and git history reads; the proof trees stayed locked and the consultation log
  stayed at 0 lines.
