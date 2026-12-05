# XCII.143 — five claims separated, four tiers declared (T11.23.9 / T11.10.1)

- **Date:** 2026-12-05
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no new branch)
- **Base:** `88895e9` (`XCII.142: the packaged-crate gate emits and adjudicates`)
- **Objective:** separate the five claims with distinct evidence (T11.23.9) and
  declare the four evaluation tiers (T11.10.1).
- **Write set:** `research/CLAIMS.md`, `research/protocols/evaluation-tiers.md`,
  `README.md`, `research/receipts/xcii143-claims.md`, `TODO.md`,
  `CHANGELOG.md` `[Unreleased]`. No `src/**`, ledger/aggregates, `REPORT.md`,
  `.bench/**`, evaluator/setup/objects or tags were touched.

## 1. The claim table

Every number below is quoted from a committed file; none is hand-entered.

| # | Claim | Current status | Evidence (file → value) |
|---|---|---|---|
| i | 898/898 retrospective coverage | **253 / 898** accepted; **643** unsupported; **0** official failures | `research/axis-a/coverage-summary.json` → `"total": 898`, `"official_accepted": 253`, `"unsupported": 643`, `"official_failure": 0`; per-arch `arm 119/463`, `x86 134/435`. `README.md` → **253/898 = 28.17 %** |
| ii | 898/898 dependency-closed assurance | **253 / 253** of the accepted answers close in the genuine session (mask `[1,2,3]`, `nhyps 0`); **not** 898/898, since 643 have no answer | `research/receipts/xcii25-dependency-closed-replay.json` → `foundational_closure.current_artefact_closure = {closed: 253, total: 253, reused: 101, re_run: 152}`; all `rows` `status: PASS`, mask `[1,2,3]`, `nhyps 0`. (255 raw rows include the two superseded `madd` rows; the current-artefact set excludes them.) `README.md` → "**253/253** are dependency-closed …" |
| iii | Independent synthesis under a verified withholding protocol | **yes = 0, no = 44, unknown = 209** | `research/axis-a/evidence-dimensions.csv` → `independently_constructed` column (`no` 44, `unknown` 209; no `yes`), recomputed with `awk -F, 'NR>1 {c[$9]++} END {for (k in c) print k, c[k]}'`. `research/protocols/withholding.json` → `"status": "defined-no-runs"`. `research/receipts/xcii104-evidence-key.md` → same counts |
| iv | Generalisation to unseen code with a frozen compiler | **No evaluation.** Harness built; synthetic self-test only | `research/protocols/tekmerion-sealed.md` → "No sealed evaluation has been run and no sealed result is claimed." `research/axis-a/sealed-results.csv` → 3 rows, all `synthetic=true`. `tests/sealed_bench.rs` → six tests. `TODO.md` T11.23.10 → "Harness built, evaluation not run (XCII.141)" |
| v | Frontier superiority under matched budgets | **No causal result.** Only scoped, in-sample, same-engine comparisons on three ARM Curve25519 routines | `README.md` Results table → add 740,901 vs 1,576,920 (0.4698×), sub 683,597 vs 991,532 (0.6894×), neg 688,058 vs 562,053 (1.2242×). `TODO.md` T11.11 → arms A0–A8 registered, all open; workstream table → "Experimental validation … `[ ]` not started — no frontier arm run". No causal receipt exists (`ls research/receipts | grep causal` → empty) |

The full statements — what is and is not asserted, required evidence, and the
route from the current status to established — are in `research/CLAIMS.md`.

### What cannot currently be stated without over-claiming

These are the specific sentences that would be false or unsupported if written:

1. **"898/898 coverage."** It is a target. Current accepted coverage is **253/898**
   (`coverage-summary.json`), with 643 unsupported.
2. **"898/898 dependency-closed."** **253/253** is scoped to the accepted answers.
   The 643 unsupported tasks have nothing to replay.
3. **"Independently constructed."** `independently_constructed = yes` is **0**. The
   209 generated rows are `unknown`; the 44 transplants are `no`.
4. **"Sealed / held-out / blind generalisation."** The harness is machinery; no
   sealed run exists and all committed result rows are `synthetic=true`. The 253 are
   S1 with disclosed exposure, and the `README.md` states that the tactics were
   developed with reference to the upstream proofs.
5. **"Beats the frontier / beats the human proof overall."** The cost table is
   same-engine and in-sample: add 0.4698×, sub 0.6894×, **neg 1.2242× (a loss)**.
   There is no external frontier baseline and no matched-budget causal run.
6. **"253/253 replay proves the corpus."** It does not: replay is conditional on the
   253 accepted, and 255 raw rows include two superseded `madd` rows that the ledger
   no longer counts.
7. **"Coverage implies assurance."** An official `OK` is "valid under the benchmark's
   declared environment", not dependency-free; the two claims are separate
   (`README.md`).
8. **"Textual similarity = independence."** The token detector is a classification
   (71 text-ports, 67 mixed, 115 text-structural), not a construction-origin or
   withholding proof; `construction` records origin, not exposure.

## 2. The four tiers

Declared in `research/protocols/evaluation-tiers.md`; a concise restatement:

| Tier | Admission in one line | Current status |
|---|---|---|
| **S1 — public-corpus reconstruction** | All 898 public tasks, one frozen compiler, unmodified evaluator, **all** historical exposure disclosed, genuine-session dependency closure per accepted answer | **Partial (253/898), with disclosed exposure.** This is where the current 253 belong |
| **S2 — sealed family transfer** | Whole family withheld during development; external evaluator; engine frozen by tag/digest before the run; validation proofs withheld; per-task pass/fail; independent adjudication | **Not run.** Harness built, synthetic self-test only |
| **S3 — post-freeze new binaries** | Variant objects generated after the freeze (renamed registers, rescheduled instructions, novel loops); equivalence proved via `ensures2`/`equiv.ml`; frozen compiler on the variant bytes | **Not run.** None exist |
| **S4 — external industrial routines** | External party supplies object, specification and withheld proof; no project-specific source change after the freeze; independent adjudication | **Not run.** None exist |

Tier discipline: every claim names its tier; S1 completion never makes the public
corpus unseen; a result's tier is fixed before the run.

## 3. README diff summary

Two additive edits; **no existing number or caveat was changed or removed**.

1. A new `### What is not claimed` subsection after the Results table (before
   `## Architecture`). It states that the results are one claim — retrospective
   coverage of the public corpus (S1, disclosed exposure) — that independent
   synthesis, generalisation and frontier superiority are **not** established, and
   that `independently_constructed` is yes=0 / no=44 / unknown=209, the sealed
   harness has no evaluation, and no causal experiment has a result. It links
   `research/CLAIMS.md`.
2. One row in the Research table linking `research/CLAIMS.md` and
   `research/protocols/evaluation-tiers.md`.

`git diff -- README.md` shows **5 added lines, 0 removed** (`@@ -93,6 +93,10 @@`
and `@@ -238,6 +242,7 @@`). The README count guard
(`tests/readme_release_identity.rs`) still parses `**253** accepted in total`,
`**643** are unsupported` and the `| **Total** | **253** | **898** |` row
unchanged.

## 4. Non-regression (actual output)

`free -g` before the runs:

```
total        used        free      shared  buff/cache   available
Mem:             125          46          39           0          40          78
Swap:            125          22         102
```

- `tools/cap.sh --timeout 2400 12G -- cargo test --offline` →
  `TOTAL passed=1246 failed=0 ignored=7`; wrapper line
  `cap.sh: group=… rc=0`.
- `tools/cap.sh --timeout 600 12G -- cargo test --offline --test readme_release_identity` →
  `test result: ok. 2 passed; 0 failed; 0 ignored`.
- `tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings` →
  `rc=0`, no diagnostics.
- Ledger untouched: `research/axis-a/coverage-summary.json` still
  `official_accepted: 253`, `total: 898`.

Representative final test tail (from the full suite):

```
test result: ok. 5 passed; 0 failed; 0 ignored
...
test result: ok. 2 passed; 0 failed; 0 ignored
...
test result: ok. 4 passed; 0 failed; 0 ignored
...
test result: ok. 8 passed; 0 failed; 1 ignored
```

## 5. Files changed

```
research/CLAIMS.md                         (new)
research/protocols/evaluation-tiers.md     (new)
research/receipts/xcii143-claims.md        (new)
README.md                                  (+5, −0)
TODO.md                                    (+15, −3: T11.10.1 and T11.23.9 marked done; T11.10.2–4 untouched)
CHANGELOG.md                               (+22, −0, [Unreleased])
```

## 6. Reproduction

```sh
cd /mnt/1tb_kingston/Tekmerion
git switch staging
# claim status
python3 -c "import json;d=json.load(open('research/axis-a/coverage-summary.json'));print(d['official_accepted'],d['total'],d['unsupported'])"
python3 -c "import json;d=json.load(open('research/receipts/xcii25-dependency-closed-replay.json'));print(d['foundational_closure']['current_artefact_closure'])"
awk -F, 'NR>1 {c[$9]++} END {for (k in c) print k, c[k]}' research/axis-a/evidence-dimensions.csv
# tier / sealed status
sed -n '1,10p' research/protocols/tekmerion-sealed.md
head -4 research/axis-a/sealed-results.csv
# non-regression
tools/cap.sh --timeout 2400 12G -- cargo test --offline
tools/cap.sh --timeout 600 12G -- cargo test --offline --test readme_release_identity
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```
