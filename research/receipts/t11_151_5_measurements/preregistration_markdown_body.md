# T11.151.5 — Superseding fixed-batch held-out generalisation preregistration: 14 clean-by-record CMUL/TOMONT targets

- **Date (Coordinated Universal Time, UTC):** 2027-01-01
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / starting HEAD:** `staging`, `d344294539f1153819e2f7bc801c733a944e3a74`; no commit, push, branch change or tag was made (git is owned by the orchestrator).
- **Status:** **prepared, NOT authorised/executed** (`status = prepared_not_authorised_not_executed`). This document is a prepared superseding preregistration artifact only. No preflight, target selection execution, emission, capture, official evaluation or sealed spend was performed. `owner_authorization.required = true`, `owner_authorization.granted = false`, `reserve_spend = false`, `protected_probe_performed = false`, `python_invoked = false`.
- **Supersedes (preserved immutable):** `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` (22,532 B, SHA-256 `bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b`), last written at commit `522d0307829c7099587f063149de647b575b1c36` (2026-12-30T16:53:20Z, "T11.143: prepare 14-target held-out preregistration"), **unchanged and byte-identical**. This is a NEW file; the superseded file was not edited, replaced or deleted. This superseding record updates the stale freeze identity and adopts the corrected attempt/retry/stopping rules while keeping the exact 14 targets in the same fixed order.
- **Write set:** `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md`, its byte-identical machine-readable JSON companion `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json`, `research/receipts/t11_151_5_superseding_14_target_preregistration.md`, and `research/receipts/t11_151_5_measurements/**` (every file below 8,388,608 bytes). No `research/sealed/**`, `research/axis-a/**`, `TODO.md`, `README.md`, `CHANGELOG.md`, `tools/**`, `src/**`, `tests/**`, other receipt, reserve/spent/exposure record or `.py` file was modified. No protected target was opened, read, listed, decoded, disassembled, hashed, emitted, captured or executed.
- **Language/resource discipline:** metadata-only preparation using shell utilities (`sh`/`awk`/`jq`/`rg`/`sha256sum`/`diff`/`wc`/`git`) and committed native Rust binaries only; no Python interpreter or `.py` file was invoked or edited; no build of the engine, emission, kernel capture, official evaluator, `admit_candidates` or target probe was run. Validation ran the named safe Rust tests on permitted development controls only.
- **Placement:** this preregistration is deliberately outside `research/sealed/` so the sealed spend machinery cannot treat it as an active spend. It is a preparation artifact awaiting explicit owner authorisation.
- **Human-readable and machine-readable companions:** the human-readable preregistration is this Markdown file (`research/preregistrations/t11_151_5_14_target_heldout_preregistration.md`). The byte-identical machine-readable companion carrying `attempt_budget`, `targets`, `engine_identity`, etc. is `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json`; the native `target/debug/attempt_budget validate-preregistration` parses the JSON companion.

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; SHA-256 means Secure Hash Algorithm 256-bit; TSV means tab-separated values; x86 means the Intel x86-64 instruction set family.

## 0. Status and stop for owner authorisation

**STOP for explicit owner authorisation before any protected execution, preflight, target selection, emission, capture, official evaluation or sealed spend.**

This is a prepared, NOT authorised/executed superseding preregistration. It selects no target for execution now, spends no reserve, writes nothing under `research/sealed/`, and makes no claim of measured capability. The owner must first decide whether the 14 clean-by-record targets are acceptable under the intended exposure policy, given (a) the explicit historical-isolation limitation in §5 and (b) the 3 excluded development-exposed active-reserve targets listed in §1.4. Any execution requires a separate owner authorisation and an orchestrator-owned clean commit; no target may be opened, decoded, disassembled, emitted, captured, executed, probed or spent before that authorisation.

## 1. Source audit, exact membership and boundary preservation

### 1.1 Source audit and classification artifacts (read-only)

| Artifact | Bytes / rows | SHA-256 | Note |
|---|---:|---|---|
| `research/receipts/t11_142_4_protected_population_audit_17.md` | 26,167 B | `9085d110efa7d40ded589a614eb05f0741c58166d6d3fd84c1a9885894264eb4` | source audit receipt (T11.142.4); unchanged |
| `research/receipts/t11_142_4_measurements/classification_17.tsv` | 14,446 B, 17 rows + header, 22 columns | `b07dbbd470a1011f53d75f82d139b4eae5adcf5da402417de403c7e378ff93a3` | exact 17-row classification; unchanged; matches the audit's `output_sha256.txt` entry |
| `research/receipts/t11_151_5_measurements/clean_by_record_14.tsv` (re-extracted here) | 15 lines (header + 14 rows) | `71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c` | exact header + 14 clean-by-record rows copied verbatim from `classification_17.tsv`; byte-identical to the T11.143.5 extraction (`rows_vs_t11_143_5_diff.txt` is 0 B, `diff` rc=0) |
| `research/receipts/t11_151_5_measurements/clean_by_record_14_ids.txt` | 14 ids | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` | sorted-order membership list extracted from `classification_17.tsv` |
| `research/receipts/t11_151_5_measurements/expected_14_ids.txt` | 14 ids | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` | required fixed-order 14-id list (copied from the T11.143.5 required list) |
| `research/receipts/t11_151_5_measurements/membership_diff.txt` | 0 B | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `diff -u` between the required 14-id list and the `clean_by_record=1` extraction: rc=0, empty |
| `research/receipts/t11_151_5_measurements/rows_vs_t11_143_5_diff.txt` | 0 B | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `diff -u` between the T11.143.5 `clean_by_record_14.tsv` and the re-extracted rows: rc=0, empty |

**Membership verification.** Filtering `classification_17.tsv` by its `clean_by_record` column (`=1`) yields exactly **14** rows. The filtered id list is byte-identical in order to the required 14-target list (empty `diff`, rc=0). Missing = 0, substituted = 0, duplicates = 0. All 14 rows have `clean_by_record=1`, `guard_refused=1`, `active_reserve=0`, `spent_set=0`, `development_exposed=0`, `proof_exposed=0`, `previously_evaluated=0`, `unknown=0`, `historical_isolation_proven=0`.

### 1.2 Coverage status at preparation (read-only)

- `research/axis-a/coverage.csv` at preparation: **111,377 B**, SHA-256 `18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9`; 899 lines (header + 898 data rows); status histogram (header + values) `official_accepted 292`, `unsupported 606` (`research/receipts/t11_151_5_measurements/coverage_status_histogram.txt`).
- Each of the 14 exact ids matches **exactly one** row in the current `coverage.csv` (14 matches, 0 missing, 0 duplicate; `coverage_match_counts.tsv` is `1` for every id), and every matched row has `status = "unsupported"`. No matched row is `official_accepted` or `superseded`.
- Exact matched rows are stored in `research/receipts/t11_151_5_measurements/coverage_rows.txt` (14 lines, SHA-256 `a177544ea8008f68412f717229d6a19ffda50a7694ca0170490b136a8a639b61`); status distribution is 14 × `"unsupported"`. The exact-match patterns file `coverage_id_patterns.txt` has SHA-256 `d53bd9066ab26b75aceea331d36cd67cfd4be79a2c156dc84f4f6e6259e2237a`.
- **Honest provenance difference vs T11.143.5:** the T11.143.5 preregistration recorded `coverage.csv` SHA-256 `fdc493e6fea76ef45158550d60781093be2334d427c7cb09a8a992357da56609` (111,021 B). Since then `coverage.csv` changed in commits `81d9c7b42f96a466d715b0e88425e3edb2e2e658` (2026-12-30T19:16:47Z, "T11.145: add arm cmul_p521 coverage row and ripple"), `6f32f34d7d766bc3c0c51840af5cc66c28063165` (2026-12-30T21:19:17Z, "T11.145: add arm cmul_p384 coverage row and ripple"), `db10881dd7ea2512e03af1821dc0adab5527a747` (2026-12-31T01:12:35Z, "T11.146: add ARM cmul_p256 ledger row and ripple") and `cb64bd8961cbbae18bfd90362987b4a74325ecb4` (2026-12-31T06:05:00Z, "T11.149: add x86 cmul_p521_alt ledger row and ripple"); the current digest is `18d4e91e…` and the official-accepted census moved to **292** rows (unsupported **606**). The exact 14 target rows and their `unsupported` status are unchanged and byte-identical to T11.143.5 (`coverage_rows.txt` SHA-256 `a177544e…`). This difference is recorded, not conflated or hidden.

### 1.3 Exact 14-target batch (fixed order)

The batch is fixed to these 14 task ids in this order, identical to the superseded T11.143.5 batch. Architecture, split family and coverage family are quoted from `classification_17.tsv` / `coverage.csv`. The modulus symbol/expression is quoted from the committed public metadata file `research/axis-a/public-modulus-definitions.json` (SHA-256 `016388453bfac2488e399c1ec33c9e71f2469f337533e18de330ce13164c12a3`); the `_alt` suffix is the alternative implementation family label in `coverage.csv` for the same curve/modulus family.

| # | exact task id | arch | split family | op | coverage family | modulus (public symbol / expression) | default held-out marker | coverage status |
|---:|---|---|---|---|---|---|---|---|
| 1 | `arm.bignum_tomont_p256k1.BIGNUM_TOMONT_P256K1_CORRECT` | arm | ARM_TOMONT | tomont | p256k1 | `p_256k1` = `2^256 - 2^32 - 977` | `p256k1` | unsupported |
| 2 | `arm.bignum_tomont_sm2.BIGNUM_TOMONT_SM2_CORRECT` | arm | ARM_TOMONT | tomont | sm2 | `p_sm2` = `2^256 - 2^224 - 2^96 + 2^64 - 1` | `sm2` | unsupported |
| 3 | `x86.bignum_tomont_p256k1.BIGNUM_TOMONT_P256K1_CORRECT` | x86 | x86_TOMONT | tomont | p256k1 | `p_256k1` = `2^256 - 2^32 - 977` | `p256k1` | unsupported |
| 4 | `x86.bignum_tomont_p256k1_alt.BIGNUM_TOMONT_P256K1_ALT_CORRECT` | x86 | x86_TOMONT | tomont | p256k1_alt | `p_256k1` = `2^256 - 2^32 - 977` | `p256k1` | unsupported |
| 5 | `x86.bignum_tomont_sm2.BIGNUM_TOMONT_SM2_CORRECT` | x86 | x86_TOMONT | tomont | sm2 | `p_sm2` = `2^256 - 2^224 - 2^96 + 2^64 - 1` | `sm2` | unsupported |
| 6 | `arm.bignum_cmul_p25519.BIGNUM_CMUL_P25519_CORRECT` | arm | ARM_CMUL | cmul | p25519 | `p_25519` = `2^255 - 19` | `25519` | unsupported |
| 7 | `arm.bignum_cmul_p256k1.BIGNUM_CMUL_P256K1_CORRECT` | arm | ARM_CMUL | cmul | p256k1 | `p_256k1` = `2^256 - 2^32 - 977` | `p256k1` | unsupported |
| 8 | `arm.bignum_cmul_sm2.BIGNUM_CMUL_SM2_CORRECT` | arm | ARM_CMUL | cmul | sm2 | `p_sm2` = `2^256 - 2^224 - 2^96 + 2^64 - 1` | `sm2` | unsupported |
| 9 | `x86.bignum_cmul_p25519.BIGNUM_CMUL_P25519_CORRECT` | x86 | x86_CMUL | cmul | p25519 | `p_25519` = `2^255 - 19` | `25519` | unsupported |
| 10 | `x86.bignum_cmul_p25519_alt.BIGNUM_CMUL_P25519_ALT_CORRECT` | x86 | x86_CMUL | cmul | p25519_alt | `p_25519` = `2^255 - 19` | `25519` | unsupported |
| 11 | `x86.bignum_cmul_p256k1.BIGNUM_CMUL_P256K1_CORRECT` | x86 | x86_CMUL | cmul | p256k1 | `p_256k1` = `2^256 - 2^32 - 977` | `p256k1` | unsupported |
| 12 | `x86.bignum_cmul_p256k1_alt.BIGNUM_CMUL_P256K1_ALT_CORRECT` | x86 | x86_CMUL | cmul | p256k1_alt | `p_256k1` = `2^256 - 2^32 - 977` | `p256k1` | unsupported |
| 13 | `x86.bignum_cmul_sm2.BIGNUM_CMUL_SM2_CORRECT` | x86 | x86_CMUL | cmul | sm2 | `p_sm2` = `2^256 - 2^224 - 2^96 + 2^64 - 1` | `sm2` | unsupported |
| 14 | `x86.bignum_cmul_sm2_alt.BIGNUM_CMUL_SM2_ALT_CORRECT` | x86 | x86_CMUL | cmul | sm2_alt | `p_sm2` = `2^256 - 2^224 - 2^96 + 2^64 - 1` | `sm2` | unsupported |

### 1.4 Explicitly excluded 3 targets and preserved reserve records

The following **3** targets are excluded from this batch and remain in the active reserve with their existing exposure records untouched:

- `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT`
- `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT`
- `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT`

In T11.142.4 these three have `active_reserve=1`, `clean_by_record=0`, `development_exposed=1`, `development_exposure_kind=public_query_contract_and_private_witness_development`, and (for `x86.bignum_cmul_p384`) a recorded non-guard plan-gate attempt. All three are members of `research/axis-a/sealed-reserve.json` (verified read-only; `reserve_membership_check.txt`). None of the 14 batch targets is in the active reserve or the spent manifest (0 matches in each; `reserve_membership_check.txt`). The three were not selected, substituted, opened, emitted, captured, executed, probed or spent by this preparation, and no reserve/spent/exposure record was modified.

### 1.5 Preserved protected boundaries (re-measured at preparation)

| Boundary | Size / count | SHA-256 / digest | State |
|---|---:|---|---|
| `research/axis-a/sealed-reserve.json` | 7,158 B, 31 tasks (`size=31`, `n=31`) | `8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3`; sorted task-list hash (`jq -r '.tasks \| sort \| .[]' \| sha256sum`) `1f95f310170508428b84eb3e6b09dab1947a158174d9857f25b5a9f46e7e0197` | untouched; **unchanged vs T11.143.5** |
| `research/axis-a/sealed-reserve-spent.json` | 11,538 B, 9 spent ids (`n=9`) | `c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431` | untouched; **unchanged vs T11.143.5** |
| `research/axis-a/proof-consultations.jsonl` | 0 lines | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` (empty-file digest) | untouched; **unchanged vs T11.143.5** |
| `research/sealed/frozen.json` | 19,020 B | `66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d` | untouched, read-only; **changed vs T11.143.5** (see §1.6) |
| `research/axis-a/coverage.csv` | 111,377 B | `18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9` | untouched, read-only; **changed vs T11.143.5** (see §1.6) |
| `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` (superseded) | 22,532 B | `bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b` | **unchanged, byte-identical vs T11.143.5**; preserved immutable |

`git status --porcelain` for `research/sealed/frozen.json`, `research/axis-a/coverage.csv`, `research/axis-a/sealed-reserve.json`, `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/proof-consultations.jsonl` and the superseded preregistration is empty. No protected target file, object, query or proof was opened, read, listed, decoded, disassembled, hashed, emitted, captured or executed.

### 1.6 Honest differences versus the superseded T11.143.5 preregistration

| Item | T11.143.5 (superseded, preserved) | T11.151.5 (this) | Reason / effect |
|---|---|---|---|
| `research/sealed/frozen.json` | 18,085 B, SHA-256 `0f3eed118c8914b2b0e7613363042c564a72bb8c7a3609216b7e5cd8285be53e`, last written commit `faa50979a2460fc5e76ddf5dbf7629edbd9861d8` (2026-12-30T16:35:54Z) | 19,020 B, SHA-256 `66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d`, last written commit `d344294539f1153819e2f7bc801c733a944e3a74` (2027-01-01T22:00:21Z) | engine refrozen after later construction changes (last at T11.151.4) |
| `construction_source_closure_sha256` | `a3041f0052b224a6e8bbdd2abd226a6a2b8c8538cd002afdb41b2f917d2f381f` | `81fd67e43312a814c985ace8e2799d472c610311dccc9db3c7afcd372d96062c` | 19 loaded construction sources changed with the new freeze |
| `manifest_sha256` / counts | `4437f90f…`; 19 sources; 11 dependencies | `4437f90f…`; 19 sources; 11 dependencies | unchanged |
| `target/release/emit` | 9,474,824 B, SHA-256 `8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75` | 9,828,960 B, SHA-256 `1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879` | release emitter rebuilt in the new freeze; matches `frozen.json` `engine_binaries` |
| `target/release/emit_x86` | 9,615,824 B, SHA-256 `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` | 9,615,824 B, SHA-256 `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` | unchanged; matches `frozen.json` `engine_binaries` |
| bridges (`tools/bridge_fwd_mont.ml`, `tools/bridge_cmul.ml`) | not tabulated in T11.143.5 | `80ef7a8a8270215f4a3d6901dc681b60ae2ce65330376e1e19a17772bfce3829`, `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81` | recorded here at the current freeze; `frozen.json` closure binds them |
| `research/axis-a/coverage.csv` | 111,021 B, SHA-256 `fdc493e6fea76ef45158550d60781093be2334d427c7cb09a8a992357da56609` | 111,377 B, SHA-256 `18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9` | 4 ledger rows added since (T11.145/T11.146/T11.149); official-accepted census moved to 292 rows (unsupported 606); the 14 target rows and their `unsupported` status are unchanged |
| `research/axis-a/sealed-reserve.json` | 7,158 B, `8f82dd71…`, 31 tasks, sorted list `1f95f310…` | same | unchanged |
| `research/axis-a/sealed-reserve-spent.json` | 11,538 B, `c6d65b63…`, 9 spent ids | same | unchanged |
| `research/axis-a/proof-consultations.jsonl` | 0 lines, `e3b0c442…` | same | unchanged |
| superseded T11.143.5 preregistration | 22,532 B, `bf65e397…` | same | unchanged, preserved immutable |
| `classification_17.tsv` | 14,446 B, `b07dbbd4…` | same | unchanged; re-extraction yields the same 14 rows/order |
| rules | one attempt/capture per target, no retry of any outcome, batch stop on any cap/timeout/OOM | corrected per-target attempt with the single registered structural retry and target-level failure continuation (§4) | superseding correction required by T11.144.4 |

No claim of "unchanged" is made for items whose digests moved; each moved digest is stated above.

## 2. Frozen engine identity

The engine is frozen by the current `research/sealed/frozen.json` and its release emitter binaries (all measured read-only at starting HEAD `d344294539f1153819e2f7bc801c733a944e3a74`):

| Component | Identity |
|---|---|
| `research/sealed/frozen.json` | **19,020 B**, SHA-256 `66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d`, schema `sealed-engine-freeze/v2`, `engine_profile = release` |
| Freeze manifest / construction closure | `manifest_sha256 = 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`; `construction_source_count = 19`; `construction_source_closure_sha256 = 81fd67e43312a814c985ace8e2799d472c610311dccc9db3c7afcd372d96062c`; `dependency_count = 11` |
| Active release emitter `target/release/emit` | **9,828,960 B**, SHA-256 `1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879` — verified **equal** to the `engine_binaries` entry in `frozen.json` (bytes and SHA-256 match) |
| Active release emitter `target/release/emit_x86` | **9,615,824 B**, SHA-256 `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` — verified **equal** to the `engine_binaries` entry in `frozen.json` (bytes and SHA-256 match) |
| Bridge sources | `tools/bridge_fwd_mont.ml` SHA-256 `80ef7a8a8270215f4a3d6901dc681b60ae2ce65330376e1e19a17772bfce3829`; `tools/bridge_cmul.ml` SHA-256 `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81` (bound by the `frozen.json` closure) |
| Freeze verification | `target/debug/freeze_sealed_engine --verify` → `freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json`, rc=0 (re-run after all test/validation work) |
| Freeze provenance (honest) | `research/sealed/frozen.json` last written at git commit `d344294539f1153819e2f7bc801c733a944e3a74` (2027-01-01T22:00:21Z, "T11.151.4: exact fraction-free LP certificate search for forward-Montgomery"); unchanged at starting HEAD `d344294539f1153819e2f7bc801c733a944e3a74` (`git status --porcelain` empty). The `frozen.json` document itself carries no `freeze_written_commit` / `generated_at_utc` value (`null`), so the provenance is the git commit that last wrote it, recorded honestly. |

**Fresh-freeze rule.** Any engine change before execution — rebuilding or replacing `emit`/`emit_x86`, editing loaded construction sources, bridges, inference configuration or environment defaults, or changing any freeze-bound identity under decision 0044 — invalidates this identity. It requires a fresh freeze and a **new** preregistration; it is forbidden to run this batch against a changed engine, to refreeze after seeing a result, or to tune the engine between targets.

## 3. Unchanged resource conditions, caps and timeouts

No new cap or timeout is invented here. The unchanged standard conditions are those recorded in `research/sealed/frozen.json` `resource_conditions` (SHA-256 `66d1ca5f…`) and the cited policy decisions:

- **Memory caps (default heavy cap):** `proof_memory_cap_default = 16G`, `capture_emitted_memory_cap_default = 16G`, `cargo_memory_cap_default = 16G`, per `research/decisions/0010-raised-memory-cap-16gb.md` (SHA-256 `396fa9f0af61a022802dd70ab99a73ab134f9057486dfd06fc92919e3b1ffec5`) and `AGENTS.md` §7a (SHA-256 `4d030db795bcae9f6cff7a24680492b7c6ffcf4d1b020e47e69f90b99288f874`). The 3× available-memory preflight remains: a 16G run requires at least 48 GiB available; a preflight refusal is a recorded result, not a reason to lower the cap or retry without a new owner-authorised preregistration.
- **Timeouts:** `proof_capture_timeout_default_s = 1800`, `capture_emitted_timeout_default_s = 2400`, `cargo_timeout_default_s = 1200`, per `frozen.json` `resource_conditions`.
- **Cap-enforcement sources (pinned in `frozen.json`):** `tools/cap.sh` (28,878 B, SHA-256 `d3e0a26f92a0a71ed40af6a9a062cbc93cf5e46fd8a23bf450b4f9842ac09cc1`), `tools/cap_cargo.sh` (2,965 B, SHA-256 `c775ca7be6206dd092fbc98ab4910ad9f5a865c27ca80b505a89250ef9cc51ae`), `tools/cap_cargo_direct.sh` (2,149 B, SHA-256 `4770407ea1ada30c22a6cc42a75c8d5ac23c83bb6171493ec734f612789a819f`), `tools/capture_emitted.sh` (17,853 B, SHA-256 `444ba8652f5e72a5775ec8639351ff6a453b0d84d4549224c818101edb36dd28`), `tools/sealed_capture.sh` (37,110 B, SHA-256 `ab25daa1cf79d1b709b3ce0b6d783782e73b11f2946e5d4a9e16546ec8b669f0`). `tools/cap.sh` provides the single heavy-session lock, group TERM/KILL timeout and cap enforcement.
- **Serialisation / parallelism:** `single_heavy_session_lock = true`, `cargo_build_jobs = 1`, `rust_test_threads = 1`, `worker_policy = sequential_one_heavy_session`; no two heavy runs or proof builds at once (`AGENTS.md` §7a).
- **Memory accounting and caps:** decisions `0026` (cgroup-only memory enforcement; SHA-256 `bc03ab2d1a953d8f6d101a02e43a1e272fe3c6e1c1d081e688af52ed1c2ff8df`) and `0027` (`19c6a2a5fb6af5198d2f56b731f465f9a6d5b816acecd54b997faf00289634cc`); `0037` existing-host exclusive-budget continuation protocol (`0e6ebcaff27d7e5769e960c2ea4d8b6353dda01e958a311b7041f5a0e879caaf`). A cap that fires is recorded as `capped` with the limit; it is not silently retried.
- **Attempt budget:** `research/decisions/0019-kernel-attempt-budget-and-information-logging.md` (SHA-256 `74deb91a86861b8c22a4233b7e6b6aaedd37dc2116686181f40513f85199af2c`) and `research/sealed/attempt-budget-protocol.json` (`kernel-attempt-budget-v1`, SHA-256 `62b868c00ce28724e2fc14b743480e9b0397d348864d62f6c9dddac6e306b898`); plus decision `0018` (`2469026f6553a13197f20197e33d82e305e1f5d38d44691bfdc0408b6a80f815`).
- **Admission evidence and evaluator isolation:** decisions `0042` (locked proof tree not consulted; SHA-256 `1b9b11939102de08fe5c66ea65c7d65220c318a1e0be4e485f06568917455005`), `0043` (isolated official evaluator exception; `ff474e8f73b1723897eb0f82e5d8eea5191ff8e38d6d7944bd2e61df16c29c6b`), `0058` (post-spend admission transition; `8302c7612b4d0da626f7793bbe91fca5641306faa1db30634ee326d693f13288`). Delegated work runs under `tools/python_free_launch.sh`; publication and the official evaluator run only in the supervising process with owner authorisation. This preparation invokes no evaluator and no `admit_candidates`.
- **Freeze binding:** decision `0044` (freeze binds loaded construction sources and config; SHA-256 `46996aebc4d3d19e3cb5c798d8729038ab9614054ec27dd530698ce85e73e233`).
- **Evidence size:** every committed evidence blob must be below 8,388,608 bytes (`AGENTS.md` §7b).

Host preflight (`free -g`, MemAvailable and the 3× rule) is required before any future heavy run; it is not performed as part of the metadata-only target preparation (only as the recorded test-command preflight in §7).

## 4. Corrected deterministic attempt, retry and stopping rules

These rules supersede T11.143.5 §4. They adopt the corrected attempt/retry/stopping policy required by T11.144.4 and reuse the exact registered `X86_MK_CORE_EXEC_RULE` structural retry wording/signature from the T11.139 receipts; no new rule is invented.

### 4.1 Fixed order, one emission and one logical capture per target

- **Fixed order.** Targets are executed in the exact order 1–14 of §1.3, one at a time. No reordering, addition, removal or substitution after any result.
- **Per target.** Exactly one authorised experimental emission attempt with the frozen release emitter inside the sealed jail, and, only if an answer is emitted, exactly one logical cold kernel capture/replay of that same target under the sealed-clean image. (T11.139 wording reused verbatim: "Exactly one authorised experimental emission attempt with the frozen release emitter inside the sealed jail; only if an answer is emitted, exactly one cold kernel replay of that same target under the sealed-clean image.")
- **One target at a time.** Each target completes (or stops as a recorded outcome) before the next begins; one heavy session at a time; no parallel targets or subagents.
- **Attempt budget fields (machine-readable).** `attempt_budget.max_attempts = 1`, `attempt_budget.per_target = true`, `attempt_budget.positive_integer_only = true`, `attempt_budget.unlimited_allowed = false`, `attempt_budget.zero_or_negative_allowed = false`, `attempt_budget.increase_after_results_allowed = false`, `attempt_budget.ad_hoc_budget_increase_allowed = false`, `attempt_budget.exhaustion_outcome = "exhausted"`, `attempt_budget.exhaustion_stops_run = true`, `attempt_budget.retry_counts_toward_budget = true`, per `kernel-attempt-budget-v1` and decision 0019. Every kernel attempt — `default`, `automatic_retry` and `manual_switch` — counts against that target's budget; unlimited budgets and ad-hoc budget increases after results are forbidden. No manual constructor switch is ever permitted in this batch.

### 4.2 The single registered `X86_MK_CORE_EXEC_RULE` structural retry

- **Registered structural failure signature (exact, from the T11.139 receipts and the native driver).** The native x86 sealed-clean cold-capture driver's first attempt uses the default constructor `X86_MK_EXEC_RULE`. Only when the first transcript contains the registered structural `bytes_loaded` constructor-mismatch signature — the regex `can['\u2019]?t find .*bytes_loaded` (case-insensitive) recognised as `failure_class = structural_signature`, recorded as `reason = bytes_loaded-constructor-mismatch` — and only when the attempt is non-explicit, `arch = x86` and the constructor is `X86_MK_EXEC_RULE`, the driver performs its single predetermined automatic retry, rebuilding once with `X86_MK_CORE_EXEC_RULE`. The T11.139 receipts record the exact retry lines: `sealed_clean_capture: RETRY: first transcript shows the bytes_loaded constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE`; attempt 1 `constructor=X86_MK_EXEC_RULE ... status=failed reason=bytes_loaded-constructor-mismatch switch_kind=default automatic_retry=False ... failure_class=structural_signature`; attempt 2 `constructor=X86_MK_CORE_EXEC_RULE ... status=passing reason=adjudicated-checked switch_kind=automatic_retry automatic_retry=True manual_switch=False hand_choice=False`; `===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=1 attempts=2 manual_switch=0 hand_choice_count=0` (T11.139.32 rehearsal and T11.139.36 final spend).
- **Exact registered rule wording reused.** "The native x86 sealed-clean driver's single automatic structural bytes_loaded constructor retry (`X86_MK_CORE_EXEC_RULE` after the initial `X86_MK_EXEC_RULE` attempt, with `hand_choice_count=0`) is the standard one-logical-capture behaviour recorded in the admission record and the T11.139.32 rehearsal; no manual constructor switch and no second capture." (from `research/receipts/t11_139_final_spend/preregistration_finalised.json`, `attempt_budget.stopping_rule`).
- **Never for any other failure.** This single predetermined retry is NEVER permitted for mathematical failure, a non-checked verdict other than the registered structural signature, timeout, memory cap, resource exhaustion, or process failure. It applies only to x86 targets with the registered structural signature; it does not apply to ARM targets. A second retry, a different constructor, a manual switch or a second capture is forbidden. If the single retry does not yield a checked verdict, the target's outcome is final and recorded as that target's result.

### 4.3 How the single structural retry interacts with the attempt budget (no contradiction)

- The preregistered per-target experimental attempt budget remains `attempt_budget = 1` / `max_attempts = 1` for the protocol as `kernel-attempt-budget-v1` defines it: one emission attempt and, only if an answer is emitted, one logical cold kernel capture/replay per target. No second emission and no second capture is permitted.
- The single registered `X86_MK_CORE_EXEC_RULE` structural retry is the driver's standard predetermined one-logical-capture behaviour inside that single logical cold capture (T11.139 receipt wording above), not a second experimental attempt or a second capture. The native attempt ledger records both constructor attempts of that one logical capture (`attempts=2`, `final=2`, `outcome=checked`, `hand_choice_count=0` in T11.139), with `switch_kind=automatic_retry` and `retry_counts_toward_budget = true`; the retry is accounted, predetermined and non-manual.
- There is no contradiction with `max_attempts = 1`: the budget is one authorised experimental attempt/one logical capture, and the registered automatic structural retry is the standard structural behaviour of that one capture (exactly as T11.139 records `max_attempts = 1` together with the single automatic retry). Beyond that single automatic structural retry there is no other retry of any kind: no manual switch, no second capture, no second structural retry, no additional emission, and no budget increase after results. Exhaustion outcome remains `exhausted` and stops the target (the single structural retry is already included within the one logical capture).

### 4.4 Target-specific outcomes and batch continuation (corrected)

- **Target-specific outcomes are final for that target only.** For each target, any outcome — checked acceptance, guard refusal, unsupported/deferred route or emission refusal, adjudicator rejection, non-checked verdict, timeout, memory cap, process failure or resource exhaustion — is recorded as that target's result. It is not retried (except the single registered structural retry of §4.2 within the one logical capture). The batch then **continues** to the next target in the fixed order while the host, isolation and enforcement remain healthy.
- **Remaining targets not skipped by another target's failure.** A target-specific refusal, adjudicator rejection, non-checked verdict, timeout, cap, process failure or resource exhaustion does not stop the batch; subsequent targets are attempted under the identical frozen engine, configuration, caps, timeouts and rules.
- **No modified or target-specific constructor/routing** is produced after seeing any target's result.

### 4.5 Batch-wide stopping only for infrastructure, freeze/guard, isolation/enforcement or preflight failure (corrected)

Batch-wide stopping occurs **only** for:

- infrastructure failure (for example jail launch failure before target execution, host crash/lost mount/harness failure, independently established infrastructure failure not target-dependent);
- freeze / guard verification failure (including `freeze_sealed_engine --verify` not ok, freeze-bound identity mismatch, guard attestation or guard-mode refusal failure);
- isolation / enforcement failure (sealed-jail/isolation breach, cap/attempt-budget enforcement failure, required 3× memory preflight refusal, or `tools/cap.sh` refusal);
- host memory-preflight refusal for the required condition.

On such a batch-wide stop, the affected and remaining targets are recorded as **not attempted (batch stopped for <exact infrastructure/freeze/guard/isolation/enforcement/preflight reason>)**, distinct from a target refusal. A host/preflight refusal or cap failure is not silently retried, and no cap may be lowered or `CAP_GUARD_OVERRIDE` used without a fresh owner-authorised preregistration. Infrastructure events are recorded separately with failing stage, command, `rc` and evidence, and are not a second experimental attempt.

### 4.6 No modification or tuning between targets or after any outcome

No engine rebuild, refreeze, source/config edit, environment tuning, bridge change, constructor switch, routing change or target-specific shortcut is permitted between targets or after any outcome. Any such need stops the batch and requires a fresh freeze and a new owner-authorised preregistration. The engine identity in §2 is fixed for the whole batch.

### 4.7 Exact executable commands, guard mode, manifest bindings and attempt-budget enforcement

**Pre-run validation (run in this preparation, current tree):**

```sh
target/debug/attempt_budget validate-preregistration \
  --preregistration research/preregistrations/t11_151_5_14_target_heldout_preregistration.json
# expected and observed: {"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]} rc=0
```

**Guard mode.** Execution (only after explicit owner authorisation and an orchestrator-owned clean commit) uses the native sealed guard mode: `target/release/guard` with a sealed manifest declaring the permitted batch ids/objects; unlisted held-out ids/objects, sealed proof files and moved tools are refused; `develop` mode is not used; `CAP_GUARD_OVERRIDE` is never used.

**Manifest bindings.** The freeze identity is bound by `research/sealed/frozen.json` (SHA-256 `66d1ca5f…`) and its `engine_binaries` (release `emit` `1f48f29a…`, `emit_x86` `bbc2eae1…`) plus the 19-source closure `81fd67e4…` and bridge digests in §2. The per-batch guard manifest (`$GUARD_MANIFEST`), sealed harness manifest (`$HARNESS_MANIFEST_JAIL`), freeze attestation (`$FREEZE_ATTESTATION`), and the per-target object/query/expected-statement bindings are **not created, read or fabricated in this preparation**: they are `pending_orchestrator` and must be prepared and committed by the orchestrator after owner authorisation in a clean finalisation commit before any preflight or execution. No protected object/query identity is guessed here; the sealed capture derives the expected conclusion digest in-capture from the statement under the prepared sealed-manifest binding (as in T11.139).

**Exact per-target pipeline (template; parameterised by orchestrator-bound `$TASK`, `$ARCH`, `$OBJECT_PATH`, `$QUERY_PATH`, `$GUARD_MANIFEST`, `$HARNESS_MANIFEST_JAIL`, `$FREEZE_ATTESTATION`, `$WORKDIR`, `$CLEAN_COMMIT`, `<MC>`, `<EXEC>`, `<THEOREM>`, in fixed order 1–14; NOT executed here):**

```sh
# 0. freeze verify (before and after; light stage, 2G)
tools/cap.sh --timeout 120 2G -- target/debug/freeze_sealed_engine \
  --verify --manifest research/sealed/frozen.json

# 1. guard manifest attestation and verification (native target/release/guard)
target/release/guard --attest \
  --sealed-manifest "$GUARD_MANIFEST" \
  --freeze-tag "$CLEAN_COMMIT" \
  --population-manifest "$HARNESS_MANIFEST_JAIL" \
  --attestation-out "$FREEZE_ATTESTATION" \
  --emitter arm=target/release/emit --emitter x86=target/release/emit_x86
target/release/guard --verify-attestation "$FREEZE_ATTESTATION" \
  --sealed-manifest "$GUARD_MANIFEST" \
  --population-manifest "$HARNESS_MANIFEST_JAIL"

# 2. native preflight (8G condition, 600 s outer; needs >= 24 GiB available)
tools/cap.sh --timeout 600 8G -- target/debug/sealed_preflight \
  --preregistration research/preregistrations/t11_151_5_14_target_heldout_preregistration.json \
  --manifest "$HARNESS_MANIFEST_JAIL" \
  --guards "$GUARD_MANIFEST" \
  --freeze research/sealed/frozen.json \
  --receipts-at "$CLEAN_COMMIT" \
  --stamp "$WORKDIR/preflight-stamp.json" \
  --spent-manifest research/axis-a/sealed-reserve-spent.json

# 3. native plan-only route gate with required attempt budget (light stage)
tools/cap.sh --timeout 180 2G -- target/debug/sealed_spend_gate \
  --preregistration research/preregistrations/t11_151_5_14_target_heldout_preregistration.json \
  --frozen research/sealed/frozen.json \
  --sealed-manifest "$GUARD_MANIFEST" \
  --freeze-attestation "$FREEZE_ATTESTATION" \
  --timeout 120 --require-attempt-budget

# 4. sealed-jail emission (16G condition, 900 s timeout; needs >= 48 GiB available)
TEKMERION_CAP_LEDGER="$WORKDIR/sessions.jsonl" \
TEKMERION_JAIL_SEALED_MANIFEST="$GUARD_MANIFEST" \
TEKMERION_JAIL_FREEZE_ATTESTATION="$FREEZE_ATTESTATION" \
tools/cap.sh --timeout 900 16G -- tools/sealed_jail.sh \
  "$TASK" "$ARCH" "$OBJECT_PATH" "$QUERY_PATH" \
  "$WORKDIR/emission/answer.txt" "$WORKDIR/emission"

# 5. sealed-clean image audit (light)
target/debug/sealed_clean_image audit \
  --image .bench/sealed-clean/"$ARCH"/image \
  --meta .bench/sealed-clean/"$ARCH"/build/sealed_clean_meta.ml

# 6. sealed-clean cold kernel capture (16G cap, 1200 s outer, 900 s inner)
tools/cap.sh --timeout 1200 16G -- target/debug/sealed_clean_capture --mode cold \
  --task "$TASK" --arch "$ARCH" \
  --statement "$QUERY_PATH" \
  --object "$OBJECT_PATH" \
  --answer "$WORKDIR/emission/answer.txt" \
  --image-dir .bench/sealed-clean/"$ARCH"/image \
  --sealed-manifest "$HARNESS_MANIFEST_JAIL" \
  --workdir "$WORKDIR/cold" \
  --mc-name <MC> --exec-name <EXEC> --cap 16G --timeout 900

# 7. independent adjudicate on the final transcript and fed answer
#    (digests read from the capture manifest/answer at run time, not guessed here)
target/debug/adjudicate \
  --theorem <THEOREM> \
  --conclusion-sha256 <derived expected statement sha256 from the sealed capture> \
  --object-sha256 <object sha256 bound in the prepared sealed manifest> \
  --answer "$WORKDIR/cold/run/answer.fed" \
  --answer-digest <sha256 of answer.fed> \
  --transcript "$WORKDIR/cold/run/verdict.transcript" \
  --exit-code 0 \
  --source "$TASK"

# 8. evidence save under research/receipts/t11_151_5_spend/<target>/ (each < 8,388,608 bytes)
```

**Attempt-budget enforcement.** `attempt_budget validate-preregistration` validates the preregistered `attempt_budget` (`max_attempts = 1`) before launch; `sealed_spend_gate --require-attempt-budget` enforces it on the preregistration; the cold capture records the bounded attempt ledger with the `attempt_budget` field and bounded `failure_information` (`failure_class`, `message_sha256`, `message_bytes`, `message_lines`, `message_truncated`, caps 4,096 bytes / 64 lines) for any failed attempt; reports show closes alongside attempts and never allow an ad-hoc budget increase. The single registered x86 structural retry is recorded as attempt 2 `automatic_retry` with `hand_choice` false (as in the T11.139 ledger: `attempts=2 final=2 outcome=checked hand_choice_count=0`).

## 5. Historical-isolation limitation, exact T11.142.4 classifications and scoring

**Explicit limitation (identical to T11.143.5).** These 14 targets are **clean-by-record**, not proven continuously isolated. Clean-by-record means a positive record-based finding: the default held-out marker in `src/tools/guard.rs` (`DEFAULT_HELD_OUT`), T11.138 baseline and frozen guard refusals (14/14; rc=1, 0 B), T11.139 transfer-attempt guard refusals for the 5 affected targets, an empty proof-consultation log, no committed record of target-content use, and membership in no exposure/spend/evaluation ledger. It is **not** a claim of continuous historical isolation:

- historical access records are incomplete;
- guard protection is API-entry-point-level, not arbitrary-filesystem-level;
- the proof root lock and consultation log postdate earlier work;
- a guard refusal is not exposure, but absence of an exposure record is also not proof of non-exposure;
- `historical_isolation_proven = 0` for every one of the 14 rows; under a strict continuous-isolation definition all 14 remain unresolved and the owner must decide acceptability.

**Exact T11.142.4 classification vector (verified identical for all 14 rows of `clean_by_record_14.tsv`):**

- `coverage_status = unsupported`
- `default_held_out_marker` present (values in §1.3: `25519`, `p256k1`, `sm2`)
- `active_reserve = 0`
- `spent_set = 0`
- `guard_refused = 1`
- `clean_by_record = 1`
- `development_exposed = 0`
- `development_exposure_kind = none_recorded`
- `proof_exposed = 0`
- `previously_evaluated = 0`
- `unknown = 0` (record-based count; absence of an exposure record is not proof of non-exposure)
- `historical_isolation_proven = 0`
- `public_query_consulted = no_committed_record`
- `non_guard_plan_gate_attempt = none`
- `object_or_source_read_established = no`

Per-row evidence-path columns (`recorded_guard_refusal_paths`, `other_evidence_paths`) are preserved verbatim in `clean_by_record_14.tsv` (SHA-256 `71a9dad5…`) and `classification_17.tsv` (SHA-256 `b07dbbd4…`). The 3 excluded targets in §1.4 are the only development-exposed members of the 17 and are not part of this batch.

**Primary score.** The primary score is the number of kernel `CheckedVerdict`s out of **14**, reported in the fixed batch order and stratified by:
- architecture: ARM (5 targets: #1, #2, #6, #7, #8) and x86 (9 targets: #3, #4, #5, #9, #10, #11, #12, #13, #14);
- split family: ARM_TOMONT (2: #1, #2), x86_TOMONT (3: #3, #4, #5), ARM_CMUL (3: #6, #7, #8), x86_CMUL (6: #9, #10, #11, #12, #13, #14);
- coverage family: p256k1 (4: #1, #3, #7, #11), p256k1_alt (2: #4, #12), sm2 (4: #2, #5, #8, #13), sm2_alt (1: #14), p25519 (2: #6, #9), p25519_alt (1: #10);
- modulus: `p_25519` (3: #6, #9, #10), `p_256k1` (6: #1, #3, #4, #7, #11, #12), `p_sm2` (5: #2, #5, #8, #13, #14);
- operation: tomont (5: #1–#5), cmul (9: #6–#14).

A kernel `CheckedVerdict` counts only if it meets the expected requirements (`hyp=0`, `frees=0`, foundational axiom mask `[1, 2, 3]`, independent `adjudicate` rc=0, `hand_choice_count=0`); a non-checked verdict is not counted.

**Separate official-evaluator outcomes.** The official evaluator is an external judge (decision 0043) and runs only in the supervising process with owner authorisation; its outcomes (`OK`/non-`OK`) are reported separately per target, never merged into the primary kernel `CheckedVerdict` score, with receipts. No official evaluator run is performed in this preparation. The regression corpus (279 accepted rows) remains read-only; no `admit_candidates` run is authorised or performed.

## 6. Publication of every outcome and protected-population separation

- **Publish every outcome.** Every one of the 14 outcomes — including checked acceptances, refusals, unsupported/deferred routes, adjudicator rejections, timeouts, cap hits, process failures, resource exhaustion, non-checked verdicts and not-attempted/stopped targets — must be published with actual command output and receipted claims, alongside positive results, in fixed batch order. No negative result is omitted or reframed. Attempts and closes are shown together per decision 0019. No hand-typed numbers; each claim carries a receipt under `research/receipts/`. Primary score and separate official-evaluator outcomes are reported distinctly (§5).
- **No engine modification or tuning between targets** (see §2, §4.6).
- **Separate protected population preservation.** The active sealed reserve (31 tasks; `sealed-reserve.json` SHA-256 `8f82dd71…`, size 7,158 B), the spent manifest (9 spent ids; SHA-256 `c6d65b63…`, size 11,538 B), the empty proof-consultation log (`e3b0c442…`, 0 lines), the 3 excluded active-reserve targets and all development-exposure records remain untouched and separate. The 279 accepted regression rows remain a read-only regression corpus. Development, regression and blind populations remain distinct (`AGENTS.md` §13.5); this batch is a candidate held-out generalisation population and must not be merged with the sealed reserve or the development/regression corpora. No sealed spend, reserve edit, spent-manifest edit or proof consultation is authorised by this preparation.
- **Prohibited-access statement.** No protected target was opened, read, listed, decoded, disassembled, hashed, emitted, captured, executed or probed by this preparation; no protected object, query or proof was touched; no file under protected target locations was accessed; only committed receipts/manifests, `coverage.csv`, `frozen.json`, public modulus metadata, bridge source digests, decision records and policy files were read.
- **No-spend statement.** No sealed reserve spend, reserve edit, spent-manifest edit, proof consultation, official evaluation, `admit_candidates` run, emission, kernel capture or target execution occurred. `reserve_spend = false`, `protected_probe_performed = false`.
- **No Python statement.** No Python interpreter or `.py` file was invoked or edited in this preparation. `python_invoked = false`.

## 7. Rehearsal evidence at this freeze and validation on permitted controls

- **Plan-only entry-point rehearsal records** in `research/receipts/t11_118_18-entrypoint-rehearsal.json` (4,259 B, SHA-256 `2a36b8cbe589e85aaecc72cf81c93094ac9be56c7764e626595fd54fbe299d65`) carry the current frozen digest `66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d` and the current release `emit` digest `1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879` in **both** records (`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` and `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT`), each `returncode = 0`, `observed_route = expected_route = forward-mont`, `protected_target_probed = false`, `reserve_spend_applied = false`, `answer_written = false`. Both records are permitted development-corpus plan-only rehearsals; the protected 14 targets were not probed. No re-run of `reserve_entrypoint_reachability rehearse` was needed. (Measurement: `research/receipts/t11_151_5_measurements/rehearsal_evidence.txt`.)
- **Clean full test suite log**: `research/receipts/t11_151_4_measurements/full_suite_clean.log.gz` (115,428 B, SHA-256 `8cab85f3b717565e86113db53a1b83691a5463347467e88ba168c653c4188874`); summing its 584 `test result:` lines gives `passed_sum=4820 failed_sum=0 ignored_sum=9` (`clean_suite_summary.txt`).
- **Guard / attempt-budget / adjudication path validation on permitted development controls (this preparation):** the six named safe Rust tests passed under `tools/cap_cargo.sh` at the 4G cap (available memory 15 GiB ≥ 3×4G): `adjudicate_bin` (8 passed), `admissibility_guard` (2 passed), `t11_120_rehearsal_path_guard` (4 passed), `t11_143_4_re_adjudicate_semantics_allowlist` (5 passed), `tools_attempt` (14 passed), `tools_guard` (30 passed); total 63 passed, 0 failed, 0 ignored, rc=0 (`research/receipts/t11_151_5_measurements/rust_tests_guard_attempt_adjudication.out`). No test was modified; no protected target was accessed.
- **Freeze verification:** `target/debug/freeze_sealed_engine --verify` returned `freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json`, rc=0 (re-run after validation; `freeze_verify.txt`).
- **Preregistration budget validation:** `target/debug/attempt_budget validate-preregistration --preregistration research/preregistrations/t11_151_5_14_target_heldout_preregistration.json` returns `{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}` rc=0 (see receipt).

## 8. Preparation compliance and receipt pointers

- No target was opened, read, decoded, disassembled, hashed, emitted, captured, executed or probed. No protected object, query or proof was touched. No evaluator, kernel capture, emitter target run, `admit_candidates` run or sealed spend occurred. Only permitted safe Rust tests were run on development controls.
- No Python interpreter or `.py` file was invoked or edited; no commit, push, branch change or tag was made.
- The human-readable preregistration is `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md`; its byte-identical machine-readable JSON companion (whose top-level `markdown` field contains this text) is `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json`.
- Exact preparation commands and actual outputs are recorded in `research/receipts/t11_151_5_superseding_14_target_preregistration.md`. Measurement files under `research/receipts/t11_151_5_measurements/` include `clean_by_record_14.tsv`, `clean_by_record_14_ids.txt`, `expected_14_ids.txt`, `membership_diff.txt`, `rows_vs_t11_143_5_diff.txt`, `coverage_id_patterns.txt`, `coverage_rows.txt`, `coverage_match_counts.tsv`, `coverage_status_histogram.txt`, `excluded_3_coverage_status.txt`, `boundary_state.txt`, `engine_identity.txt`, `reserve_membership_check.txt`, `freeze_verify.txt`, `rehearsal_evidence.txt`, `clean_suite_summary.txt`, `rust_tests_guard_attempt_adjudication.out`, `source_sha256.txt`, `output_sha256.txt`.
- **Stop condition:** this preparation is complete on reporting; **STOP and await explicit owner authorisation** before any protected execution, preflight, emission, capture, official evaluation or sealed spend.
