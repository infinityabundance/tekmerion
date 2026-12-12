# XCII.532 — Dependency-closure audit and certificate-substitution binding (T11.86.4.4 / T11.86.4.5)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` (not switched).
- **Date:** 2026-12-12.
- **Scope:** audit the per-row dependency closure of the 256 advertised accepted
  artefacts and test whether a certificate substitution with every
  record-local hash recomputed is refused by the existing admission path.
- **No commit and no push.** No HOL run; no proof build.

## 1. Resource record

`free -g` before the run:

```
total        used        free      shared  buff/cache   available
Mem:             125          36          88           0           1          89
Swap:            125          42          83
```

Project volume: **71 G** available. The inputs are small tables and JSON; no
`tools/cap.sh` was needed and none was used. Available memory was far above the
4 G floor.

## 2. Files written

- `tools/dependency_closure.py`
- `tests/test_dependency_closure.py`
- `research/axis-a/dependency-closure.csv`
- `research/axis-a/dependency-closure.md`
- `research/receipts/xcii532-dependency-closure.md` (this file)

No input table, JSON, observation, `TODO.md`, `src/**`, `Cargo.*`, `.bench/**`
or `proofs/**` file was edited.

## 3. Audit

Command:

```
python3 tools/dependency_closure.py --audit
```

Verbatim output:

```
wrote research/axis-a/dependency-closure.csv
rows 256
components 17
dependency_closed 223/256
gaps 246
gap_rows 33
```

Reconciliation: 256 tasks × 17 components = **4352** cells; 4106 closed and 246
gap cells. **223** rows are fully closed; **33** rows carry at least one gap.
Per-component gaps: `kernel 33`, `engine 33`, `configuration 33`,
`transcript 33`, `proof_key 33`, `construction_key 33`, `observation_key 33`,
`certificate 15`.

### Explicit gap list

The 33 rows below are the explicit per-row gaps required by T11.86.4.5. The 15
rows marked `[+cert]` also have the certificate gap; the other 18 have exactly
the seven bound-observation-component gaps.

```
arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT            kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT             kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT             kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT             kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT       kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT          kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT       kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT          kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT  [+cert] kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT   [+cert] kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT   [+cert] kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT   [+cert] kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT   [+cert] kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT                   [+cert] kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT       [+cert] kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT                 kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT                 kernel engine configuration transcript proof_key construction_key observation_key
arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT       [+cert] kernel engine configuration transcript proof_key construction_key observation_key
arm.word_negmodinv.WORD_NEGMODINV_CORRECT                     [+cert] kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT             kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT             kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT             kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT             kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT       kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT          kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT       kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT          kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT           [+cert] kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT  [+cert] kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT   [+cert] kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT           [+cert] kernel engine configuration transcript proof_key construction_key observation_key
x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT   [+cert] kernel engine configuration transcript proof_key construction_key observation_key
x86.word_negmodinv.WORD_NEGMODINV_CORRECT                     [+cert] kernel engine configuration transcript proof_key construction_key observation_key
```

The exact per-cell rows and recorded reasons are in
`research/axis-a/dependency-closure.csv`; the per-row grouping is in
`research/axis-a/dependency-closure.md`.

### Why the 15 certificate gaps are not a refusal

The 15 `[+cert]` rows are `currently_admissible=yes` while their
current-emission `certificate` is `unknown`. Under the authoritative table's own
policy this is a named gap, not a contradiction: `reviewer-conjunction-v1`
conjoins historical proof validity, artifact binding, statement binding and
dependency closure, but **not** current reproducibility (XCII.502). Each of the
15 records `certificate-recorded-emission-mismatch:no` in
`evidence_key_reason` and a `current-emission-sha256-mismatch:…` in
`currently_reproducible_reason`. The audit refuses an admitted row whose
certificate is absent and for which no reason is recorded, and refuses a row
that claims `currently_reproducible=yes` with no certificate; it does not infer
the missing certificate from `audit_sha256` or another row.

## 4. Substitution control

Command:

```
python3 tools/dependency_closure.py --substitution-control arm.bignum_add.BIGNUM_ADD_CORRECT
```

Verbatim output:

```
substitution_control task=arm.bignum_add.BIGNUM_ADD_CORRECT
baseline admitted 1
tampered_copy /tmp/tekmerion-substitution-control/arm.bignum_add.BIGNUM_ADD_CORRECT-9briazmd/observation.json
original_certificate_sha256 8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
substituted_certificate_sha256 580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1
admission_exit 1
substitution_control accepted=false
refusal:
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: adjudication:answer_sha256-mismatch:event='8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14':record='580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1'
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: adjudication:answer_fed_sha256-mismatch:event='8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14':record='580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1'
```

The control updated the certificate bytes and digest, the `certificate.emitted`
entry, the observation answer digest and its structured digest, the adjudication
answer field, and all three keys. The existing admission path
(`tools/evidence_dimensions.py --admit-observation`, not reimplemented) refused
it. The binding is the adjudication event: the path re-hashes
`adjudication.path` (the captured `capture.log.gz`) and requires its
`CheckedVerdict.answer_sha256` and sealed-manifest `answer_fed` digest to equal
the certificate component. Those event bytes still authenticate the original
certificate, so substituting the certificate and recomputing every record-local
hash is refused. **Outcome: `accepted=false` (T11.86.4.4 acceptance met).** The
tampered copy remained under `/tmp`; the original observation was
byte-unchanged.

## 5. Tests

Command:

```
python3 -m unittest tests.test_dependency_closure -v
```

Verbatim result:

```
test_audit_is_deterministic ... ok
test_audit_refuses_a_malformed_digest ... ok
test_audit_refuses_admissible_without_certificate_or_reason ... ok
test_summary_counts_reconcile_with_csv_rows ... ok
test_unavailable_component_is_a_named_gap_not_inferred ... ok
test_substitution_control_records_a_boolean_and_a_finding ... ok
test_substitution_control_rejects_an_unknown_task ... ok

----------------------------------------------------------------------
Ran 7 tests in 0.717s

OK
```

The tests cover (a) determinism (two CLI runs byte-identical plus a pure-function
repeat), (b) the inconsistency refusal (malformed digest; admitted row with no
certificate and no recorded reason), (c) the substitution control's actual
boolean outcome recorded without smoothing, and (d) the summary counts equal to
the CSV row counts (4352 cells, 256 tasks, 246 gaps, 223 fully closed).

## 6. Working tree

```
?? research/axis-a/dependency-closure.csv
?? research/axis-a/dependency-closure.md
?? research/receipts/xcii532-dependency-closure.md
?? tests/test_dependency_closure.py
?? tools/dependency_closure.py
```

No commit and no push were performed. `TODO.md` and every input CSV/JSON and
observation were left untouched.

## 7. Boundary

- This is evidence bookkeeping: it changes no proof, no kernel verdict, no
  coverage row and no `currently_admissible` cell.
- `dependency_closed 223/256` is reported with the explicit 33-row gap list
  above, which is the T11.86.4.5 alternative to `256/256`.
- The audit checks recorded presence and internal consistency; it does not
  re-hash the large artifacts or claim that the 223 closed rows re-emit today.
  Current reproducibility remains `yes=210, no=46` in the authoritative table.
- The control is an admission-path test, not a new proof. No HOL run occurred.
