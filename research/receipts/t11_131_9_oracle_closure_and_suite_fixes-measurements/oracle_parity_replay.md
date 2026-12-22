# Oracle parity replay

- task: `T11.132.2`
- schema: `tekmerion.oracle-parity-replay/1`
- manifest: `research/rust-oracle-manifest.json` (sha256 `791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe`, 25306 bytes, 29 oracles)
- cases: 47 total, 47 passed, 0 failed
- comparisons: 45 byte-identical, 2 red-team decision-canonical, 35 reserve pair cases (7 valid, 28 refused identically)
- mismatches: 0; red-team raw diff ledger entries: 143

- raw outputs: `/mnt/1tb_kingston/Tekmerion/research/receipts/t11_131_9-measurements/oracle_replay_raw`
- exact diff ledger: `/mnt/1tb_kingston/Tekmerion/research/receipts/t11_131_9-measurements/oracle_parity_ledger.json`

## Per-case matrix

| case | kind | py rc | native rc | comparison | counts | status |
|---|---|---:|---:|---|---|---|
| `sealed_report` | byte-identical | 0 | 0 | byte-identical | rows=47 targets=47 populations=2 emitted=0 refused=47 crashed=0 expectation_correct=0 sources=11 | pass |
| `self_containment_status_summary` | byte-identical | 0 | 0 | byte-identical | official_accepted=279 self_contained_accepted=246 pending_repair_unbound=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 | pass |
| `self_containment_status_write` | byte-identical | 0 | 0 | byte-identical | official_accepted=279 self_contained_accepted=246 pending_repair_unbound=33 rows=279 | pass |
| `select_sealed_targets` | byte-identical | 0 | 0 | byte-identical | candidate_count=230 selected=12 targets=12 touched_ops=66 exclusions=218 | pass |
| `classify_sealed_targets` | byte-identical | 0 | 0 | byte-identical | targets=12 stratum_S1=0 stratum_S2=3 stratum_S3=7 stratum_S4=2 manifest_sha256=4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605 | pass |
| `reserve_populations__live__live` | byte-identical | 0 | 0 | byte-identical | pair_valid=true refused=false rows=33 total=33 v4_eligible=4 v4_ineligible=29 v4_witness_eligible=5 eligible_in_active_reserve=4 spent_excluded=1 voided_but_restored=0 states={3} | pass |
| `reserve_populations__live__sealed-reserve-spent-pre-reserve3` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__live__sealed-reserve-spent-pre-reserve3-attempt2` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__live__sealed-reserve-spent-reserve3-attempt1` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__live__sealed-reserve-spent` | byte-identical | 0 | 0 | byte-identical | pair_valid=true refused=false rows=33 total=33 v4_eligible=4 v4_ineligible=29 v4_witness_eligible=5 eligible_in_active_reserve=4 spent_excluded=1 voided_but_restored=0 states={3} | pass |
| `reserve_populations__sealed-reserve-v1__live` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v1__sealed-reserve-spent-pre-reserve3` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v1__sealed-reserve-spent-pre-reserve3-attempt2` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v1__sealed-reserve-spent-reserve3-attempt1` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v1__sealed-reserve-spent` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v2__live` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v2__sealed-reserve-spent-pre-reserve3` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v2__sealed-reserve-spent-pre-reserve3-attempt2` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v2__sealed-reserve-spent-reserve3-attempt1` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v2__sealed-reserve-spent` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v3__live` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v3__sealed-reserve-spent-pre-reserve3` | byte-identical | 0 | 0 | byte-identical | pair_valid=true refused=false rows=33 total=33 v4_eligible=5 v4_ineligible=28 v4_witness_eligible=5 eligible_in_active_reserve=5 spent_excluded=0 voided_but_restored=0 states={2} | pass |
| `reserve_populations__sealed-reserve-v3__sealed-reserve-spent-pre-reserve3-attempt2` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v3__sealed-reserve-spent-reserve3-attempt1` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v3__sealed-reserve-spent` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v4__live` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v4__sealed-reserve-spent-pre-reserve3` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v4__sealed-reserve-spent-pre-reserve3-attempt2` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v4__sealed-reserve-spent-reserve3-attempt1` | byte-identical | 0 | 0 | byte-identical | pair_valid=true refused=false rows=33 total=33 v4_eligible=4 v4_ineligible=29 v4_witness_eligible=5 eligible_in_active_reserve=4 spent_excluded=1 voided_but_restored=0 states={3} | pass |
| `reserve_populations__sealed-reserve-v4__sealed-reserve-spent` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v5__live` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v5__sealed-reserve-spent-pre-reserve3` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v5__sealed-reserve-spent-pre-reserve3-attempt2` | byte-identical | 0 | 0 | byte-identical | pair_valid=true refused=false rows=33 total=33 v4_eligible=5 v4_ineligible=28 v4_witness_eligible=5 eligible_in_active_reserve=5 spent_excluded=0 voided_but_restored=1 states={3} | pass |
| `reserve_populations__sealed-reserve-v5__sealed-reserve-spent-reserve3-attempt1` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve-v5__sealed-reserve-spent` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve__live` | byte-identical | 0 | 0 | byte-identical | pair_valid=true refused=false rows=33 total=33 v4_eligible=4 v4_ineligible=29 v4_witness_eligible=5 eligible_in_active_reserve=4 spent_excluded=1 voided_but_restored=0 states={3} | pass |
| `reserve_populations__sealed-reserve__sealed-reserve-spent-pre-reserve3` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve__sealed-reserve-spent-pre-reserve3-attempt2` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve__sealed-reserve-spent-reserve3-attempt1` | byte-identical | 1 | 1 | byte-identical | pair_valid=false refused=true rows=0 | pass |
| `reserve_populations__sealed-reserve__sealed-reserve-spent` | byte-identical | 0 | 0 | byte-identical | pair_valid=true refused=false rows=33 total=33 v4_eligible=4 v4_ineligible=29 v4_witness_eligible=5 eligible_in_active_reserve=4 spent_excluded=1 voided_but_restored=0 states={3} | pass |
| `reserve_scope` | byte-identical | 0 | 0 | byte-identical | classes=9 classes_with_witness=3 valid_witnesses=18 | pass |
| `reserve_scope_v4` | byte-identical | 0 | 0 | byte-identical | rows=33 total=33 eligible=5 eligible_ids=5 | pass |
| `reserve_v4_metadata_check` | byte-identical | 0 | 0 | byte-identical | check_ok=true contracts_rows=33 witness_classes=9 witnesses_annotated=18 | pass |
| `proof_access_status_unlocked` | byte-identical | 1 | 1 | byte-identical | locked=false roots=2 files=3 dirs=3 status_rc=1 content_read=false state_manifest_used_for_locked=false | pass |
| `proof_access_status_locked` | byte-identical | 0 | 0 | byte-identical | locked=true roots=2 files=null dirs=null status_rc=0 content_read=false state_manifest_used_for_locked=false | pass |
| `redteam_corpus` | redteam-decision-canonical | 0 | 0 | decision-canonical; documented raw diffs=32 | attacks=30 refused=30 not_refused=0 command_diffs=30 excerpt_exact=29 excerpt_documented=1 evidence_sha256_diffs=1 diff_entries=32 categories_covered=12 categories_required=12 reported_total=30 | pass |
| `redteam_pipeline` | redteam-decision-canonical | 0 | 0 | decision-canonical; documented raw diffs=111 | attacks=109 refused=109 not_refused=0 command_diffs=109 excerpt_exact=108 excerpt_documented=1 evidence_sha256_diffs=1 diff_entries=111 reported_total=109 | pass |

## Red-team raw difference ledger

Decision fields compared canonically and byte-identically: `id`, `category`, `target`, `attack`, `expected_refusal`, `actual_rc`, `actual_outcome`, `refused`.

- `redteam_corpus`: attacks=30 decision_sha256=c55be976e63bd24b42982e771fe9fde31e1d7f967f2b3da907d8a911ca2570bb command_diffs=30 excerpt_exact=29 excerpt_documented=1 evidence_sha256_diffs=1 documented_exception_ids=["rx-cap-memory-exhaustion"]
- `redteam_pipeline`: attacks=109 decision_sha256=5c7acd2bb30618bb79ec959fe6f83e2b9e0fdd3f36f4fcd297974089f4072ed5 command_diffs=109 excerpt_exact=108 excerpt_documented=1 evidence_sha256_diffs=1 documented_exception_ids=["ch-malicious-extra-argument"]

The full exact per-attack raw diff ledger (python/native values and SHA-256 digests) is written to the ledger JSON named above; no raw field is normalized away.

## Mismatch ledger

None. Every replay case passed.

## Honest limits

- No kernel, HOL Light proof, cargo proof, live compiler or full sealed capture was run; classify_sealed_targets only runs llvm-objdump on the committed objects named by the frozen manifest.
- tools/answer_self_containment.py and tools/self_containment_replay.py are listed as frozen oracles but are not replayed against the real repository because they read answer text (answer.fed).
- proof_access is replayed only as status on bounded synthetic unlocked/locked temporary roots; the harness never locks, unlocks, lists or opens the real proof tree or .bench/ml_files.
- The real .bench/s2n-bignum proof trees and answer text are never opened by the harness; reserve_scope/reserve_v4_metadata/reserve_populations read only committed metadata and receipts. The harness does not hash or walk the object tree.
- redteam_corpus and redteam_pipeline raw outputs differ only in command-surface strings and one documented exception excerpt per suite; canonical decision records are compared byte-for-byte and the exact raw diff ledger is stored, not silently normalized.
- Processes are run sequentially (one at a time), without network access, under bounded subprocess timeouts; no shell is used to launch the implementations.
