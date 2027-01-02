# T11.151.10 — Superseding fixed-batch held-out generalisation preregistration: 14 clean-by-record CMUL/TOMONT targets

- **Date (Coordinated Universal Time, UTC):** 2027-01-02
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / starting HEAD:** `staging`, `b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae`; repository publication is handled by the orchestrator.
- **Status:** **prepared, NOT authorised/executed** (`status = prepared_not_authorised_not_executed`). This document is a prepared superseding preregistration artifact only. No preflight, target selection execution, emission, capture, official evaluation or sealed spend was performed. `owner_authorization.required = true`, `owner_authorization.granted = false`, `reserve_spend = false`, `protected_probe_performed = false`, `python_invoked = false`.
- **Supersedes (preserved immutable):** `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md` (49,971 B, SHA-256 `6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8`) and its machine companion `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json` (82,880 B, SHA-256 `546821e6bc02a17abb4eed9ec699590a92926a0d863721dc8e367966393c67cf`), prepared at freeze `66d1ca5f…` and last written at commit `d8b4dc01bf9eb61530eb7017b1bf5d038d50d79f` (2027-01-01T22:19:31Z, "T11.151.5: superseding fourteen-target held-out preregistration"), both **unchanged and byte-identical**. **Supersession note: this revision supersedes T11.151.5 at freeze `66d1ca5f…`; this revision is at freeze `15625fbf…`.** The original `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` (22,532 B, SHA-256 `bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b`, last written at commit `522d0307829c7099587f063149de647b575b1c36`, 2026-12-30T16:53:20Z) remains preserved byte-identical as well. This is a NEW pair of files; no superseded file was edited, replaced or deleted. This superseding record updates the stale freeze identity, the coverage/census state, the rehearsal and clean-suite evidence references and the measurement pointers while keeping the exact 14 targets in the same fixed order and carrying forward the corrected attempt/retry/stopping rules unchanged.
- **Write set:** `research/preregistrations/t11_151_10_14_target_heldout_preregistration.md`, its byte-identical machine-readable JSON companion `research/preregistrations/t11_151_10_14_target_heldout_preregistration.json`, `research/receipts/t11_151_10_superseding_14_target_preregistration.md`, and `research/receipts/t11_151_10_measurements/**` (every file below 8,388,608 bytes). No `research/sealed/**`, `research/axis-a/**`, `TODO.md`, `README.md`, `CHANGELOG.md`, `tools/**`, `src/**`, `tests/**`, other receipt, reserve/spent/exposure record or `.py` file was modified. No protected target was opened, read, listed, decoded, disassembled, hashed, emitted, captured or executed.
- **Language/resource discipline:** metadata-only preparation using shell utilities (`sh`/`awk`/`jq`/`rg`/`sha256sum`/`diff`/`wc`/`git`) and committed native Rust binaries only; no Python interpreter or `.py` file was invoked or edited; no build of the engine, emission, kernel capture, official evaluator, `admit_candidates` or target probe was run. Every shell/tool command ran through `tools/python_free_launch.sh -- tools/cap.sh --timeout <secs> <CAP> -- <cmd>` with small caps (2G). Validation ran only the named read-only native checks (`freeze_sealed_engine --verify`, `attempt_budget validate-preregistration`, `evidence_dimensions --historical-audit` writing only to `/tmp`) and the four lints; the T11.151.9 clean full-suite log is cited as suite evidence.
- **Placement:** this preregistration is deliberately outside `research/sealed/` so the sealed spend machinery cannot treat it as an active spend. It is a preparation artifact awaiting explicit owner authorisation.
- **Human-readable and machine-readable companions:** the human-readable preregistration is this Markdown file (`research/preregistrations/t11_151_10_14_target_heldout_preregistration.md`). The byte-identical machine-readable companion carrying `attempt_budget`, `targets`, `engine_identity`, etc. is `research/preregistrations/t11_151_10_14_target_heldout_preregistration.json`; the native `target/debug/attempt_budget validate-preregistration` parses the JSON companion.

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
| `research/receipts/t11_151_10_measurements/clean_by_record_14.tsv` (re-extracted here) | 15 lines (header + 14 rows) | `71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c` | exact header + 14 clean-by-record rows copied verbatim from `classification_17.tsv`; byte-identical to both the T11.143.5 and T11.151.5 extractions (`rows_vs_t11_143_5_diff.txt` and `rows_vs_t11_151_5_diff.txt` are 0 B) |
| `research/receipts/t11_151_10_measurements/clean_by_record_14_ids.txt` | 14 ids | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` | fixed-order membership list extracted from `classification_17.tsv` |
| `research/receipts/t11_151_10_measurements/expected_14_ids.txt` | 14 ids | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` | required fixed-order 14-id list (copied from the T11.143.5 required list) |
| `research/receipts/t11_151_10_measurements/membership_diff.txt` | 0 B | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `diff -u` between the required 14-id list and the `clean_by_record=1` extraction: rc=0, empty |
| `research/receipts/t11_151_10_measurements/rows_vs_t11_143_5_diff.txt` | 0 B | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `diff -u` between the T11.143.5 `clean_by_record_14.tsv` and the re-extracted rows: rc=0, empty |
| `research/receipts/t11_151_10_measurements/rows_vs_t11_151_5_diff.txt` | 0 B | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `diff -u` between the T11.151.5 `clean_by_record_14.tsv` and the re-extracted rows: rc=0, empty |

**Membership verification.** Filtering `classification_17.tsv` by its `clean_by_record` column (`=1`) yields exactly **14** rows. The filtered id list is byte-identical in order to the required 14-target list (empty `diff`, rc=0). Missing = 0, substituted = 0, duplicates = 0. All 14 rows have `clean_by_record=1`, `guard_refused=1`, `active_reserve=0`, `spent_set=0`, `development_exposed=0`, `proof_exposed=0`, `previously_evaluated=0`, `unknown=0`, `historical_isolation_proven=0`.

### 1.2 Coverage status at preparation (read-only)

- `research/axis-a/coverage.csv` at preparation: **111,466 B**, SHA-256 `dab0bee75e4a2dd93765ee7e9ecb68fdca8c1699dfdae1a37577b2ab30eab326`; 899 lines (header + 898 data rows); status histogram (header + values) `official_accepted 293`, `unsupported 605` (`research/receipts/t11_151_10_measurements/coverage_status_histogram.txt`).
- Each of the 14 exact ids matches **exactly one** row in the current `coverage.csv` (14 matches, 0 missing, 0 duplicate; `coverage_match_counts.tsv` is `1` for every id), and every matched row has `status = "unsupported"`. No matched row is `official_accepted` or `superseded`.
- Exact matched rows are stored in `research/receipts/t11_151_10_measurements/coverage_rows.txt` (14 lines, 1,444 B, SHA-256 `a177544ea8008f68412f717229d6a19ffda50a7694ca0170490b136a8a639b61`); status distribution is 14 × `"unsupported"`. The exact-match patterns file `coverage_id_patterns.txt` has SHA-256 `d53bd9066ab26b75aceea331d36cd67cfd4be79a2c156dc84f4f6e6259e2237a`, and `coverage_match_counts.tsv` has SHA-256 `4d4b5c359020967bef842a25a119703f3ed887bf36dcc0801f5e11784bac7690`. All three digests are byte-identical to T11.151.5.
- **Honest provenance difference vs T11.151.5:** the T11.151.5 preregistration recorded `coverage.csv` SHA-256 `18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9` (111,377 B) with `official_accepted 292` / `unsupported 606`. Since then `coverage.csv` changed in commit `b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae` (2027-01-02T14:27:12Z, "T11.151.9: official evaluator OK for arm tomont_p256 and ledger ripple"); the current digest is `dab0bee7…` (111,466 B) and the official-accepted census is **293** rows (unsupported **605**, total 898). The exact 14 target rows and their `unsupported` status are unchanged and byte-identical to T11.151.5 (`coverage_rows.txt` SHA-256 `a177544e…`). This difference is recorded, not conflated or hidden.
- **Canonical coverage state after the T11.151.9 admission (re-measured read-only; digests in `coverage_sources_sha256.txt`, parsed values in `coverage_state.txt`):**
  - `research/axis-a/coverage-summary.json` (4,198 B, SHA-256 `4e23111bdba40258892a67c185a197b9489374778699f47ba7e2101c949eebd8`): `official_accepted = 293`, `unsupported = 605`, `total = 898`, `superseded = 0`, `official_failure = 0`.
  - `research/axis-a/self-containment-admission-status.json` (173,733 B, SHA-256 `187a68510376ec8f9518beca05073b42a6adcaf19e9073e50624588c2de0fdf8`): strict self-containment **260 self-contained accepted + 33 pending repair** (`expected_classes`: `official_accepted_rows = 293`, `self_contained_accepted = 260`, `pending_repair_unbound = 33`); `distinct_unbound_identifiers = 12`.
  - `research/axis-a/evidence-record-completeness.json` (60,135 B, SHA-256 `20237ef9f4ca818c08fd3e53897b8299f45b5238eb0af8cfe387d5c89250db54`): evidence-record completeness **260 / 293** (`rows = 293`, `fully_complete_rows = 260`, `gap_rows = 33`, `gaps = 246`; `class_counts`: `permanently-unrecorded = 231`, `policy-superseded = 15`, `recoverable-from-stored-bytes = 0`).
  - `research/axis-a/current-emission.csv` (218,892 B, SHA-256 `31a333592d90a1f0c5782e4b5da465bf2af4ffc7fbf53d1693644ecae39abfaf`): 294 lines (header + **293** rows); `compiler_revision = e70b6449fc87e6b83dd3089303feaa595f24ba01` (293 rows); `emitter_source_sha256 = d95ee1ba4c4395cf4e990570e54a83a41416b146c316fcc9b4fb20451960dc5a` (293 rows); `matches`: **yes 145 / no 148**; `emitter_sha256`: arm `8f44d98873388e2119bba8eb4032be48994f1fa6ac2e05957fa8d9dd0619acba` (133 rows), x86 `b9b38d612f1ac0d2e81d9568a8ed4ad70b289ae175e1f665970eb320e43ab486` (160 rows).
  - `research/dashboard.json` (60,151 B, SHA-256 `2fa53c82f9b4fd3618bcf3c16254a97820677b844314f57188336fff1bbb30a7`): coverage `accepted = 293` / `unsupported = 605` / `total = 898`; strict `260 self-contained accepted + 33 pending repair`; `evidence.counts.independently_constructed`: **yes 0 / no 65 / unknown 228**; `evidence.counts.currently_reproducible`: yes 145 / no 148; `evidence.counts.currently_admissible`: yes 293.
  - `research/axis-a/evidence-dimensions.csv` (420,342 B, SHA-256 `ea5f34892f0fbff502722cd8cfd6c324c2efb2d466200d260d0997addf461003`): the stored table records `currently_admissible = yes` for all 293 rows and `independently_constructed`: yes 0 / no 65 / unknown 228 (`coverage_state.txt`). The native `target/debug/evidence_dimensions --historical-audit --out /tmp/t11_151_10_evidence_dimensions.csv --evidence-keys-out /tmp/t11_151_10_evidence_keys.csv` report (verbatim in `evidence_dimensions_historical_report.txt`; writes only under `/tmp`) records `currently_admissible: yes=272 no=21 unknown=0` — the 21 rows carrying construction records are unbound without bound observations — together with `independently_constructed: yes=0 no=65 unknown=228`, `currently_reproducible: yes=145 no=148 unknown=0`, `construction_records 21 invalid 0`, `rows 293`, and `observation_denominator 260 admitted, 33 refused, of 293 (benchmark 260/293, extra 0/0)`. Both the stored-table (`yes 293`) and historical-audit (`272 yes / 21 no`) values are recorded honestly; the `272 yes / 21 no` figure is the historical-audit regeneration report for the 21 unbound construction records.

### 1.3 Exact 14-target batch (fixed order)

The batch is fixed to these 14 task ids in this order, identical to the superseded T11.143.5 and T11.151.5 batches. Architecture, split family and coverage family are quoted from `classification_17.tsv` / `coverage.csv`. The modulus symbol/expression is quoted from the committed public metadata file `research/axis-a/public-modulus-definitions.json` (SHA-256 `016388453bfac2488e399c1ec33c9e71f2469f337533e18de330ce13164c12a3`); the `_alt` suffix is the alternative implementation family label in `coverage.csv` for the same curve/modulus family.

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

In T11.142.4 these three have `active_reserve=1`, `clean_by_record=0`, `development_exposed=1`, `development_exposure_kind=public_query_contract_and_private_witness_development`, and (for `x86.bignum_cmul_p384`) a recorded non-guard plan-gate attempt. All three are members of `research/axis-a/sealed-reserve.json` (verified read-only; `reserve_membership_check.txt`) and all three are still `unsupported` in current `coverage.csv` (`excluded_3_coverage_status.txt`). None of the 14 batch targets is in the active reserve or the spent manifest (0 matches in each; `reserve_membership_check.txt`). The three were not selected, substituted, opened, emitted, captured, executed, probed or spent by this preparation, and no reserve/spent/exposure record was modified.

### 1.5 Preserved protected boundaries (re-measured at preparation)

| Boundary | Size / count | SHA-256 / digest | State |
|---|---:|---|---|
| `research/axis-a/sealed-reserve.json` | 7,158 B, 31 tasks (`size=31`, `n=31`) | `8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3`; sorted task-list hash (`jq -r '.tasks \| sort \| .[]' \| sha256sum`) `1f95f310170508428b84eb3e6b09dab1947a158174d9857f25b5a9f46e7e0197` | untouched; **unchanged vs T11.143.5 and T11.151.5** |
| `research/axis-a/sealed-reserve-spent.json` | 11,538 B, 9 spent ids (`n=9`) | `c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431` | untouched; **unchanged vs T11.143.5 and T11.151.5** |
| `research/axis-a/proof-consultations.jsonl` | 0 lines | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` (empty-file digest) | untouched; **unchanged vs T11.143.5 and T11.151.5** |
| `research/sealed/frozen.json` | 19,495 B | `15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0` | untouched, read-only; **changed vs T11.151.5** (see §1.6) |
| `research/axis-a/coverage.csv` | 111,466 B | `dab0bee75e4a2dd93765ee7e9ecb68fdca8c1699dfdae1a37577b2ab30eab326` | untouched, read-only; **changed vs T11.151.5** (see §1.2, §1.6) |
| `research/preregistrations/t11_143_5_14_target_heldout_preregistration.md` (original, superseded) | 22,532 B | `bf65e397e79e65c61daffe7e98d52f5babb26707eca31963f58a397fca25dd7b` | **unchanged, byte-identical**; preserved immutable |
| `research/preregistrations/t11_151_5_14_target_heldout_preregistration.md` (superseded here) | 49,971 B | `6f79221a4ee9267b5432f7787ddc82231226bb3b61b74b9bcc020cd1b4c871c8` | **unchanged, byte-identical vs recorded digest**; preserved immutable |
| `research/preregistrations/t11_151_5_14_target_heldout_preregistration.json` (superseded here) | 82,880 B | `546821e6bc02a17abb4eed9ec699590a92926a0d863721dc8e367966393c67cf` | **unchanged, byte-identical vs recorded digest**; preserved immutable |

`git status --porcelain` for `research/sealed/frozen.json`, `research/axis-a/coverage.csv`, `research/axis-a/sealed-reserve.json`, `research/axis-a/sealed-reserve-spent.json`, `research/axis-a/proof-consultations.jsonl` and the three preserved preregistration files is empty. No protected target file, object, query or proof was opened, read, listed, decoded, disassembled, hashed, emitted, captured or executed.

### 1.6 Honest differences versus T11.151.5 (and via it T11.143.5)

| Item | T11.151.5 (superseded, preserved) | T11.151.10 (this) | Reason / effect |
|---|---|---|---|
| `research/sealed/frozen.json` | 19,020 B, SHA-256 `66d1ca5f6ac14311cd0d9afaceeb5bb842b7bb3657763b9a9e4ac8ffa1aab01d`, last written commit `d344294539f1153819e2f7bc801c733a944e3a74` (2027-01-01T22:00:21Z) | 19,495 B, SHA-256 `15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0`, last written commit `b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae` (2027-01-02T14:27:12Z) | engine refrozen at T11.151.9 after the arm tomont_p256 admission and ledger ripple |
| `construction_source_closure_sha256` | `81fd67e43312a814c985ace8e2799d472c610311dccc9db3c7afcd372d96062c` | `e42d79bd56685cc92912bb44eb8363ea2595407ccb5b5d1d3f196f5eeedf7160` | 19 loaded construction sources; the only changed source is `tools/bridge_fwd_mont.ml` (`80ef7a8a…` -> `8332f36766b48aa4bcacf800fdb09bfa7637f7f823b4139a4290002c90784a6b`; `frozen_sources_diff_vs_t11_151_5.txt`) |
| `manifest_sha256` / counts | `4437f90f…`; 19 sources; 11 dependencies | `4437f90f…`; 19 sources; 11 dependencies | unchanged |
| `target/release/emit` | 9,828,960 B, SHA-256 `1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879` | 9,828,960 B, SHA-256 `1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879` | unchanged; matches `frozen.json` `engine_binaries` |
| `target/release/emit_x86` | 9,615,824 B, SHA-256 `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` | 9,615,824 B, SHA-256 `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` | unchanged; matches `frozen.json` `engine_binaries` |
| bridges (`tools/bridge_fwd_mont.ml`, `tools/bridge_cmul.ml`) | `80ef7a8a8270215f4a3d6901dc681b60ae2ce65330376e1e19a17772bfce3829`, `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81` | `8332f36766b48aa4bcacf800fdb09bfa7637f7f823b4139a4290002c90784a6b`, `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81` | `bridge_fwd_mont.ml` changed at commit `e70b6449fc87e6b83dd3089303feaa595f24ba01` (2027-01-02T12:09:50Z, T11.151.8) and is bound by the current `frozen.json` closure; `bridge_cmul.ml` unchanged |
| `research/axis-a/coverage.csv` | 111,377 B, SHA-256 `18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9`; `official_accepted 292` / `unsupported 606` | 111,466 B, SHA-256 `dab0bee75e4a2dd93765ee7e9ecb68fdca8c1699dfdae1a37577b2ab30eab326`; `official_accepted 293` / `unsupported 605` (total 898) | one official-accepted row added (T11.151.9); the 14 target rows and their `unsupported` status are byte-identical (`coverage_rows.txt` `a177544e…`) |
| canonical coverage state | not tabulated in T11.151.5 | `coverage-summary.json` `4e23111b…` (293/605/898); `self-containment-admission-status.json` `187a6851…` (260 self-contained accepted + 33 pending repair); `evidence-record-completeness.json` `20237ef9…` (260/293 complete); `current-emission.csv` `31a33359…` (293 rows, `e70b6449…`, `d95ee1ba…`, matches 145 yes / 148 no); `dashboard.json` `2fa53c82…` (independently_constructed 0/65/228; historically-audit currently_admissible 272 yes / 21 no; stored table 293 yes) | recorded read-only at this preparation; see §1.2 and `coverage_state.txt` |
| `research/axis-a/sealed-reserve.json` | 7,158 B, `8f82dd71…`, 31 tasks, sorted list `1f95f310…` | same | unchanged |
| `research/axis-a/sealed-reserve-spent.json` | 11,538 B, `c6d65b63…`, 9 spent ids | same | unchanged |
| `research/axis-a/proof-consultations.jsonl` | 0 lines, `e3b0c442…` | same | unchanged |
| original T11.143.5 preregistration | 22,532 B, `bf65e397…` | same | unchanged, preserved immutable |
| superseded T11.151.5 preregistration pair | itself (the previous superseding pair) | md 49,971 B `6f79221a…`; json 82,880 B `546821e6…` | **unchanged, byte-identical vs recorded digests**; preserved immutable |
| `classification_17.tsv` and 14 membership | 14,446 B, `b07dbbd4…`; 14 rows `71a9dad5…`; ids `6c570d4d…` | same; empty membership/rows diffs vs T11.143.5 and T11.151.5 | unchanged; re-extraction yields the same 14 rows/order |
| rehearsal records | `t11_118_18-entrypoint-rehearsal.json` 4,259 B `2a36b8cb…`; both records at frozen `66d1ca5f…` and emit `1f48f29a…` | same path 4,259 B `9b93236e819251afcd75676e9e3010dfb575b46b8241051a5b70bbe6d2d29948`; both records at frozen `15625fbf…` and emit `1f48f29a…` | records refreshed at the current freeze; both p384/p521 plan-only records carry the current frozen digest; no protected probe was run |
| clean full-suite evidence | `t11_151_4_measurements/full_suite_clean.log.gz` 115,428 B `8cab85f3…`; 584 test-result lines, 4820 passed / 0 failed / 9 ignored | `t11_151_9_measurements/full_suite_clean.log.gz` 115,470 B `e52baed2055babcad64f0d9fd4ef7ca4e450c5fd23ccf88fba623321bf4bf949`; 584 test-result lines, 4820 passed / 0 failed / 9 ignored | newest clean full-suite log cited |
| rules | corrected attempt/retry/stopping rules | carried forward unchanged (§4) | no rule change; only engine identity, counts and evidence references updated |

No claim of "unchanged" is made for items whose digests moved; each moved digest is stated above.

## 2. Frozen engine identity

The engine is frozen by the current `research/sealed/frozen.json` and its release emitter binaries (all measured read-only at starting HEAD `b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae`):

| Component | Identity |
|---|---|
| `research/sealed/frozen.json` | **19,495 B**, SHA-256 `15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0`, schema `sealed-engine-freeze/v2`, `engine_profile = release` |
| Freeze manifest / construction closure | `manifest_sha256 = 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`; `construction_source_count = 19`; `construction_source_closure_sha256 = e42d79bd56685cc92912bb44eb8363ea2595407ccb5b5d1d3f196f5eeedf7160`; `dependency_count = 11` |
| Active release emitter `target/release/emit` | **9,828,960 B**, SHA-256 `1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879` — verified **equal** to the `engine_binaries` entry in `frozen.json` (bytes and SHA-256 match) |
| Active release emitter `target/release/emit_x86` | **9,615,824 B**, SHA-256 `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` — verified **equal** to the `engine_binaries` entry in `frozen.json` (bytes and SHA-256 match) |
| Bridge sources | `tools/bridge_fwd_mont.ml` SHA-256 `8332f36766b48aa4bcacf800fdb09bfa7637f7f823b4139a4290002c90784a6b`; `tools/bridge_cmul.ml` SHA-256 `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81` (bound by the `frozen.json` closure; `bridge_fwd_mont.ml` changed vs T11.151.5) |
| Freeze verification | `target/debug/freeze_sealed_engine --verify` → `freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json`, rc=0 (run at this preparation; `freeze_verify.txt`) |
| Freeze provenance (honest) | `research/sealed/frozen.json` last written at git commit `b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae` (2027-01-02T14:27:12Z, "T11.151.9: official evaluator OK for arm tomont_p256 and ledger ripple"); unchanged at starting HEAD `b68cd9f5b2f88d6b5e3b079c7ec2e7a58735afae` (`git status --porcelain` empty for `frozen.json`, `target/release/emit`, `target/release/emit_x86`). The `frozen.json` document itself carries no `freeze_written_commit` / `generated_at_utc` value (`null`), so the provenance is the git commit that last wrote it, recorded honestly. |

**Fresh-freeze rule.** Any engine change before execution — rebuilding or replacing `emit`/`emit_x86`, editing loaded construction sources, bridges, inference configuration or environment defaults, or changing any freeze-bound identity under decision 0044 — invalidates this identity. It requires a fresh freeze and a **new** preregistration; it is forbidden to run this batch against a changed engine, to refreeze after seeing a result, or to tune the engine between targets.

## 3. Unchanged resource conditions, caps and timeouts

No new cap or timeout is invented here. The unchanged standard conditions are those recorded in `research/sealed/frozen.json` `resource_conditions` (SHA-256 `15625fbf…`) and the cited policy decisions:

- **Memory caps (default heavy cap):** `proof_memory_cap_default = 16G`, `capture_emitted_memory_cap_default = 16G`, `cargo_memory_cap_default = 16G`, per `research/decisions/0010-raised-memory-cap-16gb.md` (SHA-256 `396fa9f0af61a022802dd70ab99a73ab134f9057486dfd06fc92919e3b1ffec5`) and `AGENTS.md` §7a (SHA-256 `4d030db795bcae9f6cff7a24680492b7c6ffcf4d1b020e47e69f90b99288f874`). The 3× available-memory preflight remains: a 16G run requires at least 48 GiB available; a preflight refusal is a recorded result, not a reason to lower the cap or retry without a new owner-authorised preregistration.
- **Timeouts:** `proof_capture_timeout_default_s = 1800`, `capture_emitted_timeout_default_s = 2400`, `cargo_timeout_default_s = 1200`, per `frozen.json` `resource_conditions`.
- **Cap-enforcement sources (pinned in `frozen.json`):** `tools/cap.sh` (28,878 B, SHA-256 `d3e0a26f92a0a71ed40af6a9a062cbc93cf5e46fd8a23bf450b4f9842ac09cc1`), `tools/cap_cargo.sh` (2,965 B, SHA-256 `c775ca7be6206dd092fbc98ab4910ad9f5a865c27ca80b505a89250ef9cc51ae`), `tools/cap_cargo_direct.sh` (2,149 B, SHA-256 `4770407ea1ada30c22a6cc42a75c8d5ac23c83bb6171493ec734f612789a819f`), `tools/capture_emitted.sh` (17,853 B, SHA-256 `444ba8652f5e72a5775ec8639351ff6a453b0d84d4549224c818101edb36dd28`), `tools/sealed_capture.sh` (37,110 B, SHA-256 `ab25daa1cf79d1b709b3ce0b6d783782e73b11f2946e5d4a9e16546ec8b669f0`). `tools/cap.sh` provides the single heavy-session lock, group TERM/KILL timeout and cap enforcement.
- **Serialisation / parallelism:** `single_heavy_session_lock = true`, `cargo_build_jobs = 1`, `rust_test_threads = 1`, `worker_policy = sequential_one_heavy_session`; no two heavy runs or proof builds at once (`AGENTS.md` §7a).
- **Memory accounting and caps:** decisions `0026` (cgroup-only memory enforcement; SHA-256 `bc03ab2d1a953d8f6d101a02e43a1e272fe3c6e1c1d081e688af52ed1c2ff8df`) and `0027` (`19c6a2a5fb6af5198d2f56b731f465f9a6d5b816acecd54b997faf00289634cc`); `0037` existing-host exclusive-budget continuation protocol (`0e6ebcaff27d7e5769e960c2ea4d8b6353dda01e958a311b7041f5a0e879caaf`). A cap that fires is recorded as `capped` with the limit; it is not silently retried.
- **Attempt budget:** `research/decisions/0019-kernel-attempt-budget-and-information-logging.md` (SHA-256 `74deb91a86861b8c22a4233b7e6b6aaedd37dc2116686181f40513f85199af2c`) and `research/sealed/attempt-budget-protocol.json` (`kernel-attempt-budget-v1`, SHA-256 `62b868c00ce28724e2fc14b743480e9b0397d348864d62f6c9dddac6e306b898`); plus decision `0018` (`2469026f6553a13197f20197e33d82e305e1f5d38d44691bfdc0408b6a80f815`).
- **Admission evidence and evaluator isolation:** decisions `0042` (locked proof tree not consulted; SHA-256 `1b9b11939102de08fe5c66ea65c7d65220c318a1e0be4e485f06568917455005`), `0043` (isolated official evaluator exception; `ff474e8f73b1723897eb0f82e5d8eea5191ff8e38d6d7944bd2e61df16c29c6b`), `0058` (post-spend admission transition; `8302c7612b4d0da626f7793bbe91fca5641306faa1db30634ee326d693f13288`). Delegated work runs under `tools/python_free_launch.sh`; publication and the official evaluator run only in the supervising process with owner authorisation. This preparation invokes no evaluator and no `admit_candidates`.
- **Freeze binding:** decision `0044` (freeze binds loaded construction sources and config; SHA-256 `46996aebc4d3d19e3cb5c798d8729038ab9614054ec27dd530698ce85e73e233`).
- **Evidence size:** every committed evidence blob must be below 8,388,608 bytes (`AGENTS.md` §7b).

Host preflight (`free -g`, MemAvailable and the 3× rule) is required before any future heavy run; it is not performed as part of the metadata-only target preparation (only the recorded preflight of the read-only validation commands, available memory 73 GiB at 2G cap, ≥ 3×2G).

## 4. Corrected deterministic attempt, retry and stopping rules

These rules are carried forward unchanged from T11.151.5 §4; they adopt the corrected attempt/retry/stopping policy required by T11.144.4 and reuse the exact registered `X86_MK_CORE_EXEC_RULE` structural retry wording/signature from the T11.139 receipts; no new rule is invented.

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
  --preregistration research/preregistrations/t11_151_10_14_target_heldout_preregistration.json
# expected and observed: {"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]} rc=0
```

**Guard mode.** Execution (only after explicit owner authorisation and an orchestrator-owned clean commit) uses the native sealed guard mode: `target/release/guard` with a sealed manifest declaring the permitted batch ids/objects; unlisted held-out ids/objects, sealed proof files and moved tools are refused; `develop` mode is not used; `CAP_GUARD_OVERRIDE` is never used.

**Manifest bindings.** The freeze identity is bound by `research/sealed/frozen.json` (SHA-256 `15625fbf…`) and its `engine_binaries` (release `emit` `1f48f29a…`, `emit_x86` `bbc2eae1…`) plus the 19-source closure `e42d79bd…` and bridge digests in §2. The per-batch guard manifest (`$GUARD_MANIFEST`), sealed harness manifest (`$HARNESS_MANIFEST_JAIL`), freeze attestation (`$FREEZE_ATTESTATION`), and the per-target object/query/expected-statement bindings are **not created, read or fabricated in this preparation**: they are `pending_orchestrator` and must be prepared and committed by the orchestrator after owner authorisation in a clean finalisation commit before any preflight or execution. No protected object/query identity is guessed here; the sealed capture derives the expected conclusion digest in-capture from the statement under the prepared sealed-manifest binding (as in T11.139).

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
  --preregistration research/preregistrations/t11_151_10_14_target_heldout_preregistration.json \
  --manifest "$HARNESS_MANIFEST_JAIL" \
  --guards "$GUARD_MANIFEST" \
  --freeze research/sealed/frozen.json \
  --receipts-at "$CLEAN_COMMIT" \
  --stamp "$WORKDIR/preflight-stamp.json" \
  --spent-manifest research/axis-a/sealed-reserve-spent.json

# 3. native plan-only route gate with required attempt budget (light stage)
tools/cap.sh --timeout 180 2G -- target/debug/sealed_spend_gate \
  --preregistration research/preregistrations/t11_151_10_14_target_heldout_preregistration.json \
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

# 8. evidence save under research/receipts/t11_151_10_spend/<target>/ (each < 8,388,608 bytes)
```

**Attempt-budget enforcement.** `attempt_budget validate-preregistration` validates the preregistered `attempt_budget` (`max_attempts = 1`) before launch; `sealed_spend_gate --require-attempt-budget` enforces it on the preregistration; the cold capture records the bounded attempt ledger with the `attempt_budget` field and bounded `failure_information` (`failure_class`, `message_sha256`, `message_bytes`, `message_lines`, `message_truncated`, caps 4,096 bytes / 64 lines) for any failed attempt; reports show closes alongside attempts and never allow an ad-hoc budget increase. The single registered x86 structural retry is recorded as attempt 2 `automatic_retry` with `hand_choice` false (as in the T11.139 ledger: `attempts=2 final=2 outcome=checked hand_choice_count=0`).

## 5. Historical-isolation limitation, exact T11.142.4 classifications and scoring

**Explicit limitation (identical to T11.143.5 and T11.151.5).** These 14 targets are **clean-by-record**, not proven continuously isolated. Clean-by-record means a positive record-based finding: the default held-out marker in `src/tools/guard.rs` (`DEFAULT_HELD_OUT`), T11.138 baseline and frozen guard refusals (14/14; rc=1, 0 B), T11.139 transfer-attempt guard refusals for the 5 affected targets, an empty proof-consultation log, no committed record of target-content use, and membership in no exposure/spend/evaluation ledger. It is **not** a claim of continuous historical isolation:

- historical access records are incomplete;
- guard protection is API-entry-point-level, not arbitrary-filesystem-level;
- the proof root lock and consultation log postdate earlier work;
- a guard refusal is not exposure, but absence of an exposure record is also not proof of non-exposure;
- `historical_isolation_proven = 0` for every one of the 14 rows; under a strict continuous-isolation definition all 14 remain unresolved and the owner must decide acceptability.

**Exact T11.142.4 classification vector (verified identical for all 14 rows of `clean_by_record_14.tsv`):**

- `coverage_status = unsupported` (and still `unsupported` in current `coverage.csv`, §1.2)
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

**Separate official-evaluator outcomes.** The official evaluator is an external judge (decision 0043) and runs only in the supervising process with owner authorisation; its outcomes (`OK`/non-`OK`) are reported separately per target, never merged into the primary kernel `CheckedVerdict` score, with receipts. No official evaluator run is performed in this preparation. The accepted regression corpus remains read-only (`AGENTS.md` §13.5 records 279 accepted rows; the current official coverage ledger records 293 official_accepted rows); no `admit_candidates` run is authorised or performed.

## 6. Publication of every outcome and protected-population separation

- **Publish every outcome.** Every one of the 14 outcomes — including checked acceptances, refusals, unsupported/deferred routes, adjudicator rejections, timeouts, cap hits, process failures, resource exhaustion, non-checked verdicts and not-attempted/stopped targets — must be published with actual command output and receipted claims, alongside positive results, in fixed batch order. No negative result is omitted or reframed. Attempts and closes are shown together per decision 0019. No hand-typed numbers; each claim carries a receipt under `research/receipts/`. Primary score and separate official-evaluator outcomes are reported distinctly (§5).
- **No engine modification or tuning between targets** (see §2, §4.6).
- **Separate protected population preservation.** The active sealed reserve (31 tasks; `sealed-reserve.json` SHA-256 `8f82dd71…`, size 7,158 B), the spent manifest (9 spent ids; SHA-256 `c6d65b63…`, size 11,538 B), the empty proof-consultation log (`e3b0c442…`, 0 lines), the 3 excluded active-reserve targets and all development-exposure records remain untouched and separate. The accepted regression corpus remains a read-only regression corpus (`AGENTS.md` §13.5 records 279 accepted rows; the current official coverage ledger records 293 official_accepted rows). Development, regression and blind populations remain distinct (`AGENTS.md` §13.5); this batch is a candidate held-out generalisation population and must not be merged with the sealed reserve or the development/regression corpora. No sealed spend, reserve edit, spent-manifest edit or proof consultation is authorised by this preparation.
- **Prohibited-access statement.** No protected target was opened, read, listed, decoded, disassembled, hashed, emitted, captured, executed or probed by this preparation; no protected object, query or proof was touched; no file under protected target locations was accessed; only committed receipts/manifests, `coverage.csv`, `frozen.json`, canonical coverage-state files, public modulus metadata, bridge source digests, decision records and policy files were read.
- **No-spend statement.** No sealed reserve spend, reserve edit, spent-manifest edit, proof consultation, official evaluation, `admit_candidates` run, emission, kernel capture or target execution occurred. `reserve_spend = false`, `protected_probe_performed = false`.
- **No Python statement.** No Python interpreter or `.py` file was invoked or edited in this preparation. `python_invoked = false`.

## 7. Rehearsal evidence at this freeze and validation on permitted controls

- **Plan-only entry-point rehearsal records** in `research/receipts/t11_118_18-entrypoint-rehearsal.json` (4,259 B, SHA-256 `9b93236e819251afcd75676e9e3010dfb575b46b8241051a5b70bbe6d2d29948`) carry the current frozen digest `15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0` and the current release `emit` digest `1f48f29a2cddd9b71e005ae2dc541b8dedd20c2882d6d79d78777f9264288879` in **both** records (`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` and `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT`), each `returncode = 0`, `observed_route = expected_route = forward-mont`, `protected_target_probed = false`, `reserve_spend_applied = false`, `answer_written = false`. Both records are permitted development-corpus plan-only rehearsals; the protected 14 targets were not probed. No re-run of `reserve_entrypoint_reachability rehearse` was needed or performed. (Measurement: `research/receipts/t11_151_10_measurements/rehearsal_evidence.txt`.)
- **Clean full test suite log**: `research/receipts/t11_151_9_measurements/full_suite_clean.log.gz` (115,470 B, SHA-256 `e52baed2055babcad64f0d9fd4ef7ca4e450c5fd23ccf88fba623321bf4bf949`); summing its 584 `test result:` lines gives `passed_sum=4820 failed_sum=0 ignored_sum=9` (`clean_suite_summary.txt`). This is the newest clean full-suite evidence at this HEAD; the previous T11.151.5 reference (`t11_151_4_measurements/full_suite_clean.log.gz`, 115,428 B, `8cab85f3…`) recorded the same totals.
- **No new Rust test run was performed in this metadata-only revision.** The T11.151.5 validation on permitted development controls (six named safe Rust tests, 63 passed, 0 failed, 0 ignored, rc=0; `research/receipts/t11_151_5_measurements/rust_tests_guard_attempt_adjudication.out`, 73,941 B, SHA-256 `fd9ee4be3f1ecffb3353be356cb7c612dcbd7e6f5f078f63ee6baefde27ec1b8`) and the T11.151.9 clean full-suite log above stand as the cited validation evidence. No test was modified; no protected target was accessed.
- **Freeze verification:** `target/debug/freeze_sealed_engine --verify` returned `freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json`, rc=0 (`freeze_verify.txt`).
- **Preregistration budget validation:** `target/debug/attempt_budget validate-preregistration --preregistration research/preregistrations/t11_151_10_14_target_heldout_preregistration.json` returns `{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}` rc=0 (`attempt_budget_validation.txt`; see receipt).
- **Read-only metadata regeneration report:** `target/debug/evidence_dimensions --historical-audit --out /tmp/t11_151_10_evidence_dimensions.csv --evidence-keys-out /tmp/t11_151_10_evidence_keys.csv` (writes only under `/tmp`) reported `rows 293`, `currently_admissible: yes=272 no=21 unknown=0`, `independently_constructed: yes=0 no=65 unknown=228`, `currently_reproducible: yes=145 no=148 unknown=0`, `construction_records 21 invalid 0`, `observation_denominator 260 admitted, 33 refused, of 293 (benchmark 260/293, extra 0/0)` (`evidence_dimensions_historical_report.txt`). No file under `research/axis-a/` was modified (`git status --porcelain` empty).

## 8. Preparation compliance and receipt pointers

- No target was opened, read, decoded, disassembled, hashed, emitted, captured, executed or probed. No protected object, query or proof was touched. No evaluator, kernel capture, emitter target run, `admit_candidates` run or sealed spend occurred. Only read-only native checks and lints were run; the clean full-suite evidence of T11.151.9 is cited.
- No Python interpreter or `.py` file was invoked or edited; repository publication is handled by the orchestrator.
- The human-readable preregistration is `research/preregistrations/t11_151_10_14_target_heldout_preregistration.md`; its byte-identical machine-readable JSON companion (whose top-level `markdown` field contains this text) is `research/preregistrations/t11_151_10_14_target_heldout_preregistration.json`.
- Exact preparation commands and actual outputs are recorded in `research/receipts/t11_151_10_superseding_14_target_preregistration.md`. Measurement files under `research/receipts/t11_151_10_measurements/` include `clean_by_record_14.tsv`, `clean_by_record_14_ids.txt`, `expected_14_ids.txt`, `membership_diff.txt`, `rows_vs_t11_143_5_diff.txt`, `rows_vs_t11_151_5_diff.txt`, `coverage_id_patterns.txt`, `coverage_rows.txt`, `coverage_match_counts.tsv`, `coverage_status_histogram.txt`, `coverage_sources_sha256.txt`, `coverage_state.txt`, `evidence_dimensions_historical_report.txt`, `excluded_3_coverage_status.txt`, `boundary_state.txt`, `engine_identity.txt`, `frozen_sources_diff_vs_t11_151_5.txt`, `reserve_membership_check.txt`, `freeze_verify.txt`, `rehearsal_evidence.txt`, `clean_suite_summary.txt`, `attempt_budget_validation.txt`, `source_sha256.txt`, `output_sha256.txt`, `two_file_layout_check.txt`, `preregistration_machine_fields.json`, `preregistration_markdown_body.md`, `extracted_markdown_check.md`, `markdown_roundtrip_diff.txt`.
- **Stop condition:** this preparation is complete on reporting; **STOP and await explicit owner authorisation** before any protected execution, preflight, emission, capture, official evaluation or sealed spend.
