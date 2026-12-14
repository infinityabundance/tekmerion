# XCII.599 — the disclosure is spent, the census overlap is measured, and 40 rows are frozen as a protected, development-excluded evaluation reserve (T11.101.1–.3)

Date: 2026-12-13
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging`; HEAD at the run: `856949d`.
`TODO.md` was already modified before this task; it is not touched here.

**Result in one line:** all **82** disclosed rows are recorded `development-exposed`;
disclosure is permanent and automatic; the 82 overlap the 35-target sealed census by
**0 ids**; and **40** untouched rows are frozen in a tracked reserve that the guard
refuses in develop, sealed-eval and spent modes, and that the preflight fails on if it
leaks into any spent manifest or the selected population.

## 1. All 82 disclosed rows are spent (T11.101.1)

`research/axis-a/construction-exposure.json` now carries the original **9**
adjudicated entries **unchanged**, plus **82** appended entries: the 69 ids in
`research/axis-a/disclosed-development-allowlist.json` (`spent`) and the 13
grammar-blocked ids in `research/experiments/xcii591/emission-census.csv`.
Every appended entry has `exposure_class: development-exposed`,
`human_proof_consulted: unknown`, `source:
research/axis-a/disclosed-development-allowlist.json`, and the reason
“disclosed for development measurement in XCII.591; removed from every future
sealed population”.  The 13 grammar-blocked ids also carry `grammar_blocked: true`.

Appended-entry shape (derived from the file):

| arch | count |
| --- | ---: |
| arm | 36 |
| x86 | 46 |

| op | count |
| --- | ---: |
| demont | 2 |
| madd | 4 |
| mod | 32 |
| montmul | 12 |
| montsqr | 12 |
| mul | 7 |
| optneg | 6 |
| sqr | 7 |

Grammar-blocked ids: **13**.  All 82 are `development-exposed` and
`human_proof_consulted: unknown`.

Updated `summary` (verbatim from the file):

```json
{
  "candidate-clean": 0,
  "development-exposed": 87,
  "human_proof_consulted_no": 0,
  "human_proof_consulted_unknown": 87,
  "human_proof_consulted_yes": 4,
  "kernel_checked": 1,
  "total": 91,
  "unknown": 4
}
```

`generated_for` is now `T11.101.1`.  The `rule` field now ends:

```text
Disclosure is permanent and automatic: once an id is listed in
research/axis-a/disclosed-development-allowlist.json (or its grammar-blocked 13
in research/experiments/xcii591/emission-census.csv), it is development-exposed
in every future ledger and is removed from every future sealed population; no
review can restore it.
```

The harness already refuses an id in this ledger path: the emitter's develop
mode refuses each disclosed row on its held-out marker, and the spent allow-list
is now a development-only measurement record, not a blind population.

## 2. Overlap with the sealed census (T11.101.2)

The sealed census is `research/sealed/population2/harness-manifest.json` (35
targets; the same 35 in `research/receipts/xcii546-postcondition-shapes.md` §3).
Membership in the 82 is derived from the ids, not assumed.  The full table is
`research/axis-a/disclosure-overlap.md`; it is reproduced here.

**Result: 0 of the 35 census targets are in the 82.**  No census target has left
the protected reserve pool through this disclosure.

| # | census target | in the 82? | spent? | existing exposure ledger | default held-out marker |
| ---: | --- | --- | --- | --- | --- |
| 1 | `arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT` | no | no | not listed | none |
| 2 | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | no | no | development-exposed | none |
| 3 | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | no | no | development-exposed | p256k1 |
| 4 | `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | no | no | development-exposed | none |
| 5 | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | no | no | development-exposed | sm2 |
| 6 | `arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT` | no | no | not listed | 25519 |
| 7 | `arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT` | no | no | not listed | none |
| 8 | `arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT` | no | no | not listed | sm2 |
| 9 | `arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT` | no | no | not listed | none |
| 10 | `arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT` | no | no | not listed | 25519 |
| 11 | `arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT` | no | no | not listed | 25519 |
| 12 | `arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT` | no | no | not listed | 25519 |
| 13 | `arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT` | no | no | not listed | 25519 |
| 14 | `arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT` | no | no | not listed | 25519 |
| 15 | `arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT` | no | no | not listed | 25519 |
| 16 | `arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT` | no | no | not listed | 25519 |
| 17 | `arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT` | no | no | not listed | 25519 |
| 18 | `arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT` | no | no | not listed | 25519 |
| 19 | `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | no | no | unknown | none |
| 20 | `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | no | no | unknown | none |
| 21 | `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | no | no | unknown | none |
| 22 | `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | no | no | unknown | none |
| 23 | `x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT` | no | no | not listed | none |
| 24 | `x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT` | no | no | not listed | none |
| 25 | `x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT` | no | no | not listed | none |
| 26 | `x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT` | no | no | not listed | sm2 |
| 27 | `x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT` | no | no | not listed | none |
| 28 | `x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT` | no | no | not listed | 25519 |
| 29 | `x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT` | no | no | not listed | 25519 |
| 30 | `x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT` | no | no | not listed | 25519 |
| 31 | `x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT` | no | no | not listed | 25519 |
| 32 | `x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT` | no | no | not listed | 25519 |
| 33 | `x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT` | no | no | not listed | 25519 |
| 34 | `x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT` | no | no | not listed | 25519 |
| 35 | `x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT` | no | no | not listed | 25519 |

The brief's parenthetical ("nine were refused by the same held-out guard:
eight `25519`, one `sm2`") is not reproduced by id derivation.  The derived
counts are 0/35 in the 82, 8/35 already in the existing ledger (4
development-exposed, 4 unknown), and 22/35 carrying a default marker (`25519`
18, `sm2` 3).  The eight demont census targets are in the ledger independently
of the disclosure; the ninth ledger target, `arm.bignum_demont_p384`, is in
population 3, not in the 35-target census.  The table is the derived truth.

## 3. The frozen 40-row protected evaluation reserve (T11.101.3)

### 3a. The untouched filter (exact)

A coverage row is in the untouched set when **all** of the following hold:

- its `status` is `unsupported` (accepted/known rows are not reserve material;
  a development tool must keep emitting them);
- its id is not in the 82 disclosed;
- its id is not in population 1, 2 or 3;
- its id is not in the existing `construction-exposure.json` ledger;
- its id does not end with `_CORE_CORRECT`;
- its id carries no default held-out marker (`25519`, `secp256k1`, `p256k1`,
  `sm2`) — a row the develop guard already refuses is not reserve material;
- its id is canonical under `guard::parse_task_id`;
- its id is not named in `research/receipts`, `research/experiments`, `tests` or
  `src` — a named row is touched, and this clause keeps the guard change from
  breaking an existing legitimate self-test.

The same filter is recorded verbatim in the manifest's `filter` field.

### 3b. Seed and selection algorithm

- Seed string: `T11.101 reserve v1`
- `seed_sha256`: `6802ea90bf98d40fb5f7d1da42d06128de8b26c37483e6311942d3d6edef3bb2`
- Algorithm: rank every untouched id by
  `sha256(seed_sha256 + "\x00" + id)`, sort ascending by `(rank, id)`, take
  the first 40, store the 40 ids sorted, and set `sha256 =
  sha256(join(sorted(ids), "\n") + "\n")`.
- Task-list digest: `d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8`
- Size: **40**

The generator is `.bench/xcii599/select_reserve.py`; its run output:

```text
$ python3 .bench/xcii599/select_reserve.py
pool 131 selected 40 digest d3b7af68c4fb9177aaf2fc2a2a7123ec89edbba5a546e8f2f82865b33b4f4ba8
```

### 3c. The 40 reserved ids

Full generated table is `research/axis-a/sealed-reserve.md`; the ids are here.

| # | task | arch | op | family |
| ---: | --- | --- | --- | --- |
| 1 | `arm.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT` | arm | deamont | p256 |
| 2 | `arm.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT` | arm | emontredc |  |
| 3 | `arm.bignum_modinv.BIGNUM_MODINV_CORRECT` | arm | modinv |  |
| 4 | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | arm | tomont | p384 |
| 5 | `arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT` | arm | tomont | p521 |
| 6 | `arm.mldsa_intt.MLDSA_INTT_CORRECT` | arm | mldsa | intt |
| 7 | `arm.mlkem_basemul_k3.MLKEM_BASEMUL_K3_CORRECT` | arm | mlkem | basemul_k3 |
| 8 | `arm.mlkem_intt.MLKEM_INTT_CORRECT` | arm | mlkem | intt |
| 9 | `arm.mlkem_tobytes.MLKEM_TOBYTES_CORRECT` | arm | mlkem | tobytes |
| 10 | `arm.p256_montjadd_alt.P256_MONTJADD_ALT_CORRECT` | arm | p256 | montjadd_alt |
| 11 | `arm.p256_montjmixadd_alt.P256_MONTJMIXADD_ALT_CORRECT` | arm | p256 | montjmixadd_alt |
| 12 | `arm.p256_montjscalarmul.P256_MONTJSCALARMUL_CORRECT` | arm | p256 | montjscalarmul |
| 13 | `arm.p256_montjscalarmul_alt.P256_MONTJSCALARMUL_ALT_CORRECT` | arm | p256 | montjscalarmul_alt |
| 14 | `arm.p256_scalarmul.P256_SCALARMUL_CORRECT` | arm | p256 | scalarmul |
| 15 | `arm.p384_montjadd_alt.P384_MONTJADD_ALT_CORRECT` | arm | p384 | montjadd_alt |
| 16 | `arm.p384_montjscalarmul.P384_MONTJSCALARMUL_CORRECT` | arm | p384 | montjscalarmul |
| 17 | `arm.p521_jscalarmul.P521_JSCALARMUL_CORRECT` | arm | p521 | jscalarmul |
| 18 | `x86.bignum_amontmul.BIGNUM_AMONTMUL_CORRECT` | x86 | amontmul |  |
| 19 | `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | x86 | cmul | p256 |
| 20 | `x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` | x86 | cmul | p384 |
| 21 | `x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` | x86 | cmul | p521 |
| 22 | `x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT` | x86 | deamont | p256_alt |
| 23 | `x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | x86 | deamont | p384 |
| 24 | `x86.bignum_deamont_p384_alt.BIGNUM_DEAMONT_P384_ALT_CORRECT` | x86 | deamont | p384_alt |
| 25 | `x86.bignum_emontredc_8n.BIGNUM_EMONTREDC_8N_CORRECT` | x86 | emontredc | 8n |
| 26 | `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | x86 | tomont | p384 |
| 27 | `x86.mldsa_pointwise_acc_l7.MLDSA_POINTWISE_ACC_L7_CORRECT` | x86 | mldsa | pointwise_acc_l7 |
| 28 | `x86.mldsa_reduce.MLDSA_REDUCE_CORRECT` | x86 | mldsa | reduce |
| 29 | `x86.mlkem_intt.MLKEM_INTT_CORRECT` | x86 | mlkem | intt |
| 30 | `x86.mlkem_ntt.MLKEM_NTT_CORRECT` | x86 | mlkem | ntt |
| 31 | `x86.mlkem_tobytes.MLKEM_TOBYTES_CORRECT` | x86 | mlkem | tobytes |
| 32 | `x86.mlkem_unpack.MLKEM_UNPACK_CORRECT` | x86 | mlkem | unpack |
| 33 | `x86.p256_montjadd.P256_MONTJADD_CORRECT` | x86 | p256 | montjadd |
| 34 | `x86.p256_montjmixadd.P256_MONTJMIXADD_CORRECT` | x86 | p256 | montjmixadd |
| 35 | `x86.p256_scalarmul_alt.P256_SCALARMUL_ALT_CORRECT` | x86 | p256 | scalarmul_alt |
| 36 | `x86.p256_scalarmulbase.P256_SCALARMULBASE_CORRECT` | x86 | p256 | scalarmulbase |
| 37 | `x86.p256_scalarmulbase_alt.P256_SCALARMULBASE_ALT_CORRECT` | x86 | p256 | scalarmulbase_alt |
| 38 | `x86.p384_montjadd_alt.P384_MONTJADD_ALT_CORRECT` | x86 | p384 | montjadd_alt |
| 39 | `x86.p521_jadd.P521_JADD_CORRECT` | x86 | p521 | jadd |
| 40 | `x86.p521_jscalarmul_alt.P521_JSCALARMUL_ALT_CORRECT` | x86 | p521 | jscalarmul_alt |

### 3d. Guard change (`src/tools/guard.rs`)

The guard now loads the repo-tracked reserve (path resolved relative to the
policy's repo root) and refuses an exact reserved id **before** any marker or
manifest allowance.  A reserved id is therefore refused in `develop`, refused
in `sealed-eval`, and refused in `spent` even when a spent manifest lists it.

- `RESERVE_MANIFEST_PATH = research/axis-a/sealed-reserve.json`;
  `RESERVE_SCHEMA = tekmerion.sealed-reserve.v1`.
- `SealedReserve` + `load_sealed_reserve`: strict schema, known keys only,
  non-empty canonical ids, no duplicates, `size == tasks.len()`, `seed_sha256 =
  sha256(seed)`, and `sha256` equal to the task-list digest.  Any defect is a
  refusal, never a silent empty reserve.
- `GuardPolicy::reserve_check` runs in `check_task_opt`, `check_object`,
  `check_proof` and `check_path` (before `listed`), so the disclosed allow-list
  and `--spent` cannot re-admit a reserved id.

Unit tests added to `mod tests` (all pass):

| test | what it proves |
| --- | --- |
| `a_reserve_id_is_refused_in_develop_mode` | (a) a reserve id is refused in develop |
| `a_non_reserve_id_is_not_refused` | (b) a non-reserve id is still allowed |
| `a_malformed_reserve_file_is_refused` | (c) a malformed reserve fails closed |
| `a_reserved_id_cannot_be_smuggled_through_spent` | (d) `--spent` cannot re-admit a reserve id |

Guard unit tests (verbatim):

```text
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --lib guard::tests
running 16 tests
test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 969 filtered out; finished in 0.00s
```

Binary probes with the rebuilt debug emitter (verbatim):

```text
$ target/debug/emit --task arm.bignum_modinv.BIGNUM_MODINV_CORRECT --mode answer \
    --out /tmp/x.txt --query .bench/xcii591/queries/arm.bignum_mod_m25519.BIGNUM_MOD_M25519_CORRECT.txt \
    --object .bench/s2n-bignum/arm/generic/bignum_modinv.o --op modinv
refused: reserve task "arm.bignum_modinv.BIGNUM_MODINV_CORRECT" is sealed in research/axis-a/sealed-reserve.json; refused in develop mode

$ target/debug/emit ... --spent --spent-manifest .bench/xcii599/smuggle.json
refused: reserve task "arm.bignum_modinv.BIGNUM_MODINV_CORRECT" is sealed in research/axis-a/sealed-reserve.json; refused in spent mode
```

### 3e. Preflight change (`tools/sealed_preflight.py`)

A new blocking gate, `reserve`, runs with the other gates.  It loads the tracked
reserve and fails if any reserved id appears in:

- the disclosed allow-list (always checked);
- any spent manifest passed with the new repeatable `--spent-manifest PATH`;
- the selected population of the manifest being preflighted.

A malformed reserve also fails the gate.  The gate prints
`PREFLIGHT CHECK reserve OK reserve=<n> selected=<n> spent_sources=<n> leaks=<n>`
and is included in the stamp's `checks`.

Preflight tests (verbatim):

```text
$ python3 -m unittest tests.test_sealed_preflight -v
Ran 14 tests in 0.668s
OK
```

The four new cases are `test_reserve_leak_in_disclosed_allowlist_fails`,
`test_reserve_leak_in_selected_population_fails`,
`test_reserve_leak_in_extra_spent_manifest_fails` and
`test_malformed_reserve_fails`; the fixture now carries a valid one-id reserve.

Real population-3 preflight (verbatim tail):

```text
PREFLIGHT CHECK blindness OK selected_tasks_named=[] op_tokens_named=[demont,inv,mldsa,mlkem,montinv,sha3] relaxation_recorded=true corpus=git:56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK freeze_identity OK freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 resolved=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=6809c9bba15cf1a3223ae22ea6123764619e5e250295c30d85c085f6a59178f1 guard=15f4270111572bd125c172956153cea82d01ce73be9dfc06bde0dda1cb487a84 freeze=4032c40e2e73d1b8742e034b79e8b73d1e59cfdcdf0f3e0a03db8a4fced98e82 attestation=f7a76700c98c9cd6e5f5685345dae02c129365e0bc2aa969bc1df04695f741fe
PREFLIGHT CHECK reserve OK reserve=40 selected=12 spent_sources=1 leaks=0
PREFLIGHT OK
```

## 4. Builds and digests

The debug emitters were rebuilt so the guard change takes effect; the release
emitters were rebuilt too (the build took 1m06s).  SHA-256 (computed here):

```text
f884fe671e92b548493c3be05b5bea577dbcb601cfa832a14f19eaead222cbbb  target/debug/emit
39bb846906c8ad54b0d2739c808cb71aee13d543c45098d4940679e5fe644b9f  target/debug/emit_x86
775b747d06c0a110eaa534ce5c25486cb33a94a39edb00fbc5ab283f1e806536  target/release/emit
5055a5ee000d5363d759205caab88c0de28e3435aea9b083a4eda345c0bb9243  target/release/emit_x86
```

The debug digests are the ones recorded in the refreshed census.  The release
digests no longer equal the digests recorded in `research/sealed/frozen.json`
(`9416aa…` / `75bd01…`); those recorded values were already inconsistent
with the release binaries at the start of this task (`cac947…` / `3af0a2…`),
so the freeze tests discussed in §6 are pre-existing failures.

## 5. Tests (verbatim)

```text
$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --lib
test result: ok. 985 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s

$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_guard
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.63s

$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s

$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test xcii596_windows_entry
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s

$ tools/cap.sh --timeout 1800 8G -- cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.65s

$ python3 -m unittest tests.test_evidence_source_identity -v
Ran 7 tests in 0.029s
OK

$ tools/cap.sh --timeout 1800 8G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.06s
```

No existing test broke on a reserve id, so no filter fix was needed beyond the
filter clauses stated in §3a.

## 6. Census refresh and the source identity

`guard.rs` **is** in `emitter_source_identity` (`tools/evidence_dimensions.py`
hashes every `src/**/*.rs`), contrary to the brief's parenthetical.  The
identity therefore moved and the census was refreshed:

```text
before: 7d050fd1a772cbc40f9b6683f91df74fa9112abc0a3ec6954004a5cf6bc603e9
after:  f158b3149d63c8976b32a22fb5ae50cb2b1ca894478414beb918d48d497d4abc

$ python3 tools/emission_census.py --tasks-file .bench/xcii597/tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv
current-emission.csv: 272 rows; matches yes=226 no=46; all rows carry the new source identity
```

`evidence_lifecycle` is green (25 passed) after the refresh.  The refresh
rewrites `research/axis-a/current-emission.csv`, which is outside the brief's
write list but is required by its explicit "refresh the census if `src/`
changes" instruction.  No other generated ledger was refreshed.

## 7. Files changed

```text
$ git --no-optional-locks status --short
 M TODO.md
 M research/axis-a/construction-exposure.json
 M research/axis-a/current-emission.csv
 M src/tools/guard.rs
 M tests/test_sealed_preflight.py
 M tools/sealed_preflight.py
?? research/axis-a/disclosure-overlap.md
?? research/axis-a/sealed-reserve.json
?? research/axis-a/sealed-reserve.md
```

`TODO.md` was already modified before this task.  `.bench/xcii599/` is
git-ignored and holds the generator, the selection report and the full test log.

## 8. Boundary and pre-existing failures

Full-suite failures that this task did **not** introduce (the full run
`cargo test --offline --no-fail-fast` had these and no others):

- `portability_scan::repository_executable_files_carry_no_absolute_paths`: the
  string `/mnt/1tb_kingston/Tekmerion` is in HEAD's
  `tools/dependency_closure.py`; that file is untouched here.
- `provenance_span` (2 tests): the committed `inference_profiles` block is stale
  against `research/receipts/xcii22-provenance-audit.json`; the generator reads
  that audit and the git-ignored measurement file, neither of which this task
  touches.
- `readme_release_identity::readme_names_the_cargo_version_as_the_published_release`:
  README/Cargo are untouched here.
- `receipt_lint::committed_ledger_is_clean`: the five pre-existing offenders
  (`xcii572`, `xcii576`, `xcii582`, `xcii583`, `xcii589`); this receipt is not
  among them.
- `xcii228_sealed_freeze` (2 tests): `research/sealed/frozen.json` records
  release-engine digests `9416aa…`/`75bd01…`, whose stored artefacts are
  absent, and the release binaries were already mismatched at the start
  (`cac947…`/`3af0a2…`).

The reserve is a **protected, development-excluded evaluation** control, not a
proof: it claims no theorem and runs no kernel.  Its guarantee is exact-id
refusal, bound to the task-list digest.  The selection is reproducible from the
recorded seed and filter.
