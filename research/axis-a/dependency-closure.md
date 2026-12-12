# Dependency-closure audit of the accepted evidence table (T11.86.4.5)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` (not switched).
- **Date:** 2026-12-12.
- **Tool:** `tools/dependency_closure.py` (stdlib plus the project's existing
  `tools/evidence_dimensions.py`; no admission logic is reimplemented).
- **Output table:** `research/axis-a/dependency-closure.csv`
  (`task,component,state,present,sha256,reason`).

## 1. Inputs and component source

The authoritative table is `research/axis-a/evidence-dimensions.csv` (27
columns, 256 accepted rows). The per-row component values are the same task's
row in `research/axis-a/evidence-keys.csv`. Nothing is borrowed from a sibling
row or from a different table.

| closure component | source column in `evidence-keys.csv` |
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

## 2. Closure rule

A component is **closed** when the row records a 64-hex digest. It is a **named
gap** when the row records `unknown`, `unavailable` or nothing. A gap keeps the
reason the table itself records (`evidence_key_reason`,
`construction_key_reason`, `observation_key_reason`, or
`currently_reproducible_reason`); it is never filled from another row and never
inferred from the historical audit digest.

`--audit` refuses with a non-zero exit and writes nothing on an internal
inconsistency:

- a digest that is neither 64 hex nor `unknown`/`unavailable`/empty;
- a duplicate task, or a task set that differs between the two tables;
- `currently_admissible=yes` whose recorded conjuncts
  (`valid_proof`, `dependency_closed`, `artifact_bound`, `statement_bound`) are
  not all `yes`, or whose `revoked` is not `no`;
- `currently_reproducible=yes` with no certificate;
- `currently_admissible=yes` with no certificate **and no recorded reason for the
  gap** (an unexplained absence is the inconsistency; a recorded gap is allowed
  by T11.86.4.5);
- `dependency_closed=yes` whose `dependencies` digest is not the canonical
  foundational closure (`mask [1,2,3]`, `nhyps 0`, `nfrees 0`);
- a recorded `proof_key` / `construction_key` / `observation_key` that does not
  recompute from the row's own recorded components.

## 3. Result

```
dependency_closed 223/256
gaps 246
gap_rows 33
```

- 256 tasks × 17 components = **4352** cells: **4106 closed**, **246 gaps**.
- **223 rows** have every component closed.
- **33 rows** have a gap: 18 rows with 7 gaps, 15 rows with 8 gaps.
- Per-component gap counts: `kernel 33`, `engine 33`, `configuration 33`,
  `transcript 33`, `proof_key 33`, `construction_key 33`, `observation_key 33`,
  `certificate 15`.

### Explicit per-row gap list

The 18 rows below are missing the seven bound-observation components; the 15
rows marked `+certificate` are also missing the current-emission certificate.

| task | gap components |
|---|---|
| `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `arm.word_negmodinv.WORD_NEGMODINV_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |
| `x86.word_negmodinv.WORD_NEGMODINV_CORRECT` | +certificate, kernel, engine, configuration, transcript, proof_key, construction_key, observation_key |

### The 15 admitted rows with a certificate gap

The 15 `+certificate` rows are `currently_admissible=yes` while the
current-emission certificate is `unknown`. This is **not** a silent
contradiction under the table's own policy. `reviewer-conjunction-v1`
(`tools/evidence_dimensions.py`; XCII.502) conjoins historical proof validity,
artifact binding, statement binding and dependency closure, but **not** current
reproducibility; the table records for each of these rows
`certificate-recorded-emission-mismatch:no` and a
`current-emission-sha256-mismatch:…` reason. The audit therefore records an
explicit named gap. It refuses an admitted row whose certificate is absent and
for which **no** reason is recorded, and it refuses a row that claims
`currently_reproducible=yes` with no certificate.

## 4. Certificate-substitution control (T11.86.4.4)

```
python3 tools/dependency_closure.py --substitution-control arm.bignum_add.BIGNUM_ADD_CORRECT
```

The control copies the row's evidence to a per-invocation directory under
`/tmp/tekmerion-substitution-control/` (for the recorded run,
`/tmp/tekmerion-substitution-control/arm.bignum_add.BIGNUM_ADD_CORRECT-9briazmd/`),
substitutes the certificate bytes and digest, updates every hash that is
mechanically recomputable from the record (`certificate`, `observation`,
adjudication answer field and all three keys), and runs the result through the
existing `tools/evidence_dimensions.py --admit-observation` path.

```
baseline admitted 1
original_certificate_sha256 8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
substituted_certificate_sha256 580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1
admission_exit 1
substitution_control accepted=false
refusal:
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: adjudication:answer_sha256-mismatch:event='8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14':record='580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1'
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: adjudication:answer_fed_sha256-mismatch:event='8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14':record='580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1'
```

The binding that bites is the adjudication event, not a record-local hash. The
admission path re-hashes `adjudication.path` (the captured
`capture.log.gz`), parses the `CheckedVerdict` line and the sealed manifest, and
requires both `answer_sha256` and `answer_fed` to equal the certificate
component. Those bytes still authenticate the original certificate, so a
substituted certificate is refused even when every hash stored in
`observation.json` was updated to match it. **No HOL run was performed.**

## 5. Boundary

- This is an evidence audit. It changes no proof, no kernel verdict, no coverage
  row and no admissible-state cell.
- `dependency_closed 223/256` is not a regression: the 33 gaps are the rows for
  which the committed table records no validated bound-observation components.
  T11.86.4.5 accepts either `256/256` or explicit per-row gaps; the per-row gaps
  are listed above and in `dependency-closure.csv`.
- The audit does not claim that the 223 fully closed rows are reproducible today;
  `currently_reproducible` is separate (`yes=210, no=46` in the authoritative
  table). It claims only that the recorded components are present and internally
  consistent.
- The substituted copy is under `/tmp`; it is never written into
  `research/axis-a/observations/`.

## 6. Reproduction

```
python3 tools/dependency_closure.py --audit
python3 tools/dependency_closure.py --substitution-control arm.bignum_add.BIGNUM_ADD_CORRECT
python3 -m unittest tests.test_dependency_closure -v
```
