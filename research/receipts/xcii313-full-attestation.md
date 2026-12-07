# XCII.313 — complete judge attestation of the current default artifacts

**Branch:** `staging` at `f1ef51b` (HEAD at start and end of this run).
**Scope:** judge attestation of the current default artifacts. This is **not** a coverage
change — coverage stays **254/898**. No default answer, golden, coverage row, or frozen
manifest was modified.

XCII.302 judged 109 answers `OK` (87 `Empty` reduced + 22 `SAT` fallback) and XCII.305 judged
the remaining 54 `Empty`; XCII.312 judged the 25 `NonEmpty`. The last un-attested group was the
**22 SAT-fallback** answers that XCII.302 did not reach. This receipt judges them, after which
**all 210 generated current-default artifacts carry a judge verdict**.

## 1. Source list — the 22 SAT-fallback tasks

Selected from `research/axis-a/dependency-sweep.json` with

```
records = [t for t in sweep["tasks"] if t["fallback"] is True and t["verdict"] != "OK"]
```

which yields exactly **22** records (all `solver-assisted`, `fallback=true`, `verdict="missing"`).
For these the current default is the full bridge (unchanged from the sweep's `default_bytes` /
`default_sha256`). Held-out markers use `--spent --spent-manifest <primary>` where `<primary>` is
read from `research/axis-a/heldout-reemission.json` (7 rows: `p256k1`, `sm2`, `p25519`).

## 2. Emission — 22 tasks, current default (no env flags)

`TEKMERION_DEPENDENCY_ASSEMBLY` and `TEKMERION_DEPENDENCY_NONEMPTY` are unset. `arm.*` uses
`target/release/emit`, `x86.*` uses `target/release/emit_x86`, invoked as
`<emit> --task <task> [--spent --spent-manifest <manifest>] --mode answer --out /tmp/finalattest/<i>.answer`.

All **22/22** returned `rc=0` with non-zero bytes. Each emitted digest was compared against the
sweep's recorded `default_bytes`/`default_sha256`: **22/22 identical**, i.e. the unchanged full
bridge.

| # | task | held-out | bytes | sha256 | `default` match |
| ---: | --- | :---: | ---: | --- | :---: |
| 1 | `arm.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` |  | 379757 | `c1f2a4bcf2aaebc371aa4ba0bcc09851a24b0499bd3bd0d1d545035bbd9c5305` | OK |
| 2 | `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | yes | 379767 | `71277db003d9e76f9747dc21478470233d2ca07697d9e7f64d2a5e22adebf8eb` | OK |
| 3 | `arm.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` |  | 379787 | `5fd078a79cb317364b9e81276da747bbfc5ad7fd9a169f8760b7c8b13f00a7fe` | OK |
| 4 | `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | yes | 379756 | `86200c863d1282b366fc3e959efce991c024820dbde05e323a8a422a082e02db` | OK |
| 5 | `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` |  | 379696 | `502ec75155ef524c8b556ecabf62c0b9575c60938a236548f91adbaff7ee4a07` | OK |
| 6 | `arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` |  | 379707 | `70cc5d6ca920d8bb24f8f9a7b7fd4191cd333ec8d6ea809edbd648e62a06d593` | OK |
| 7 | `arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` |  | 379699 | `c22dc8ab0e7e50e7d1894d640735966396d2d0c112b12d952e44f00f6b4776e8` | OK |
| 8 | `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | yes | 379695 | `81d0287519b46a9af116311843eee4967723adf357509df1e912412712f699c8` | OK |
| 9 | `arm.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` |  | 347442 | `6e9475b0680f5e1c94b4a7cdc2fabd475a9116eb0860b5ffed595ec0f276cf3b` | OK |
| 10 | `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | yes | 379658 | `02f9efdc6011b24c3811f87ec9bad0f14e61730c2e9c1198972c2db43c9d1300` | OK |
| 11 | `x86.bignum_add_p256.BIGNUM_ADD_P256_CORRECT` |  | 347679 | `bf2ed1a04217f00f6c90b7562ae01c23c904ee167a4a3d63b5fa31c263e59709` | OK |
| 12 | `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | yes | 347674 | `150ada7d88fc98b00cbb3cea751c5bd414247ddb63d163bc52ae72120181f3dc` | OK |
| 13 | `x86.bignum_add_p384.BIGNUM_ADD_P384_CORRECT` |  | 347767 | `8f55fec0456af5688373164a46ad3ebd18b4e03d47690c8c5b9b3f7edb474f86` | OK |
| 14 | `x86.bignum_add_p521.BIGNUM_ADD_P521_CORRECT` |  | 347694 | `1e81971d9f7bee04276a5affa229a66b67ef598d5073330dfb778ca9d1c70d6a` | OK |
| 15 | `x86.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` |  | 347619 | `03444c718291913d430efb1a8624e611faaa3d99282728db8f8dd24b2e6b89f9` | OK |
| 16 | `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | yes | 347606 | `4e01e49a60391b44a5aecf103dbc49e02269eb169a006411d3092cefb626290b` | OK |
| 17 | `x86.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` |  | 347707 | `0d06d4700eee4154171aecf83206e1495e4b2d080f65a61d6841f984886b9054` | OK |
| 18 | `x86.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` |  | 347606 | `0e042998aed401e9f5b3ead9951a14f332fe1f733c9ee807de99519a89736093` | OK |
| 19 | `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | yes | 347535 | `975f90337b47198f3e7774c989c40e4187fd9aa1c9a9f00f32c20cc22fb06e13` | OK |
| 20 | `x86.bignum_neg_p521.BIGNUM_NEG_P521_CORRECT` |  | 347514 | `05480f1b252bd13feb0e2efce448a74c728143f4af306c3565ddd937a2115036` | OK |
| 21 | `x86.bignum_sub_p256.BIGNUM_SUB_P256_CORRECT` |  | 347569 | `db449bfc92c3d0bec98d61c786acc523f9ac7fbbb7fc0b9e97a26117465f1906` | OK |
| 22 | `x86.bignum_sub_p384.BIGNUM_SUB_P384_CORRECT` |  | 347648 | `a334547ac4e9b5a2a5826404fe152409d83bea20c49d4196fc803917a7b98982` | OK |
| | **total** | | **7,936,582** | | **22/22** |

Held-out manifests used:

| task | `--spent-manifest` |
| --- | --- |
| `arm.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | `research/receipts/spent-r4-arm.json` |
| `arm.bignum_add_sm2.BIGNUM_ADD_SM2_CORRECT` | `research/receipts/spent-r4-arm.json` |
| `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | `research/protocols/xcii1-arm-doubling-spent.json` |
| `arm.bignum_sub_sm2.BIGNUM_SUB_SM2_CORRECT` | `research/receipts/spent-r4-arm.json` |
| `x86.bignum_add_p256k1.BIGNUM_ADD_P256K1_CORRECT` | `research/protocols/xcii1-official-eval-spent.json` |
| `x86.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | `research/protocols/xcii1-official-eval-spent.json` |
| `x86.bignum_neg_p25519.BIGNUM_NEG_P25519_CORRECT` | `research/protocols/xcii1-official-eval-spent.json` |

Engine binaries at emission (match `research/sealed/frozen.json`):

| binary | bytes | sha256 |
| --- | ---: | --- |
| `target/release/emit` | 5,346,904 | `4787030171f8ae0529bd1e52ae15127af9070f8dab819095a768db0500d65f73` |
| `target/release/emit_x86` | 5,198,344 | `9665235773a2e71601243381b77740c0385773cabcef4bbb3ddd53184167d541` |

## 3. Syntactic check

Each answer was placed at `/tmp/finalattest/judge/<task>/answer.txt` and checked:

```
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/finalattest/judge 1)
Loaded per-problem timeouts for 2622 problems from timeout-map.json
... 22 x "<task>: syntactic check PASSED" ...
eval-20261207_150642
cap.sh: group=28963 rc=0 sampled_group_peak_rss_kb=392784 max_process_vmhwm_kb=226064
```

**22 PASSED, 0 FAILED.** Stamp **`eval-20261207_150642`**. No task was refused or removed; failure
list empty.

## 4. Official judge

Memory immediately before the run:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          65          54           0           6          59
Swap:            125          61          63
```

```
$ (cd .bench && ../tools/cap.sh --timeout 3600 12G -- bash run-answers.sh eval-20261207_150642 1)
... 22 x "Compiling" / 22 x "Running" ...
cap.sh: group=31344 rc=0 sampled_group_peak_rss_kb=1596100 max_process_vmhwm_kb=1579644
```

**rc=0; no timeout.** Memory cap 12G, parallelism 1.

## 5. Verdicts

```
$ (cd .bench && python3 collect-verdicts.py eval-20261207_150642 /tmp/finalattest/verdicts.csv)
SUMMARY,
OK,22
```

All 22 `<task>.judge.txt` files were read; each is exactly the two bytes `OK` (`od -c`:
`0000000   O   K` / `0000002`). A byte-exact check (`open(f,'rb').read() == b'OK'`) passes for
**22/22**. **22 judged, 22 OK, 0 fail, 0 missing.**

## 6. Corpus tally — 210/210 generated current-default artifacts attested

| class | source | count | verdict |
| --- | --- | ---: | --- |
| `Empty` reduced (87) | XCII.302 | 87 | OK |
| `Empty` reduced (remaining 54) | XCII.305 | 54 | OK |
| `NonEmpty` (full bridge) | XCII.312 | 25 | OK |
| `SAT` fallback (22) | XCII.302 | 22 | OK |
| `SAT` fallback (remaining 22) | **XCII.313 (this run)** | 22 | OK |
| **total** | | **210** | **OK** |

**141 reduced (XCII.302 87 + XCII.305 54) + 25 NonEmpty (XCII.312) + 44 SAT
(XCII.302 22 + this run 22) = 210 generated current-default artifacts**, each with a judge
verdict. The tally reaches **210/210 attested, 0 unattested.** This is derived from
`research/axis-a/dependency-sweep.json` (`fallback` 44, `reduced_path` 166 = 141 `Empty` +
25 `NonEmpty`; verdicts 109 OK + 76 missing + 25 syntactically-refused).

## 7. Scope and decision

- **Attestation, not coverage.** The 210 artifacts already counted as generated current-default
  artifacts; this run adds judge verdicts for the 22 that lacked one. **Coverage stays
  254/898.** No default, golden, coverage row, or frozen manifest was modified.
- **Current default is the unchanged full bridge.** All 22 emissions reproduce the sweep's
  recorded default bytes/hashes exactly, with no assembly env flags.
- **No held-out leakage beyond disclosure.** Held-out-marker tasks were emitted only through the
  `--spent --spent-manifest` path using the primary manifests already recorded in
  `research/axis-a/heldout-reemission.json`.
- **Result: positive.** Every one of the 22 returned `OK`; there is no failure or missing row.

## 8. Reproduce

```
$ python3 -c 'import json; d=json.load(open("research/axis-a/dependency-sweep.json")); \
    print([t["task"] for t in d["tasks"] if t["fallback"] and t["verdict"]!="OK"])'
$ <emit> --task <task> [--spent --spent-manifest <primary>] --mode answer --out /tmp/finalattest/<i>.answer
$ cp /tmp/finalattest/<i>.answer /tmp/finalattest/judge/<task>/answer.txt
$ (cd .bench && ../tools/cap.sh 12G -- python3 combine-answer-and-setup.py /tmp/finalattest/judge 1)
    # stamp eval-20261207_150642, 22 PASSED
$ (cd .bench && ../tools/cap.sh --timeout 3600 12G -- bash run-answers.sh eval-20261207_150642 1)
$ (cd .bench && python3 collect-verdicts.py eval-20261207_150642 /tmp/finalattest/verdicts.csv)
    # SUMMARY, OK,22
```

## 9. Artefacts

- `research/axis-a/current-default-attestation.json` — deterministic per-task record
  (task, arch, heldout, manifest, bytes, sha256, verdict, judge_bytes), sorted by task.
- `research/receipts/xcii313-full-attestation.md` — this receipt.
