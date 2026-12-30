# T11.143.5 — Fixed-batch held-out generalisation preregistration: 14 clean-by-record CMUL/TOMONT targets

- **Date (Coordinated Universal Time, UTC):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / starting HEAD:** `staging`, `a37f44d4127686e39ba2f54270e68cb60bec0566`; no commit, push, branch change or tag was made (git is owned by the orchestrator).
- **Status:** **prepared, NOT authorised/executed** (`status = prepared_not_authorised_not_executed`). This document is a prepared preregistration artifact only. No preflight, target selection execution, emission, capture, official evaluation or sealed spend was performed. `owner_authorization.required = true`, `owner_authorization.granted = false`, `reserve_spend = false`, `protected_probe_performed = false`, `python_invoked = false`.
- **Write set:** this file, `research/receipts/t11_143_5_preregistration_preparation.md`, and `research/receipts/t11_143_5_measurements/**` (every file below 8,388,608 bytes). No `TODO.md`, `README.md`, `CHANGELOG.md`, source, test, coverage, ledger, reserve, spent manifest, protected evidence or other receipt was edited. The two pre-existing untracked files (`Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were not read or modified.
- **Language/resource discipline:** metadata-only preparation using light `sh`/`awk`/`jq`/`rg`/`sha256sum`/`git` commands only; no Python interpreter or `.py` file was invoked or edited; no build, test, proof, kernel capture, emitter, evaluator or target probe was run; no heavy command or memory cap was needed.
- **Placement:** this preregistration is deliberately outside `research/sealed/` so the sealed spend machinery cannot treat it as an active spend. It is a preparation artifact awaiting explicit owner authorisation.

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; SHA-256 means Secure Hash Algorithm 256-bit; TSV means tab-separated values; x86 means the Intel x86-64 instruction set family.

## 0. Status and stop for owner authorisation

**STOP for explicit owner authorisation before any preflight, target selection execution, emission, capture, official evaluation or sealed spend.**

This is a prepared, NOT authorised/executed preregistration. It selects no target for execution now, spends no reserve, writes nothing under `research/sealed/`, and makes no claim of measured capability. The owner must first decide whether the 14 clean-by-record targets are acceptable under the intended exposure policy, given (a) the explicit historical-isolation limitation in §7 and (b) the 3 excluded development-exposed active-reserve targets listed in §1.4. Any execution requires a separate owner authorisation and an orchestrator-owned clean commit; no target may be opened, decoded, disassembled, emitted, captured, executed, probed or spent before that authorisation.

## 1. Source audit, exact membership and boundary preservation

### 1.1 Source audit and classification artifacts (read-only)

| Artifact | Bytes / rows | SHA-256 | Note |
|---|---:|---|---|
| `research/receipts/t11_142_4_protected_population_audit_17.md` | 26,167 B | `9085d110efa7d40ded589a614eb05f0741c58166d6d3fd84c1a9885894264eb4` | source audit receipt (T11.142.4) |
| `research/receipts/t11_142_4_measurements/classification_17.tsv` | 14,446 B, 17 rows + header, 22 columns | `b07dbbd470a1011f53d75f82d139b4eae5adcf5da402417de403c7e378ff93a3` | exact 17-row classification; digest matches the audit's `output_sha256.txt` entry |
| `research/receipts/t11_142_4_measurements/clean_by_record_14.tsv` (extracted here) | 15 lines (header + 14 rows) | `71a9dad5f763958664fa31d042fafae698c84c12801195baae2648de09754f8c` | exact header + 14 clean-by-record rows copied verbatim from `classification_17.tsv` |
| `research/receipts/t11_143_5_measurements/clean_by_record_14_ids.txt` | 14 ids | `6c570d4d6014ccd9763e613b4dcf22685beed7ba6687acf1f70909e88da5b72f` | sorted-order membership list extracted from `classification_17.tsv` |
| `research/receipts/t11_143_5_measurements/membership_diff.txt` | 0 B | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | `diff -u` between the required 14-id list and the `clean_by_record=1` extraction: rc=0, empty |

**Membership verification.** Filtering `classification_17.tsv` by its `clean_by_record` column (`=1`) yields exactly **14** rows. The filtered id list is byte-identical in order to the required 14-target list (empty `diff`, rc=0). Missing = 0, substituted = 0. All 14 rows have `clean_by_record=1`, `guard_refused=1`, `active_reserve=0`, `spent_set=0`, `development_exposed=0`, `proof_exposed=0`, `previously_evaluated=0`, `unknown=0`, `historical_isolation_proven=0`.

### 1.2 Coverage status at preparation (read-only)

- `research/axis-a/coverage.csv` at preparation: 111,021 B, SHA-256 `fdc493e6fea76ef45158550d60781093be2334d427c7cb09a8a992357da56609`.
- Each of the 14 exact ids matches **exactly one** row in the current `coverage.csv` (14 matches, 0 missing, 0 duplicate), and every matched row has `status = "unsupported"`. No matched row is `official_accepted` or `superseded`.
- Exact matched rows are stored in `research/receipts/t11_143_5_measurements/coverage_rows.txt` (14 lines, SHA-256 `a177544ea8008f68412f717229d6a19ffda50a7694ca0170490b136a8a639b61`); status distribution is 14 × `"unsupported"`.
- **Honest provenance difference:** the T11.142.4 audit's `source_sha256.txt` records the then-current `coverage.csv` digest `0cbebbf2f67722227df297587e0714b644adc76f90348820b59bb0b85d37c797`. Since that audit, commit `c179792187cfcc3f4f0e3ad76ddb859156cba49c` (2026-12-30T11:38:57Z, "add tomont_p384 ledger row and reconcile evidence ripple") changed `coverage.csv` by 1 line; the 14 targets and their `unsupported` status are unchanged in the current file (SHA-256 `fdc493e6…`). This is recorded rather than conflated.

### 1.3 Exact 14-target batch (fixed order)

The batch is fixed to these 14 task ids in this order. Architecture, split family and coverage family are quoted from `classification_17.tsv` / `coverage.csv`. The modulus symbol/expression is quoted from the committed public metadata file `research/axis-a/public-modulus-definitions.json` (SHA-256 `016388453bfac2488e399c1ec33c9e71f2469f337533e18de330ce13164c12a3`); the `_alt` suffix is the alternative implementation family label in `coverage.csv` for the same curve/modulus family.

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

In T11.142.4 these three have `active_reserve=1`, `clean_by_record=0`, `development_exposed=1`, `development_exposure_kind=public_query_contract_and_private_witness_development`, and (for `x86.bignum_cmul_p384`) a recorded non-guard plan-gate attempt. They were not selected, substituted, opened, emitted, captured, executed, probed or spent by this preparation, and no reserve/spent/exposure record was modified.

### 1.5 Preserved protected boundaries (re-measured at preparation)

| Boundary | Size / count | SHA-256 / digest | State |
|---|---:|---|---|
| `research/axis-a/sealed-reserve.json` | 7,158 B, 31 tasks (`size=31`, `n=31`) | `8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3`; sorted task-list hash (`jq -r '.tasks \| sort \| .[]' \| sha256sum`) `1f95f310170508428b84eb3e6b09dab1947a158174d9857f25b5a9f46e7e0197` | untouched |
| `research/axis-a/sealed-reserve-spent.json` | 11,538 B, 9 spent ids (`n=9`) | `c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431` | untouched |
| `research/axis-a/proof-consultations.jsonl` | 0 lines | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` (empty-file digest) | untouched |
| `research/sealed/frozen.json` | 18,085 B | `0f3eed118c8914b2b0e7613363042c564a72bb8c7a3609216b7e5cd8285be53e` | untouched |
| `research/axis-a/coverage.csv` | 111,021 B | `fdc493e6fea76ef45158550d60781093be2334d427c7cb09a8a992357da56609` | untouched, read-only |

`git status --porcelain` for `research/sealed/frozen.json`, `research/axis-a/coverage.csv`, `research/axis-a/sealed-reserve.json`, `research/axis-a/sealed-reserve-spent.json` and `research/axis-a/proof-consultations.jsonl` is empty. No protected target file, object, query or proof was opened, read, listed, decoded, disassembled, hashed, emitted, captured or executed.

## 2. Frozen engine identity

The engine is frozen by the current `research/sealed/frozen.json` and its release emitter binaries (all read-only):

| Component | Identity |
|---|---|
| `research/sealed/frozen.json` | 18,085 B, SHA-256 `0f3eed118c8914b2b0e7613363042c564a72bb8c7a3609216b7e5cd8285be53e`, schema `sealed-engine-freeze/v2`, `engine_profile = release` |
| Freeze manifest / construction closure | `manifest_sha256 = 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`; `construction_source_count = 19`; `construction_source_closure_sha256 = a3041f0052b224a6e8bbdd2abd226a6a2b8c8538cd002afdb41b2f917d2f381f`; `dependency_count = 11` |
| Active release emitter `target/release/emit` | 9,474,824 B, SHA-256 `8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75` (matches `frozen.json` `engine_binaries`) |
| Active release emitter `target/release/emit_x86` | 9,615,824 B, SHA-256 `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f` (matches `frozen.json` `engine_binaries`) |
| Freeze provenance | `research/sealed/frozen.json` last written at commit `faa50979a2460fc5e76ddf5dbf7629edbd9861d8` (2026-12-30T16:35:54Z); unchanged at starting HEAD `a37f44d4127686e39ba2f54270e68cb60bec0566` |

**Fresh-freeze rule.** Any engine change before execution — rebuilding or replacing `emit`/`emit_x86`, editing loaded construction sources, bridges, inference configuration or environment defaults, or changing any freeze-bound identity under decision 0044 — invalidates this identity. It requires a fresh freeze and a **new** preregistration; it is forbidden to run this batch against a changed engine, to refreeze after seeing a result, or to tune the engine between targets.

## 3. Unchanged resource conditions, caps and timeouts

No new cap or timeout is invented here. The unchanged standard conditions are those recorded in `research/sealed/frozen.json` (`resource_conditions`; SHA-256 `0f3eed11…`) and the cited policy decisions:

- **Memory caps (default heavy cap):** `proof_memory_cap_default = 16G`, `capture_emitted_memory_cap_default = 16G`, `cargo_memory_cap_default = 16G`, per `research/decisions/0010-raised-memory-cap-16gb.md` (SHA-256 `396fa9f0af61a022802dd70ab99a73ab134f9057486dfd06fc92919e3b1ffec5`) and `AGENTS.md` §7a (SHA-256 `4d030db795bcae9f6cff7a24680492b7c6ffcf4d1b020e47e69f90b99288f874`). The 3× available-memory preflight remains: a 16G run requires at least 48 GiB available; a preflight refusal is a recorded result, not a reason to lower the cap or retry without a new owner-authorised preregistration.
- **Timeouts:** `proof_capture_timeout_default_s = 1800`, `capture_emitted_timeout_default_s = 2400`, `cargo_timeout_default_s = 1200`, per `frozen.json` `resource_conditions`. `tools/cap.sh` (`d3e0a26f92a0a71ed40af6a9a062cbc93cf5e46fd8a23bf450b4f9842ac09cc1`, as pinned in `frozen.json`) provides the single heavy-session lock, group TERM/KILL timeout and cap enforcement.
- **Serialisation / parallelism:** `single_heavy_session_lock = true`, `cargo_build_jobs = 1`, `rust_test_threads = 1`, `worker_policy = sequential_one_heavy_session`; no two heavy runs or proof builds at once (`AGENTS.md` §7a).
- **Memory accounting and caps:** decisions `0026` (cgroup-only memory enforcement; SHA-256 `bc03ab2d1a953d8f6d101a02e43a1e272fe3c6e1c1d081e688af52ed1c2ff8df`) and `0027` (`19c6a2a5fb6af5198d2f56b731f465f9a6d5b816acecd54b997faf00289634cc`). A cap that fires is recorded as `capped` with the limit; it is not silently retried.
- **Attempt budget:** `research/decisions/0019-kernel-attempt-budget-and-information-logging.md` (SHA-256 `74deb91a86861b8c22a4233b7e6b6aaedd37dc2116686181f40513f85199af2c`) and `research/sealed/attempt-budget-protocol.json` (`kernel-attempt-budget-v1`, SHA-256 `62b868c00ce28724e2fc14b743480e9b0397d348864d62f6c9dddac6e306b898`).
- **Evaluator isolation:** decision `0043` (isolated official evaluator Python exception; SHA-256 `ff474e8f73b1723897eb0f82e5d8eea5191ff8e38d6d7944bd2e61df16c29c6b`). Delegated work runs under `tools/python_free_launch.sh`; publication and the official evaluator run only in the supervising process with owner authorisation. This preparation invokes no evaluator.
- **Freeze binding:** decision `0044` (freeze binds loaded construction sources and config; SHA-256 `46996aebc4d3d19e3cb5c798d8729038ab9614054ec27dd530698ce85e73e233`).
- **Evidence size:** every committed evidence blob must be below 8,388,608 bytes (`AGENTS.md` §7b).

Host preflight (`free -g`, MemAvailable and the 3× rule) is required before any future heavy run; it is not performed in this metadata-only preparation.

## 4. Deterministic one-attempt-per-target budget and stopping rules

- **Fixed order.** Targets are executed in the exact order 1–14 of §1.3, one at a time. No reordering, addition, removal or substitution after any result.
- **Budget.** `attempt_budget = 1` per target (`max_attempts = 1`, positive integer only, default `1`, per `kernel-attempt-budget-v1` and decision 0019). Every emission attempt, kernel capture attempt, automatic retry or manual constructor switch counts against that target's budget. Unlimited budgets and ad-hoc budget increases after results are forbidden. Exhaustion outcome is `exhausted` and stops that run.
- **One target at a time.** Each target completes (or stops as a recorded outcome) before the next begins; one heavy session at a time; no parallel targets or subagents.
- **Target-level stopping.** For each target, at most one emission attempt with the frozen release emitter and, only if an answer is emitted, at most one cold kernel capture/replay of that same target. Any outcome — checked acceptance, guard refusal, unsupported/deferred route or emission refusal, adjudicator rejection, non-checked verdict, timeout, memory cap, process failure or resource exhaustion — is the recorded result for that target. It is not retried. No modified or target-specific constructor/routing is produced after seeing the result.
- **Batch-level safety stop.** If freeze verification, guard attestation or preflight fails; if host memory preflight denies the required 3× headroom; or if a cap, timeout, group kill, OOM or resource exhaustion occurs, stop the whole batch immediately and record the remaining targets as **not attempted (stopped for infrastructure/resource reason)** — distinct from a target refusal. Do not lower the cap, retry the target, or continue without a fresh owner-authorised preregistration.
- **No modification or tuning between targets.** No engine rebuild, refreeze, source/config edit, environment tuning, bridge change, constructor switch or target-specific shortcut is permitted between targets or after any outcome. Any such need stops the batch and requires a fresh freeze and new preregistration.

## 5. Historical-isolation limitation and exact T11.142.4 classifications

**Explicit limitation.** These 14 targets are **clean-by-record**, not proven continuously isolated. Clean-by-record means a positive record-based finding: the default held-out marker in `src/tools/guard.rs` (`DEFAULT_HELD_OUT`), T11.138 baseline and frozen guard refusals (14/14; rc=1, 0 B), T11.139 transfer-attempt guard refusals for the 5 affected targets, an empty proof-consultation log, no committed record of target-content use, and membership in no exposure/spend/evaluation ledger. It is **not** a claim of continuous historical isolation:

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

## 6. Publication of every outcome and protected-population separation

- **Publish every outcome.** Every one of the 14 outcomes — including refusals, unsupported/deferred routes, adjudicator rejections, timeouts, cap hits, process failures, resource exhaustion, non-checked verdicts and not-attempted/stopped targets — must be published with actual command output and receipted claims, alongside positive results, in fixed batch order. No negative result is omitted or reframed. Attempts and closes are shown together per decision 0019. No hand-typed numbers; each claim carries a receipt under `research/receipts/`.
- **No engine modification or tuning between targets** (see §2 and §4).
- **Separate protected population preservation.** The active sealed reserve (31 tasks; `sealed-reserve.json` SHA-256 `8f82dd71…`, size 7,158 B), the spent manifest (9 spent ids; SHA-256 `c6d65b63…`, size 11,538 B), the empty proof-consultation log (`e3b0c442…`, 0 lines), the 3 excluded active-reserve targets and all development-exposure records remain untouched and separate. The 279 accepted regression rows remain a read-only regression corpus. Development, regression and blind populations remain distinct (`AGENTS.md` §13.5); this batch is a candidate held-out generalisation population and must not be merged with the sealed reserve or the development/regression corpora. No sealed spend, reserve edit, spent-manifest edit or proof consultation is authorised by this preparation.

## 7. Preparation compliance and receipt pointers

- No target was opened, read, decoded, disassembled, hashed, emitted, captured, executed or probed. No protected object, query or proof was touched. No evaluator, kernel capture, emitter target run or sealed spend occurred.
- No Python interpreter or `.py` file was invoked or edited; no build/test was run; no commit/push/branch change was made.
- Exact preparation commands and actual outputs are recorded in `research/receipts/t11_143_5_preregistration_preparation.md`. Measurement files under `research/receipts/t11_143_5_measurements/` include `clean_by_record_14.tsv`, `clean_by_record_14_ids.txt`, `expected_14_ids.txt`, `membership_diff.txt`, `coverage_id_patterns.txt`, `coverage_rows.txt`, `boundary_state.txt`, `engine_identity.txt`, `source_sha256.txt` and `output_sha256.txt`.
- **Stop condition:** this preparation is complete on reporting; **STOP and await explicit owner authorisation** before any execution, preflight, emission, capture, official evaluation or sealed spend.
