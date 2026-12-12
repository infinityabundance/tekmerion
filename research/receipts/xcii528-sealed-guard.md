# XCII.528 — sealed population 2 under the `sealed-eval` guard: manifest, freeze tag, and the grammar refusal

Date: 2026-12-12
Repository branch: `staging` (not switched)
Host: `linux` (125 GiB RAM; 51 GiB available before the runs)

**Result in one line.** The new `sealed-eval` guard manifest
`research/sealed/population2/guard-manifest.json` (35 ids, SHA-256
`0fa3d1dd8d4a2e1d8c6fa832be8833495038bcc5167ce023477728269bb1b055`) is
**refused at manifest load** by `target/debug/guard`:
`REFUSED: sealed id is not in the declared format: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT"`.
The 35 ids use operation tokens the sealed-set grammar does not admit
(`amontsqr`, `demont`, `edwards25519`, `inv`, `montinv`, `negmodinv`, `sqrt`),
and `src/**` is a forbidden write, so the guard was **not** weakened. The
population was still rerun through the new opt-in path: **0 proved / 35 refused
/ 0 crashed**, every refusal at sealed-manifest validation (census stage
`unknown`), i.e. before any object decode. The 9 XCII.527 identifier-level
refusals did **not** become structural outcomes: all 35 are refused one stage
earlier. `proved` means an answer was emitted, not a checked theorem; none was.

## 1. Inputs

- `research/sealed/population2/targets.json` — SHA-256
  `46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016`.
- `research/sealed/population2/harness-manifest.json` — SHA-256
  `6d345fab10b63ec9092a089fcb64b6db2462663258aa887c8a76ebdc3ad48919`.
- `research/sealed/population2/queries.json` — SHA-256
  `279a37fdac20924b49dcadceca0622865ad53b109323ef5ceaac76345fc3fe56`.
- Frozen pilot untouched (recomputed just now):
  `research/sealed/targets.json` `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`,
  `research/sealed/queries.json` `431db5a8398a12ca0b62fc003d5e485daca0dc598cbd3353ecdead10e6ff8381`,
  `research/sealed/harness-manifest.json` `4ceee85b745564548e789d7fec15c078da107e2a58e08cd5e6d2fc93ca1b7912`,
  `research/sealed/frozen.json` `3ffec9187c250c8082780919484a99a4060633969fc963e4f6a41c6dbb798b86`.

No `.bench/s2n-bignum/**/proofs/**` and no `.bench/ml_files/**` file was opened.
No `.ml` proof text was read.

## 2. The guard manifest

Schema accepted by `src/tools/guard.rs` (`MANIFEST_KEYS`): `freeze_commit`,
`freeze_tag`, `sealed_ids`, `note` (no `freeze_closure`, so the legacy
`tools/` verifier scope applies). `freeze_commit` is a real 40-hex SHA-1;
`sealed_ids` is exactly the 35 ids of `targets.json`.

```json
{
  "freeze_commit": "f7b0df282069c6c188238211d8b39a1ff54074ad",
  "freeze_tag": "freeze-sealed-population2-v1",
  "sealed_ids": [
    "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT",
    "arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT",
    "arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT",
    "arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT",
    "arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT",
    "arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT",
    "arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT",
    "arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT",
    "arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT",
    "arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT",
    "arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT",
    "arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT",
    "arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT",
    "arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT",
    "arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT",
    "arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT",
    "arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT",
    "arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT",
    "x86.bignum_demont.BIGNUM_DEMONT_CORRECT",
    "x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT",
    "x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT",
    "x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT",
    "x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT",
    "x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT",
    "x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT",
    "x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT",
    "x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT",
    "x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT",
    "x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT",
    "x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT",
    "x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT",
    "x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT",
    "x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT",
    "x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT",
    "x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT"
  ],
  "note": "XCII.527 fresh 35-target population (18 ARM + 17 x86, 7 ops: amontsqr, demont, edwards25519, inv, montinv, negmodinv, sqrt). Freeze tag is local and unpushed. Sealed-eval scope via the legacy tools/ verifier (no freeze_closure). IDs are exactly research/sealed/population2/targets.json."
}
```

## 3. The freeze tag

```
$ git --no-optional-locks status --short -- tools src
(no output)
$ git tag freeze-sealed-population2-v1
TAG_CREATED
$ git --no-pager rev-parse --verify 'freeze-sealed-population2-v1^{commit}'
f7b0df282069c6c188238211d8b39a1ff54074ad
$ git --no-pager show-ref --tags freeze-sealed-population2-v1
f7b0df282069c6c188238211d8b39a1ff54074ad refs/tags/freeze-sealed-population2-v1
```

The tag is **lightweight, local, and unpushed**. It points at the current
`HEAD` (`f7b0df28…`), which is also the manifest `freeze_commit`.

## 4. Guard validation — decisive refusal

```
$ target/debug/guard --sealed-eval \
    --sealed-manifest research/sealed/population2/guard-manifest.json \
    --freeze-tag freeze-sealed-population2-v1
REFUSED: sealed id is not in the declared format: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT"
rc=2
```

The refusal comes from `load_sealed_manifest`, **before** any tag, commit or
`tools/` cleanliness check runs.

### Control: tag/commit/cleanliness are not the cause

A temporary diagnostic manifest with **one grammar-valid id** and the same
commit and tag (created while `tools/` was still clean):

```
$ cat /tmp/guard-control-manifest.json
{
  "freeze_commit": "f7b0df282069c6c188238211d8b39a1ff54074ad",
  "freeze_tag": "freeze-sealed-population2-v1",
  "sealed_ids": ["arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT"],
  "note": "diagnostic control: one grammar-valid id, same commit/tag; not the sealed manifest"
}
$ target/debug/guard --sealed-eval \
    --sealed-manifest /tmp/guard-control-manifest.json \
    --freeze-tag freeze-sealed-population2-v1
warning: freeze manifest has no freeze_closure; the legacy scope (tools/) does not bind the Rust producer in src/tools, src/bin or target/release. See research/receipts/ix59-freeze-closure.md.
REFUSED: no path given (fail closed)
rc=2
```

`verify_freeze` **passed** (tag resolved to the manifest commit; `tools/` was
clean and equal to the commit); the CLI then refused only because no path was
supplied. So the sole blocker for the real manifest is the id grammar.

## 5. Why the grammar refuses the population

`src/tools/guard.rs::parse_task_id` admits only these operation tokens:

```
"add" | "sub" | "neg" | "double" | "triple" | "half" | "sqr" | "mul"
```

and for `bignum_*` ids it strips a mandatory `bignum_` prefix, splits
`op_family`, and requires the family to match `[a-z0-9_]{1,32}` and the theorem
name to be `BIGNUM_<OP>_<FAMILY>_CORRECT`. Population 2 uses:

```
amontsqr, demont, edwards25519, inv, montinv, negmodinv, sqrt
```

None is admitted; and the `edwards25519_*` ids do not start with `bignum_` at
all. `load_sealed_manifest` therefore fails closed on the first sorted invalid
id and refuses the whole manifest. Extending this grammar would require editing
`src/tools/guard.rs`, which this task forbids, and would weaken the declared
sealed-set scope. It was not done.

## 6. `tools/sealed_compiler.sh`: opt-in sealed guard

The dispatcher now reads two environment variables:

- `TEKMERION_SEALED_GUARD_MANIFEST` — path to the sealed manifest;
- `TEKMERION_SEALED_FREEZE_TAG` — the freeze tag.

When **both** are set, the emitter is invoked with its real sealed-eval flags,
`--sealed-eval --sealed-manifest PATH --freeze-tag TAG` (this tree has no
literal `--guard`/`--guard-manifest` flag; `guard::ModeArgs` names them
`sealed_manifest`/`freeze_tag`). Setting exactly one is a usage error (exit 2).
With neither set the extra argument vector is empty and the invocation is
unchanged.

Default-path evidence (`bash -x`, no env vars) — the `exec` words end at
`--out`, exactly as before:

```
$ tools/cap.sh --timeout 900 8G -- bash -x tools/sealed_compiler.sh \
    <task> x86 <object> <query> /tmp/.../default2.txt /tmp/.../wd
+ guard_freeze_tag=
+ guard_args=()
+ '[' -n '' ']'
+ '[' -n '' ']'
+ exec .../target/release/emit_x86 --task ... --query ... --object ... --mode answer --out /tmp/.../default2.txt
ROUTE_REASON reason=deferred-op task=x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT
refused: held-out marker "25519" in task "x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT"
cap.sh: group=2832412 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

So the default develop-mode invocation still refuses exactly as before.

Half-set environment fails closed:

```
$ TEKMERION_SEALED_GUARD_MANIFEST=research/sealed/population2/guard-manifest.json \
    tools/sealed_compiler.sh <task> x86 <object> <query> /tmp/.../half.txt /tmp/.../wd
sealed_compiler: TEKMERION_SEALED_GUARD_MANIFEST and TEKMERION_SEALED_FREEZE_TAG must both be set
rc=2
```

Sealed path on one target (both variables set): the guard refusal propagates as
a controlled emitter refusal (exit 1):

```
$ TEKMERION_SEALED_GUARD_MANIFEST=... TEKMERION_SEALED_FREEZE_TAG=... \
    tools/cap.sh --timeout 900 8G -- tools/sealed_compiler.sh \
    x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT x86 <object> <query> /tmp/.../sealed.txt /tmp/.../wd
refused: sealed id is not in the declared format: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT"
cap.sh: group=2829657 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
rc=1
```

## 7. Rerun of the 35 targets

The guard flags cannot be threaded through `tools/sealed_jail.sh` (its emitter
argv is fixed, and that file is not an allowed write), so the sealed guard was
exercised through the dispatcher — the only organ that carries the opt-in path.
This does not change the outcome: the guard's refusal is at manifest load,
before any filesystem/git check the jail would affect.

```
$ export TEKMERION_SEALED_GUARD_MANIFEST=research/sealed/population2/guard-manifest.json
$ export TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-v1
$ tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --compiler 'tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' \
    --out research/axis-a/sealed-results-population2-sealedguard.csv --cap 8G --timeout 900
SEALED_SUMMARY synthetic=false tasks=35
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=35
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=35 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=35
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV research/axis-a/sealed-results-population2-sealedguard.csv
cap.sh: group=2829704 rc=0 sampled_group_peak_rss_kb=121304 max_process_vmhwm_kb=25712
harness rc=0
```

Outcome distribution: **proved 0 / refused 35 / crashed 0**. The CSV has 35
rows, SHA-256
`6ee72e426cfef3ebb8c7db9d611f28214773118aeb7be5dc68fcdfd0a73e686c`. (The
harness `detail` column is `cap.sh`'s summary line; the emitter's typed reason
is recovered by the census.)

## 8. Fresh refusal census

```
$ export TEKMERION_SEALED_GUARD_MANIFEST=research/sealed/population2/guard-manifest.json
$ export TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-v1
$ tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_refusal_census.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --out-json research/sealed/population2/sealed-refusals-sealedguard.json \
    --out-md research/sealed/population2/sealed-refusals-sealedguard.md \
    --compiler research/sealed/population2/census_compiler.sh
CENSUS_STAGE stage=emit count=0
CENSUS_STAGE stage=close count=0
CENSUS_STAGE stage=structure count=0
CENSUS_STAGE stage=parse count=0
CENSUS_STAGE stage=registry count=0
CENSUS_STAGE stage=unknown count=35
CENSUS_WROTE json=research/sealed/population2/sealed-refusals-sealedguard.json md=research/sealed/population2/sealed-refusals-sealedguard.md tasks=35
cap.sh: group=2830601 rc=0 sampled_group_peak_rss_kb=35024 max_process_vmhwm_kb=24432
census rc=0
```

Census SHA-256: JSON
`21a98282a75f983957f8116247303b8dd72d1d19b4401452c1bf034d287482bf`, Markdown
`51c6ee1efc0faaae73f60c403e1ae613dccccc4476a0438efd58e0a7e1734b73`.

**Every one of the 35 rows carries the same verbatim reason:**

> R1 = `refused: sealed id is not in the declared format: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT"`

The manifest is validated as a whole at load, so whichever target is requested,
the first sorted invalid id produces the same refusal. All exits are `1`; every
answer is empty (`answer_bytes=0`).

### Per-target table

| # | arch | task | harness | census stage | exit | answer bytes |
|---|---|---|---|---|---|---|
| 1 | arm | `arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT` | refused | unknown | 1 | 0 |
| 2 | arm | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | refused | unknown | 1 | 0 |
| 3 | arm | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | refused | unknown | 1 | 0 |
| 4 | arm | `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | refused | unknown | 1 | 0 |
| 5 | arm | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | refused | unknown | 1 | 0 |
| 6 | arm | `arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT` | refused | unknown | 1 | 0 |
| 7 | arm | `arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT` | refused | unknown | 1 | 0 |
| 8 | arm | `arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT` | refused | unknown | 1 | 0 |
| 9 | arm | `arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT` | refused | unknown | 1 | 0 |
| 10 | arm | `arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT` | refused | unknown | 1 | 0 |
| 11 | arm | `arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT` | refused | unknown | 1 | 0 |
| 12 | arm | `arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT` | refused | unknown | 1 | 0 |
| 13 | arm | `arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 14 | arm | `arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 15 | arm | `arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 16 | arm | `arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 17 | arm | `arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 18 | arm | `arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 19 | x86 | `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | refused | unknown | 1 | 0 |
| 20 | x86 | `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 21 | x86 | `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | refused | unknown | 1 | 0 |
| 22 | x86 | `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 23 | x86 | `x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT` | refused | unknown | 1 | 0 |
| 24 | x86 | `x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT` | refused | unknown | 1 | 0 |
| 25 | x86 | `x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT` | refused | unknown | 1 | 0 |
| 26 | x86 | `x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT` | refused | unknown | 1 | 0 |
| 27 | x86 | `x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT` | refused | unknown | 1 | 0 |
| 28 | x86 | `x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 29 | x86 | `x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT` | refused | unknown | 1 | 0 |
| 30 | x86 | `x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT` | refused | unknown | 1 | 0 |
| 31 | x86 | `x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT` | refused | unknown | 1 | 0 |
| 32 | x86 | `x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT` | refused | unknown | 1 | 0 |
| 33 | x86 | `x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT` | refused | unknown | 1 | 0 |
| 34 | x86 | `x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT` | refused | unknown | 1 | 0 |
| 35 | x86 | `x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT` | refused | unknown | 1 | 0 |

Reason for every row: R1 (above). `unknown` is the census's classification for a
refusal with no typed stage rule; the raw line is retained verbatim.

## 9. Did the 9 identifier refusals become structural outcomes?

**No.** In XCII.527 nine refusals were the emitter's develop-mode identifier
guard (`"25519"` ×8, `"sm2"` ×1), raised after the task id was seen. Under the
new sealed guard all 35 targets are refused earlier: `load_sealed_manifest`
rejects the whole manifest before the emitter reaches `check_task`, the object
decode, or any structural route. There is therefore **no structural outcome for
any target**, and the 9 identifier refusals did not become structural; they were
subsumed by the manifest-format refusal, which is a distinct, earlier cause.

## 10. Second independent guard refusal (cleanliness)

After `tools/sealed_compiler.sh` was extended (an uncommitted working-tree
change), the *control* manifest with a grammar-valid id is refused by the
legacy `verify_freeze` scope, proving the cleanliness check fires independently:

```
$ target/debug/guard --sealed-eval \
    --sealed-manifest /tmp/guard-control-manifest.json \
    --freeze-tag freeze-sealed-population2-v1
warning: freeze manifest has no freeze_closure; the legacy scope (tools/) does not bind the Rust producer in src/tools, src/bin or target/release. See research/receipts/ix59-freeze-closure.md.
REFUSED: working tree has changes to tracked files under tools/: M tools/sealed_compiler.sh
rc=2

$ git --no-optional-locks status --porcelain --untracked-files=no -- tools
 M tools/sealed_compiler.sh
```

So even with a grammar-valid manifest, the sealed run cannot start with an
uncommitted `tools/` change under the legacy scope. Both refusals are reported;
neither was weakened. Per the stop condition, the sealed run stops here.

## 11. Boundary (explicit)

- `proved` in `tools/sealed_bench.py` means **the construction engine emitted an
  answer**, not a checked theorem. Here it is **0**; no answer was emitted.
- A refusal is the engine's controlled exit, not a counterexample and not a
  correctness claim. There were **0 crashes**.
- The sealed guard was exercised through `tools/sealed_compiler.sh`, not the
  bubblewrap jail. `tools/sealed_jail.sh` is not an allowed write and its emitter
  argv is fixed; moreover the guard's manifest-load refusal happens before any
  filesystem or git check the jail would influence. The XCII.527 jail run
  remains the isolation control; this receipt is about the guard's admission of
  the population, not about isolation.
- No `.ml` proof was opened. Queries come from
  `problems.json#query`, recorded with exact byte digests.
- No kernel verdict is claimed anywhere in this receipt.

## 12. Resource accounting (AGENTS.md §7a)

Before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          74          35           1          17          51
Swap:            125         101          24
$ df -h /mnt/1tb_kingston/Tekmerion
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T   72G  95% /mnt/1tb_kingston
```

Available memory 51 GiB ≥ 3 × the 8 GiB cap (24 GiB); free disk 72 GB ≥ 3 GB.
Every engine run was bounded by `tools/cap.sh --timeout 900 8G`, run
sequentially (one at a time). Peak observed RSS: harness 121,304 KB, census
35,024 KB. No cap fired. HOL was not needed.

## 13. Files changed by this task

- `research/sealed/population2/guard-manifest.json` (new)
- `tools/sealed_compiler.sh` (modified: opt-in sealed-guard env vars; default
  invocation unchanged)
- `research/axis-a/sealed-results-population2-sealedguard.csv` (new harness output)
- `research/sealed/population2/sealed-refusals-sealedguard.json` (new census)
- `research/sealed/population2/sealed-refusals-sealedguard.md` (new census)
- `research/receipts/xcii528-sealed-guard.md` (this receipt)
- local tag `freeze-sealed-population2-v1` (not pushed)

Working tree and tag at the end:

```
$ git --no-optional-locks status --short
 M TODO.md
 M tools/sealed_compiler.sh
?? research/axis-a/sealed-results-population2-sealedguard.csv
?? research/sealed/population2/guard-manifest.json
?? research/sealed/population2/sealed-refusals-sealedguard.json
?? research/sealed/population2/sealed-refusals-sealedguard.md
$ git --no-pager tag --list 'freeze-sealed-population2*'
freeze-sealed-population2-v1
$ git --no-pager rev-parse --verify 'freeze-sealed-population2-v1^{commit}'
f7b0df282069c6c188238211d8b39a1ff54074ad
```

`TODO.md` was already modified before this task and was not touched. No source
file under `src/**` was modified; no commit was made; nothing was pushed.

## 14. Stop statement

Two guard refusals were reached (the manifest grammar, and the legacy-scope
`tools/` cleanliness control). The guard was not weakened: extending the
task-id grammar would require `src/**`, which is forbidden, and dropping the
`tools/` cleanliness check would remove the freeze binding. The sealed-eval
admission of this 35-target population is therefore **blocked**, and the
blocker is recorded here rather than worked around.
