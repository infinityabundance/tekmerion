# XCII.770 — T11.119.6 template provenance map, source tags and construction-level propagation

- **Date:** 2026-12-19
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Task:** T11.119.6 (P0)
- **Base state line** (`sh tools/receipt_state.sh` before adding this receipt):

```text
base=9b50f004514dfa77dbac75b1b03d96938fce85d3 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Result in one line:** Implemented the deterministic 81-template provenance
  map and row view (`research/axis-a/template-provenance*.{json,md}`), tagged
  all seven Rust template/lemma sources with `// TEMPLATE_PROVENANCE` comments,
  propagated the additive `template_provenance` object into all seven
  construction records and the regenerated `hand-choices.csv`, added
  `tests/test_template_provenance.py` (6 tests), refroze the comment-only engine
  (`emit` `70bb1497…`, `emit_x86` `80f7a098…`; artifacts stored/verified;
  `frozen.json` `cdaae286…`), refreshed the identity-only 279-row census, and
  fixed the derived/documentation/regression drift found by the full test
  suite (PASS_CLOSE line pin, perf-gate refreeze allowance, OTS status with the
  T11.119.3 anchor, XCII.708 report, nested-cap test isolation). No proof file
  was read; exposure log remains 0 lines; no coverage/admission cell changed.

## 1. Method and results

`tools/template_provenance.py` scans the proof/template string constants and
dynamic template functions in `src/tools/emit.rs`,
`src/tools/arith_derive/{exit_frame,pass_conservation,pass_close,mont_unguarded_primitives}.rs`,
`src/tools/mod_loop_templates.rs` and `src/tools/inline_answer.rs`. It records
each template's introducing commit (`git log --reverse -S`/`-A`), origin
exposure class, evidence paths, proof-local helper names, resolved source line,
and SHA-256; `--write` regenerates the map/row reports and record tags;
`--check` verifies report bytes, source tags, schema, construction records,
hand-choices digests and census freshness.

Committed counts (`research/axis-a/template-provenance.json`):

```text
templates=81 const=77 dynamic=4 related_lemma_sources=8
by_exposure_class: consulted-proof-derived=44, pre-lock-unknown=31,
  pre-lock-local-source=3, post-lock-no-human-proof-recorded=3,
  unknown-needs-review=0
with_proof_local_helpers=21 unknown_introducing_commit=0
```

Row-level view (`research/axis-a/template-provenance-rows.json`): **279**
accepted rows, **108** with a scanned-template match, **171** without (all
explicitly `unknown-needs-review`), matched summaries: `consulted-proof-derived`
83, `mixed` 5, `post-lock-no-human-proof-recorded` 1,
`pre-lock-local-source` 1, `pre-lock-unknown` 18; `self_contained_status`
`self_contained=246`, `unbound=33`; every row has
`independently_constructed_claim=false` and `strict_admission_eligible` is true
only for the 246 self-contained rows. The origin class is a template
provenance statement; it does not change self-containment or claim independent
construction.

The additive construction-record tag `template_provenance` carries schema
`tekmerion.template-provenance-tag/1`, the map path and SHA-256, the matched
template entries, origin exposure summary/classes, the legacy/row construction
exposure class, `self_contained_claim_separate=true`, and
`independently_built_claim=false`. All seven construction records were
regenerated and `hand-choices.csv` was regenerated through
`evidence_dimensions._regenerate_hand_choices_ledger`.

## 2. Key files and digests

| path | bytes | sha256 |
|---|---:|---|
| `tools/template_provenance.py` | 106745 | `a631b7a55d101a7d51659406598b1d4b665271807fc54a63b2397af95dd97eef` |
| `tests/test_template_provenance.py` | 11585 | `75eb3faa6e64646c43fb486f064f017ddeeac770c3f62b179dbca95f8c8b17ee` |
| `research/axis-a/template-provenance.json` | 203968 | `1455a7d52b32d237e537762c7df4f818a7433cf0d405086315c3ea78363d9f4a` |
| `research/axis-a/template-provenance.md` | 113842 | `975791f5343f13523c69d1769196731b526b2215f3ea0d140c43569de40322b9` |
| `research/axis-a/template-provenance-rows.json` | 375751 | `fc50c08faae4ea270dbb76245bfda0c53380f6b0d183c2037756bfdd2b1c3992` |
| `research/axis-a/template-provenance-rows.md` | 44618 | `49088061d7c2eb797b960fc67c56c9b425fd17f90df5b67cbcea93711a6710cb` |
| `research/axis-a/construction-records/schema.json` | 21316 | `44577de5ecdc9dd04a596fa1eff0f822241a3267b9d47610fe26b0c8a99b3777` |
| `research/axis-a/construction-records/hand-choices.csv` | 1157 | `36ee2f9f172e69702b1a90a459fcb64855e780ebc2a5605ff40442cd2f109266` |
| `research/axis-a/current-emission.csv` | 208404 | `8fd0aba872fddfcb21f1be24141cfce89cf79aa4bcba5ce7fbca1ede0d665d30` |
| `research/sealed/frozen.json` | 5663 | `cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6` |
| `research/sealed/artifacts/sha256/70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f.xz` | 1779220 | `b7deacad9fe859c708abe84d133a40efe03447a6e2f92a80f2acbeee5f3ca308` |
| `research/sealed/artifacts/sha256/80f7a098dafdd687d13693207f61412f0db94643567c007d61bcaaeaeb30225e.xz` | 1807580 | `b2c07b0846d57f4d7779a10df11cd5d9aee1eaa1c83cdc37e8f12d39eebd9f5d` |
| `tools/evidence_dimensions.py` | 407616 | `eede08c9ba2d585e71982b532dbc6541d5bc4440f21c33bf302bb92febb5b6b0` |
| `tools/sealed_perf_gate.py` | 78420 | `3d210bca70c5c5c610550b0abfc2e857fb25d6bddfaa8dc65258e1a23866d5f6` |
| `tests/test_t11_118_8_ots_status.py` | 13473 | `0f84ee2ede685b97907f4f9ce80126e80f0d68f40c26881146dfb8984cf4354e` |
| `tests/test_cap_rss.py` | 11351 | `bcf3adc49a1c86bdc4e2d5004e4e9d324e100ce3ddf16be967b4bb13b5be1634` |
| `research/ots-status.json` | 43772 | `13649f72f2d44a440b79424dad1c583cc35e756682f3f24f6210da14752ea449` |
| `research/experiments/xcii708/report.json` | 19633 | `968f9804abf9868af5047b212c3ca95cab39b3d4c1b237ea9454160c1cd20e16` |
| `research/experiments/xcii708/report.md` | 6253 | `68e2c10501787443e5f95433863b2b4fd7c75083a11dc88be57902843207eab3` |
| `src/tools/emit.rs` | 2056921 | `9e16007d82b73220b89f70271a27684eaf95ca355d81e4e8e41a991371db5b43` |
| `src/tools/arith_derive/pass_close.rs` | 28850 | `ccf3d6b57722d217c804db67d414ccf83020f35dfcdbf38e81706b8079418344` |

Also modified: the other six tagged Rust files (comments only; hashes in the
generated map/receipts), seven construction records, derived reports refreshed
by their generators (`coverage-frontier.{json,md}`, `capability-dependency-graph.json`,
`capability-portfolio.json`, `coverage-frontier-metamorphic.json`,
`lifecycle-perf-receipt.{json,md}`, `performance-ambitions.{json,md}`,
`self-containment-pending-repair.{json,md}`, `marginal-cost.{json,md}`,
`research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md`),
`README.md`, `SOUNDNESS.md`, and `TODO.md`.

## 3. Refreeze and census (comment-only source tags)

Source changes are comment lines only; template string contents and emitted
answer bytes are unchanged. The release binaries nevertheless changed because
the source spans shifted, so the frozen identity was updated through the
protocol (6G capped build, `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`,
`cargo build --release --offline`):

```text
cap.sh: group=511402 rc=0 sampled_group_peak_rss_kb=3146856 max_process_vmhwm_kb=2351076 elapsed_s=75.021
70bb149712058088e8b1269361d041bf6db3e00cb4e2d1a0e48a28871f5e893f  target/release/emit
80f7a098dafdd687d13693207f61412f0db94643567c007d61bcaaeaeb30225e  target/release/emit_x86
freeze_sealed_engine: wrote .bench/xcii770/frozen_run1.json ...
freeze_sealed_engine: wrote .bench/xcii770/frozen_run2.json ...
byte_identical=yes
equals_committed_frozen=yes
cdaae2868bc7f0cc3ca9afa08e746340ce501bb635379022595b6127bf8d1db6  research/sealed/frozen.json
```

Artifact verification:

```text
$ python3 tools/frozen_artifact.py verify
verify: emit ok digest=70bb1497… bytes=6174872 stored=1779220 …
verify: emit_x86 ok digest=80f7a098… bytes=6321592 stored=1807580 …
verify=ok artifacts=2 store=research/sealed/artifacts
```

Census reconciliation is identity-only: 279 rows, `matches yes=233 / no=46`,
`emitted_sha256`/`audit_sha256` unchanged on all rows; only
`compiler_revision`, `emitter_sha256`, `emitter_bytes_sha256` and
`emitter_source_sha256` were refreshed to the refrozen engine. `Cargo.lock` is
unchanged (`git diff --stat Cargo.lock` empty).

## 4. Drift found by full verification and fixed

- `tools/evidence_dimensions.py` pinned `PASS_CLOSE_LINES = 598`; the two
  provenance comment lines in `pass_close.rs` shifted the file to 600 lines.
  Updated the pin to `600`; the routine-specific range `67..460` (394 lines)
  is unchanged and the Rust evidence-lifecycle tests then pass.
- `tools/sealed_perf_gate.py` checked `ok = not changed_pins …` which refused
  every valid refreeze because `frozen.json` is in the pinned list. Fixed to
  require unchanged dependency pins (`Cargo.toml`, `Cargo.lock`) and permit the
  frozen identity pins only through the existing `src_changed` + valid-policy
  refreeze path; added `non_identity_pins_changed` evidence.
- `research/ots-status.json` was stale after T11.119.3 added the attempt-2
  reexecution anchor. Regenerated it (21 anchors, 2 original Bitcoin-block, 14
  upgraded, 5 pending; pending list includes
  `research/sealed/reserve3/attempt2/reexecution/preregistration.json.ots`) and
  updated `tests/test_t11_118_8_ots_status.py`, `README.md` and `SOUNDNESS.md`.
- `research/experiments/xcii708/report.{json,md}` were stale because the
  arithmetic-boundary audit scans the tagged sources; regenerated with
  `python3 research/experiments/xcii708/report.py`.
- `tests/test_cap_rss.py` now notes when a nested outer `tools/cap.sh` session
  holds the single heavy-session lock (skip the standalone lock test; check the
  outer summary only when not nested), so full discovery passes under the cap.

## 5. Verification commands and actual outputs

```text
$ python3 tools/template_provenance.py --check
template_provenance: OK templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=279 rows_matched=108 tags=ok schema=ok records=ok census=ok

$ python3 -m unittest tests.test_template_provenance -v
Ran 6 tests in 13.719s
OK

$ TEKMERION_CAP_LEDGER=... tools/cap_cargo.sh --timeout 3600 16G -- cargo test --offline
test result: ok. 8 passed; 0 failed; 1 ignored; ... (doc-tests)
sum passed result lines: 2653; ignored lines: 9; failed: 0
cap.sh: group=584296 rc=0 ... elapsed_s=56.462

$ TEKMERION_CAP_LEDGER=... tools/cap.sh --timeout 1200 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 678 tests in 122.395s
OK (skipped=1)
cap.sh: group=567420 rc=0 ... elapsed_s=122.497

$ python3 tools/coverage_frontier.py --check
coverage_frontier: OK (total=898 accepted=279 unsupported=619 classified=619 capabilities=9)
$ python3 tools/coverage_frontier_metamorphic.py --check
coverage_frontier_metamorphic: OK development_identical=True protected_changed=True privacy=True
$ python3 tools/lifecycle_perf_receipt.py --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 ...
$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 ...
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match ...)
$ python3 tools/pending_repair_ledger.py --check
pending_repair_ledger: OK pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=279/898 dry_run_unchanged=true
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=10 ... construction_records=7
marginal_cost: check=ok ...
$ python3 tools/current_evidence.py --check
BASE_ROWS 279 ... MISSING 0
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279 dimensions_checked 2511 policy_differences_recorded 0 allowed_transitions 0 policy_regressions 0
$ python3 tools/self_containment_status.py --check
self_containment_status: OK official_accepted=279 self_contained_accepted=246 pending_repair_unbound=33 strict_headline='246 self-contained accepted + 33 pending repair'
$ python3 tools/redteam_pipeline.py --check
redteam_pipeline: OK attacks=109 refused=109 ...
$ python3 tools/redteam_corpus.py --check
redteam_corpus: OK attacks=30 refused=30 ... categories=12/12 ...
$ python3 tools/rate_confidence_report.py --check
rate_confidence_report: check=ok rates=28 not_converted=9 ...
$ python3 tools/attempt_budget.py table --check
attempt_budget_table: check=ok rows=11 attempts=10 closes=5 ...
$ python3 tools/engine_prediction.py validate
engine_prediction: OK records=4 predictions=2 outcomes=2 ...
$ python3 tools/engine_prediction.py report --check
engine_prediction: OK prospective_scored=2 retrospective_scored=0 outcome_correct=2/2 ...
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) ...
```

Proof exposure status:

```text
$ python3 tools/proof_access.py status
content_read: false; locked: true; counts: dirs=7 files=1393
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Blob-size check (limit 8,388,608 B), largest new/modified committed blobs:

```text
1807580 research/sealed/artifacts/sha256/80f7a098…xz
1779220 research/sealed/artifacts/sha256/70bb1497…xz
2056921 src/tools/emit.rs
  375751 research/axis-a/template-provenance-rows.json
  203968 research/axis-a/template-provenance.json
  113842 research/axis-a/template-provenance.md
   44618 research/axis-a/template-provenance-rows.md
```

All are below 8 MiB.

## 6. Honest limits

- **Origin classification is not independence.** `unknown-needs-review`
  (171 rows with no scanned-template match) is explicit; no template or row is
  claimed independently constructed, and self-containment remains a separate
  246/33 audit. The map classifies source origin from committed git history
  and cited receipts; it does not re-run any proof or establish novelty.
- **Comment-only refreeze.** The Rust changes add `// TEMPLATE_PROVENANCE`
  comments and nothing else; emitted answer bytes and the 279 census identities
  are unchanged (`emitted_sha256` 0 differences; matches 233/46). The release
  binaries were rebuilt and deterministically refrozen per protocol; no HOL
  kernel or proof build ran and no human proof was read.
- **No coverage or admission change.** Official coverage remains 279/898,
  strict self-containment remains 246 self-contained accepted + 33 pending
  repair; all answer/coverage/evidence-dimensions ledgers are untouched.
- **Historical receipts untouched.** XCII.650's historical 598-line statement
  remains historical; the live pin was updated in `tools/evidence_dimensions.py`
  and recorded here.
