# T11.143.5 — Preparation receipt for the 14-target held-out generalisation preregistration

- **Date (Coordinated Universal Time, UTC):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / starting HEAD:** `staging`, `a37f44d4127686e39ba2f54270e68cb60bec0566`; no commit, push, branch change or tag was made (git is owned by the orchestrator).
- **Status:** **prepared, NOT authorised/executed.** Metadata-only preregistration preparation; no target was opened, read, decoded, disassembled, hashed, emitted, captured, executed or probed; no official evaluator, kernel capture, emitter target run or sealed spend occurred; no reserve/spent/exposure/protected file was written.
- **Write set:** `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` (22532 B, SHA-256 `bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b`), this receipt, and `research/receipts/t11_143_5_measurements/**` (every file below 8,388,608 bytes). No `TODO.md`, `README.md`, `CHANGELOG.md`, source, test, coverage, ledger, reserve, spent manifest, protected evidence or other receipt was edited. The two pre-existing unrelated files (`Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were not read or modified.
- **Language/resource discipline:** no Python interpreter or `.py` helper was invoked or edited; no network was used; no build, test, proof, kernel capture, emitter, evaluator or heavy command was run; no memory-cap command was needed.

**Abbreviations:** ARM means Advanced RISC Machine; SHA-256 means Secure Hash Algorithm 256-bit; TSV means tab-separated values; x86 means the Intel x86-64 instruction set family.

## 0. Artifact and measurement files

| File | Bytes | SHA-256 | State |
|---|---:|---|---|
| `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` | 22,532 | `bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b` | **new**, prepared, not authorised/executed |
| `research/receipts/t11_143_5_preregistration_preparation.md` | this file | (reported in final message) | **new** |
| `research/receipts/t11_143_5_measurements/clean_by_record_14.tsv` | 10,116 | `71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c` | new, header + 14 rows verbatim from `classification_17.tsv` |
| `research/receipts/t11_143_5_measurements/clean_by_record_14_ids.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` | new |
| `research/receipts/t11_143_5_measurements/expected_14_ids.txt` | 722 | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` | new, required list |
| `research/receipts/t11_143_5_measurements/membership_diff.txt` | 0 | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | empty diff |
| `research/receipts/t11_143_5_measurements/coverage_id_patterns.txt` | 750 | `d53bd9066ab26b75aceea331d36cd67cfd4be79a2c156dc84f4f6e6259e2237a` | new |
| `research/receipts/t11_143_5_measurements/coverage_rows.txt` | 1,444 | `a177544ea8008f68412f717229d6a19ffda50a7694ca0170490b136a8a639b61` | new, 14 matched rows |
| `research/receipts/t11_143_5_measurements/boundary_state.txt` | 1,750 | `130755bd3c1c1c8c6606e96eb2a9f4a46ad0c6a08d5b1fc40065a6d0b363b2f0` | new |
| `research/receipts/t11_143_5_measurements/engine_identity.txt` | 2,951 | `12daaa183f9f29027df4e3b0d3d48e9d514433e65e5aa8f8fe6832619d2d968b` | new |
| `research/receipts/t11_143_5_measurements/source_sha256.txt` | 3,064 | `b09515803417983c37ca1eb469449d139efa10e1be0cc901b02c8bd36ea4034d` | new |
| `research/receipts/t11_143_5_measurements/output_sha256.txt` | 1,153 | `ad3f68b60c619de639223d5b203856fb943e7e01042816bf86d8201e082addc2` | new, hashes of the 9 other measurement files |

No existing file was modified or deleted. `research/preregistrations/` was created for the prepared artifact specifically outside `research/sealed/` so the sealed spend machinery cannot treat it as an active spend.

## 1. Source audit and exact membership verification

Source audit receipt and classification:

```text
$ sha256sum research/receipts/t11_142_4_protected_population_audit_17.md research/receipts/t11_142_4_measurements/classification_17.tsv
9085d110efa7d40ded589a614eb05f0741c58166d6d3fd84c1a9885894264eb4  research/receipts/t11_142_4_protected_population_audit_17.md
b07dbbd470a1011f53d75f82d139b4eae5adcf5da402417de403c7e378ff93a3  research/receipts/t11_142_4_measurements/classification_17.tsv
```

The `classification_17.tsv` digest matches its entry in the audit's `output_sha256.txt`. `classification_17.tsv` has 17 rows + header and 22 columns (`NF=22` for every row).

Exact extraction and membership comparison (commands and actual output):

```text
$ awk -F'\t' 'NR==1{for(i=1;i<=NF;i++) h[$i]=i; print; next} $(h["clean_by_record"])==1' \
    research/receipts/t11_142_4_measurements/classification_17.tsv \
    > research/receipts/t11_143_5_measurements/clean_by_record_14.tsv
$ awk -F'\t' 'NR>1{print $1}' research/receipts/t11_143_5_measurements/clean_by_record_14.tsv \
    > research/receipts/t11_143_5_measurements/clean_by_record_14_ids.txt
$ diff -u research/receipts/t11_143_5_measurements/expected_14_ids.txt \
    research/receipts/t11_143_5_measurements/clean_by_record_14_ids.txt \
    > research/receipts/t11_143_5_measurements/membership_diff.txt; echo "diff_rc=$?"
diff_rc=0
$ wc -l research/receipts/t11_143_5_measurements/clean_by_record_14.tsv \
    research/receipts/t11_143_5_measurements/clean_by_record_14_ids.txt \
    research/receipts/t11_143_5_measurements/expected_14_ids.txt
   15 .../clean_by_record_14.tsv
   14 .../clean_by_record_14_ids.txt
   14 .../expected_14_ids.txt
   43 total
$ sha256sum .../clean_by_record_14.tsv .../clean_by_record_14_ids.txt .../membership_diff.txt
71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c  .../clean_by_record_14.tsv
6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f  .../clean_by_record_14_ids.txt
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  .../membership_diff.txt
```

Result: the `clean_by_record=1` rows are **exactly** the 14 required targets, in the same order, 0 missing, 0 substituted, 0 duplicates.

### 1.1 Exact 14-row table (with T11.142.4 classifications)

All 14 rows have the classification vector `coverage_status=unsupported`, `active_reserve=0`, `spent_set=0`, `guard_refused=1`, `clean_by_record=1`, `development_exposed=0`, `development_exposure_kind=none_recorded`, `proof_exposed=0`, `previously_evaluated=0`, `unknown=0`, `historical_isolation_proven=0`, `public_query_consulted=no_committed_record`, `non_guard_plan_gate_attempt=none`, `object_or_source_read_established=no`.

| # | exact task id | arch | split family | family (modulus label) | default marker | coverage | clean-by-record | guard-refused | dev-exposed | proof/eval/unknown | hist. isolation proven |
|---:|---|---|---|---|---|---|---|---:|---:|---:|---|---:|
| 1 | `arm.bignum_tomont_p256k1.BIGNUM_TOMONT_P256K1_CORRECT` | arm | ARM_TOMONT | p256k1 | `p256k1` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 2 | `arm.bignum_tomont_sm2.BIGNUM_TOMONT_SM2_CORRECT` | arm | ARM_TOMONT | sm2 | `sm2` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 3 | `x86.bignum_tomont_p256k1.BIGNUM_TOMONT_P256K1_CORRECT` | x86 | x86_TOMONT | p256k1 | `p256k1` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 4 | `x86.bignum_tomont_p256k1_alt.BIGNUM_TOMONT_P256K1_ALT_CORRECT` | x86 | x86_TOMONT | p256k1_alt | `p256k1` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 5 | `x86.bignum_tomont_sm2.BIGNUM_TOMONT_SM2_CORRECT` | x86 | x86_TOMONT | sm2 | `sm2` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 6 | `arm.bignum_cmul_p25519.BIGNUM_CMUL_P25519_CORRECT` | arm | ARM_CMUL | p25519 | `25519` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 7 | `arm.bignum_cmul_p256k1.BIGNUM_CMUL_P256K1_CORRECT` | arm | ARM_CMUL | p256k1 | `p256k1` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 8 | `arm.bignum_cmul_sm2.BIGNUM_CMUL_SM2_CORRECT` | arm | ARM_CMUL | sm2 | `sm2` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 9 | `x86.bignum_cmul_p25519.BIGNUM_CMUL_P25519_CORRECT` | x86 | x86_CMUL | p25519 | `25519` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 10 | `x86.bignum_cmul_p25519_alt.BIGNUM_CMUL_P25519_ALT_CORRECT` | x86 | x86_CMUL | p25519_alt | `25519` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 11 | `x86.bignum_cmul_p256k1.BIGNUM_CMUL_P256K1_CORRECT` | x86 | x86_CMUL | p256k1 | `p256k1` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 12 | `x86.bignum_cmul_p256k1_alt.BIGNUM_CMUL_P256K1_ALT_CORRECT` | x86 | x86_CMUL | p256k1_alt | `p256k1` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 13 | `x86.bignum_cmul_sm2.BIGNUM_CMUL_SM2_CORRECT` | x86 | x86_CMUL | sm2 | `sm2` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |
| 14 | `x86.bignum_cmul_sm2_alt.BIGNUM_CMUL_SM2_ALT_CORRECT` | x86 | x86_CMUL | sm2_alt | `sm2` | unsupported | 1 | 1 | 0 | 0/0/0 | 0 |

Excluded 3 development-exposed active-reserve targets (preserved, untouched, not in the batch): `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT`, `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT`, `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` (all `active_reserve=1`, `clean_by_record=0`, `development_exposed=1`).

## 2. Coverage verification (read-only)

```text
$ sha256sum research/axis-a/coverage.csv
fdc493e6fea76ef45158550d60781093be2334d427c7cb09a8a992357da56609  research/axis-a/coverage.csv
$ sed 's/^/"/;s/$/"/' .../clean_by_record_14_ids.txt > .../coverage_id_patterns.txt
$ rg -n -F -f .../coverage_id_patterns.txt research/axis-a/coverage.csv > .../coverage_rows.txt; echo "rg_rc=$?"
rg_rc=0
$ wc -l .../coverage_rows.txt
14 .../coverage_rows.txt
$ awk -F',' '{print $5}' .../coverage_rows.txt | sort | uniq -c
     14 "unsupported"
```

All 14 ids matched exactly one current `coverage.csv` row each; every row is `unsupported`. **Honest provenance note:** T11.142.4's `source_sha256.txt` recorded the then-current `coverage.csv` digest `0cbebbf2f67722227df297587e0714b644adc76f90348820b59bb0b85d37c797`; commit `c179792187cfcc3f4f0e3ad76ddb859156cba49c` (2026-12-30T11:38:57Z, "add tomont_p384 ledger row and reconcile evidence ripple") changed `coverage.csv` by 1 line since the audit. The 14 target rows and their `unsupported` status are unchanged in the current file (`fdc493e6…`).

## 3. Frozen engine identity (read-only)

```text
$ sha256sum research/sealed/frozen.json target/release/emit target/release/emit_x86
0f3eed118c8914b2b0e7613363042c564a72bb8c7a3609216b7e5cd8285be53e  research/sealed/frozen.json
8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75  target/release/emit
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
$ wc -c target/release/emit target/release/emit_x86
 9474824 target/release/emit
 9615824 target/release/emit_x86
19090648 total
```

From `research/sealed/frozen.json` (18,085 B): schema `sealed-engine-freeze/v2`, `engine_profile = release`, `manifest_sha256 = 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`, `construction_source_count = 19`, `construction_source_closure_sha256 = a3041f0052b224a6e8bbdd2abd226a6a2b8c8538cd002afdb41b2f917d2f381f`, `dependency_count = 11`. Actual release emitter binaries match the `engine_binaries` entries in `frozen.json`. `frozen.json` last written at commit `faa50979a2460fc5e76ddf5dbf7629edbd9861d8` (2026-12-30T16:35:54Z), unchanged at HEAD `a37f44d4…`.

Resource conditions in `frozen.json` (unchanged; cited, not invented): `proof_memory_cap_default = 16G`, `capture_emitted_memory_cap_default = 16G`, `cargo_memory_cap_default = 16G`, `proof_capture_timeout_default_s = 1800`, `capture_emitted_timeout_default_s = 2400`, `cargo_timeout_default_s = 1200`, `cargo_build_jobs = 1`, `rust_test_threads = 1`, `single_heavy_session_lock = true`, `worker_policy = sequential_one_heavy_session`. Policy citations are in the preregistration §3 (decisions 0010, 0018, 0019, 0026, 0027, 0042, 0043, 0044; `AGENTS.md` §7a/§7b; `research/sealed/attempt-budget-protocol.json`).

## 4. Preserved protected boundaries

```text
$ sha256sum research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json research/axis-a/proof-consultations.jsonl
8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3  research/axis-a/sealed-reserve.json
c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431  research/axis-a/sealed-reserve-spent.json
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  research/axis-a/proof-consultations.jsonl
$ wc -c research/axis-a/sealed-reserve.json research/axis-a/sealed-reserve-spent.json
 7158 research/axis-a/sealed-reserve.json
11538 research/axis-a/sealed-reserve-spent.json
18696 total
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
    research/axis-a/proof-consultations.jsonl
(no output)
```

Summary: active reserve 31 tasks / 7,158 B / file SHA-256 `8f82dd71…` / sorted task-list SHA-256 `1f95f310…` — preserved. Spent manifest 9 spent ids / 11,538 B / SHA-256 `c6d65b63…` — preserved. Proof-consultation log 0 lines / SHA-256 `e3b0c442…` — preserved. All match the T11.142.4 values exactly.

Source digests for the audit, classification, coverage, engine, decisions, protocol and `AGENTS.md` are in `research/receipts/t11_143_5_measurements/source_sha256.txt` (26 entries; SHA-256 `b0951580…`).

## 5. Statement: no target touched

**Explicit statement:** no protected target was opened, read, decoded, disassembled, listed, hashed, emitted, captured, executed, probed or spent by T11.143.5, and no preregistration was written into `research/sealed/` or any sealed spend/reserve location. Only committed receipts, manifests, `coverage.csv`, `frozen.json`, public modulus metadata, decision records and policy files were read. The release emitter binaries were hashed read-only (not executed); no target object, target query or target proof was accessed. No evaluator, kernel, emitter or test was run. No Python was invoked. No file outside the §0 write set was created or modified.

## 6. Status and stop

This preregistration is **prepared, NOT authorised/executed**. It deliberately records the T11.142.4 historical-isolation limitation: all 14 targets are clean-by-record with `historical_isolation_proven=0`, which is not a claim of proven continuous historical isolation; guard refusals are not exposure. The 3 development-exposed active-reserve targets are excluded and preserved untouched. **STOP for explicit owner authorisation** before any execution, preflight, target selection, emission, capture, official evaluation or sealed spend; the orchestrator owns any commit or push.
