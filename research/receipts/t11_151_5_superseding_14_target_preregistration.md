# T11.151.5 — Preparation receipt for the superseding 14-target held-out generalisation preregistration

- **Date (Coordinated Universal Time, UTC):** 2027-01-01
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / starting HEAD:** `staging`, `d344294539f1153819e2f7bc801c733a944e3a74`; no commit, push, branch change or tag was made (git is owned by the orchestrator). Repository publication is handled by the orchestrator.
- **Status:** **prepared, NOT authorised/executed.** Metadata-only superseding preregistration preparation; no protected target was opened, read, decoded, disassembled, listed, hashed, emitted, captured, executed or probed; no official evaluator, `admit_candidates`, kernel capture, emitter target run or sealed spend occurred; no reserve/spent/exposure/protected file was written.
- **Write set:** `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md` (49,971 B, SHA-256 `6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8`), its byte-identical machine-readable JSON companion `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json` (82,880 B, SHA-256 `546821e6bc02a17abb4eed9ec699590a92926a0d863721dc8e367966393c67cf`), this receipt, and `research/receipts/t11_151_5_measurements/**` (every file below 8,388,608 bytes). No `research/sealed/**`, `research/axis-a/**`, `TODO.md`, `README.md`, `CHANGELOG.md`, `tools/**`, `src/**`, `tests/**`, other receipt, reserve/spent/exposure record or `.py` file was edited. The superseded `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` was preserved byte-identical. The two pre-existing unrelated files (`Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were not read or modified.
- **Language/resource discipline:** no Python interpreter or `.py` helper was invoked or edited; no network; no engine build, proof build, kernel capture, emission, official evaluator or `admit_candidates` run. Validation ran the six named safe Rust tests on permitted development controls at the 4G cap. Every shell/tool command ran through `tools/python_free_launch.sh -- tools/cap.sh --timeout <secs> <CAP> -- <cmd>` except the cargo tests, which ran directly through `tools/cap_cargo.sh` as instructed.

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; SHA-256 means Secure Hash Algorithm 256-bit; TSV means tab-separated values; x86 means the Intel x86-64 instruction set family.

## 0. Artifacts and digests

| File | Bytes | SHA-256 | State |
|---|---:|---|---|
| `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md` | 49,971 | `6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8` | **new**, plain Markdown human-readable preregistration, prepared, not authorised/executed |
| `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json` | 82,880 | `546821e6bc02a17abb4eed9ec699590a92926a0d863721dc8e367966393c67cf` | **new**, byte-identical machine-readable companion carrying `attempt_budget`, `targets`, `engine_identity`, etc.; its `markdown` field is byte-identical to the `.md` file |
| `research/receipts/t11_151_5_superseding_14_target_preregistration.md` | this file | reported in the final message | **new** |

**Two-file layout.** The human-readable preregistration is the plain Markdown file `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md` (same style and sections as the superseded `t11_143_5` Markdown). The machine-parseable document is the sibling JSON file `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json`; the native `target/debug/attempt_budget validate-preregistration` parses that JSON companion. The JSON keeps a top-level `markdown` field containing the byte-identical Markdown text of the `.md` file (round-trip diff 0 B, rc=0), so the JSON is self-contained. The earlier single-file JSON-in-`.md` layout (82,333 B, SHA-256 `7f8fbb44…`) was restructured into these two files and the affected measurements were refreshed.

### 0.1 Measurement files (`research/receipts/t11_151_5_measurements/**`)

| File | Bytes | SHA-256 |
|---|---:|---|
| `attempt_budget_validation.txt` | 237 | `b90500678b894c0b21b98e72cf1d1cf3dab57a9445e6ebb684f1d9336802e477` |
| `boundary_state.txt` | 2,236 | `b9181a2b8adf450f476c5954224977c67dd6b11313e25817322e08e0a2218551` |
| `clean_by_record_14_ids.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` |
| `clean_by_record_14.tsv` | 10,116 | `71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c` |
| `clean_suite_summary.txt` | 167 | `5b7192edf07c0d2db8d59d12704ded48f40b260dbbd333ff1a59f0c126ae3b7b` |
| `coverage_id_patterns.txt` | 750 | `d53bd9066ab26b75aceea331d36cd67cfd4be79a2c156dc84f4f6e6259e2237a` |
| `coverage_match_counts.tsv` | 750 | `4d4b5c359020967bef842a25a119703f3ed887bf36dcc0801f5e11784bac7690` |
| `coverage_rows.txt` | 1,444 | `a177544ea8008f68412f717229d6a19ffda50a7694ca0170490b136a8a639b61` |
| `coverage_status_histogram.txt` | 38 | `fb55af4e751e2c859d574f0f99d8aac2ec60f5bd44b0b31498121e60e3f6b981` |
| `engine_identity.txt` | 4,038 | `c9702c1dae1e44a7a2ffbb0abed8ad50628ff5e5060df4adf897a9cceef73f13` |
| `excluded_3_coverage_status.txt` | 184 | `7d7dc7bc0e2811fd282f544d032bf6c81acbaba75e3c2587851815dda0751365` |
| `expected_14_ids.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` |
| `extracted_markdown_check.md` | 49,971 | `6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8` |
| `freeze_verify.txt` | 529 | `948bc47b693ead2a605112a56a92b3a66f4219acb669670d28f6876a95bf2ca4` |
| `markdown_roundtrip_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `membership_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `output_sha256.txt` | 3,718 | `fdb177193b0b03a5080878d0f0e8916f6bc85d0f0503b374f71731e5d9ba2a1b` |
| `preregistration_machine_fields.json` | 29,245 | `e7a4a4eb898a65d058ba249f5a226e23ee98536270d66ee807858e7377882592` |
| `preregistration_markdown_body.md` | 49,971 | `6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8` |
| `rehearsal_evidence.txt` | 1,218 | `9066b34afc3216dbb28754591234c4925123918e4d5e12532c7995b542c74216` |
| `reserve_membership_check.txt` | 346 | `47392bf3934c1faa7d0963ce4d6da0c9554e2be8ca8aa96fca2f78b8ab434862` |
| `rows_vs_t11_143_5_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `rust_tests_guard_attempt_adjudication.out` | 73,941 | `fd9ee4be3f1ecffb3353be356cb7c612dcbd7e6f5f078f63ee6baefde27ec1b8` |
| `selected_order_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `selected_task_ids.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` |
| `source_sha256.txt` | 3,897 | `cace39b1862f908e3bb1bd6564977024f35db82d728081d9c9acef9155b41510` |
| `targets_from_machine_fields.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` |
| `targets_order_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `two_file_layout_check.txt` | 1,544 | `b18b78bfd60dde80721eb4d7f25075ca59ee324b50fd48ade43962c495917e71` |

All 29 measurement files are below 8,388,608 bytes. `source_sha256.txt` lists 33 input digests; `output_sha256.txt` lists the SHA-256 of the other 28 measurement files (including the two markdown copies).

## 1. Source audit and exact membership verification

```text
$ sha256sum research/receipts/t11_142_4_measurements/classification_17.tsv
b07dbbd470a1011f53d75f82d139b4eae5adcf5da402417de403c7e378ff93a3  research/receipts/t11_142_4_measurements/classification_17.tsv
$ awk -F"\t" 'NR==1{for(i=1;i<=NF;i++) h[$i]=i; print; next} $(h["clean_by_record"])==1' \
    research/receipts/t11_142_4_measurements/classification_17.tsv \
    > research/receipts/t11_151_5_measurements/clean_by_record_14.tsv
$ awk -F"\t" 'NR>1{print $1}' research/receipts/t11_151_5_measurements/clean_by_record_14.tsv \
    > research/receipts/t11_151_5_measurements/clean_by_record_14_ids.txt
$ cp research/receipts/t11_143_5_measurements/expected_14_ids.txt \
    research/receipts/t11_151_5_measurements/expected_14_ids.txt
$ diff -u research/receipts/t11_151_5_measurements/expected_14_ids.txt \
    research/receipts/t11_151_5_measurements/clean_by_record_14_ids.txt \
    > research/receipts/t11_151_5_measurements/membership_diff.txt; echo "membership_diff_rc=$?"
membership_diff_rc=0
$ diff -u research/receipts/t11_143_5_measurements/clean_by_record_14.tsv \
    research/receipts/t11_151_5_measurements/clean_by_record_14.tsv \
    > research/receipts/t11_151_5_measurements/rows_vs_t11_143_5_diff.txt; echo "rows_diff_rc=$?"
rows_diff_rc=0
$ wc -l research/receipts/t11_151_5_measurements/clean_by_record_14.tsv \
    research/receipts/t11_151_5_measurements/clean_by_record_14_ids.txt \
    research/receipts/t11_151_5_measurements/expected_14_ids.txt
   15 research/receipts/t11_151_5_measurements/clean_by_record_14.tsv
   14 research/receipts/t11_151_5_measurements/clean_by_record_14_ids.txt
   14 research/receipts/t11_151_5_measurements/expected_14_ids.txt
   43 total
$ sha256sum research/receipts/t11_151_5_measurements/clean_by_record_14.tsv \
    research/receipts/t11_151_5_measurements/clean_by_record_14_ids.txt \
    research/receipts/t11_151_5_measurements/expected_14_ids.txt \
    research/receipts/t11_151_5_measurements/membership_diff.txt \
    research/receipts/t11_151_5_measurements/rows_vs_t11_143_5_diff.txt
71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c  research/receipts/t11_151_5_measurements/clean_by_record_14.tsv
6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f  research/receipts/t11_151_5_measurements/clean_by_record_14_ids.txt
6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f  research/receipts/t11_151_5_measurements/expected_14_ids.txt
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  research/receipts/t11_151_5_measurements/membership_diff.txt
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  research/receipts/t11_151_5_measurements/rows_vs_t11_143_5_diff.txt
```

Result: re-extracting `clean_by_record=1` from `classification_17.tsv` yields exactly the 14 fixed-order targets; membership diff and rows diff are both empty (rc=0). Missing = 0, substituted = 0, duplicates = 0. The machine-readable target list and `selected_task_ids` in the new preregistration were also diffed against `expected_14_ids.txt` (both empty diffs, rc=0: `targets_order_diff.txt`, `selected_order_diff.txt`).

## 2. Coverage verification (read-only)

```text
$ sha256sum research/axis-a/coverage.csv
18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9  research/axis-a/coverage.csv
$ wc -l research/axis-a/coverage.csv
899 research/axis-a/coverage.csv
$ awk -F"," 'NR>1{gsub(/"/,"",$5); c[$5]++} END{for(k in c) print k, c[k]}' research/axis-a/coverage.csv | sort
official_accepted 292
unsupported 606
$ rg -n -F -f .../coverage_id_patterns.txt research/axis-a/coverage.csv > .../coverage_rows.txt; echo "rg_rc=$?"
rg_rc=0
$ wc -l .../coverage_rows.txt
14 .../coverage_rows.txt
$ awk -F',' '{print $5}' .../coverage_rows.txt | sort | uniq -c
     14 "unsupported"
$ cat .../coverage_match_counts.tsv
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
$ sha256sum .../coverage_id_patterns.txt .../coverage_rows.txt
d53bd9066ab26b75aceea331d36cd67cfd4be79a2c156dc84f4f6e6259e2237a  research/receipts/t11_151_5_measurements/coverage_id_patterns.txt
a177544ea8008f68412f717229d6a19ffda50a7694ca0170490b136a8a639b61  research/receipts/t11_151_5_measurements/coverage_rows.txt
$ cat .../excluded_3_coverage_status.txt
arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT	"unsupported"
x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT	"unsupported"
x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT	"unsupported"
```

All 14 targets match exactly one current `coverage.csv` row each and every matched row is `unsupported`. **Honest provenance difference vs T11.143.5:** the previous preregistration recorded `coverage.csv` SHA-256 `fdc493e6…` (111,021 B); since then four commits (`81d9c7b4`, `6f32f34d`, `db10881d`, `cb64bd89`, last written `cb64bd8961cbbae18bfd90362987b4a74325ecb4` at 2026-12-31T06:05:00Z) changed `coverage.csv` to SHA-256 `18d4e91e…` (111,377 B) and moved the official-accepted census to **292** rows (unsupported 606). The exact 14 target rows and their `unsupported` status are byte-identical to T11.143.5 (`coverage_rows.txt` `a177544e…`).

## 3. Frozen engine identity (read-only) and validation

```text
$ sha256sum research/sealed/frozen.json target/release/emit target/release/emit_x86
66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d  research/sealed/frozen.json
1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879  target/release/emit
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
$ wc -c research/sealed/frozen.json target/release/emit target/release/emit_x86
   19020 research/sealed/frozen.json
 9828960 target/release/emit
 9615824 target/release/emit_x86
19463804 total
$ jq '{schema,engine_profile,manifest_sha256,construction_source_count,construction_source_closure_sha256,dependency_count,engine_binaries,resource_conditions}' research/sealed/frozen.json
{
  "schema": "sealed-engine-freeze/v2",
  "engine_profile": "release",
  "manifest_sha256": "4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605",
  "construction_source_count": 19,
  "construction_source_closure_sha256": "81fd67e43312a814c985ace8e2799d472c610311dccc9db3c7afcd372d96062c",
  "dependency_count": 11,
  "engine_binaries": [
    {"bytes": 9828960, "name": "emit", "path": "target/release/emit", "present": true, "profile": "release", "sha256": "1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879"},
    {"bytes": 9615824, "name": "emit_x86", "path": "target/release/emit_x86", "present": true, "profile": "release", "sha256": "bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f"}
  ],
  "resource_conditions": {
    "capture_emitted_memory_cap_default": "16G",
    "capture_emitted_timeout_default_s": 2400,
    "cargo_build_jobs": 1,
    "cargo_memory_cap_default": "16G",
    "cargo_timeout_default_s": 1200,
    "proof_capture_timeout_default_s": 1800,
    "proof_memory_cap_default": "16G",
    "rust_test_threads": 1,
    "single_heavy_session_lock": true,
    "worker_policy": "sequential_one_heavy_session"
  }
}
$ engine_binaries equality check vs disk
target/release/emit declared=[9828960 1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879] actual=[9828960 1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879] match=true
target/release/emit_x86 declared=[9615824 bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f] actual=[9615824 bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f] match=true
$ git log -1 --format='%H %cI %s' -- research/sealed/frozen.json
d344294539f1153819e2f7bc801c733a944e3a74 2027-01-01T22:00:21Z T11.151.4: exact fraction-free LP certificate search for forward-Montgomery
$ git rev-parse HEAD
d344294539f1153819e2f7bc801c733a944e3a74
$ git status --porcelain -- research/sealed/frozen.json target/release/emit target/release/emit_x86
(no output)
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
freeze_verify_rc=0
$ sha256sum tools/bridge_fwd_mont.ml tools/bridge_cmul.ml
80ef7a8a8270215f4a3d6901dc681b60ae2ce65330376e1e19a17772bfce3829  tools/bridge_fwd_mont.ml
b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81  tools/bridge_cmul.ml
```

Freeze provenance is reported honestly: `frozen.json` embeds `freeze_written_commit = null` and `generated_at_utc = null`; the provenance is the git commit that last wrote it (`d344294539f1153819e2f7bc801c733a944e3a74`, 2027-01-01T22:00:21Z). The `frozen.json` document changed versus T11.143.5 (`0f3eed11…`, 18,085 B, closure `a3041f00…`, `emit` `8e1a911e…` 9,474,824 B); `emit_x86` (`bbc2eae1…`), `manifest_sha256` (`4437f90f…`), source count 19 and dependency count 11 are unchanged. All values are recorded in `engine_identity.txt`.

## 4. Preserved protected boundaries and reserve membership (read-only)

```text
$ sha256sum research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json \
    research/axis-a/proof-consultations.jsonl research/axis-a/coverage.csv \
    research/preregistrations/t11_143_5_14_target_heldout_preregistration.md research/sealed/frozen.json
8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3  research/axis-a/sealed-reserve.json
c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431  research/axis-a/sealed-reserve-spent.json
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  research/axis-a/proof-consultations.jsonl
18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9  research/axis-a/coverage.csv
bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b  research/preregistrations/t11_143_5_14_target_heldout_preregistration.md
66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d  research/sealed/frozen.json
$ wc -c research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json \
    research/axis-a/coverage.csv research/preregistrations/t11_143_5_14_target_heldout_preregistration.md
  7158 research/axis-a/sealed-reserve.json
 11538 research/axis-a/sealed-reserve-spent.json
111377 research/axis-a/coverage.csv
 22532 research/preregistrations/t11_143_5_14_target_heldout_preregistration.md
152605 total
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
    research/preregistrations/t11_143_5_14_target_heldout_preregistration.md
(no output)
$ git log -1 --format='%H %cI %s' -- research/preregistrations/t11_143_5_14_target_heldout_preregistration.md
522d0307829c7099587f063149de647b575b1c36 2026-12-30T16:53:20Z T11.143: prepare 14-target held-out preregistration
$ reserve membership check
in_reserve_matches=0
in_spent_matches=0
excluded3_in_reserve:
in_reserve: arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT
in_reserve: x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT
in_reserve: x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT
```

Summary: active reserve 31 tasks / 7,158 B / `8f82dd71…` / sorted task-list `1f95f310…` preserved and unchanged vs T11.143.5; spent manifest 9 ids / 11,538 B / `c6d65b63…` preserved and unchanged; proof-consultation log 0 lines / `e3b0c442…` preserved and unchanged; superseded preregistration 22,532 B / `bf65e397…` preserved and unchanged; the 14 targets are in neither the reserve nor the spent manifest (0 matches each); the 3 excluded targets are in the reserve. `frozen.json` and `coverage.csv` changed as stated in §2/§3; they were read-only.

## 5. Superseding preregistration and corrected rules

The new Markdown file `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md` and its byte-identical machine-readable JSON companion `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json` supersede only the stale freeze identity and the attempt/retry/stopping rules (the exact 14 targets and fixed order are unchanged from T11.143.5). They reuse, without inventing a new rule, the T11.139 registered structural retry:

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
    --preregistration research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}
attempt_budget_rc=0
```

Human-readable text round-trip (the JSON companion `markdown` field is byte-identical to the plain Markdown file):

```text
$ jq -j '.markdown' research/preregistrations/t11_151_5_14_target_heldout_preregistration.json \
    > research/receipts/t11_151_5_measurements/extracted_markdown_check.md
$ diff -u research/preregistrations/t11_151_5_14_target_heldout_preregistration.md \
    research/receipts/t11_151_5_measurements/extracted_markdown_check.md \
    > research/receipts/t11_151_5_measurements/markdown_roundtrip_diff.txt; echo "markdown_roundtrip_diff_rc=$?"
markdown_roundtrip_diff_rc=0
```

## 6. Rehearsal evidence at this freeze

```text
$ sha256sum research/receipts/t11_118_18-entrypoint-rehearsal.json \
    research/receipts/t11_151_4_measurements/full_suite_clean.log.gz
2a36b8cbe589e85aaecc72cf81c93094ac9be56c7764e626595fd54fbe299d65  research/receipts/t11_118_18-entrypoint-rehearsal.json
8cab85f3b717565e86113db53a1b83691a5463347467e88ba168c653c4188874  research/receipts/t11_151_4_measurements/full_suite_clean.log.gz
$ jq -r '.records[] | [.witness_task,.arch,.frozen_sha256,.emitter_sha256,.returncode,.observed_route,.expected_route,.protected_target_probed,.reserve_spend_applied] | @tsv' \
    research/receipts/t11_118_18-entrypoint-rehearsal.json
arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT	arm	66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d	1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879	0forward-mont	forward-mont	false	false
arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT	arm	66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d	1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879	0forward-mont	forward-mont	false	false
$ jq -r '[.records[] | select(.frozen_sha256 == "66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d")] | length' research/receipts/t11_118_18-entrypoint-rehearsal.json
2
$ jq -r '[.records[] | select(.emitter_sha256 == "1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879")] | length' research/receipts/t11_118_18-entrypoint-rehearsal.json
2
$ jq -r '.records | length' research/receipts/t11_118_18-entrypoint-rehearsal.json
2
$ gzip -dc research/receipts/t11_151_4_measurements/full_suite_clean.log.gz \
    | rg '^test result: ' \
    | awk '{for(i=1;i<=NF;i++){if($i=="passed;"||$i=="passed"){p+=$(i-1)} if($i=="failed;"||$i=="failed"){f+=$(i-1)} if($i=="ignored;"||$i=="ignored"){g+=$(i-1)}}} END{print "passed_sum="p" failed_sum="f" ignored_sum="g" lines="NR}'
passed_sum=4820 failed_sum=0 ignored_sum=9 lines=584
```

The plan-only rehearsal records in `research/receipts/t11_118_18-entrypoint-rehearsal.json` carry the current frozen digest `66d1ca5f…` and current `emit` digest `1f48f29a…` in both p384/p521 records, each returncode 0, route `forward-mont`, `protected_target_probed = false`, `reserve_spend_applied = false`. `reserve_entrypoint_reachability rehearse` was not re-run; no protected target was probed. The clean suite log sums to 4820 passed, 0 failed, 9 ignored.

## 7. Safe Rust tests on permitted development controls

`free -g` before the heavy command:

```text
               total        used        free      shared  buff/cache   available
Mem:             125         110           1           0          14          15
Swap:            125         116           9
```

Available 15 GiB ≥ 3 × 4G (12 GiB), so the 4G cap was used (8G would require 24 GiB). Command and results (`research/receipts/t11_151_5_measurements/rust_tests_guard_attempt_adjudication.out`; full output stored there):

```text
$ CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
  tools/cap_cargo.sh --timeout 2400 4G -- cargo test --offline -j1 --no-fail-fast \
  --test tools_attempt --test tools_guard --test adjudicate_bin --test admissibility_guard \
  --test t11_143_4_re_adjudicate_semantics_allowlist --test t11_120_rehearsal_path_guard
cap_cargo: CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1
cap.sh: preflight memory available_gb=15 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
     Running tests/adjudicate_bin.rs (target/debug/deps/adjudicate_bin-933dc5414d3a6925)
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/admissibility_guard.rs (target/debug/deps/admissibility_guard-4495f5ab6a9ddc5f)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/t11_120_rehearsal_path_guard.rs (target/debug/deps/t11_120_rehearsal_path_guard-977c361d280ea1ab)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/t11_143_4_re_adjudicate_semantics_allowlist.rs (target/debug/deps/t11_143_4_re_adjudicate_semantics_allowlist-70c7b052470b9230)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/tools_attempt.rs (target/debug/deps/tools_attempt-20f84e8182e64e95)
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
     Running tests/tools_guard.rs (target/debug/deps/tools_guard-d66f03436964c5db)
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.62s
cap.sh: group=3179275 rc=0 sampled_group_peak_rss_kb=85528 max_process_vmhwm_kb=36704 elapsed_s=0.787
cargo_test_rc=0
```

Total 63 tests passed, 0 failed, 0 ignored; rc=0. No test was modified; no protected target was accessed. The 6 test binaries are the exact names requested.

## 8. Post-write checks and lints

```text
$ wc -c research/preregistrations/t11_151_5_14_target_heldout_preregistration.md \
    research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
 49971 research/preregistrations/t11_151_5_14_target_heldout_preregistration.md
 82880 research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
132851 total
$ sha256sum research/preregistrations/t11_151_5_14_target_heldout_preregistration.md \
    research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8  research/preregistrations/t11_151_5_14_target_heldout_preregistration.md
546821e6bc02a17abb4eed9ec699590a92926a0d863721dc8e367966393c67cf  research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
$ head -1 research/preregistrations/t11_151_5_14_target_heldout_preregistration.md
# T11.151.5 — Superseding fixed-batch held-out generalisation preregistration: 14 clean-by-record CMUL/TOMONT targets
$ target/debug/attempt_budget validate-preregistration \
    --preregistration research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}
attempt_budget_rc=0
$ sha256sum research/sealed/frozen.json target/release/emit target/release/emit_x86
66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d  research/sealed/frozen.json
1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879  target/release/emit
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
$ target/debug/freeze_sealed_engine --verify
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
freeze_verify_rc=0
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99977 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_lint_rc=0
$ target/debug/template_provenance --root . --check
template_provenance: OK templates=81 consulted=44 pre_lock_unknown=31 unknown_needs_review=0 rows=292 rows_matched=113 rows_classified=171 rows_unresolved=8 tags=ok schema=ok records=ok census=ok
template_provenance_rc=0
$ target/debug/fixture_refresh --root . --check
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json
fixture_refresh_rc=0
$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
```

`template_provenance` and `fixture_refresh` printed the same per-entry OK lines as the baseline run before the new files; only the final summary lines are shown above. `receipt_lint` reported 0 offenders; its 49 "corrected" entries are pre-existing historical receipts, not files modified here. `free -g` after all validation: available 17 GiB; disk on the project volume 87G free (well above the 3 GiB floor). No blob exceeds 8,388,608 bytes.

## 9. Honest differences versus T11.143.5

| Item | T11.143.5 (superseded) | T11.151.5 (this) |
|---|---|---|
| `research/sealed/frozen.json` | 18,085 B, `0f3eed11…`, last written `faa50979…` | 19,020 B, `66d1ca5f…`, last written `d3442945…` (2027-01-01T22:00:21Z) |
| `construction_source_closure_sha256` | `a3041f00…` | `81fd67e4…` |
| `manifest_sha256`, source count, dependency count | `4437f90f…`, 19, 11 | same (`4437f90f…`, 19, 11) |
| `target/release/emit` | 9,474,824 B, `8e1a911e…` | 9,828,960 B, `1f48f29a…` |
| `target/release/emit_x86` | 9,615,824 B, `bbc2eae1…` | same (`bbc2eae1…`) |
| `research/axis-a/coverage.csv` | 111,021 B, `fdc493e6…` | 111,377 B, `18d4e91e…`; official-accepted 292, unsupported 606; 14 target rows unchanged (`a177544e…`) |
| `sealed-reserve.json` / spent / proof-consultations | `8f82dd71…` 31 tasks / `c6d65b63…` 9 ids / `e3b0c442…` 0 lines | same |
| superseded preregistration | 22,532 B, `bf65e397…` | same (preserved immutable) |
| classification and 14 membership | `classification_17.tsv` `b07dbbd4…`; 14 rows `71a9dad5…`; ids `6c570d4d…` | same; empty membership/rows diffs |
| rules | one attempt/capture; no retry of any outcome; batch stop on any cap/timeout/OOM | single registered `X86_MK_CORE_EXEC_RULE` structural retry within the one logical capture; target-specific failure continues batch; batch stop only for infrastructure/freeze/guard/isolation/preflight |

## 10. Compliance, prohibited access, no spend and stop

- **No target touched:** No protected target was opened, read, decoded, disassembled, listed, hashed, emitted, captured, executed or probed; no protected object, query or proof was accessed. Only committed receipts/manifests, `coverage.csv`, `frozen.json`, public modulus metadata, bridge digests, decision records and policy files were read. Validation ran only safe Rust tests on permitted development controls.
- **No spend:** No sealed reserve spend, reserve edit, spent-manifest edit, proof consultation, official evaluation, `admit_candidates` run, emission, kernel capture or target execution occurred. `reserve_spend = false`, `protected_probe_performed = false`.
- **No Python:** No Python interpreter or `.py` file was invoked or edited in this preparation. `python_invoked = false`.
- **Stop condition:** the superseding preregistration is **prepared, NOT authorised/executed**. **STOP and await explicit owner authorisation** before any protected execution, preflight, emission, capture, official evaluation or sealed spend. Repository publication is handled by the orchestrator.

## 11. Orchestrator publication validation

After the orchestrator's documentation updates (TODO/README/CHANGELOG) and the doc-ripple fixture refresh, the capped single-threaded debug-disabled full suite was re-run directly with `tools/cap_cargo.sh` on the published tree (4G cap; `free -g` available 21 GiB, `cap.sh` preflight `available_gb=22`):

```text
cap.sh: group=3239854 rc=0 sampled_group_peak_rss_kb=1425060 max_process_vmhwm_kb=1453644 elapsed_s=1200.995
test result lines: 584
totals: passed=4820 failed=0 ignored=9
```

`research/receipts/t11_151_5_measurements/full_suite_clean.log.gz`
(115,465 bytes, SHA-256
`033ec807616026549a1d30c4cb83014ef2e508f50dff8de6efa2cbbb4e4f7099`).
`fixture_refresh --root . --check` `OK entries=12`;
`template_provenance --root . --check` `census=ok`; `research_dashboard --root .
--check` OK (`accepted=292/898`); `semantic_coverage_metrics --root . --check`
OK (`accepted=292 strict_self_contained=259`); `todo_lint` OK (99,980
bytes); `doctrine-laws --check` `problems=0`; `receipt_lint` 0 offenders.
The ten fixture/doc-sensitive test binaries pass (12, 13, 15, 11, 195, 236,
2, 4, 3, 3 tests; all 0 failed).
