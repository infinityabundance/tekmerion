# XCII.526 — sealed population 2: selection, query block, and the honest boundary

Date: 2026-12-12
Repository branch: `staging` (not switched)
Host: `linux` (125 GiB RAM; 53 GiB available before the runs)

This receipt records an attempt to scale the sealed evaluation population away from
the 12 development-exposed pilot targets (T11.86.1.3 / T11.86.1.6). It adds a
**second, deterministic, preregistered selection** under
`research/sealed/population2/` and records what the existing integrity rules admit.

**Result in one line:** the conservative unseen rule admits a **35-target
selection** (18 ARM + 17 x86), but **0 of those 35 have an already-retrieved
query**, so the manifest builder refuses and the harness is **not run**. The
buildable admissible population is **0**, produced by the query-retrieval rule,
not by a shortage of candidates. No protocol rule was loosened and no query was
taken from a proof file.

## 1. Inputs and frozen files

Read-only inputs:

- `research/sealed/SELECTION.md` — the frozen pilot rule and its freeze point.
- `research/sealed/targets.json` — the frozen 12-target pilot
  (sha256 `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`).
- `research/sealed/queries.json`, `research/sealed/harness-manifest.json` — the
  frozen pilot's queries and harness manifest.
- `research/axis-a/coverage.csv` (898 data rows) and the 898-row freeze snapshot
  `research/sealed/coverage-at-freeze.csv`; they differ only in three rows
  (`madd` ×2 superseded→accepted, `x86.bignum_muladd10` unsupported→accepted),
  every one of which is already excluded below.
- `research/receipts/` — text only, for the touched-op derivation.

`research/sealed/targets.json`, `queries.json`, `harness-manifest.json` and
`frozen.json` were **not modified**. `TODO.md` was already modified when this
task started (`M TODO.md`) and was not touched.

## 2. The selector change (defaults preserved)

`tools/select_sealed_targets.py` is parameterised with:

- `--per-arch N` — targets per architecture (default 6);
- `--min-distinct-ops N` — default 6;
- `--exclude-task TASK` (repeatable) — drop an exposed task id and its whole op;
- `--exclude-op OP` (repeatable) — drop an op entirely;
- `--live-touched` — derive the touched set from **every receipt on disk**
  (`apply_cutoff=False`), not the XCII.218 freeze-epoch evidence;
- `--allow-partial` — treat `--per-arch` as a cap and accept a smaller selection
  when the unique `(op, family)` pool is exhausted.

The default run is unchanged. `tests/test_select_sealed_targets.py` pins it, and
the existing Rust guards still pass:

```
$ python3 tools/select_sealed_targets.py --out /tmp/pop_default.json
selected 12 targets (6 arm + 6 x86, 11 distinct ops)
candidates 230 (arm 122, x86 108); touched ops 66
manifest /tmp/pop_default.json
$ sha256sum /tmp/pop_default.json
4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605  /tmp/pop_default.json
```

One further rule is needed for reproducibility once a population record exists.
`--live-touched` reads every receipt, and the population receipt itself names the
selected tasks, so re-reading it would mark the whole population as touched and
collapse the pool to zero. The selector therefore excludes
`xcii*-sealed-population*.md` from the touched derivation, exactly as it already
excludes `xcii218-sealed-targets.md`: both are records of a selection, not
evidence that anyone read a proof. With that guard, the committed population
still reproduces after this receipt is present (§5).

```
$ python3 -m unittest tests.test_select_sealed_targets -v
...
Ran 4 tests in 5.666s
OK

$ tools/cap.sh 8G -- cargo test --offline --test xcii218_sealed_targets \
    --test xcii230_selector_invariance
test result: ok. 5 passed; 0 failed  (xcii218_sealed_targets)
test result: ok. 3 passed; 0 failed  (xcii230_selector_invariance)
```

## 3. The unseen rule used for population 2

The brief says: exclude the 12 exposed targets and **every op the receipts
touched**. The frozen pilot used the XCII.218 freeze-epoch evidence, which cuts
every receipt numbered `>= 218`; that device keeps the frozen 12 stable but is
wrong for a fresh population, because later receipts are exactly the development
exposure. Applying the selector's own `derive_touched` to **all** receipts on
disk gives:

```
live touched ops: 82
new vs the frozen 66: aes, amontredc, cdiv, cmadd, cmnegadd, cmod, divmod10,
  kmul, ksqr, mldsa, mlkem, modexp, montifier, montredc, muladd10, sha3
```

The 11 pilot ops are excluded by the explicit `--exclude-task` list. The other
five are genuine development/design exposure:

- `cmadd` — 11 receipts (`xcii331`, `337`, `449`, `450`, `456`, `457`, `477`,
  `501`, `522`, `524`, `525`), including answer/kernel receipts.
- `aes`, `mldsa`, `mlkem`, `sha3` — named with their exact task ids and object
  basenames by `research/receipts/xcii337-pilot-b-design.md` (Pilot B design).

A diagnostic run that used only the frozen 66-op set (the selector default) was
**rejected**: it selected 50 targets (25 ARM + 25 x86, 9 ops) including
`aes`, `cmadd`, `mldsa`, `sha3`, which the live receipts name. That variant is
not unseen and is not committed. The committed population uses `--live-touched`.

## 4. Population 2 selection

Command (all 12 exposed task ids passed explicitly; `--per-arch 25` is a cap):

```
$ tools/cap.sh 8G -- python3 tools/select_sealed_targets.py \
    --live-touched --allow-partial --per-arch 25 \
    --out research/sealed/population2/targets.json \
    --exclude-task arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT \
    --exclude-task arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT \
    --exclude-task arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT \
    --exclude-task arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT \
    --exclude-task arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT \
    --exclude-task arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
    --exclude-task x86.bignum_cdiv.BIGNUM_CDIV_CORRECT \
    --exclude-task x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT \
    --exclude-task x86.bignum_cmod.BIGNUM_CMOD_CORRECT \
    --exclude-task x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT \
    --exclude-task x86.bignum_modexp.BIGNUM_MODEXP_CORRECT \
    --exclude-task x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT
selected 35 targets (18 arm + 17 x86, 7 distinct ops)
candidates 132 (arm 65, x86 67); touched ops 82
manifest research/sealed/population2/targets.json
```

Counts, exactly:

| quantity | value |
|---|---:|
| ledger rows | 898 |
| live touched ops | 82 |
| exposed pilot ops excluded | 11 (of 12 tasks) |
| candidate rows | 132 (65 ARM, 67 x86) |
| distinct `(op, family)` groups | 35 (33 with both arches, 2 x86-only) |
| selected | **35** (18 ARM, 17 x86) |
| distinct selected ops | 7 |
| selected `(op, family)` pairs | 35 (all unique) |

**Why 25+25 undershoots.** The rule takes at most one target per
`(op, family)` group. The live-touched pool has only 35 such groups, so the total
is capped at 35 regardless of `--per-arch`; the greedy arch balance yields
18 ARM + 17 x86. The per-architecture cap of 25 is never reached. The candidate
*row* counts by arch (65 ARM, 67 x86) do not help because rows sharing an
`(op, family)` pair cannot both be selected. Smaller caps converge to fewer
targets while still meeting the ≥6-op gate (for example `--per-arch 15` selects
30 targets with 6 distinct ops); `--per-arch 17` (34 targets) is used as the
second count in §7.

Selected ops: `amontsqr` (1), `demont` (8), `edwards25519` (15), `inv` (5),
`montinv` (3), `negmodinv` (1), `sqrt` (2).

**Selected tasks (tool-derived; every query column is the extractor's status):**

| # | arch | op | family | task | query |
| ---: | --- | --- | --- | --- | --- |
| 1 | arm | amontsqr | — | `arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT` | absent |
| 2 | arm | demont | p256 | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | absent |
| 3 | arm | demont | p256k1 | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | absent |
| 4 | arm | demont | p521 | `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | absent |
| 5 | arm | demont | sm2 | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | absent |
| 6 | arm | inv | p25519 | `arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT` | absent |
| 7 | arm | inv | p384 | `arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT` | absent |
| 8 | arm | inv | sm2 | `arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT` | absent |
| 9 | arm | montinv | p384 | `arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT` | absent |
| 10 | arm | sqrt | p25519 | `arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT` | absent |
| 11 | arm | edwards25519 | decode | `arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT` | absent |
| 12 | arm | edwards25519 | encode | `arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT` | absent |
| 13 | arm | edwards25519 | epadd_alt | `arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT` | absent |
| 14 | arm | edwards25519 | epdouble_alt | `arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT` | absent |
| 15 | arm | edwards25519 | pdouble_alt | `arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT` | absent |
| 16 | arm | edwards25519 | pepadd_alt | `arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT` | absent |
| 17 | arm | edwards25519 | scalarmulbase_alt | `arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT` | absent |
| 18 | arm | edwards25519 | scalarmuldouble_alt | `arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT` | absent |
| 19 | x86 | demont | — | `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | absent |
| 20 | x86 | demont | p256_alt | `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | absent |
| 21 | x86 | demont | p384 | `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | absent |
| 22 | x86 | demont | p384_alt | `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | absent |
| 23 | x86 | inv | p256 | `x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT` | absent |
| 24 | x86 | inv | p521 | `x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT` | absent |
| 25 | x86 | montinv | p256 | `x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT` | absent |
| 26 | x86 | montinv | sm2 | `x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT` | absent |
| 27 | x86 | negmodinv | — | `x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT` | absent |
| 28 | x86 | sqrt | p25519_alt | `x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT` | absent |
| 29 | x86 | edwards25519 | decode_alt | `x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT` | absent |
| 30 | x86 | edwards25519 | epadd | `x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT` | absent |
| 31 | x86 | edwards25519 | epdouble | `x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT` | absent |
| 32 | x86 | edwards25519 | pdouble | `x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT` | absent |
| 33 | x86 | edwards25519 | pepadd | `x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT` | absent |
| 34 | x86 | edwards25519 | scalarmulbase | `x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT` | absent |
| 35 | x86 | edwards25519 | scalarmuldouble | `x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT` | absent |

Integrity checks (derived, not hand-typed): 35/35 objects rehash to their
`object_sha256`, 35/35 specs rehash to `spec_sha256` (0 mismatches); 0 selected
tasks and 0 selected ops overlap the exposed pilot; 0 selected ops are in the
82-op touched set.

## 5. Determinism (digest reproduced twice)

```
$ tools/cap.sh 8G -- python3 tools/select_sealed_targets.py --live-touched \
    --allow-partial --per-arch 25 --out /tmp/pop2-rerun.json <same 12 excludes>
$ sha256sum research/sealed/population2/targets.json /tmp/pop2-rerun.json
46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016  research/sealed/population2/targets.json
46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016  /tmp/pop2-rerun.json
$ cmp research/sealed/population2/targets.json /tmp/pop2-rerun.json && echo BYTE_IDENTICAL
BYTE_IDENTICAL
```

**Population 2 manifest SHA-256:**
`46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016`

This digest is reproduced **after this receipt is written**, because the
population record is excluded from the touched derivation (§2):

```
$ tools/cap.sh 8G -- python3 tools/select_sealed_targets.py --live-touched \
    --allow-partial --per-arch 25 --out /tmp/pop2-after-receipt.json <same 12 excludes>
selected 35 targets (18 arm + 17 x86, 7 distinct ops)
$ sha256sum /tmp/pop2-after-receipt.json research/sealed/population2/targets.json
46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016  /tmp/pop2-after-receipt.json
46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016  research/sealed/population2/targets.json
$ cmp /tmp/pop2-after-receipt.json research/sealed/population2/targets.json && echo REPRODUCES_AFTER_RECEIPT
REPRODUCES_AFTER_RECEIPT
```

Audit recheck against the recorded evidence:

```
$ python3 tools/select_sealed_targets.py --recheck \
    --manifest research/sealed/population2/targets.json
recheck: recorded touched ops 82 (from research/sealed/population2/targets.json)
recheck: live receipts under research/receipts add no touched ops
recheck: selection unchanged: 35 targets (18 arm + 17 x86, 7 distinct ops)
```

## 6. Query extraction — 0 extracted, 35 absent

The shipped extractor hardcodes the frozen-pilot paths, so
`research/sealed/population2/build_artifacts.py` is a thin adapter that overrides
only those module path constants and calls the **unchanged** tool logic. It reads
`.bench/*/<task>/query.txt`; it never opens a `.ml`.

```
$ tools/cap.sh 8G -- python3 research/sealed/population2/build_artifacts.py extract
extract_sealed_queries: wrote research/sealed/population2/queries.json (extracted=0, absent=35, targets=35)
counts {'absent': 35, 'extracted': 0, 'targets': 35}
manifest_sha256 46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016
```

`queries.json` SHA-256: `a4d18b51d7f8e33533374a9800957c0bd4de883052b6618580a5236fd361279d`
(reproduced byte-identically on a second extraction).

Every one of the 35 targets carries the same typed reason, verbatim:

```
not retrieved locally; requires the benchmark retrieval step, not the upstream .ml
```

This is the extractor's own `status: absent` record. It is **not** a crash and
**not** an engine refusal; it means no query artefact exists at
`.bench/*/<task>/query.txt` for that task. The only pre-retrieved queries in the
tree belong to the exposed/touched tasks (the 12 pilot queries under
`.bench/retrieved-queries/` and older development runs). The fresh ops here
(`amontsqr`, `demont`, `inv`, `montinv`, `negmodinv`, `sqrt`, `edwards25519`)
have none.

## 7. The manifest builder refuses (two different counts)

With `queries.json` holding 35 absent entries, the builder's
`counts.extracted == len(targets)` check fires before anything is written:

```
$ tools/cap.sh 8G -- python3 research/sealed/population2/build_artifacts.py manifest
make_sealed_manifest: REFUSE: queries.json counts.extracted=0 disagrees with target count 35
manifest rc=2
$ ls research/sealed/population2/harness-manifest.json
ls: cannot access '.../harness-manifest.json': No such file or directory
```

A second candidate count (17 + 17 = 34 targets, still 7 ops) was produced into
`research/sealed/population2/control-count17/` to show the refusal is not a
count-specific artifact (targets SHA-256
`adb79ad265ec97a27f99fbd7d4ac83de4dd8b7aab3d083b677fc29ab37cd15b4`, reproduced
after this receipt was written):

```
selected 34 targets (17 arm + 17 x86, 7 distinct ops)
extract_sealed_queries: wrote .../control-count17/queries.json (extracted=0, absent=34, targets=34)
make_sealed_manifest: REFUSE: queries.json counts.extracted=0 disagrees with target count 34
manifest rc=2
```

The builder refused **two different candidate counts** (35 and 34), which is the
brief's stop condition for this path. No `harness-manifest.json` exists in either
directory, so `tools/sealed_bench.py` was **not** run: there is no buildable
manifest to run. This is an upstream refusal, not a crash.

## 8. Harness and jail status

The jail itself is healthy; the negative control passes and denies every proof
path:

```
$ tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh
...
SELFTEST_RESULT denied=all object=readable rc=0
```

Because the manifest builder refused, no construction engine was invoked:

| category | count |
|---|---:|
| targets selected | 35 |
| targets with a retrieved query | 0 |
| engine runs | 0 |
| `proved` (answer emitted) | 0 |
| engine `refused` (controlled exit 1) | 0 |
| `crashed` (signal/timeout/unrecognised exit) | 0 |
| unexplained crashes | 0 |
| typed pre-harness refusals (`query absent`) | 35 |
| manifest-builder refusals | 2 (counts 35, 34) |

`proved` in `tools/sealed_bench.py` means **the engine emitted an answer**; it is
not a checked theorem. Here it is vacuously 0 — nothing ran. A crash and a
refusal are different categories, and neither occurred.

## 9. The admissible population and the rule that blocks it

Two counts must be stated separately, because they answer different questions:

- **Selectable under the unseen rule: 35 targets** (18 ARM + 17 x86, 7 ops,
  35 unique `(op, family)` groups). This meets T11.86.1.3's 30–50 size on its
  face, and it is deterministic (digest `46a06997…`, reproduced twice).
- **Buildable / admissible for evaluation: 0.** The rule that blocks it is the
  query rule: *a query comes only from an already-retrieved
  `.bench/*/<task>/query.txt`*. None of the 35 has one; the extractor records 35
  `absent`; the builder refuses on `counts.extracted=0`.

No protocol rule was loosened. In particular:

- no query was taken from a `.ml` proof (the selector only hashed the specs; the
  extractor opened no `.ml`);
- no query was staged from `.bench/problems.json` into a new
  `.bench/retrieved-queries/<task>/query.txt` (that would be an unauthorised
  retrieval step, per T11.43.12.6 "no automatic retrieval into a sealed
  experiment");
- the frozen pilot's `targets.json`, `queries.json` and
  `harness-manifest.json` were not edited.

**A second, independent limit.** Even the 35 selectable targets are not a
"genuinely blind" population in the semantic sense XCII.337 already documented:
that design receipt labels `amontsqr`, `demont`, `negmodinv`, `sqrt` and
`edwards25519` as *family transfer* (siblings of developed arithmetic routes) and
`inv`/`montinv` as p-curve *accepted-family* transfers. The strict-blind core it
identified (`aes`, `mldsa`, `mlkem`, `sha3`) is exactly the set the live-receipt
rule now excludes. So the honest statement is: **there is no 30–50 target,
strictly-blind, query-retrievable population left in the current tree.** The
35-target manifest is the token-level admissible remainder, not a blindness
claim.

## 10. Resource accounting (AGENTS.md §7a)

Before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          71          38           1          17          53
Swap:            125         103          22
$ df -h /mnt/1tb_kingston/Tekmerion
/dev/nvme1n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

Available memory 53 GiB ≥ 3 × the 8 GiB cap (24 GiB); free disk 72 GB ≥ 3 GB.
Every Python/selection/extract step ran through `tools/cap.sh 8G`; the only
compilation (`cargo test`) also ran through `cap.sh`. No proof build was run and
no two construction engines were run concurrently (none was run at all).

## 11. Honest boundary

- This receipt does **not** claim any target was proved, refuted, or evaluated.
  The engine was not run because there was nothing buildable to run.
- `proved` would mean **an answer was emitted**, not a checked theorem. No
  kernel verdict is claimed anywhere here.
- The `absent` status is a **retrieval** fact, not a capability or correctness
  claim about any operation.
- Selection is necessary, not sufficient, for "unseen": local evidence cannot
  prove nobody read these routines. `SELECTION.md` §5's operator attestation
  still applies before any future run on this population.
- The 35-target selection is saved for a future retrieval step; it must not be
  evaluated until a sanctioned retrieval has populated
  `.bench/*/<task>/query.txt` for it, which is a separate task with its own
  provenance record.

## 12. Files changed by this task

- `tools/select_sealed_targets.py` (parameterised; default digest unchanged)
- `tests/test_select_sealed_targets.py` (new)
- `research/sealed/population2/targets.json` (generated, 35 targets)
- `research/sealed/population2/queries.json` (generated, 0 extracted / 35 absent)
- `research/sealed/population2/build_artifacts.py` (path adapter; unchanged tool
  logic)
- `research/sealed/population2/README.md` (directory summary)
- `research/sealed/population2/control-count17/{targets,queries}.json`
  (second-count control; builder refused)
- `research/receipts/xcii526-sealed-population2.md` (this receipt)

Working tree at the end:

```
$ git --no-optional-locks status --short
 M TODO.md
 M tools/select_sealed_targets.py
?? research/receipts/xcii526-sealed-population2.md
?? research/sealed/population2/
?? tests/test_select_sealed_targets.py
```

`TODO.md` was already modified before this task and was not touched. Nothing was
committed or pushed.
