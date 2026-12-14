# XCII.616 — README coverage numbers reconciled with the canonical ledger (T11.104.5)

## 1. Reviewer point

> "One additional engineering concern: some of the README's older summary sections still contain historical population counts alongside the new 272-task results. I would generate all current numerical claims directly from the canonical ledger, leaving historical numbers explicitly attached to their experimental revisions."

This audit compared every **current** coverage claim in `README.md` with
`research/axis-a/coverage-summary.json` and the per-row source
`research/axis-a/coverage.csv`. Historical figures were not rewritten as current
numbers; they were labelled with their revision/population.

## 2. Ledger values

Verbatim output of the comparison script's ledger section:

```
== LEDGER: research/axis-a/coverage-summary.json ==
official_accepted = 272
total = 898
unsupported = 626
official_failure = 0
superseded = 0
arm = 463 x86 = 435
by_arch = {'arm': {'accepted': 128, 'official_failure': 0, 'superseded': 0, 'unsupported': 335}, 'x86': {'accepted': 144, 'official_failure': 0, 'superseded': 0, 'unsupported': 291}}
provenance = {'structural': 123, 'ported': 78, 'mixed': 71}
construction = {'generated': 228, 'transplanted': 44}
== DERIVED FROM research/axis-a/coverage.csv ==
rows = 898 status = {'official_accepted': 272, 'unsupported': 626}
accepted arch = {'arm': 128, 'x86': 144}
accepted provenance = {'structural': 123, 'mixed': 71, 'ported': 78}
accepted construction = {'generated': 228, 'transplanted': 44}
accepted solver = {'solver-free': 203, 'solver-assisted': 69}
disclosed exclusions = [('arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT', 'structural', 'transplanted'), ('x86.bignum_madd.BIGNUM_MADD_CORRECT', 'structural', 'generated')]
derived generated text-structural = 121
```

## 3. Comparison command and full check output

The command run from `/mnt/1tb_kingston/Tekmerion` was:

```sh
python3 - <<'PY'
import json, csv, re
from collections import Counter

summary = json.load(open('research/axis-a/coverage-summary.json'))
rows = list(csv.DictReader(open('research/axis-a/coverage.csv')))
accepted = [r for r in rows if r['status'] == 'official_accepted']
sc = Counter(r['solver'] for r in accepted)
raw = open('README.md').read().splitlines()
plain = [l.replace('**', '') for l in raw]
norm = lambda s: re.sub(r'\s+', ' ', s).strip()

print('== LEDGER: research/axis-a/coverage-summary.json ==')
for k in ['official_accepted', 'total', 'unsupported', 'official_failure', 'superseded']:
    print(f'{k} = {summary[k]}')
print('arm =', summary['arm'], 'x86 =', summary['x86'])
print('by_arch =', summary['by_arch'])
print('provenance =', summary['provenance'])
print('construction =', summary['construction'])
print('== DERIVED FROM research/axis-a/coverage.csv ==')
print('rows =', len(rows), 'status =', dict(Counter(r['status'] for r in rows)))
print('accepted arch =', dict(Counter(r['arch'] for r in accepted)))
print('accepted provenance =', dict(Counter(r['provenance'] for r in accepted)))
print('accepted construction =', dict(Counter(r['construction'].split(':')[0] for r in accepted)))
print('accepted solver =', dict(sc))
excluded = [r for r in accepted if r['task'].startswith(('arm.bignum_mul_4_8.', 'x86.bignum_madd.'))]
print('disclosed exclusions =', [(r['task'], r['provenance'], r['construction'].split(':')[0]) for r in excluded])
gen_text = summary['provenance']['structural'] - sum(1 for r in excluded if r['provenance'] == 'structural')
print('derived generated text-structural =', gen_text)

s = summary
current = [
    f"Counter 1 — ledger accepted rows: {s['official_accepted']}/{s['total']}",
    f"ARM {s['by_arch']['arm']['accepted']} / {s['arm']}; x86 {s['by_arch']['x86']['accepted']} / {s['x86']}",
    f"{s['unsupported']} unsupported",
    f"provenance {s['provenance']['structural']} structural / {s['provenance']['ported']} ported / {s['provenance']['mixed']} mixed",
    f"construction {s['construction']['generated']} generated / {s['construction']['transplanted']} transplanted",
    f"solver {sc['solver-free']} solver-free / {sc['solver-assisted']} solver-assisted",
    f"| ARM | {s['by_arch']['arm']['accepted']} | {s['arm']} |",
    f"| x86 | {s['by_arch']['x86']['accepted']} | {s['x86']} |",
    f"| Total | {s['official_accepted']} | {s['total']} |",
    f"by_arch.arm.accepted` = {s['by_arch']['arm']['accepted']}",
    f"by_arch.x86.accepted` = {s['by_arch']['x86']['accepted']}",
    f"official_accepted` = {s['official_accepted']}",
    f"total` = {s['total']}",
    f"{gen_text} / {s['total']} generated text-structural",
    f"{gen_text}/{s['total']} generated text-structural",
    f"{s['provenance']['structural']} structural-token answers",
    f"{s['provenance']['ported']} accepted text-ports",
    f"{s['provenance']['mixed']} answers with ambiguous token overlap",
    f"{s['construction']['generated']} generated, {s['construction']['transplanted']} transplanted, 0 unrecorded",
    f"ledger accepted rows = {s['official_accepted']}/{s['total']} ({s['official_accepted']/s['total']*100:.2f}%)",
    f"{s['official_accepted']} accepted in total",
    f"{s['unsupported']} are unsupported",
    f"{sc['solver-free']} of {s['official_accepted']} are solver-free",
    f"the solver-free split is {sc['solver-free']} of {s['official_accepted']}",
    f"{s['construction']['generated']} generated + {s['construction']['transplanted']} transplanted",
    f"{s['provenance']['structural']} structural, {s['provenance']['ported']} ported, {s['provenance']['mixed']} mixed",
    f"{s['construction']['generated']} generated / {s['construction']['transplanted']} transplanted",
    f"{s['provenance']['structural']} `provenance=structural` accepted answers",
    f"{s['provenance']['ported']} accepted text-ports and {s['provenance']['mixed']} ambiguous",
]
print('== CURRENT-CLAIM CHECKS (expected string derived from ledger) ==')
for phrase in current:
    hits = [i + 1 for i, l in enumerate(plain) if phrase in l]
    print(('PASS' if hits else 'FAIL'), repr(phrase), 'lines=', hits)

blocks = []
start_line = 1
buf = []
for i, l in enumerate(raw, 1):
    if not l.strip():
        if buf:
            blocks.append((start_line, i - 1, norm(' '.join(buf).replace('**', ''))))
            buf = []
        start_line = i + 1
    else:
        if not buf:
            start_line = i
        buf.append(l)
if buf:
    blocks.append((start_line, len(raw), norm(' '.join(buf).replace('**', ''))))

historical = [
    ('116 measured / 115 generated', '255-row census'),
    ('72 text-ports', 'prior 255'),
    ('67 ambiguous', 'prior 255'),
    ('115/255', '255-row census'),
    ('256/898 = 212 generated + 44 transplanted', 'at that point'),
    ('187 of 256', 'at that point'),
    ('642 remained unsupported', 'at that point'),
    ('40 (15.69%) of the 255 accepted rows', '255'),
    ('108 / 255 (42.35%)', '255'),
    ('0/255', '255'),
    ('222 admitted / 33 refused', '255-task pass'),
    ('211 yes / 44 no / 0 unknown', '255-task pass'),
    ('120 structural / 78 ported / 68 mixed, 222 generated / 44 transplanted', '266-row XCII.593 snapshot'),
    ('210 generated accepted answers of the 254-row XCII.295–XCII.313 ledger', 'historical population'),
]
print('== HISTORICAL CLAIMS (numeric phrase + revision/population label in same markdown block) ==')
for phrase, label in historical:
    hits = [f'{a}-{b}' for a, b, t in blocks if phrase in t and label in t]
    print(('PASS' if hits else 'FAIL'), repr(phrase), '+', repr(label), 'blocks=', hits)

print('== COUNTER LABELS IN README ==')
for phrase in ['Counter 1 — ledger accepted rows', 'Counter 2 — documented official-evaluator `OK` runs']:
    hits = [i + 1 for i, l in enumerate(plain) if phrase in l]
    print(repr(phrase), 'lines=', hits)
PY
```

Verbatim output (ledger section above repeated here in full):

```
== LEDGER: research/axis-a/coverage-summary.json ==
official_accepted = 272
total = 898
unsupported = 626
official_failure = 0
superseded = 0
arm = 463 x86 = 435
by_arch = {'arm': {'accepted': 128, 'official_failure': 0, 'superseded': 0, 'unsupported': 335}, 'x86': {'accepted': 144, 'official_failure': 0, 'superseded': 0, 'unsupported': 291}}
provenance = {'structural': 123, 'ported': 78, 'mixed': 71}
construction = {'generated': 228, 'transplanted': 44}
== DERIVED FROM research/axis-a/coverage.csv ==
rows = 898 status = {'official_accepted': 272, 'unsupported': 626}
accepted arch = {'arm': 128, 'x86': 144}
accepted provenance = {'structural': 123, 'mixed': 71, 'ported': 78}
accepted construction = {'generated': 228, 'transplanted': 44}
accepted solver = {'solver-free': 203, 'solver-assisted': 69}
disclosed exclusions = [('arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT', 'structural', 'transplanted'), ('x86.bignum_madd.BIGNUM_MADD_CORRECT', 'structural', 'generated')]
derived generated text-structural = 121
== CURRENT-CLAIM CHECKS (expected string derived from ledger) ==
PASS 'Counter 1 — ledger accepted rows: 272/898' lines= [50]
PASS 'ARM 128 / 463; x86 144 / 435' lines= [50]
PASS '626 unsupported' lines= [50]
PASS 'provenance 123 structural / 78 ported / 71 mixed' lines= [50, 219]
PASS 'construction 228 generated / 44 transplanted' lines= [50]
PASS 'solver 203 solver-free / 69 solver-assisted' lines= [50, 219]
PASS '| ARM | 128 | 463 |' lines= [264]
PASS '| x86 | 144 | 435 |' lines= [265]
PASS '| Total | 272 | 898 |' lines= [266]
PASS 'by_arch.arm.accepted` = 128' lines= [268]
PASS 'by_arch.x86.accepted` = 144' lines= [268]
PASS 'official_accepted` = 272' lines= [268]
PASS 'total` = 898' lines= [268]
PASS '121 / 898 generated text-structural' lines= [219]
PASS '121/898 generated text-structural' lines= [260]
PASS '123 structural-token answers' lines= [260]
PASS '78 accepted text-ports' lines= [219, 260]
PASS '71 answers with ambiguous token overlap' lines= [260]
PASS '228 generated, 44 transplanted, 0 unrecorded' lines= [260]
PASS 'ledger accepted rows = 272/898 (30.29%)' lines= [272, 276]
PASS '272 accepted in total' lines= [272]
PASS '626 are unsupported' lines= [272]
PASS '203 of 272 are solver-free' lines= [272]
PASS 'the solver-free split is 203 of 272' lines= [276]
PASS '228 generated + 44 transplanted' lines= [88, 272, 276]
PASS '123 structural, 78 ported, 71 mixed' lines= [477]
PASS '228 generated / 44 transplanted' lines= [50, 219, 477]
PASS '123 `provenance=structural` accepted answers' lines= [219]
PASS '78 accepted text-ports and 71 ambiguous' lines= [219]
== HISTORICAL CLAIMS (numeric phrase + revision/population label in same markdown block) ==
PASS '116 measured / 115 generated' + '255-row census' blocks= ['217-222']
PASS '72 text-ports' + 'prior 255' blocks= ['284-284']
PASS '67 ambiguous' + 'prior 255' blocks= ['284-284']
PASS '115/255' + '255-row census' blocks= ['474-563']
PASS '256/898 = 212 generated + 44 transplanted' + 'at that point' blocks= ['274-274']
PASS '187 of 256' + 'at that point' blocks= ['274-274']
PASS '642 remained unsupported' + 'at that point' blocks= ['274-274']
PASS '40 (15.69%) of the 255 accepted rows' + '255' blocks= ['270-270']
PASS '108 / 255 (42.35%)' + '255' blocks= ['270-270']
PASS '0/255' + '255' blocks= ['278-278', '474-563']
PASS '222 admitted / 33 refused' + '255-task pass' blocks= ['474-563']
PASS '211 yes / 44 no / 0 unknown' + '255-task pass' blocks= ['474-563']
PASS '120 structural / 78 ported / 68 mixed, 222 generated / 44 transplanted' + '266-row XCII.593 snapshot' blocks= ['474-563']
PASS '210 generated accepted answers of the 254-row XCII.295–XCII.313 ledger' + 'historical population' blocks= ['252-252']
== COUNTER LABELS IN README ==
'Counter 1 — ledger accepted rows' lines= [50, 219, 268, 272, 276]
'Counter 2 — documented official-evaluator `OK` runs' lines= [50, 219, 268, 272, 276]
```

## 4. Historical revision checks

The two historical populations that were misreadable as current were verified
against their ledger revisions with:

```sh
git --no-pager show 7597895:research/axis-a/coverage-summary.json | python3 -c "import sys,json; s=json.load(sys.stdin); print('7597895 accepted',s['official_accepted'],'prov',s['provenance'],'cons',s['construction'])"
git --no-pager show abde24d:research/axis-a/coverage-summary.json | python3 -c "import sys,json; s=json.load(sys.stdin); print('abde24d accepted',s['official_accepted'],'prov',s['provenance'],'cons',s['construction'])"
git --no-pager show dba6e91:research/axis-a/coverage-summary.json | python3 -c "import sys,json; s=json.load(sys.stdin); print('dba6e91 accepted',s['official_accepted'],'prov',s['provenance'],'cons',s['construction'])"
```

Verbatim output:

```
7597895 accepted 266 prov {'structural': 120, 'ported': 78, 'mixed': 68} cons {'generated': 222, 'transplanted': 44}
abde24d accepted 254 prov {'structural': 115, 'ported': 72, 'mixed': 67} cons {'generated': 210, 'transplanted': 44}
dba6e91 accepted 272 prov {'structural': 123, 'ported': 78, 'mixed': 71} cons {'generated': 228, 'transplanted': 44}
```

## 5. What changed and why

Every current LEDGER-DERIVED claim already matched `coverage-summary.json` /
`coverage.csv` except one paragraph. Changes to `README.md`:

1. **Coverage ledger line (line 50).** Numbers unchanged (all matched). Added the
   source fields (`total`, `official_accepted`, `unsupported`, `by_arch`,
   `provenance`, `construction`) and stated that the solver split is counted from
   the per-row `solver` column of `research/axis-a/coverage.csv`, because that
   split is not a field of `coverage-summary.json`.
2. **Measurement-rule labels.** Reused the two-counter terminology in the
   scopes of the Results table row (line 219), the summary paragraph (line 272),
   and the ledger-update paragraph (line 276): "Counter 1 — ledger accepted rows =
   272/898" and "Counter 2 — documented official-evaluator `OK` runs = 271/272".
   The existing two-counter section (line 268) was already correct.
3. **Historical 210-generated population (lines 252, 254).** The sentence
   "Across the 210 generated accepted answers" read as current beside the
   272-row ledger (which has 228 generated). It is now explicitly labelled the
   **210 generated accepted answers of the 254-row XCII.295–XCII.313 ledger** (a
   historical population; the current 272-row ledger has **228 generated**). The
   following sentence is now prefixed "At that XCII.313 population". The 210
   figure was not changed.
4. **Stale present-tense provenance/construction counts (line 477).** The bullet
   said "**120 structural, 78 ported, 68 mixed** ... ledger `construction` **222
   generated / 44 transplanted**" as a present-tense statement about every
   accepted answer. That is the 266-row `XCII.593` snapshot (`7597895` above),
   not the current 272-row ledger. It now states the current ledger values
   **123 structural, 78 ported, 71 mixed** and **228 generated / 44
   transplanted / 0 unrecorded** from `coverage-summary.json`, and explicitly
   attaches the old numbers to the 266-row `XCII.593` snapshot.
5. **Historical figures left as history and checked for labels.** The 255-row
   census figures (`116/115`, `72/67`, `115/255`, `40 (15.69%)`, `108/255
   (42.35%)`, `0/255`, `222/255`, `211 yes / 44 no / 0 unknown`, `222 admitted /
   33 refused`), the `XCII.438/440` 256/898 and 187/256 and 642 figures, and the
   prior 255-row audit figures remain at their values and are tied to their
   revision/population (see PASS output above).

## 6. New test

Added `readme_coverage_ledger_matches_summary_and_csv` to
`tests/readme_release_identity.rs` (existing tests and assertions were not
modified). It asserts:

- `coverage-summary.json` `official_accepted`, `unsupported` and `total` equal
  the counts derived from `coverage.csv`;
- `by_arch.arm.accepted + by_arch.x86.accepted == official_accepted`;
- the README architecture table rows `| ARM | ... |` and `| x86 | ... |` have
  accepted and task-total cells equal to `by_arch.*.accepted` and the summary's
  `arm` / `x86` totals;
- the README's current ledger line contains the `provenance`, `construction`,
  and solver split strings derived from the ledger and CSV.

The existing release-identity and headline-count assertions were kept intact.

## 7. Command outputs

### 7.1 Memory gate before the full suite

```
total        used        free      shared  buff/cache   available
Mem:             125          22          68           0          35         103
Swap:            125          23         102
```

### 7.2 `readme_release_identity` test

Command:
`tools/cap.sh 12G -- cargo test --offline --test readme_release_identity 2>&1 | tail -10`

```
Running tests/readme_release_identity.rs (target/debug/deps/readme_release_identity-03a3da5b67d89907)

running 3 tests
test readme_names_the_cargo_version_as_the_published_release ... ok
test readme_ledger_counts_equal_coverage_csv ... ok
test readme_coverage_ledger_matches_summary_and_csv ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1199434 rc=0 sampled_group_peak_rss_kb=27920 max_process_vmhwm_kb=138716
```

### 7.3 Full offline test suite

Command:
`tools/cap.sh 12G -- cargo test --offline --no-fail-fast 2>&1 | tail -20`

```
test windows_sub_region_declares_the_six_facts ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests tekmerion

running 9 tests
test src/tools/holes.rs - tools::holes::Search (line 1022) ... ignored
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2987) - compile ... ok
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2977) - compile fail ... ok
test src/tools/arith_derive/sum.rs - tools::arith_derive::sum::DischargedObligation (line 2008) - compile fail ... ok
test src/tools/arith_derive/lift.rs - tools::arith_derive::lift::InitialCarry (line 480) - compile fail ... ok
test src/tools/arith_derive/sum.rs - tools::arith_derive::sum::Evidence (line 1856) - compile fail ... ok
test src/tools/arith_derive/lift.rs - tools::arith_derive::lift::ZeroCarryWitness (line 313) - compile fail ... ok
test src/tools/dropin.rs - tools::dropin::DiagnosticComparison (line 2914) - compile fail ... ok
test src/tools/verdict.rs - tools::verdict (line 18) - compile fail ... ok

test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=1199549 rc=0 sampled_group_peak_rss_kb=609828 max_process_vmhwm_kb=402688
```

The two documented expected-red ignored tests in `xcii228_sealed_freeze` were
confirmed separately with
`tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze 2>&1 | tail -15`:

```
Finished `test` profile [optimized + debuginfo] target(s) in 0.00s
     Running tests/xcii228_sealed_freeze.rs (target/debug/deps/xcii228_sealed_freeze-161a8db2d0a8b4a9)

running 5 tests
test the_freeze_is_deterministic ... ignored, expected-red until the next release/freeze refresh (2026-12-14): frozen.json pins the 0.5.1 engine and Cargo.lock
test the_frozen_artifacts_are_preserved_by_content_id ... ignored, expected-red until the next release/freeze refresh (2026-12-14): artifact store lacks the current descriptor's engine digests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok

test result: ok. 3 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1209122 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### 7.4 Receipt lint

Command: `python3 tools/receipt_lint.py 2>&1 | tail -5`

```
corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 8. Unverified items

- **Counter 2 (`271/272`)** is not present in `coverage-summary.json` or
  `coverage.csv` (no official-evaluator `OK` column). This audit checked that the
  README's Counter 2 wording is present and consistent with its own 255 prior +
  16 post-256 breakdown, but did not re-run the official evaluator or re-derive
  the `OK` set from receipts.
- Historical figures (`255-row census`, `XCII.438/440` `256/898`, the
  `XCII.295–XCII.313` 210-generated population, the `XCII.593` 266-row snapshot)
  were checked for revision/population labelling and, where a ledger snapshot was
  available in git history, for agreement with that snapshot. Their underlying
  experiments were not re-executed (no HOL, no network).
- `git status --short` and `git diff --stat` are recorded in section 9 below.

## 9. Working tree at report time

Command: `git --no-optional-locks status --short`

```
M README.md
 M tests/readme_release_identity.rs
?? research/receipts/xcii616-readme-ledger-numbers.md
```

Command: `git --no-pager diff --stat`

```
 README.md                        |  14 ++---
 tests/readme_release_identity.rs | 198 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 205 insertions(+), 7 deletions(-)
```
