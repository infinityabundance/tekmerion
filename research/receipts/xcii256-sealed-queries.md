# XCII.256 — the sealed pilot's formal queries are extracted and hashed

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `6faa036` (checked out; the orchestrator commits)
- **Deliverable:** populate `research/sealed/queries.json` from the retrieved
  benchmark problem set, separating each formal query from the upstream `.ml`
  proof, and hash it.
- **Result in one line:** all **12/12** frozen targets now have `status:
  extracted` queries with committed, digest-checked copies; the pilot's query
  set is complete. **No pilot run was made.**

## 1. Source and separation

The query is the formal statement handed to the engine, never the proof. The
source is the benchmark **problem set**, `.bench/problems.json` (sha256
`74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4`), which is a
retrieved benchmark artefact and lies outside the off-limits
`.bench/s2n-bignum-bench` tree. Each task's `query` field was copied verbatim to
`.bench/retrieved-queries/<task>/query.txt`; **no upstream `.ml` file was opened,
parsed, or reconstructed from.** The provenance note is
`.bench/retrieved-queries/PROVENANCE.txt`.

```
$ python3 tools/extract_sealed_queries.py
extract_sealed_queries: wrote research/sealed/queries.json
  (extracted=12, absent=0, targets=12)
```

`research/sealed/queries.json` now records `counts {targets: 12, extracted: 12,
absent: 0}`, binds the frozen manifest (`4437f90f…`), and names each source
path. The query text is committed under `research/sealed/queries/<task>.txt`;
the extractor re-checks that the copy matches its digest.

## 2. The 12 queries

| task | sha256(query) | bytes |
|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | `df4cf42b9d9a307fe9148d8ca4767046b2e12cad55c295361a486ebdcda29312` | 991 |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | `a8eb0d5e91b71241a3fdb00cce4e2694d4639cf7d2364e032c0115ee07309a2b` | 810 |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | `c0c233d5326ad89db9406b571c15199de82b61ca3d58ded6a172f3c4958ed27f` | 600 |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | `81200a8b62d0db92fe1d0c4aa2561ce99f50a5b7da18323efcbec9c0aad80515` | 760 |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | `02014f6421b5dbb41c5f8de12be6d5f2f13193d62e416c78512729bee02e68dd` | 858 |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | `72e07fa98a0aed0971049fbfd9722061c650549070574ec9679fc5596120a21c` | 701 |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | `54831c7bbff15100005527d519e381caf06a11f22f59002969629ed055cf5934` | 863 |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | `40c84fbbbfa3839946eee0f9a0fc9c0020d5eff617b32d0421351262eb1f6050` | 1004 |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | `edec6a75df424108cb7594e6fb8e5d9fc612298eaa70210e233d786ea762cc41` | 460 |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | `fcc4be73fcf1d2528c628c49255c0c296dce70a856600deeaaaa5a0a32664a2f` | 764 |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | `39731b0a2e4d903e527f54d132679185a005d9e73874d1d6da86314c207cef31` | 1280 |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | `cb8da6f08a73e7826177bc8d064c950242408a2dbe5e8aa69823a9e56e1e1e73` | 1320 |

## 3. Validation (actual)

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze \
    --test xcii218_sealed_targets --test xcii227_strata --test xcii250_pilot_endpoint
test result: ok. 5 passed   (xcii228_sealed_freeze)
test result: ok. 5 passed   (xcii218_sealed_targets)
test result: ok. 4 passed   (xcii227_strata)
test result: ok. 4 passed   (xcii250_pilot_endpoint)
```

The guard at `tests/xcii228_sealed_freeze.rs` re-checks the separation rule: an
extracted query must not point at a `.ml` proof, must come from a retrieved
`query.txt`, and its committed copy must match its digest.

## 4. Scope

- This is the **query-separation** step (T11.43.7 / T11.46.5.4). It does not run
  the pilot, does not claim any target outcome, and does not change the frozen
  target set, the strata, the endpoint, the engine freeze or `frozen.json`.
- The pre-registered primary endpoint (`research/sealed/endpoint.json`,
  `strict_certified_invariant_count` vs the no-engine baseline) is unchanged.
- With queries now present, the remaining pilot prerequisite is the run itself.
