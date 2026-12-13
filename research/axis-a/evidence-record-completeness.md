# Evidence-record completeness audit of the accepted evidence table (T11.91.8)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` (not switched).
- **Tool:** `tools/dependency_closure.py` (stdlib plus the project's existing `tools/evidence_dimensions.py`; no admission logic is reimplemented).
- **Metric:** **evidence-record completeness** (renamed from *dependency closure* by T11.91.8).
- **Output tables:** `research/axis-a/evidence-record-completeness.csv`, `.json` and this report.

## 1. What this metric establishes, and what it does not

It checks the recorded component presence and internal consistency:

- that every recorded component is present as a 64-hex digest, or is a named gap with the reason the authoritative table records.
- that each row's own recorded cells are internally consistent (the admission conjunction, the canonical dependency digest, and the recomputed K_proof/K_construction/K_observation).

It does **not** establish:

- replay of every theorem.
- verification of every referenced artifact.
- logical dependency closure.

A `closed` component is a recorded digest. It is not a re-executed theorem, a re-hashed artifact or a logical dependency claim.

## 2. Inputs and component source

The authoritative table is `research/axis-a/evidence-dimensions.csv` (260 accepted rows). The per-row component values are the same task's row in `research/axis-a/evidence-keys.csv`. Nothing is borrowed from a sibling row or a different table.

| completeness component | source column in `evidence-keys.csv` |
|---|---|
| `task` | `task` (row identity) |
| `artifact` | `artifact` |
| `statement` | `statement` |
| `certificate` | `certificate` |
| `semantics` | `semantics` |
| `dependencies` | `dependencies` |
| `target_manifest` | `target_manifest` |
| `kernel` | `kernel` |
| `engine` | `engine` |
| `configuration` | `configuration` |
| `ledger` | `ledger` |
| `observation` | `observation_sha256` |
| `transcript` | `transcript_sha256` |
| `verdict` | `verdict` |
| `proof_key` | `proof_key` |
| `construction_key` | `construction_key` |
| `observation_key` | `observation_key` |

## 3. Rule

A component is **closed** when the row records a 64-hex digest. It is a **named gap** when the row records `unknown`, `unavailable` or nothing. A gap keeps the reason the table records and is never filled from another row. Every gap is then classified from stored bytes only:

- `recoverable-from-stored-bytes` - a stored file supplies it; the file is named in the CSV `recovery_source`.
- `permanently-unrecorded` - the historical capture never recorded it and no stored bytes can supply it.
- `policy-superseded` - the certificate was superseded by a current-artifact observation (the current-emission census row and the stored emission).

## 4. Result

```
evidence_record_complete 223/260
gaps 278
gap_rows 37
class recoverable-from-stored-bytes 32
class permanently-unrecorded 231
class policy-superseded 15
```

260 tasks x 17 components = 4420 cells: 4142 closed, 278 gaps; 223 rows fully complete and 37 rows with at least one gap.

Per-component gap counts:

- `certificate 19`
- `kernel 37`
- `engine 37`
- `configuration 37`
- `transcript 37`
- `proof_key 37`
- `construction_key 37`
- `observation_key 37`

## 5. Per-row gap classification and action plan

Every gap row is scheduled. Batch 1 resolves the certificate policy (current emission) and then re-captures; batch 2 is re-capture only. A re-capture is a new capped sealed adjudication - the stored bytes cannot supply it - and is not performed by this audit.

| # | batch | task | gaps by class | actions |
|---|---|---|---|---|
| 1 | 1 | `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 2 | 1 | `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 3 | 1 | `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 4 | 1 | `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 5 | 1 | `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 6 | 1 | `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 7 | 1 | `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 8 | 1 | `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 9 | 1 | `arm.word_negmodinv.WORD_NEGMODINV_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 10 | 1 | `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 11 | 1 | `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 12 | 1 | `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 13 | 1 | `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 14 | 1 | `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 15 | 1 | `x86.word_negmodinv.WORD_NEGMODINV_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key; policy-superseded: certificate | accept-current-emission-certificate, re-capture-bound-observation |
| 16 | 2 | `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 17 | 2 | `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 18 | 2 | `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 19 | 2 | `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 20 | 2 | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | recoverable-from-stored-bytes: certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | fold-recoverable-components |
| 21 | 2 | `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | recoverable-from-stored-bytes: certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | fold-recoverable-components |
| 22 | 2 | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | recoverable-from-stored-bytes: certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | fold-recoverable-components |
| 23 | 2 | `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 24 | 2 | `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 25 | 2 | `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 26 | 2 | `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 27 | 2 | `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 28 | 2 | `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 29 | 2 | `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 30 | 2 | `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 31 | 2 | `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 32 | 2 | `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 33 | 2 | `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | recoverable-from-stored-bytes: certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | fold-recoverable-components |
| 34 | 2 | `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 35 | 2 | `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 36 | 2 | `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |
| 37 | 2 | `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | permanently-unrecorded: kernel, engine, configuration, transcript, proof_key, construction_key, observation_key | re-capture-bound-observation |

## 6. Certificate-substitution control (required negative control)

```
python3 tools/dependency_closure.py --substitution-control arm.bignum_add.BIGNUM_ADD_CORRECT
```

The control copies the row's evidence to a per-invocation directory under `/tmp/tekmerion-substitution-control/`, substitutes the certificate bytes and digest, updates every hash that is mechanically recomputable from the record, and runs the result through the existing `tools/evidence_dimensions.py --admit-observation` path. It is a **required** control: the test asserts `accepted=false` and that the refusal is the adjudication-event mismatch (`adjudication:answer_sha256-mismatch`), not a record-local checksum. The test skips only when `research/axis-a/observations` is absent, and the skip is loud.

## 7. Boundary

- This is an evidence audit. It changes no proof, no kernel verdict, no coverage row and no admissible-state cell.
- `evidence_record_complete 223/260` is not a regression: the gaps are the rows for which the committed table records no validated bound-observation components. The per-row gaps and their scheduled actions are listed above.
- The audit does not claim the fully complete rows are reproducible today; `currently_reproducible` is a separate, recorded dimension. It claims only that the recorded components are present and internally consistent.
- No gap is repaired by this audit. A `permanently-unrecorded` gap is reported as permanent; the scheduled re-capture is a new observation, not a back-fill.
- The substituted copy is under `/tmp`; it is never written into `research/axis-a/observations/`.

## 8. Reproduction

```
python3 tools/dependency_closure.py --audit
python3 tools/dependency_closure.py --self-test
python3 tools/dependency_closure.py --substitution-control arm.bignum_add.BIGNUM_ADD_CORRECT
python3 -m unittest tests.test_dependency_closure -v
```
