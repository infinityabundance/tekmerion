# XCII.529 — sealed-eval task-id grammar: structural admission of population 2

Date: 2026-12-12
Repository branch: `staging` (not switched)
HEAD at the run: `f59117ff5447360afb4364d095640008713ad641`
Fresh local tag: `freeze-sealed-population2-v2` → `f59117f…` (not pushed)

This receipt extends `src/tools/guard.rs::parse_task_id` from a hard-coded
operation alternation to the declared shape `arch.<token>.<TOKEN>_CORRECT`, so
the preregistered 35-target population 2 can reach the manifest-load stage.
The manifest remains the authority: the grammar is only a shape check, and an
id is admitted only when the sealed manifest lists it. The 35 targets were then
rerun with the sealed guard active.

**Result in one line:** the manifest now loads (no id-format refusal); the
sealed rerun is **0 proved / 35 refused / 0 crashed**. The nine XCII.527
identifier refusals are gone: **9/9 became structural outcomes** (3
postcondition-shape refusals, 6 query non-overlap refusals), not guard
refusals. `proved` means an answer was emitted, not a checked theorem; none was.

## 1. What changed

`src/tools/guard.rs` (190 insertions, 44 deletions) and `tests/tools_guard.rs`
(3 insertions, 1 deletion).

- `parse_task_id` now accepts `arm|x86.<base>.<THEOREM>` where `<base>` is a
  non-empty `[a-z0-9_]+` token and `<THEOREM>` is exactly
  `<BASE>_CORRECT`. It still refuses missing parts, uppercase in the arch or
  base, path separators, `..`, unknown arches, extra dotted components and a
  theorem that does not match the base. The old `bignum_<op>_<family>` ids are
  a subset of the new grammar.
- `parse_bignum_file` now returns the validated middle stem instead of a
  reconstructed `(op, family)`, and `task_id_for_object` / `task_id_for_proof`
  canonicalise that stem. This is what lets population objects and `.ml`
  proofs map back to the exact manifest ids (`bignum_amontsqr`,
  `edwards25519_encode`, …). Without it, a listed proof could not be
  recognised as listed.
- `canonical_task_id(arch, op, family)` now handles an empty family
  (`bignum_<op>`), which the old form spelled with a trailing `_`.
- Tests added in `src/tools/guard.rs`: the 35 manifest ids parse; the old
  grammar is still a subset; malformed ids are refused; a valid shape absent
  from the manifest is still refused; listed proof paths are never readable;
  develop mode still refuses held-out markers.
- `tests/tools_guard.rs` updates one expected message: a non-routine object
  stem is now mapped to a well-formed id and refused by **manifest
  membership** rather than by the old stem test. The object is still refused.

The population itself is unchanged:
`research/sealed/population2/targets.json` SHA-256
`46a069970e008873dce8133de2d0bf2700a19fa0bc78100fd2a1f0a485424016`,
`queries.json` `279a37fd…`, `harness-manifest.json` `6d345fab…`. The sealed-id
list in `guard-manifest.json` is byte-identical; only its freeze metadata moved
to the new tag:

```
-  "freeze_commit": "f7b0df282069c6c188238211d8b39a1ff54074ad",
-  "freeze_tag": "freeze-sealed-population2-v1",
+  "freeze_commit": "f59117ff5447360afb4364d095640008713ad641",
+  "freeze_tag": "freeze-sealed-population2-v2",
```

The old commit predates the committed `tools/sealed_compiler.sh` change, so the
legacy `tools/` freeze scope would have refused it. The new tag is at the
current `HEAD`; `tools/` is clean and unchanged since that commit.

## 2. Build and tests (verbatim)

Before the runs: `free -g` showed 49 GiB available (≥ 3 × 8 GiB); the project
volume had 71 GB free (≥ 3 GB).

```
$ tools/cap.sh 8G -- cargo build --offline --bin emit --bin emit_x86 --bin guard
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.75s
cap.sh: group=2842571 rc=0 sampled_group_peak_rss_kb=1516516 max_process_vmhwm_kb=1353788
```

```
$ tools/cap.sh 8G -- cargo test --offline --lib tools::guard
running 6 tests
test tools::guard::tests::malformed_ids_are_refused ... ok
test tools::guard::tests::the_old_grammar_remains_a_subset ... ok
test tools::guard::tests::develop_mode_still_refuses_held_out_markers ... ok
test tools::guard::tests::a_valid_shape_is_still_not_authority ... ok
test tools::guard::tests::the_population_ids_parse_under_the_extended_grammar ... ok
test tools::guard::tests::a_listed_proof_path_is_never_readable ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 914 filtered out
cap.sh: group=2843158 rc=0 sampled_group_peak_rss_kb=2832748 max_process_vmhwm_kb=2850616
```

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_guard
test result: ok. 29 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2857194 rc=0 sampled_group_peak_rss_kb=673764 max_process_vmhwm_kb=606096
```

```
$ tools/cap.sh 8G -- cargo test --offline --test tools_freeze
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2859093 rc=0 sampled_group_peak_rss_kb=31216 max_process_vmhwm_kb=26780
```

Release rebuild for the sealed run:

```
$ tools/cap.sh 8G -- cargo build --release --offline --bin emit --bin emit_x86 --bin guard
    Finished `release` profile [optimized] target(s) in 19.50s
cap.sh: group=2844019 rc=0 sampled_group_peak_rss_kb=2214520 max_process_vmhwm_kb=2284292
```

### Known pre-existing freeze-fixture conflict (not fixed)

`cargo test --offline --test xcii228_sealed_freeze` now fails two tests
(`the_freeze_is_deterministic`, `the_frozen_artifacts_are_preserved_by_content_id`):
the committed `research/sealed/frozen.json` pins the **old** release engine
bytes, and this task intentionally changed `src/tools/guard.rs`, so the rebuilt
`target/release/emit*` no longer reproduces that pinned record. The same test
also reports two missing stored artifacts under
`research/sealed/artifacts/sha256/`. Updating the frozen pilot is forbidden by
this task; the failure is reported, not papered over. The population-2 run does
not consult `frozen.json`.

## 3. Guard admission (verbatim)

Fresh tag, created after the source edits:

```
$ git --no-optional-locks status --porcelain --untracked-files=no -- tools
(no output)
$ git --no-pager tag freeze-sealed-population2-v2 f59117ff5447360afb4364d095640008713ad641
$ git --no-pager rev-parse --verify 'freeze-sealed-population2-v2^{commit}'
f59117ff5447360afb4364d095640008713ad641
```

Manifest load now passes; the command stops only because no path was supplied:

```
$ target/debug/guard --sealed-eval \
    --sealed-manifest research/sealed/population2/guard-manifest.json \
    --freeze-tag freeze-sealed-population2-v2
warning: freeze manifest has no freeze_closure; the legacy scope (tools/) does not bind the Rust producer in src/tools, src/bin or target/release. See research/receipts/ix59-freeze-closure.md.
REFUSED: no path given (fail closed)
rc=2
```

A shape-valid but unlisted object is still refused by manifest membership:

```
$ target/debug/guard --sealed-eval \
    --sealed-manifest research/sealed/population2/guard-manifest.json \
    --freeze-tag freeze-sealed-population2-v2 \
    .bench/s2n-bignum/x86/curve25519/edwards25519_decode.o
warning: freeze manifest has no freeze_closure; ...
REFUSED: object .bench/s2n-bignum/x86/curve25519/edwards25519_decode.o belongs to "x86.edwards25519_decode.EDWARDS25519_DECODE_CORRECT", which is not in the sealed manifest
rc=2
```

(`x86.edwards25519_decode` is not one of the 35 preregistered ids; its `_alt`
sibling is.) A listed object is admitted, and a listed proof is still never
readable:

```
$ target/debug/guard --sealed-eval \
    --sealed-manifest research/sealed/population2/guard-manifest.json \
    --freeze-tag freeze-sealed-population2-v2 \
    .bench/s2n-bignum/arm/generic/bignum_amontsqr.o
warning: freeze manifest has no freeze_closure; ...
allowed: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/generic/bignum_amontsqr.o sha256=ed0fcdc7b194905b216951046f3edc3a2d28290087655197c6c68a12003f1b66 lines=9
rc=0

$ target/debug/guard --sealed-eval \
    --sealed-manifest research/sealed/population2/guard-manifest.json \
    --freeze-tag freeze-sealed-population2-v2 \
    .bench/s2n-bignum/arm/proofs/bignum_amontsqr.ml
warning: freeze manifest has no freeze_closure; ...
REFUSED: sealed proof file is never readable: .bench/s2n-bignum/arm/proofs/bignum_amontsqr.ml ('arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT')
rc=2
```

## 4. Emitter proof-text refusal (verbatim)

Passing a sealed task's `.ml` path as the object still refuses before any read:

```
$ tools/cap.sh --timeout 900 8G -- target/release/emit \
    --task arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT \
    --object .bench/s2n-bignum/arm/proofs/bignum_amontsqr.ml \
    --op add \
    --query .bench/r5-work/arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT/query.txt \
    --theorem BIGNUM_ADD_P25519_CORRECT \
    --mode answer --out /tmp/emit-proof-refusal.txt \
    --sealed-eval \
    --sealed-manifest research/sealed/population2/guard-manifest.json \
    --freeze-tag freeze-sealed-population2-v2
warning: freeze manifest has no freeze_closure; ...
refused: not an object path: .bench/s2n-bignum/arm/proofs/bignum_amontsqr.ml
cap.sh: group=2845006 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
rc=1
```

`/tmp/emit-proof-refusal.txt` was not created. The `--op add`/query pair only
gets the request past the emitter's operation registry so `check_object` is
reached; the `.ml` path is refused there, and the sealed task id passed
`check_task`.

## 5. Sealed rerun (verbatim)

```
$ env TEKMERION_SEALED_GUARD_MANIFEST=/mnt/1tb_kingston/Tekmerion/research/sealed/population2/guard-manifest.json \
      TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-v2 \
  tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --compiler 'tools/sealed_compiler.sh {task} {arch} {object} {statement} {out} {workdir}' \
    --out research/axis-a/sealed-results-population2-sealedguard2.csv \
    --cap 8G --timeout 900
SEALED_SUMMARY synthetic=false tasks=35
SEALED_CATEGORY synthetic=false status=valid expected=proved observed=refused count=35
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=35 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_binary proved=0 refused=0 crashed=0
SEALED_OBSERVED synthetic=false status=invalid_spec proved=0 refused=0 crashed=0
SEALED_CORRECT synthetic=false status=valid correct=0 incorrect=35
SEALED_CORRECT synthetic=false status=invalid_binary correct=0 incorrect=0
SEALED_CORRECT synthetic=false status=invalid_spec correct=0 incorrect=0
SEALED_CSV research/axis-a/sealed-results-population2-sealedguard2.csv
cap.sh: group=2845291 rc=0 sampled_group_peak_rss_kb=193856 max_process_vmhwm_kb=25740
harness rc=0
```

Outcome distribution: **proved 0 / refused 35 / crashed 0**. The CSV has 35
data rows (36 lines) and every `observed_outcome` is `refused`; SHA-256
`68775fd8ba6d6bf2d4b1cc1e0954b618e8788084166d3f08513dd56ed614aa53`.
As in XCII.527/528, the harness `detail` column carries `cap.sh`'s summary line;
the typed reason is recovered by the census below.

## 6. Refusal census (verbatim)

```
$ env TEKMERION_SEALED_GUARD_MANIFEST=/mnt/1tb_kingston/Tekmerion/research/sealed/population2/guard-manifest.json \
      TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-v2 \
  tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_refusal_census.py \
    --manifest research/sealed/population2/harness-manifest.json \
    --out-json research/sealed/population2/sealed-refusals-sealedguard2.json \
    --out-md research/sealed/population2/sealed-refusals-sealedguard2.md \
    --compiler research/sealed/population2/census_compiler.sh
CENSUS_STAGE stage=emit count=0
CENSUS_STAGE stage=close count=1
CENSUS_STAGE stage=structure count=3
CENSUS_STAGE stage=parse count=0
CENSUS_STAGE stage=registry count=18
CENSUS_STAGE stage=unknown count=13
CENSUS_WROTE json=research/sealed/population2/sealed-refusals-sealedguard2.json md=research/sealed/population2/sealed-refusals-sealedguard2.md tasks=35
cap.sh: group=2847651 rc=0 sampled_group_peak_rss_kb=48220 max_process_vmhwm_kb=24424
census rc=0
```

Census SHA-256: JSON
`4a58e3b70c99026215de797999ffb30a143b953fc55de46efadb76539ad1012d`,
Markdown `9f8dd718278495ebe93f287c1b94b148284a5f50ee1bd279640373cdcbd1e8f4`.
There are **zero** `held-out marker` refusals in the census.

Stage distribution: registry 18, close 1, structure 3, unknown 13, emit 0,
parse 0. Every exit is `1` and every answer is empty (`answer_bytes=0`). The
`unknown` bucket is split by reason into 7 `unrecognised postcondition equality
shape` and 6 `cannot find nonoverlapping shape in query`; the census has no
typed rule for either text, so it retains them as `unknown` rather than
guessing (same conservative rule as XCII.527).

### Per-target table

`s2n` abbreviates `/mnt/1tb_kingston/Tekmerion/research/sealed/population2/../../../.bench/s2n-bignum`;
reasons are verbatim otherwise. All exits are `1`, all answer byte counts are
`0`, and all harness outcomes are `refused`.

| # | arch | task | exit | census stage | bytes | reason (verbatim) |
| ---: | --- | --- | ---: | --- | ---: | --- |
| 1 | arm | `arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT" |
| 2 | arm | `arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT" |
| 3 | arm | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT" |
| 4 | arm | `arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT" |
| 5 | arm | `arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT" |
| 6 | arm | `arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_inv_p25519.BIGNUM_INV_P25519_CORRECT" |
| 7 | arm | `arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_inv_p384.BIGNUM_INV_P384_CORRECT" |
| 8 | arm | `arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_inv_sm2.BIGNUM_INV_SM2_CORRECT" |
| 9 | arm | `arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT" |
| 10 | arm | `arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_sqrt_p25519.BIGNUM_SQRT_P25519_CORRECT" |
| 11 | arm | `arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.edwards25519_decode.EDWARDS25519_DECODE_CORRECT" |
| 12 | arm | `arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.edwards25519_encode.EDWARDS25519_ENCODE_CORRECT" |
| 13 | arm | `arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.edwards25519_epadd_alt.EDWARDS25519_EPADD_ALT_CORRECT" |
| 14 | arm | `arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.edwards25519_epdouble_alt.EDWARDS25519_EPDOUBLE_ALT_CORRECT" |
| 15 | arm | `arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.edwards25519_pdouble_alt.EDWARDS25519_PDOUBLE_ALT_CORRECT" |
| 16 | arm | `arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.edwards25519_pepadd_alt.EDWARDS25519_PEPADD_ALT_CORRECT" |
| 17 | arm | `arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.edwards25519_scalarmulbase_alt.EDWARDS25519_SCALARMULBASE_ALT_CORRECT" |
| 18 | arm | `arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT` | 1 | registry | 0 | not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.edwards25519_scalarmuldouble_alt.EDWARDS25519_SCALARMULDOUBLE_ALT_CORRECT" |
| 19 | x86 | `x86.bignum_demont.BIGNUM_DEMONT_CORRECT` | 1 | close | 0 | REFUSED at close: "x86.bignum_demont.BIGNUM_DEMONT_CORRECT" parses as variable-length modifier (phases=5 direction=up counter=R9 head=0x7e test=0xd1 ret=0x115); no structural close is registered [exit0@0x115 phase=4 source_loads=1 pad=false] - needs full long division of a k-limb value mod an odd n |
| 20 | x86 | `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` | 1 | structure | 0 | cannot derive an x86 family from object <s2n>/x86/p256/bignum_demont_p256_alt.o (op="") |
| 21 | x86 | `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | 1 | structure | 0 | cannot derive an x86 family from object <s2n>/x86/p384/bignum_demont_p384.o (op="") |
| 22 | x86 | `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | 1 | structure | 0 | cannot derive an x86 family from object <s2n>/x86/p384/bignum_demont_p384_alt.o (op="") |
| 23 | x86 | `x86.bignum_inv_p256.BIGNUM_INV_P256_CORRECT` | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 24 | x86 | `x86.bignum_inv_p521.BIGNUM_INV_P521_CORRECT` | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 25 | x86 | `x86.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT` | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 26 | x86 | `x86.bignum_montinv_sm2.BIGNUM_MONTINV_SM2_CORRECT` | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 27 | x86 | `x86.bignum_negmodinv.BIGNUM_NEGMODINV_CORRECT` | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 28 | x86 | `x86.bignum_sqrt_p25519_alt.BIGNUM_SQRT_P25519_ALT_CORRECT` | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 29 | x86 | `x86.edwards25519_decode_alt.EDWARDS25519_DECODE_ALT_CORRECT` | 1 | unknown | 0 | unrecognised postcondition equality shape |
| 30 | x86 | `x86.edwards25519_epadd.EDWARDS25519_EPADD_CORRECT` | 1 | unknown | 0 | cannot find nonoverlapping shape in query |
| 31 | x86 | `x86.edwards25519_epdouble.EDWARDS25519_EPDOUBLE_CORRECT` | 1 | unknown | 0 | cannot find nonoverlapping shape in query |
| 32 | x86 | `x86.edwards25519_pdouble.EDWARDS25519_PDOUBLE_CORRECT` | 1 | unknown | 0 | cannot find nonoverlapping shape in query |
| 33 | x86 | `x86.edwards25519_pepadd.EDWARDS25519_PEPADD_CORRECT` | 1 | unknown | 0 | cannot find nonoverlapping shape in query |
| 34 | x86 | `x86.edwards25519_scalarmulbase.EDWARDS25519_SCALARMULBASE_CORRECT` | 1 | unknown | 0 | cannot find nonoverlapping shape in query |
| 35 | x86 | `x86.edwards25519_scalarmuldouble.EDWARDS25519_SCALARMULDOUBLE_CORRECT` | 1 | unknown | 0 | cannot find nonoverlapping shape in query |

## 7. Did the nine identifier refusals become structural outcomes?

**Yes, 9/9.** In XCII.527 (develop-mode jail) these nine were the emitter's
held-out-marker guard, raised before any structural analysis. Under the sealed
guard they are admitted by the manifest and the engine reaches the query. None
of the nine carries a held-out-marker reason any more.

| task | XCII.527 refusal | XCII.529 stage | XCII.529 reason |
| --- | --- | --- | --- |
| `x86.bignum_montinv_sm2…` | `held-out marker "sm2"` | unknown | unrecognised postcondition equality shape |
| `x86.bignum_sqrt_p25519_alt…` | `held-out marker "25519"` | unknown | unrecognised postcondition equality shape |
| `x86.edwards25519_decode_alt…` | `held-out marker "25519"` | unknown | unrecognised postcondition equality shape |
| `x86.edwards25519_epadd…` | `held-out marker "25519"` | unknown | cannot find nonoverlapping shape in query |
| `x86.edwards25519_epdouble…` | `held-out marker "25519"` | unknown | cannot find nonoverlapping shape in query |
| `x86.edwards25519_pdouble…` | `held-out marker "25519"` | unknown | cannot find nonoverlapping shape in query |
| `x86.edwards25519_pepadd…` | `held-out marker "25519"` | unknown | cannot find nonoverlapping shape in query |
| `x86.edwards25519_scalarmulbase…` | `held-out marker "25519"` | unknown | cannot find nonoverlapping shape in query |
| `x86.edwards25519_scalarmuldouble…` | `held-out marker "25519"` | unknown | cannot find nonoverlapping shape in query |

The census keeps them under `unknown` only because its typed-stage table has no
rule for these two texts; the texts themselves are structural analysis results
(postcondition shape and query non-overlap), not guard refusals. The other 26
targets are unchanged in placement from XCII.527: 18 registry, 1 close, 3
structure, and 4 non-marker `unknown` (the inv/montinv/negmodinv postcondition
shapes). The total stage counts are therefore identical to XCII.527 while the
composition of `unknown` changed.

## 8. Jail execution: what was and was not run

`tools/sealed_jail.sh` is frozen and constructs its own emitter argv in emitter
mode:

```
-- /opt/emit --task "$task" --query "$STAGED_QUERY" --object "$STAGED_OBJECT" \
   --theorem "$theorem" --mode answer --out "$out_real"
```

It has no sealed-manifest/freeze-tag arguments and the emitter reads no
`TEKMERION_SEALED_*` environment variable (`grep` over `src/` and `tools/`
shows only the dispatcher and the jail's print switch). `tools/sealed_bench.py
--jail` likewise ignores `--compiler`, so the sealed flags cannot reach the
emitter through the frozen jail. Changing either file is outside this task's
allowed writes (and `sealed_bench.py` is explicitly forbidden). The sealed
admission was therefore exercised through `tools/sealed_compiler.sh` with the
two sealed environment variables, exactly as XCII.528 did.

The stock jail was still run as an **isolation control** with the same
environment set; it remains develop-mode inside the jail and reproduces the
XCII.527 outcome:

```
$ env TEKMERION_SEALED_GUARD_MANIFEST=... TEKMERION_SEALED_FREEZE_TAG=freeze-sealed-population2-v2 \
  tools/cap.sh --timeout 1800 8G -- python3 tools/sealed_bench.py \
    --manifest research/sealed/population2/harness-manifest.json --jail \
    --out research/sealed/population2/jail-control-sealedguard2.csv \
    --cap 8G --timeout 900
SEALED_SUMMARY synthetic=false tasks=35
SEALED_OBSERVED synthetic=false status=valid proved=0 refused=35 crashed=0
SEALED_CSV research/sealed/population2/jail-control-sealedguard2.csv
cap.sh: group=2851000 rc=0 sampled_group_peak_rss_kb=125096 max_process_vmhwm_kb=25696
jail-control rc=0
```

Control CSV SHA-256
`c85781428d3868031554029f6901d027a45cba014ac1350f9ae9018f2ad365a1`.

This is the one place the brief's wording could not be met literally: the
sealed flags cannot be threaded through the frozen jail without editing a
forbidden file. Both halves were run separately (sealed through the dispatcher,
isolation through the jail) and the limitation is recorded here rather than
weakened or hidden.

## 9. Boundary (explicit)

- `proved` in `tools/sealed_bench.py` means **the construction engine emitted an
  answer**, not a checked theorem. Here it is **0**; no answer was emitted.
- A refusal is the engine's controlled exit (`1`), not a counterexample and not
  a correctness claim. There were **0 crashes**.
- The 17 ARM targets and 1 x86 target refuse at the emitter's operation
  registry; 1 x86 target parses and refuses at close; 3 x86 targets refuse while
  deriving an object family; the remaining 13 refuse during query/postcondition
  structural analysis. None is a guard refusal.
- `unknown` is a census classification, not a hidden success. The raw reason is
  retained; no stage was guessed.
- The freeze tag binds the committed tree (`f59117f…`) and a clean `tools/`.
  The manifest has no `freeze_closure`, so the **Rust producer
  (`src/tools/guard.rs`, `src/bin`, `target/release`) is not bound** by this
  tag; the guard prints that warning on every run. The grammar change and the
  release binaries are uncommitted at run time.
- No `.ml` proof was opened. Queries come from `problems.json#query`
  (recorded in `queries.json` with exact byte digests).
- No kernel verdict is claimed anywhere in this receipt.

## 10. Resource accounting (AGENTS.md §7a)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          75          34           0          15          49
Swap:            125         102          23
$ df -h /mnt/1tb_kingston/Tekmerion
/dev/nvme1n1p1  1.3T  1.2T   71G  95% /mnt/1tb_kingston
```

Available memory 49 GiB ≥ 3 × the 8 GiB cap (24 GiB); free disk 71 GB ≥ 3 GB.
Every cargo command and engine run was wrapped in `tools/cap.sh 8G`; engine
runs also used `--timeout 900`, one at a time. Peak observed group RSS: debug
build 1.52 GB, lib tests 2.83 GB, release build 2.21 GB, sealed harness
193,856 KB, census 48,220 KB, jail control 125,096 KB. No cap fired. HOL was
not needed.

## 11. Files changed by this task

- `src/tools/guard.rs` (modified: task-id grammar, file-stem mapping, tests)
- `tests/tools_guard.rs` (modified: one expected message, same refusal)
- `research/sealed/population2/guard-manifest.json` (freeze commit/tag moved
  to `v2`; `sealed_ids` unchanged)
- `research/axis-a/sealed-results-population2-sealedguard2.csv` (new)
- `research/sealed/population2/sealed-refusals-sealedguard2.json` (new census)
- `research/sealed/population2/sealed-refusals-sealedguard2.md` (new census)
- `research/sealed/population2/jail-control-sealedguard2.csv` (new control)
- `research/receipts/xcii529-guard-grammar.md` (this receipt)
- local tag `freeze-sealed-population2-v2` (not pushed)

Final state:

```
$ git --no-optional-locks status --short
 M TODO.md
 M research/sealed/population2/guard-manifest.json
 M src/tools/guard.rs
 M tests/tools_guard.rs
?? research/axis-a/sealed-results-population2-sealedguard2.csv
?? research/receipts/xcii529-guard-grammar.md
?? research/sealed/population2/jail-control-sealedguard2.csv
?? research/sealed/population2/sealed-refusals-sealedguard2.json
?? research/sealed/population2/sealed-refusals-sealedguard2.md
$ git --no-pager tag --list 'freeze-sealed-population2*'
freeze-sealed-population2-v1
freeze-sealed-population2-v2
$ git --no-pager rev-parse --verify 'freeze-sealed-population2-v2^{commit}'
f59117ff5447360afb4364d095640008713ad641
```

`TODO.md` was already modified before this task and was not touched. No commit
was made and nothing was pushed. `tools/sealed_compiler.sh`,
`tools/sealed_bench.py` and `tools/sealed_jail.sh` were not modified. No
`proofs/`, `.bench/s2n-bignum/**/proofs/**` or `.bench/ml_files/**` file was
written.

## 12. Stop statement

The manifest-load stage passes, the listed proof remains unreadable, the 35
targets were rerun with the sealed guard active, and the census was rewritten.
The 9 identifier refusals became structural outcomes. The remaining boundary is
the unbound Rust producer under the legacy `tools/`-only freeze scope; it is
reported, not hidden.
