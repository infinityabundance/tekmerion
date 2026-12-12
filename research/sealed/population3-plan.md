# Population 3 preregistration (T11.91.10)

**Status: preregistered. Not selected. Not run. No queries and no receipts exist
for this population.**

This document is the contract for the next blind population. It records the
selection rule, the exclusion set, the exact commands, the freeze/digest rule and
the ordering that keeps the population blind. The machine-readable twin is
`research/sealed/population3-plan.json`; `tools/sealed_report.py` exposes
`validate_population3_plan()` and the tests in `tests/test_sealed_report.py` pin
the exclusions and the overlap refusal.

It exists because the 47 evaluated targets in populations 1 and 2 are now
**development fixtures**, not independent evidence: their results and typed
refusals have been published, so they can no longer be blind. No result on those
populations counts as independent synthesis.

## 1. Selection rule

The population is selected with the XCII.218 **freeze-epoch touched set** against
the pinned ledger `research/sealed/coverage-at-freeze.csv`:

- ledger: `research/sealed/coverage-at-freeze.csv` (898 rows, digest in the plan
  JSON);
- touched set: `research/sealed/freeze-epoch-evidence.json` (66 ops), the rule
  recorded in `research/sealed/SELECTION.md` §2;
- candidate: `status != "official_accepted"` **and** `op` not in the touched set
  **and** `op` not in the excluded ops **and** a local object exists;
- exactly 6 ARM + 6 x86, at least 6 distinct ops, no two rows sharing an
  `(op, family)` pair;
- query source: `problems.json#query` (the benchmark dataset `query` field, never
  the human `.ml` proof), extracted with `--query-from-problems`.

Every task id in populations 1 and 2 is excluded explicitly. The selector also
adds each excluded task's op to the excluded set, so no sibling task of an
exposed op can re-enter. The exclusion lists are in the plan JSON:

- `exclusions.population1_pilot` — the 12 pilot task ids;
- `exclusions.population2` — the 35 population-2 task ids;
- `exclusions.all_task_ids` — their sorted union (47);
- `exclusions.excluded_ops` — the 18 distinct ops of those 47 tasks.

## 2. Ordering that makes it blind

1. **Select and freeze before any receipt names its ops.** The target list and
   the harness manifest are frozen, and their digests recorded under
   `research/sealed/` (never under `research/receipts/`), before the run starts
   and before any receipt naming a selected task id or op is written.
2. **Check blindness at freeze time.** No file under `research/receipts/` may
   name a selected task id or a selected op. This is checked before the run.
3. **Write receipts only after the run.** The single population-3 receipt is
   written after the harness run and the refusal census.

## 3. Exact commands

Run from the repository root. Memory is checked first (AGENTS.md §7a).

```sh
free -g
test -f research/sealed/coverage-at-freeze.csv
test -f research/sealed/freeze-epoch-evidence.json
test -f .bench/problems.json
sha256sum .bench/problems.json
```

Selection. This is the default (freeze-epoch) path; do **not** pass
`--live-touched`, which is the population-2 device and would read every receipt.

```sh
tools/cap.sh 8G -- python3 tools/select_sealed_targets.py \
    --out research/sealed/population3/targets.json \
    --per-arch 6 \
    --min-distinct-ops 6 \
    --exclude-task arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT \
    --exclude-task arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT \
    --exclude-task arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT \
    --exclude-task arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT \
    --exclude-task arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT \
    --exclude-task arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT \
    --exclude-task arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT \
    --exclude-task arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT \
    --exclude-task arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT \
    --exclude-task arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT \
    --exclude-task arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT \
    --exclude-task arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT \
    --exclude-task arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT \
    --exclude-task arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT \
    --exclude-task arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
    --exclude-task arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT \
    --exclude-task arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT \
    --exclude-task arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT \
    --exclude-task arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT \
    --exclude-task arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT \
    --exclude-task arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT \
    --exclude-task arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT \
    --exclude-task arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT \
    --exclude-task arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT \
    --exclude-task x86.bignum_cdiv.BIGNUM_CDIV_CORRECT \
    --exclude-task x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT \
    --exclude-task x86.bignum_cmod.BIGNUM_CMOD_CORRECT \
    --exclude-task x86.bignum_demont.BIGNUM_DEMONT_CORRECT \
    --exclude-task x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT \
    --exclude-task x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT \
    --exclude-task x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT \
    --exclude-task x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT \
    --exclude-task x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT \
    --exclude-task x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT \
    --exclude-task x86.bignum_modexp.BIGNUM_MODEXP_CORRECT \
    --exclude-task x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT \
    --exclude-task x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT \
    --exclude-task x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT \
    --exclude-task x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT \
    --exclude-task x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT \
    --exclude-task x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT \
    --exclude-task x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT \
    --exclude-task x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT \
    --exclude-task x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT \
    --exclude-task x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT \
    --exclude-task x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT \
    --exclude-task x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT
```

Blindness check, at freeze time and **before** the run:

```sh
python3 - <<'PY'
import json, pathlib
manifest = json.loads(pathlib.Path("research/sealed/population3/targets.json").read_text())
needles = [t["task"] for t in manifest["targets"]] + sorted({t["op"] for t in manifest["targets"]})
text = "\n".join(
    p.read_text(encoding="utf-8", errors="ignore")
    for p in pathlib.Path("research/receipts").rglob("*")
    if p.is_file()
)
hits = sorted(n for n in needles if n in text)
print("RECEIPT_NAMES_SELECTED", hits)
raise SystemExit(1 if hits else 0)
PY
```

Freeze digest, then queries and harness manifest (all before the run):

```sh
sha256sum research/sealed/population3/targets.json \
    > research/sealed/population3/targets.sha256

tools/cap.sh 8G -- python3 research/sealed/population2/build_artifacts.py \
    --dir research/sealed/population3 extract
tools/cap.sh 8G -- python3 research/sealed/population2/build_artifacts.py \
    --dir research/sealed/population3 manifest
sha256sum research/sealed/population3/targets.json \
    research/sealed/population3/queries.json \
    research/sealed/population3/harness-manifest.json
```

Harness run and refusal census (this is the only step that evaluates targets):

```sh
tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh
tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population3/harness-manifest.json --jail \
    --out research/axis-a/sealed-results-population3.csv --cap 8G --timeout 900
tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_refusal_census.py \
    --manifest research/sealed/population3/harness-manifest.json \
    --out-json research/sealed/population3/sealed-refusals.json \
    --out-md research/sealed/population3/sealed-refusals.md \
    --compiler research/sealed/population2/census_compiler.sh
```

Only after these commands: write the population-3 receipt, then add the
population to `POPULATIONS` and `SOURCES` in `tools/sealed_report.py` and run
`python3 tools/sealed_report.py`.

## 4. Manifest digest rule

The freeze point is the SHA-256 of
`research/sealed/population3/harness-manifest.json` exactly as written by
`tools/make_sealed_manifest.py`. It is recorded before the run, together with the
digests of `targets.json` and `queries.json`, under `research/sealed/`. A second
generation must reproduce the bytes; a difference is a new freeze and a new run,
never an edit to the recorded one. (Population 2's rule is the same; see
`research/sealed/population2/README.md`.)

## 5. Receipt rule

Receipts are written only after the run. No receipt may name a population-3 task
id or op before the run finishes. The selection and manifest digests are recorded
under `research/sealed/`, which the touched derivation never reads as evidence.

## 6. Validator and refusal

`tools/sealed_report.py:validate_population3_plan(plan, selected_tasks)` refuses
the plan when:

- the schema, ledger, freeze-epoch touched source, `problems.json#query` source,
  `frozen_before_receipts`, or `receipt_rule.written_after_run` is wrong;
- an exclusion list is missing, empty, duplicated or unsorted;
- `exclusions.all_task_ids` is not the sorted union;
- **a selected task overlaps an excluded task** (the negative control).

## 7. Feasibility boundary (reported, not hidden)

Against the current 898-row ledger this rule is **not executable**, and the plan
says so rather than quietly reframing a null:

| check | value |
| --- | ---: |
| freeze-epoch eligible candidate groups | 36 |
| freeze-epoch eligible distinct ops | 5 (`aes`, `cmadd`, `mldsa`, `mlkem`, `sha3`) |
| live-receipt touched ops | 89 (every ledger op) |
| live-receipt eligible groups | 0 |

The freeze-epoch pool has only 5 distinct ops, below the preregistered 6-op gate;
all 5 are already named in `research/receipts/`. The live-receipt pool is empty.
So the current ledger cannot supply a blind population. The plan is a
preregistration for a future frozen ledger that admits ops no receipt names.

**Stop condition.** Stop and do not select if the pool cannot meet
`--min-distinct-ops`, or if the blindness check exits non-zero. Do not relax the
op gate and do not drop the blindness check to manufacture a population.

## 8. What this plan does not do

It does not select a target, write a query, write a receipt, or assert that a
blind population currently exists. It records the rule and the ordering so the
next population is frozen before it is observed, not after.
