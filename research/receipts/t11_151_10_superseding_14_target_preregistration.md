# T11.151.10 — Preparation receipt for the superseding 14-target held-out generalisation preregistration

- **Date (Coordinated Universal Time, UTC):** 2027-01-02
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / starting HEAD:** `staging`, `b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae`; repository publication is handled by the orchestrator.
- **Status:** **prepared, NOT authorised/executed.** Metadata-only superseding preregistration preparation; no protected target was opened, read, decoded, disassembled, listed, hashed, emitted, captured, executed or probed; no official evaluator, `admit_candidates`, kernel capture, emitter target run or sealed spend occurred; no reserve/spent/exposure/protected file was written.
- **Write set:** `research/preregistrations/t11_151_10_14_target_heldout_preregistration.md` (59,021 B, SHA-256 `1cdf46c45f6fe076cdd8fb2b41383306f512eacfb54af421d2d89d9a45adcd2f`), its byte-identical machine-readable JSON companion `research/preregistrations/t11_151_10_14_target_heldout_preregistration.json` (100,220 B, SHA-256 `ef88a97e0250744cbda6488e7358c9cf68e310dbcf0b4ed0f9717d5ec28a3072`), this receipt, and `research/receipts/t11_151_10_measurements/**` (every file below 8,388,608 bytes). No `research/sealed/**`, `research/axis-a/**`, `TODO.md`, `README.md`, `CHANGELOG.md`, `tools/**`, `src/**`, `tests/**`, other receipt, reserve/spent/exposure record or `.py` file was edited. The superseded `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` and the superseded T11.151.5 pair (`t11_151_5_14_target_heldout_preregistration.md` and `.json`) were preserved byte-identical. The two pre-existing unrelated files (`Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were not read or modified.
- **Language/resource discipline:** no Python interpreter or `.py` helper was invoked or edited; no network; no engine build, proof build, kernel capture, emission, official evaluator or `admit_candidates` run. Every shell/tool command ran through `tools/python_free_launch.sh -- tools/cap.sh --timeout <secs> <CAP> -- <cmd>` with the 2G cap (free memory available 72–74 GiB, ≥ 3×2G). Validation ran the read-only `freeze_sealed_engine --verify`, `attempt_budget validate-preregistration`, the read-only `evidence_dimensions --historical-audit` report writing only under `/tmp`, and the four lints; the T11.151.9 clean full-suite log is cited as suite evidence.

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; SHA-256 means Secure Hash Algorithm 256-bit; TSV means tab-separated values; x86 means the Intel x86-64 instruction set family.

## 0. Artifacts and digests

| File | Bytes | SHA-256 | State |
|---|---:|---|---|
| `research/preregistrations/t11_151_10_14_target_heldout_preregistration.md` | 59,021 | `1cdf46c45f6fe076cdd8fb2b41383306f512eacfb54af421d2d89d9a45adcd2f` | **new**, plain Markdown human-readable preregistration, prepared, not authorised/executed |
| `research/preregistrations/t11_151_10_14_target_heldout_preregistration.json` | 100,220 | `ef88a97e0250744cbda6488e7358c9cf68e310dbcf0b4ed0f9717d5ec28a3072` | **new**, byte-identical machine-readable companion carrying `attempt_budget`, `targets`, `engine_identity`, etc.; its `markdown` field is byte-identical to the `.md` file |
| `research/receipts/t11_151_10_superseding_14_target_preregistration.md` | this file | reported in the final message | **new** |
| `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` | 22,532 | `bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b` | preserved immutable, byte-identical |
| `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md` | 49,971 | `6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8` | preserved immutable, byte-identical |
| `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json` | 82,880 | `546821e6bc02a17abb4eed9ec699590a92926a0d863721dc8e367966393c67cf` | preserved immutable, byte-identical |

**Supersession note.** This revision supersedes T11.151.5 at freeze `66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d`; this revision is at freeze `15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0`. The exact 14 targets and fixed order are unchanged from T11.143.5 and T11.151.5; the corrected attempt/retry/stopping rules are carried forward unchanged.

**Two-file layout.** The human-readable preregistration is the plain Markdown file `research/preregistrations/t11_151_10_14_target_heldout_preregistration.md` (same style and sections as the superseded `t11_151_5` Markdown). The machine-parseable document is the sibling JSON file `research/preregistrations/t11_151_10_14_target_heldout_preregistration.json`; the native `target/debug/attempt_budget validate-preregistration` parses that JSON companion. The JSON keeps a top-level `markdown` field containing the byte-identical Markdown text of the `.md` file (round-trip diff 0 B, rc=0), so the JSON is self-contained.

### 0.1 Measurement files (`research/receipts/t11_151_10_measurements/**`)

| File | Bytes | SHA-256 |
|---|---:|---|
| `attempt_budget_validation.txt` | 238 | `5a194ea310c2625c88ec276469ef0e1c9f7047d8abd5497f8debfd9d07621be5` |
| `boundary_state.txt` | 4,624 | `e580bb131b3d480de9f7fc8c15f8474154d9ca7bf576bf3e85ba453a508fe364` |
| `clean_by_record_14_ids.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` |
| `clean_by_record_14.tsv` | 10,116 | `71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c` |
| `clean_suite_summary.txt` | 53 | `a0e77b33f29076633e9c5705cb1d37724a48320f096804a18f39d76149aa3c2b` |
| `coverage_id_patterns.txt` | 750 | `d53bd9066ab26b75aceea331d36cd67cfd4be79a2c156dc84f4f6e6259e2237a` |
| `coverage_match_counts.tsv` | 750 | `4d4b5c359020967bef842a25a119703f3ed887bf36dcc0801f5e11784bac7690` |
| `coverage_rows.txt` | 1,444 | `a177544ea8008f68412f717229d6a19ffda50a7694ca0170490b136a8a639b61` |
| `coverage_sources_sha256.txt` | 1,164 | `7192c49d1db80036cfebcdc0edbd6f4c2aab16300f32550972c470755192ebfb` |
| `coverage_state.txt` | 5,372 | `1672800ee495f5d7918b1cf86ae71a6a3013d2792815b3ad9032ac081b831a87` |
| `coverage_status_histogram.txt` | 38 | `874604eb8bc451e6039d31a6070bdd226bda5d5d90a28525904f785b16f66774` |
| `engine_identity.txt` | 4,235 | `c4477adb9e8c8d6a1833222d77253f193f67e940d1e179965e0ecf839a83c39e` |
| `evidence_dimensions_historical_report.txt` | 1,457 | `ca41fc0b2e90beaa4174724504116b96842ccb055588a17558216351f45d36f1` |
| `excluded_3_coverage_status.txt` | 184 | `7d7dc7bc0e2811fd282f544d032bf6c81acbaba75e3c2587851815dda0751365` |
| `expected_14_ids.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` |
| `extracted_markdown_check.md` | 59,021 | `1cdf46c45f6fe076cdd8fb2b41383306f512eacfb54af421d2d89d9a45adcd2f` |
| `freeze_verify.txt` | 436 | `c393391bf3abfc62bf471c97dc5c9f959affe3c2a31f7bfbedde5fe6f17980e6` |
| `frozen_sources_diff_vs_t11_151_5.txt` | 893 | `46917ea8da15b3482d96c8613da1d511c0fa1fe22653c211596f2e79a77f2c13` |
| `markdown_roundtrip_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `membership_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `output_sha256.txt` | 4,289 | `b4089ad56617dcff5c2dc15a6726a7e6672a246804d05e177a83057e244b6261` |
| `preregistration_machine_fields.json` | 40,671 | `7d8c1b00a78f0f358c586396fcedf2d6204ef65b9ebe8644ce83dae5862436a6` |
| `preregistration_markdown_body.md` | 59,021 | `1cdf46c45f6fe076cdd8fb2b41383306f512eacfb54af421d2d89d9a45adcd2f` |
| `rehearsal_evidence.txt` | 1,388 | `565d56916801f2effac111f376ecfc3fd7c122f3e63d25f02b5a84a0d83e1cb3` |
| `reserve_membership_check.txt` | 346 | `47392bf3934c1faa7d0963ce4d6da0c9554e2be8ca8aa96fca2f78b8ab434862` |
| `rows_vs_t11_143_5_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `rows_vs_t11_151_5_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `selected_order_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `selected_task_ids.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` |
| `source_sha256.txt` | 5,786 | `e23d318783e67559e06cbd053a2875ae80cb9aee9fe97c5dfab992a6ad2e736b` |
| `targets_from_machine_fields.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` |
| `targets_order_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `two_file_layout_check.txt` | 1,903 | `fab92d4a4c46043c02405401f2336e6fd439ed04f494407f97dc1fce78c8cb6d` |

All 33 measurement files are below 8,388,608 bytes. `source_sha256.txt` lists the input digests; `output_sha256.txt` lists the SHA-256 of the other 32 measurement files (including the two markdown copies).

## 1. Source audit and exact membership verification

```text
$ sha256sum research/receipts/t11_142_4_measurements/classification_17.tsv
b07dbbd470a1011f53d75f82d139b4eae5adcf5da402417de403c7e378ff93a3  research/receipts/t11_142_4_measurements/classification_17.tsv
$ awk -F"\t" 'NR==1{for(i=1;i<=NF;i++) h[$i]=i; print; next} $(h["clean_by_record"])==1' \
    research/receipts/t11_142_4_measurements/classification_17.tsv \
    > research/receipts/t11_151_10_measurements/clean_by_record_14.tsv
$ awk -F"\t" 'NR>1{print $1}' research/receipts/t11_151_10_measurements/clean_by_record_14.tsv \
    > research/receipts/t11_151_10_measurements/clean_by_record_14_ids.txt
$ cp research/receipts/t11_143_5_measurements/expected_14_ids.txt \
    research/receipts/t11_151_10_measurements/expected_14_ids.txt
$ diff -u research/receipts/t11_151_10_measurements/expected_14_ids.txt \
    research/receipts/t11_151_10_measurements/clean_by_record_14_ids.txt \
    > research/receipts/t11_151_10_measurements/membership_diff.txt
(empty output, cap.sh group rc=0)
$ diff -u research/receipts/t11_143_5_measurements/clean_by_record_14.tsv \
    research/receipts/t11_151_10_measurements/clean_by_record_14.tsv \
    > research/receipts/t11_151_10_measurements/rows_vs_t11_143_5_diff.txt
(empty output, cap.sh group rc=0)
$ diff -u research/receipts/t11_151_5_measurements/clean_by_record_14.tsv \
    research/receipts/t11_151_10_measurements/clean_by_record_14.tsv \
    > research/receipts/t11_151_10_measurements/rows_vs_t11_151_5_diff.txt
(empty output, cap.sh group rc=0)
$ wc -l research/receipts/t11_151_10_measurements/clean_by_record_14.tsv \
    research/receipts/t11_151_10_measurements/clean_by_record_14_ids.txt \
    research/receipts/t11_151_10_measurements/expected_14_ids.txt
   15 research/receipts/t11_151_10_measurements/clean_by_record_14.tsv
   14 research/receipts/t11_151_10_measurements/clean_by_record_14_ids.txt
   14 research/receipts/t11_151_10_measurements/expected_14_ids.txt
   43 total
$ sha256sum research/receipts/t11_151_10_measurements/clean_by_record_14.tsv \
    research/receipts/t11_151_10_measurements/clean_by_record_14_ids.txt \
    research/receipts/t11_151_10_measurements/expected_14_ids.txt \
    research/receipts/t11_151_10_measurements/membership_diff.txt \
    research/receipts/t11_151_10_measurements/rows_vs_t11_143_5_diff.txt \
    research/receipts/t11_151_10_measurements/rows_vs_t11_151_5_diff.txt
71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c  research/receipts/t11_151_10_measurements/clean_by_record_14.tsv
6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f  research/receipts/t11_151_10_measurements/clean_by_record_14_ids.txt
6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f  research/receipts/t11_151_10_measurements/expected_14_ids.txt
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  research/receipts/t11_151_10_measurements/membership_diff.txt
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  research/receipts/t11_151_10_measurements/rows_vs_t11_143_5_diff.txt
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  research/receipts/t11_151_10_measurements/rows_vs_t11_151_5_diff.txt
```

Result: re-extracting `clean_by_record=1` from `classification_17.tsv` yields exactly the 14 fixed-order targets; membership diff, T11.143.5 rows diff and T11.151.5 rows diff are all empty (rc=0). Missing = 0, substituted = 0, duplicates = 0. The machine-readable target list and `selected_task_ids` in the new preregistration were also diffed against `expected_14_ids.txt` (both empty diffs, rc=0: `targets_order_diff.txt`, `selected_order_diff.txt`; both lists SHA-256 `6c570d4d…`).

## 2. Coverage verification (read-only)

The full verbatim measurement is `research/receipts/t11_151_10_measurements/coverage_state.txt`; source digests are in `coverage_sources_sha256.txt`.

```text
$ sha256sum research/axis-a/coverage.csv
dab0bee75e4a2dd93765ee7e9ecb68fdca8c1699dfdae1a37577b2ab30eab326  research/axis-a/coverage.csv
$ wc -l research/axis-a/coverage.csv
899 research/axis-a/coverage.csv
$ cat research/receipts/t11_151_10_measurements/coverage_status_histogram.txt
official_accepted 293
unsupported 605
$ rg -n -F -f research/receipts/t11_151_10_measurements/coverage_id_patterns.txt \
    research/axis-a/coverage.csv > research/receipts/t11_151_10_measurements/coverage_rows.txt
rg_rc=0 (14 lines)
$ awk -F, '{print $5}' research/receipts/t11_151_10_measurements/coverage_rows.txt | sort | uniq -c
     14 "unsupported"
$ cat research/receipts/t11_151_10_measurements/coverage_match_counts.tsv
1	arm.bignum_tomont_p256k1.BIGNUM_TOMONT_P256K1_CORRECT
1	arm.bignum_tomont_sm2.BIGNUM_TOMONT_SM2_CORRECT
1	x86.bignum_tomont_p256k1.BIGNUM_TOMONT_P256K1_CORRECT
1	x86.bignum_tomont_p256k1_alt.BIGNUM_TOMONT_P256K1_ALT_CORRECT
1	x86.bignum_tomont_sm2.BIGNUM_TOMONT_SM2_CORRECT
1	arm.bignum_cmul_p25519.BIGNUM_CMUL_P25519_CORRECT
1	arm.bignum_cmul_p256k1.BIGNUM_CMUL_P256K1_CORRECT
1	arm.bignum_cmul_sm2.BIGNUM_CMUL_SM2_CORRECT
1	x86.bignum_cmul_p25519.BIGNUM_CMUL_P25519_CORRECT
1	x86.bignum_cmul_p25519_alt.BIGNUM_CMUL_P25519_ALT_CORRECT
1	x86.bignum_cmul_p256k1.BIGNUM_CMUL_P256K1_CORRECT
1	x86.bignum_cmul_p256k1_alt.BIGNUM_CMUL_P256K1_ALT_CORRECT
1	x86.bignum_cmul_sm2.BIGNUM_CMUL_SM2_CORRECT
1	x86.bignum_cmul_sm2_alt.BIGNUM_CMUL_SM2_ALT_CORRECT
$ sha256sum research/receipts/t11_151_10_measurements/coverage_id_patterns.txt \
    research/receipts/t11_151_10_measurements/coverage_rows.txt \
    research/receipts/t11_151_10_measurements/coverage_match_counts.tsv \
    research/receipts/t11_151_10_measurements/coverage_status_histogram.txt
d53bd9066ab26b75aceea331d36cd67cfd4be79a2c156dc84f4f6e6259e2237a  research/receipts/t11_151_10_measurements/coverage_id_patterns.txt
a177544ea8008f68412f717229d6a19ffda50a7694ca0170490b136a8a639b61  research/receipts/t11_151_10_measurements/coverage_rows.txt
4d4b5c359020967bef842a25a119703f3ed887bf36dcc0801f5e11784bac7690  research/receipts/t11_151_10_measurements/coverage_match_counts.tsv
874604eb8bc451e6039d31a6070bdd226bda5d5d90a28525904f785b16f66774  research/receipts/t11_151_10_measurements/coverage_status_histogram.txt
$ cat research/receipts/t11_151_10_measurements/excluded_3_coverage_status.txt
arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT	"unsupported"
x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT	"unsupported"
x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT	"unsupported"
```

All 14 targets match exactly one current `coverage.csv` row each and every matched row is `unsupported`. The 14 exact rows, patterns and match-count files are byte-identical to T11.151.5 (`coverage_rows.txt` `a177544e…`). **Honest provenance difference vs T11.151.5:** `coverage.csv` moved from 111,377 B `18d4e91e…` (`official_accepted 292` / `unsupported 606`) to 111,466 B `dab0bee7…` (`official_accepted 293` / `unsupported 605`, total 898) in commit `b68cd9f5…` (T11.151.9).

**Canonical coverage state after the T11.151.9 admission (read-only, current tree; `coverage_state.txt`):**

```text
$ sha256sum research/axis-a/coverage-summary.json research/axis-a/self-containment-admission-status.json \
    research/axis-a/evidence-record-completeness.json research/axis-a/current-emission.csv \
    research/dashboard.json research/axis-a/evidence-dimensions.csv
4e23111bdba40258892a67c185a197b9489374778699f47ba7e2101c949eebd8  research/axis-a/coverage-summary.json
187a68510376ec8f9518beca05073b42a6adcaf19e9073e50624588c2de0fdf8  research/axis-a/self-containment-admission-status.json
20237ef9f4ca818c08fd3e53897b8299f45b5238eb0af8cfe387d5c89250db54  research/axis-a/evidence-record-completeness.json
31a333592d90a1f0c5782e4b5da465bf2af4ffc7fbf53d1693644ecae39abfaf  research/axis-a/current-emission.csv
2fa53c82f9b4fd3618bcf3c16254a97820677b844314f57188336fff1bbb30a7  research/dashboard.json
ea5f34892f0fbff502722cd8cfd6c324c2efb2d466200d260d0997addf461003  research/axis-a/evidence-dimensions.csv
$ jq '{official_accepted,unsupported,total,superseded,official_failure}' research/axis-a/coverage-summary.json
{"official_accepted":293,"unsupported":605,"total":898,"superseded":0,"official_failure":0}
$ jq '{expected_classes, ...}' research/axis-a/self-containment-admission-status.json
{"expected_classes":{"official_accepted_rows":293,"pending_repair_unbound":33,"self_contained_accepted":260},"official_accepted_rows":293,"self_contained_accepted":260,"pending_repair_unbound":33,"strict_headline":"260 self-contained accepted + 33 pending repair","distinct_unbound_identifiers":12}
$ jq '.summary' research/axis-a/evidence-record-completeness.json
{"class_counts":{"permanently-unrecorded":231,"policy-superseded":15,"recoverable-from-stored-bytes":0},"components":17,"fully_complete_rows":260,"gap_counts_by_component":{...},"gap_rows":33,"gap_rows_by_schedule_batch":{"1":15,"2":18},"gaps":246,"rows":293}
$ wc -l research/axis-a/current-emission.csv
294 research/axis-a/current-emission.csv   # header + 293 data rows
$ awk -F"," 'NR>1{print $7}' research/axis-a/current-emission.csv | sort | uniq -c
    293 e70b6449fc87e6b83dd3089303feaa595f24ba01
$ awk -F"," 'NR>1{print $10}' research/axis-a/current-emission.csv | sort | uniq -c
    293 d95ee1ba4c4395cf4e990570e54a83a41416b146c316fcc9b4fb20451960dc5a
$ awk -F"," 'NR>1{gsub(/"/,"",$5); c[$5]++} END{for(k in c) print k, c[k]}' research/axis-a/current-emission.csv | sort
no 148
yes 145
$ jq '{evidence_counts:.evidence.counts}' research/dashboard.json
{"evidence_counts":{"artifact_bound":{"yes":293},"currently_admissible":{"yes":293},"currently_reproducible":{"no":148,"yes":145},"dependency_closed":{"yes":293},"engine_freeze_match":{"no":243,"unknown":33,"yes":17},"historically_accepted":{"yes":293},"independently_constructed":{"no":65,"unknown":228},"revoked":{"no":293},"statement_bound":{"yes":293},"valid_proof":{"yes":293}}}
```

**Independently_constructed / currently_admissible measurement.**
- Stored authoritative table `research/axis-a/evidence-dimensions.csv` (420,342 B, `ea5f3489…`): `independently_constructed`: yes 0 / no 65 / unknown 228; `currently_admissible`: yes 293. `research/dashboard.json` also records `independently_constructed`: no 65 / unknown 228 (0 yes) and `currently_admissible`: yes 293.
- `target/debug/evidence_dimensions --historical-audit --out /tmp/t11_151_10_evidence_dimensions.csv --evidence-keys-out /tmp/t11_151_10_evidence_keys.csv` (writes only under `/tmp`; verbatim `evidence_dimensions_historical_report.txt`) reports:

```text
rows 293
observation_denominator 260 admitted, 33 refused, of 293 (benchmark 260/293, extra 0/0)
current_emission_rows 293
construction_records 21 invalid 0
currently_reproducible: yes=145 no=148 unknown=0
independently_constructed: yes=0 no=65 unknown=228
currently_admissible: yes=272 no=21 unknown=0
```

Thus the brief's `independently_constructed 0/65/228` is confirmed directly; the `currently_admissible 272 yes / 21 no` figure is the historical-audit regeneration report (the 21 construction-record rows are unbound without bound observations), while the stored authoritative table with bound observations records `yes 293`. Both are recorded honestly side by side. `git status --porcelain -- research/axis-a` is unaffected by this report (it wrote only under `/tmp`).

## 3. Frozen engine identity (read-only) and validation

```text
$ sha256sum research/sealed/frozen.json target/release/emit target/release/emit_x86
15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0  research/sealed/frozen.json
1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879  target/release/emit
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
$ wc -c research/sealed/frozen.json target/release/emit target/release/emit_x86
   19495 research/sealed/frozen.json
 9828960 target/release/emit
 9615824 target/release/emit_x86
$ jq selected fields research/sealed/frozen.json
{
  "schema": "sealed-engine-freeze/v2",
  "engine_profile": "release",
  "manifest_sha256": "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605",
  "construction_source_count": 19,
  "construction_source_closure_sha256": "e42d79bd56685cc92912bb44eb8363ea2595407ccb5b5d1d3f196f5eeedf7160",
  "dependency_count": 11,
  "engine_binaries": [
    {"bytes": 9828960, "name": "emit", "path": "target/release/emit", "present": true, "profile": "release", "sha256": "1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879"},
    {"bytes": 9615824, "name": "emit_x86", "path": "target/release/emit_x86", "present": true, "profile": "release", "sha256": "bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f"}
  ],
  "resource_conditions": {...}   # identical values and source digests to T11.151.5
}
$ engine_binaries equality check vs disk
target/release/emit declared=[9828960 1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879] actual=[9828960 1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879] match=true
target/release/emit_x86 declared=[9615824 bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f] actual=[9615824 bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f] match=true
$ git log -1 --format='%H %cI %s' -- research/sealed/frozen.json
b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae 2027-01-02T14:27:12Z T11.151.9: official evaluator OK for arm tomont_p256 and ledger ripple
$ git rev-parse HEAD
b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae
$ git status --porcelain -- research/sealed/frozen.json target/release/emit target/release/emit_x86
(no output)
$ sha256sum tools/bridge_fwd_mont.ml tools/bridge_cmul.ml
8332f36766b48aa4bcacf800fdb09bfa7637f7f823b4139a4290002c90784a6b  tools/bridge_fwd_mont.ml
b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81  tools/bridge_cmul.ml
$ jq '{freeze_written_commit,generated_at_utc}' research/sealed/frozen.json
{"freeze_written_commit":null,"generated_at_utc":null}
$ tools/python_free_launch.sh -- tools/cap.sh --timeout 120 2G -- target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
freeze_verify_rc=0
```

Freeze provenance is reported honestly: `frozen.json` embeds `freeze_written_commit = null` and `generated_at_utc = null`; the provenance is the git commit that last wrote it (`b68cd9f5…`, 2027-01-02T14:27:12Z). `frozen.json` changed versus T11.151.5 (`66d1ca5f…`, 19,020 B, closure `81fd67e4…`); the only changed loaded construction source is `tools/bridge_fwd_mont.ml` (`80ef7a8a…` -> `8332f367…`, commit `e70b6449fc87e6b83dd3089303feaa595f24ba01`, 2027-01-02T12:09:50Z, T11.151.8; `frozen_sources_diff_vs_t11_151_5.txt`, 19 source lines in both). `emit` (`1f48f29a…`), `emit_x86` (`bbc2eae1…`), `manifest_sha256` (`4437f90f…`), source count 19 and dependency count 11 are unchanged. All values are recorded in `engine_identity.txt`.

## 4. Preserved protected boundaries and reserve membership (read-only)

```text
$ sha256sum research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json \
    research/axis-a/proof-consultations.jsonl research/axis-a/coverage.csv \
    research/preregistrations/t11_143_5_14_target_heldout_preregistration.md \
    research/preregistrations/t11_151_5_14_target_heldout_preregistration.md \
    research/preregistrations/t11_151_5_14_target_heldout_preregistration.json \
    research/sealed/frozen.json \
    research/receipts/t11_151_5_superseding_14_target_preregistration.md
8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3  research/axis-a/sealed-reserve.json
c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431  research/axis-a/sealed-reserve-spent.json
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  research/axis-a/proof-consultations.jsonl
dab0bee75e4a2dd93765ee7e9ecb68fdca8c1699dfdae1a37577b2ab30eab326  research/axis-a/coverage.csv
bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b  research/preregistrations/t11_143_5_14_target_heldout_preregistration.md
6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8  research/preregistrations/t11_151_5_14_target_heldout_preregistration.md
546821e6bc02a17abb4eed9ec699590a92926a0d863721dc8e367966393c67cf  research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0  research/sealed/frozen.json
fa0da32f34f1e70919808259bc57e9cb0018c2952f8d1075d880e59bba4a2555  research/receipts/t11_151_5_superseding_14_target_preregistration.md
$ wc -c research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json \
    research/axis-a/coverage.csv research/preregistrations/t11_143_5_14_target_heldout_preregistration.md \
    research/preregistrations/t11_151_5_14_target_heldout_preregistration.md \
    research/preregistrations/t11_151_5_14_target_heldout_preregistration.json \
    research/sealed/frozen.json research/receipts/t11_151_5_superseding_14_target_preregistration.md
  7158 research/axis-a/sealed-reserve.json
 11538 research/axis-a/sealed-reserve-spent.json
111466 research/axis-a/coverage.csv
 22532 research/preregistrations/t11_143_5_14_target_heldout_preregistration.md
 49971 research/preregistrations/t11_151_5_14_target_heldout_preregistration.md
 82880 research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
 19495 research/sealed/frozen.json
 35639 research/receipts/t11_151_5_superseding_14_target_preregistration.md
$ jq '{size,n:(.tasks|length)}' research/axis-a/sealed-reserve.json
{"size":31,"n":31}
$ jq '{n:(.spent|length)}' research/axis-a/sealed-reserve-spent.json
{"n":9}
$ jq -r '.tasks | sort | .[]' research/axis-a/sealed-reserve.json | sha256sum
1f95f310170508428b84eb3e6b09dab1947a158174d9857f25b5a9f46e7e0197  -
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ git status --porcelain -- research/sealed/frozen.json research/axis-a/coverage.csv \
    research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json \
    research/axis-a/proof-consultations.jsonl \
    research/preregistrations/t11_143_5_14_target_heldout_preregistration.md \
    research/preregistrations/t11_151_5_14_target_heldout_preregistration.md \
    research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
(no output)
$ git log -1 --format='%H %cI %s' -- research/preregistrations/t11_143_5_14_target_heldout_preregistration.md
522d0307829c7099587f063149de647b575b1c36 2026-12-30T16:53:20Z T11.143: prepare 14-target held-out preregistration
$ git log -1 --format='%H %cI %s' -- research/preregistrations/t11_151_5_14_target_heldout_preregistration.md
d8b4dc01bf9eb61530eb7017b1bf5d038d50d79f 2027-01-01T22:19:31Z T11.151.5: superseding fourteen-target held-out preregistration
$ reserve membership check (research/receipts/t11_151_10_measurements/reserve_membership_check.txt)
in_reserve_matches=0
in_spent_matches=0
excluded3_in_reserve:
in_reserve: arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT
in_reserve: x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT
in_reserve: x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT
```

Summary: active reserve 31 tasks / 7,158 B / `8f82dd71…` / sorted task-list `1f95f310…` preserved and unchanged vs T11.143.5 and T11.151.5; spent manifest 9 ids / 11,538 B / `c6d65b63…` preserved and unchanged; proof-consultation log 0 lines / `e3b0c442…` preserved and unchanged; original T11.143.5 preregistration 22,532 B / `bf65e397…` preserved and unchanged; superseded T11.151.5 pair 49,971 B / `6f79221a…` and 82,880 B / `546821e6…` preserved unchanged and byte-identical to their recorded digests; the 14 targets are in neither the reserve nor the spent manifest (0 matches each); the 3 excluded targets are in the reserve. `frozen.json` and `coverage.csv` changed as stated in §2/§3; they were read-only.

## 5. Superseding preregistration and corrected rules

The new Markdown file `research/preregistrations/t11_151_10_14_target_heldout_preregistration.md` and its byte-identical machine-readable JSON companion `research/preregistrations/t11_151_10_14_target_heldout_preregistration.json` supersede T11.151.5 at freeze `66d1ca5f…`; this revision is at freeze `15625fbf…`. They update the freeze identity, coverage/census state, rehearsal and clean-suite evidence references and measurement pointers; the exact 14 targets, fixed order and corrected attempt/retry/stopping rules are unchanged from T11.151.5. The T11.139 registered structural retry wording is reused unchanged:

- default constructor `X86_MK_EXEC_RULE`, native x86 sealed-clean cold-capture driver only;
- one predetermined automatic retry with `X86_MK_CORE_EXEC_RULE` only when the first transcript contains the registered structural `bytes_loaded` constructor-mismatch signature (`failure_class = structural_signature`, `reason = bytes_loaded-constructor-mismatch`, regex `can['\u2019]?t find .*bytes_loaded`, `switch_kind = automatic_retry`, `switch_reason = automatic-retry-after-bytes_loaded-constructor-mismatch`, `hand_choice_count = 0`, `manual_switch = false`);
- never for mathematical failure, non-checked verdict, timeout, cap, resource exhaustion or process failure;
- `attempt_budget = 1` / `max_attempts = 1` for the protocol; the single structural retry is the T11.139 standard one-logical-capture behaviour inside the single logical capture (`attempts=2 final=2 outcome=checked hand_choice_count=0` in the T11.139 ledger), not a second experimental attempt or second capture; no manual switch, no second retry, no second emission, no budget increase;
- target-specific failures are recorded as that target's result and the batch continues while host/isolation/enforcement remain healthy; batch-wide stopping only for infrastructure failure, freeze/guard verification failure, isolation/enforcement failure or host memory-preflight refusal, with remaining targets recorded as not attempted for that reason;
- no engine rebuild/refreeze/source/config edit/bridge change/constructor switch/target-specific shortcut between targets or after any outcome;
- exact executable per-target commands, sealed guard mode, manifest bindings (marked `pending_orchestrator`, not fabricated) and attempt-budget enforcement;
- primary score = kernel `CheckedVerdict`s out of 14 with architecture/split-family/coverage-family/modulus/operation strata (ARM 5, x86 9) and separate official-evaluator outcomes;
- historical-isolation limitation, preserved reserve/spent records, prohibited-access and no-spend statements, no Python.

Budget validation on the JSON companion:

```text
$ target/debug/attempt_budget validate-preregistration \
    --preregistration research/preregistrations/t11_151_10_14_target_heldout_preregistration.json
{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}
attempt_budget_rc=0
```

Human-readable text round-trip (the JSON companion `markdown` field is byte-identical to the plain Markdown file):

```text
$ jq -j '.markdown' research/preregistrations/t11_151_10_14_target_heldout_preregistration.json \
    > research/receipts/t11_151_10_measurements/extracted_markdown_check.md
$ diff -u research/preregistrations/t11_151_10_14_target_heldout_preregistration.md \
    research/receipts/t11_151_10_measurements/extracted_markdown_check.md \
    > research/receipts/t11_151_10_measurements/markdown_roundtrip_diff.txt; echo "markdown_roundtrip_diff_rc=$?"
markdown_roundtrip_diff_rc=0
```

`markdown_roundtrip_diff.txt` is 0 B; `jq -e .` on the JSON returns 0; `jq -r '.targets[].task'` returns 14 tasks and matches `expected_14_ids.txt` (empty `targets_order_diff.txt`); `jq -r '.selected_task_ids[]'` also matches (empty `selected_order_diff.txt`). Full layout checks are in `two_file_layout_check.txt`.

## 6. Rehearsal evidence at this freeze

```text
$ sha256sum research/receipts/t11_118_18-entrypoint-rehearsal.json \
    research/receipts/t11_151_9_measurements/full_suite_clean.log.gz
9b93236e819251afcd75676e9e3010dfb575b46b8241051a5b70bbe6d2d29948  research/receipts/t11_118_18-entrypoint-rehearsal.json
e52baed2055babcad64f0d9fd4ef7ca4e450c5fd23ccf88fba623321bf4bf949  research/receipts/t11_151_9_measurements/full_suite_clean.log.gz
$ wc -c research/receipts/t11_118_18-entrypoint-rehearsal.json \
    research/receipts/t11_151_9_measurements/full_suite_clean.log.gz
  4259 research/receipts/t11_118_18-entrypoint-rehearsal.json
115470 research/receipts/t11_151_9_measurements/full_suite_clean.log.gz
$ jq -r '.records[] | [.witness_task,.arch,.frozen_sha256,.emitter_sha256,.returncode,.observed_route,.expected_route,.protected_target_probed,.reserve_spend_applied] | @tsv' \
    research/receipts/t11_118_18-entrypoint-rehearsal.json
arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT	arm	15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0	1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879	0	forward-mont	forward-mont	false	false
arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT	arm	15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0	1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879	0	forward-mont	forward-mont	false	false
$ jq -r '[.records[] | select(.frozen_sha256 == "15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0")] | length' research/receipts/t11_118_18-entrypoint-rehearsal.json
2
$ jq -r '[.records[] | select(.emitter_sha256 == "1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879")] | length' research/receipts/t11_118_18-entrypoint-rehearsal.json
2
$ jq -r '.records | length' research/receipts/t11_118_18-entrypoint-rehearsal.json
2
$ gzip -dc research/receipts/t11_151_9_measurements/full_suite_clean.log.gz \
    | rg '^test result: ' \
    | awk '{for(i=1;i<=NF;i++){if($i=="passed;"||$i=="passed"){p+=$(i-1)} if($i=="failed;"||$i=="failed"){f+=$(i-1)} if($i=="ignored;"||$i=="ignored"){g+=$(i-1)}}} END{print "passed_sum="p" failed_sum="f" ignored_sum="g" lines="NR}'
passed_sum=4820 failed_sum=0 ignored_sum=9 lines=584
```

The plan-only rehearsal records in `research/receipts/t11_118_18-entrypoint-rehearsal.json` carry the current frozen digest `15625fbf…` and current `emit` digest `1f48f29a…` in both p384/p521 records, each returncode 0, route `forward-mont`, `protected_target_probed = false`, `reserve_spend_applied = false`, `answer_written = false`. `reserve_entrypoint_reachability rehearse` was not re-run; no protected target was probed. The T11.151.9 clean suite log sums to 4820 passed, 0 failed, 9 ignored over 584 `test result:` lines. (Measurements: `rehearsal_evidence.txt`, `clean_suite_summary.txt`.)

## 7. Validation and lints

No new Rust test was run in this metadata-only revision; the six named safe Rust tests from T11.151.5 (63 passed, 0 failed, 0 ignored, rc=0; `research/receipts/t11_151_5_measurements/rust_tests_guard_attempt_adjudication.out`, 73,941 B, `fd9ee4be…`) and the T11.151.9 clean full-suite log above stand as the cited validation evidence. No test was modified; no protected target was accessed.

All tasks and lints ran through `tools/python_free_launch.sh -- tools/cap.sh --timeout <secs> 2G -- <cmd>` (available memory 72–74 GiB ≥ 3×2G). Verbatim results at the end of this preparation:

```text
$ target/debug/attempt_budget validate-preregistration \
    --preregistration research/preregistrations/t11_151_10_14_target_heldout_preregistration.json
{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}
attempt_budget_rc=0
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
freeze_verify_rc=0
$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99942 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_lint_rc=0
$ target/debug/template_provenance --root . --check
template_provenance: OK templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=293 rows_matched=114 rows_classified=171 rows_unresolved=8 tags=ok schema=ok records=ok census=ok
template_provenance_rc=0
$ target/debug/fixture_refresh --root . --check
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json
fixture_refresh_rc=0
```

`receipt_lint` printed the 49 corrected historical receipts and then the summary line above; 0 offenders. `fixture_refresh` printed twelve per-entry `fixture_refresh: OK target=...` lines followed by the summary line above; rc=0. `template_provenance` printed the summary line above; rc=0.

## 8. Honest differences versus T11.151.5

| Item | T11.151.5 (superseded) | T11.151.10 (this) |
|---|---|---|
| `research/sealed/frozen.json` | 19,020 B, `66d1ca5f…`, last written `d3442945…` (2027-01-01T22:00:21Z) | 19,495 B, `15625fbf…`, last written `b68cd9f5…` (2027-01-02T14:27:12Z) |
| `construction_source_closure_sha256` | `81fd67e4…` | `e42d79bd…`; only `tools/bridge_fwd_mont.ml` changed among the 19 sources (`80ef7a8a…` -> `8332f367…`) |
| `manifest_sha256`, source count, dependency count | `4437f90f…`, 19, 11 | same (`4437f90f…`, 19, 11) |
| `target/release/emit` | 9,828,960 B, `1f48f29a…` | same |
| `target/release/emit_x86` | 9,615,824 B, `bbc2eae1…` | same |
| `research/axis-a/coverage.csv` | 111,377 B, `18d4e91e…`; official-accepted 292, unsupported 606 | 111,466 B, `dab0bee7…`; official-accepted 293, unsupported 605; 14 target rows unchanged (`a177544e…`) |
| canonical coverage state | not tabulated | `coverage-summary.json` `4e23111b…`; `self-containment-admission-status.json` `187a6851…` (260 + 33); `evidence-record-completeness.json` `20237ef9…` (260/293); `current-emission.csv` `31a33359…` (293 rows, `e70b6449…`, `d95ee1ba…`, 145 yes / 148 no); `dashboard.json` `2fa53c82…` (independently 0/65/228; historical-audit currently_admissible 272/21; stored table 293 yes) |
| `sealed-reserve.json` / spent / proof-consultations | `8f82dd71…` 31 tasks / `c6d65b63…` 9 ids / `e3b0c442…` 0 lines | same |
| original T11.143.5 preregistration | 22,532 B, `bf65e397…` | same (preserved immutable) |
| superseded T11.151.5 preregistration pair | itself | md 49,971 B `6f79221a…`; json 82,880 B `546821e6…`; byte-identical, preserved immutable |
| classification and 14 membership | `classification_17.tsv` `b07dbbd4…`; 14 rows `71a9dad5…`; ids `6c570d4d…` | same; empty membership/rows diffs vs T11.143.5 and T11.151.5 |
| rehearsal records | `t11_118_18-entrypoint-rehearsal.json` 4,259 B `2a36b8cb…` (frozen `66d1ca5f…`) | same path 4,259 B `9b93236e…` (both records frozen `15625fbf…`, emit `1f48f29a…`) |
| clean suite evidence | `t11_151_4_measurements/full_suite_clean.log.gz` 115,428 B `8cab85f3…` | `t11_151_9_measurements/full_suite_clean.log.gz` 115,470 B `e52baed2…`; 4820 passed / 0 failed / 9 ignored / 584 lines |
| rules | corrected attempt/retry/stopping rules | carried forward unchanged |
| preregistration markdown | 49,971 B | 59,021 B (updated facts, supersession note, measurement pointers) |
| preregistration JSON | 82,880 B | 100,220 B (updated fields plus canonical coverage state) |

## 9. Compliance, prohibited access, no spend and stop

- **No target touched:** No protected target was opened, read, decoded, disassembled, listed, hashed, emitted, captured, executed or probed; no protected object, query or proof was accessed. Only committed receipts/manifests, `coverage.csv`, `frozen.json`, canonical coverage-state files, public modulus metadata, bridge digests, decision records and policy files were read. The read-only `evidence_dimensions --historical-audit` report wrote only under `/tmp`; no file under `research/axis-a/**` was modified.
- **No spend:** No sealed reserve spend, reserve edit, spent-manifest edit, proof consultation, official evaluation, `admit_candidates` run, emission, kernel capture or target execution occurred. `reserve_spend = false`, `protected_probe_performed = false`.
- **No Python:** No Python interpreter or `.py` file was invoked or edited in this preparation. `python_invoked = false`.
- **Stop condition:** the superseding preregistration is **prepared, NOT authorised/executed**. **STOP and await explicit owner authorisation** before any protected execution, preflight, emission, capture, official evaluation or sealed spend. Repository publication is handled by the orchestrator.
