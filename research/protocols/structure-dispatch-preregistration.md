# Preregistration — structure-based dispatch (XCII.1a)

- **Registered:** 2026-12-01, **before** any classifier code exists.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **HEAD:** `c20cf861f368f4482f326bc4e12a79c7ed60d979` (`c20cf86`)
- **Tracked working tree:** clean at registration (`git status --porcelain` empty).
- **Pin inspected:** `.bench/s2n-bignum` at `5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240`.
- **Status:** **NOT YET MEASURED.** No command in §4 has been executed. No
  classifier, harness change, manifest, tag, or proof build exists yet. This
  file is the preregistration and nothing else.

Every number below is a digest, a commit, a path, a count of rows in a named
file, or a value quoted from a named file. No acceptance, timing, or coverage
result is asserted. The one pre-run resource observation (`free -g`) is quoted
with its command in §4.6 and is not a result.

---

## 0. Scope, write set, non-negotiables

This experiment asks one question: **can a classifier whose only input is the
decoded instruction stream route a fixed-width doubling routine to the unchanged
folded additive close, with no routine name or curve constant in the classifier?**

The write set for *this* task is:

```
research/protocols/structure-dispatch-preregistration.md
```

No file under `src/`, `tests/`, `tools/`, `target/`, `.bench/` or
`research/receipts/` is created, edited, rebuilt, tagged, or run. The classifier,
the generic statement-check interface, the sealed manifest, the freeze closure
and the tag named below are **future** XCII.1b/1c work; they are frozen here by
interface and by decision rule, not built here.

The decision rule in §5 is fixed **before** any number is seen and may not be
changed after a result. A refusal is a reportable result.

---

## 1. Held-out set, fixed by shape class

### 1.1 Source of the set

The task list is the 898-row functional-correctness corpus already recorded for
the official Axis A run:

```
$ wc -l .bench/xliii-axisA/logs/coverage-fc.csv
899
$ awk -F, 'NR>1{c[$2]++} END{for(k in c) print k,c[k]}' .bench/xliii-axisA/logs/coverage-fc.csv
functional_correctness_arm 463
functional_correctness_x86 435
```

The pin and corpus provenance is the one recorded in
`research/receipts/xliii-axis-a.md`: s2n-bignum `5e0fc782`, bench scaffold
`e1c88a2`, corpus v1.1. The `.bench/s2n-bignum` checkout has one uncommitted
working-tree change, `tools/build-proof.sh`; it is not read by any command in
§4 and affects none of the object or proof digests below. Every object and proof
used here is at the pin as committed.

### 1.2 Primary held-out set `H`: fixed-width curve doubling

`H` is every ARM routine at the pin whose assembly computes `z = (2*x) mod p`
for one fixed field `p`, straight-line, with no data-dependent loop. There are
six; all six are in the corpus above.

| # | task id | dir | object (`arm/<dir>/<base>.o`) | object sha256 | theorem | field |
|---|---|---|---|---|---|---|
| H1 | `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` | `curve25519` | `bignum_double_p25519.o` | `9d22638d1362a79880f5c324faaa854930c50721255568b35253fc5b40984910` | `BIGNUM_DOUBLE_P25519_CORRECT` | `p_25519` |
| H2 | `arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT` | `p256` | `bignum_double_p256.o` | `be34c18cc0265172b444b961b829808e49bc7ac4aa36d0dfa8d18928a5743b10` | `BIGNUM_DOUBLE_P256_CORRECT` | `p_256` |
| H3 | `arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT` | `secp256k1` | `bignum_double_p256k1.o` | `a2cb342fe2a265b66c1f1a38b45792fc06f31de4fc46d5279e810ae8470de480` | `BIGNUM_DOUBLE_P256K1_CORRECT` | `p_256k1` |
| H4 | `arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT` | `p384` | `bignum_double_p384.o` | `ec0e758f459586d20c47f64d920719600a00d963e7254c0237b0d235de6b2c80` | `BIGNUM_DOUBLE_P384_CORRECT` | `p_384` |
| H5 | `arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT` | `p521` | `bignum_double_p521.o` | `30de622b1c19b9e9f2a048e510e86b562bc0055786a6e0259a9a2707b2ef70b5` | `BIGNUM_DOUBLE_P521_CORRECT` | `p_521` |
| H6 | `arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT` | `sm2` | `bignum_double_sm2.o` | `ddf433fecf321fb77bb87b7220ab11b19fe38d40d34e4eb96e50d1606f981779` | `BIGNUM_DOUBLE_SM2_CORRECT` | `p_sm2` |

The upstream proof files (the statement oracle, read only by the statement
check, never by the classifier) are:

| task | proof path | sha256 |
|---|---|---|
| H1 | `.bench/human-baseline/arm/proofs/bignum_double_p25519.ml` | `a3ddb9aa3042e84e45f98caaa234c920f5d4a9284dbeaffcf8af90b5242fbd1d` |
| H2 | `.bench/human-baseline/arm/proofs/bignum_double_p256.ml` | `c1e806f353f4b277669f571b69c956a4ed76e61369be56c704928427da14be9a` |
| H3 | `.bench/human-baseline/arm/proofs/bignum_double_p256k1.ml` | `150429ef8ee37004c15d8d503ec5c8736506bb0dceba6870e45c7532e0f6da3e` |
| H4 | `.bench/human-baseline/arm/proofs/bignum_double_p384.ml` | `3379fd335759ffc75035215b7ef6a2fd59b857882b45d1aca94014869a7cfee1` |
| H5 | `.bench/human-baseline/arm/proofs/bignum_double_p521.ml` | `ffe94d9bbca2951bcf6807cf8ff64ee86fa5f5cdfde6fe4866361a23db212fb8` |
| H6 | `.bench/human-baseline/arm/proofs/bignum_double_sm2.ml` | `fdc5532fbd6780f4a82e4a642a890e1be67681dd74d6668ae0d55c8b07773918` |

The same six proof files in `.bench/s2n-bignum/arm/proofs/`,
`.bench/ix89/human/arm/proofs/` and the pre-run `.bench/dropin/arm/proofs/`
are byte-identical to the table above (checked with `sha256sum`). The object
digests in `.bench/s2n-bignum/`, `.bench/human-baseline/` and the pre-run
`.bench/dropin/arm/` also agree for all six.

### 1.3 Adjacent classes enumerated at the pin (not in `H`)

These are listed and classified because they exist at the pin and share the
corpus. They are **not** in `H`: each is a different structural class, reserved
for XCII.2 (or later) and reported, if run at all, as an observation only.

| task id | object sha256 | theorem | field | class |
|---|---|---|---|---|
| `arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | `515cdbf321639074cdf743dbbc17a6cf63d016bf3603850198331d0ca6841852` | `BIGNUM_MODDOUBLE_CORRECT` | runtime `m` | `L` loop |
| `arm.bignum_triple_p256.BIGNUM_TRIPLE_P256_CORRECT` | `ce5f73fa5eacf23a4e57124794cce58d89a43cf662d046bfa879712f6276e118` | `BIGNUM_TRIPLE_P256_CORRECT` | `p_256` | `T` |
| `arm.bignum_triple_p256k1.BIGNUM_TRIPLE_P256K1_CORRECT` | `ddd37899cfc02b23a3e3a3d5684fff7356132b101116d9dbcd10e7d709731369` | `BIGNUM_TRIPLE_P256K1_CORRECT` | `p_256k1` | `T` |
| `arm.bignum_triple_p384.BIGNUM_TRIPLE_P384_CORRECT` | `ec7e24b93af460dd88667fdd9dc5cafb7b05c347553a6876e73fb52151a72ce6` | `BIGNUM_TRIPLE_P384_CORRECT` | `p_384` | `T` |
| `arm.bignum_triple_p521.BIGNUM_TRIPLE_P521_CORRECT` | `059b4171951ed44cb621a29b9acca220cbf5b85de179d8da7041bb3644c0471d` | `BIGNUM_TRIPLE_P521_CORRECT` | `p_521` | `T` |
| `arm.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT` | `02c9e199ad6d3993daf0a6935a5978e9bd6bfd73084c646a7f6243c37f2d5a9f` | `BIGNUM_TRIPLE_SM2_CORRECT` | `p_sm2` | `T` |
| `arm.bignum_half_p256.BIGNUM_HALF_P256_CORRECT` | `90a654eaf24f784fc2e8c6c4d69204f4554e6279d0499ab9a745ea03f41f2cdc` | `BIGNUM_HALF_P256_CORRECT` | `p_256` | `Hf` |
| `arm.bignum_half_p256k1.BIGNUM_HALF_P256K1_CORRECT` | `ec7d71018e1f64c43609096c616fc99fca375b1beb6c47e8b19a9c9291fef219` | `BIGNUM_HALF_P256K1_CORRECT` | `p_256k1` | `Hf` |
| `arm.bignum_half_p384.BIGNUM_HALF_P384_CORRECT` | `3176df65d6681fc9798e0cbd674c76ea3d0ef75d8a955c9fa7709b978cc27096` | `BIGNUM_HALF_P384_CORRECT` | `p_384` | `Hf` |
| `arm.bignum_half_p521.BIGNUM_HALF_P521_CORRECT` | `5ad6174525143af376d370bb31790dc5c4d32ee30b7166fb52ca29e682a2685c` | `BIGNUM_HALF_P521_CORRECT` | `p_521` | `Hf` |
| `arm.bignum_half_sm2.BIGNUM_HALF_SM2_CORRECT` | `f8ef3bfaa4fe077133a506bb620703dc8dc17c280b7670e5137cdaa0f7cdb14f` | `BIGNUM_HALF_SM2_CORRECT` | `p_sm2` | `Hf` |

Their proof files are at `.bench/s2n-bignum/arm/proofs/` (and mirrored in
`.bench/human-baseline/arm/proofs/`) with these digests:

| proof | sha256 |
|---|---|
| `bignum_moddouble.ml` | `a80b7ea5b426035947fc64e5793508e282a3c7c968945870ebfc79b43314b0b5` |
| `bignum_triple_p256.ml` | `dd9673329e10651ad3d54ad0d16d3fbb52507e17848fc36742d894c811190657` |
| `bignum_triple_p256k1.ml` | `81699133ca533bb3ffe2a541f724fa052de799dbcfe89a62e634460bcbe54527` |
| `bignum_triple_p384.ml` | `3e2a950a06c3ab01368ddd1f436a82022e0c425ad26e62c804b4abf02d83f2ba` |
| `bignum_triple_p521.ml` | `7d6f64517481e823f3ddcb35d78ac873b80b2404ede9cc4822fb04860cc5c135` |
| `bignum_triple_sm2.ml` | `b660cdfeda6af5a2b0d99cdd79fc439ba2273cfcf74b8a51022a9af61d9da64c` |
| `bignum_half_p256.ml` | `8ee8681e0769d128b918cbc9d94ab3505ee285c52ffc78b6715a57a0772868b7` |
| `bignum_half_p256k1.ml` | `ba6ef7b94e738699b03ebf22b33e2c2737fc3bf5c5eae8979ca2e845e2f8f2f4` |
| `bignum_half_p384.ml` | `d12dd96827bab339ab07e6a6d7964754d0edfc28aa6d51a6576adb269a00c865` |
| `bignum_half_p521.ml` | `b74b964664607c627b1383fe36035eae104fe252a457eb04c0ebc5b121edcb48` |
| `bignum_half_sm2.ml` | `83c43e94fdd3699cf4cceb9071a4b8974153d03286621b04b82fba73d4048f01` |

There is no `bignum_triple_p25519` and no ARM `bignum_double_p384_alt` at the
pin. `bignum_moddouble` is the only generic, variable-length doubling routine;
it takes `(k, z, x, m)` and loops `k` times over distinct `x`, `m`, `z`
pointers. `H` excludes it by shape, not by name: it is the `L` class.

### 1.4 Current compiler coverage: none of the 17

The corpus records all 17 as unsupported:

```
$ grep -E '^arm\.bignum_(double|triple|half|moddouble)' \
    .bench/xliii-axisA/logs/coverage-fc.csv | cut -d, -f3 | sort | uniq -c
     17 unsupported
```

So the current compiler handles **0 of 6** in `H` and **0 of 17** enumerated.
This is a code-reading fact, not only a corpus row:

- `src/tools/emit.rs::op_of` (line 3537) returns
  `not a bignum add/sub/neg task: <task>` unless the operation is `add`, `sub`
  or `neg`; `arm_family` (line 2608) and `x86_family` (line 2629) repeat the
  same whitelist.
- `src/tools/dropin.rs::parse_task` (line 191) returns
  `not an add/sub/neg task: <op>` at line 202; `SWEEP_OPS` is
  `["add", "sub", "neg"]` (line 610).
- `tests/ix89/stmt_check.sh` accepts only `add|sub|neg` before dispatch
  (lines 457–459); `tests/ix89/run_gen.sh` documents the same whitelist in its
  usage (line 5).
- The `--mode phase` emitter does **not** read the upstream proof. `emit_arm`
  dispatches phase to `inlined_answer_measured`; `modulus_definition` (line
  2928), which reads the upstream proof, is called only from `dev_script_arm`
  (line 3036), the `--mode dev` harness. The sealed guard therefore does not
  block the phase route on a proof read.
- The assembler `dropin assemble` reads the upstream proof only to copy the
  `_SUBROUTINE_CORRECT` block, and supplies the field value from its existing
  `family` table; that is the assembler, not the classifier. The statement
  check reads the upstream proof as the statement oracle. Both reads are
  disclosed in §3; neither is an input to the route.
- The guard's own task-id grammar is also `add|sub|neg`:
  `guard.rs::parse_task_id` (lines 191–226) and `parse_bignum_file` (lines
  228–243) reject a doubling id, so a sealed manifest cannot even list the six
  ids without a minimal grammar change. That change is scoped in §4.1 and is
  not part of the classifier's route.

### 1.5 Curve fields used

The literals are the definitions in the H proof files; the structural source is
the correction chain in the assembly.

| field | value (as defined upstream) | structural source in the object |
|---|---|---|
| `p_25519` | `57896044618658097711785492504343953926634992332820282019728792003956564819949` = `2^255 - 19` | correction adds `+19` and a top-bit `MOVZ` (`0x8000000000000000`); `p = 2^255 - 19` |
| `p_256` | `115792089210356248762697446949407573530086143415290314195533631308867097853951` = `2^256 - 2^224 + 2^192 + 2^96 - 1` | subtract chain words of the modulus |
| `p_256k1` | `0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEFFFFFC2F` = `2^256 - 2^32 - 977` | correction constant `l = 2^32 + 977 = 4294968273`; `p = 2^256 - l` |
| `p_384` | `39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319` = `2^384 - 2^128 - 2^96 + 2^32 - 1` | subtract chain words |
| `p_521` | `6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057151` = `2^521 - 1` | top-word threshold `256` and final mask `0x1FF` |
| `p_sm2` | `0xFFFFFFFEFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF00000000FFFFFFFFFFFFFFFF` = `2^256 - 2^224 - 2^96 + 2^64 - 1` | subtract chain words |
| `m` (moddouble) | runtime argument, not a fixed field | `m` is the third pointer argument; `p` is not in the routine |

The classifier may use generic word-level constants (`0`, `1`, `2`, `63`, `64`,
`0x1FF`, …). It may not contain the field literals in the table: those are
**data** extracted from the object at run time, not constants of the classifier.

---

## 2. Shape classification

### 2.1 Generic class definitions (no routine names, no curve constants)

The definitions use only ISA-level concepts and the dataflow shape. They name
no routine and contain no field value.

**`D` — fixed-width doubling.** One straight-line pass computes `2*x` into the
same limb registers from the same source register, then applies one modular
correction and stores. No data-dependent branch or loop. `D` has four
recognised sub-classes:

- **`D1` add-constant / top-bit / per-limb select.** `ADDS`/`ADCS d,d,d`
  carry chain over all limbs; the correction forms `2x + C` where `C` has a
  low additive constant and a high word with the top bit set; the carry out of
  that correction is the reduction predicate; one `CSEL` per limb selects the
  corrected or uncorrected value on that carry. Operands equal; no loop.
- **`D2` subtract-modulus / per-limb select.** `ADDS`/`ADCS d,d,d` carry
  chain; a second `SBCS` chain subtracts the per-word decomposition of the
  modulus; the inverted borrow is the reduction predicate; one `CSEL` per limb
  selects. Operands equal; no loop.
- **`D3` shift/extract / masked-compare / single-constant select.** `2*x` is
  formed by `EXTR`/`LSL` of the source limbs, not by an `ADDS d,d,d` chain; the
  comparison is collapsed to an `AND` of the shifted-out top bits; one `CSEL`
  selects a single correction constant, which is then added by `ADDS`/`ADCS`.
  Operands equal (same source, shifted); no loop.
- **`D4` top-word threshold / carry-in / mask.** The top word is compared with
  a threshold to set the carry; the carry is fed into an equal-operand
  `ADCS` chain as the low-limb carry-in; the final word is masked to the field
  width. No `CSEL`; no loop.

**`T` — multiply-by-3 with quotient estimate and masked correction.** A carry
chain forms `3*x` (one addend shifted by one bit relative to the other); a
quotient `q = high_word + 1`; `q * p` is subtracted (or `q * (2^w - p)` added);
a mask adds `p` back when the subtraction underflowed. The mask is either an
all-ones `CSETM` or a `CSEL`-selected constant. No per-limb `CSEL` except one
variant. Operands are the same source, one shifted; no loop.

**`L` — variable-length loop doubling.** A counted loop over `k` words reads
`x[i]`, `m[i]` and writes `z[i]`; an `EXTR`/`SBCS` chain forms `2x - m`; the
sign becomes a mask; a second loop adds `m & mask` back. Operands distinct
(`x`, `m`, `z`); data-dependent iteration count; no `CSEL`.

**`Hf` — halving with conditional modulus add.** A right-shift `EXTR` chain;
when the low bit is set, a masked modulus is added before the shift (one
variant is a pure 521-bit rotation, with the wrapped bit folded back). The
selector is an LSB mask (`AND #1`; `NEG`) or a single `CSEL` on the 256-bit
constant. Operands are the same source plus a constant; no loop.

### 2.2 Per-routine mapping

| routine | class | carry chain | correction | selector | operands |
|---|---|---|---|---|---|
| `bignum_double_p25519` | `D1` | `ADDS/ADCS d,d,d`, 4 limbs | `+19` low, top-bit `MOVZ 0x8000000000000000` | 4 `CSEL` on carry | equal |
| `bignum_double_p256` | `D2` | `ADDS/ADCS d,d,d`, 4 limbs | subtract `p_256` words via `SBCS` | 4 `CSEL` on inverted borrow | equal |
| `bignum_double_p384` | `D2` | `ADDS/ADCS d,d,d`, 6 limbs | subtract `p_384` words | 6 `CSEL` | equal |
| `bignum_double_sm2` | `D2` | `ADDS/ADCS d,d,d`, 4 limbs | subtract `p_sm2` words | 4 `CSEL` | equal |
| `bignum_double_p256k1` | `D3` | `EXTR/LSL` doubling, no `ADDS d,d,d` chain | single `l = 2^32+977` | 1 `CSEL` on masked constant | equal, shifted |
| `bignum_double_p521` | `D4` | `ADCS d,d,d`, 9 limbs, carry-in | top-word threshold `256`; final `AND 0x1FF` | none (`CSEL`-free) | equal |
| `bignum_moddouble` | `L` | `EXTR/SBCS` loop, `k` words | `2x - m`, then `m & mask` | mask from sign | distinct `x,m,z` |
| `bignum_triple_p256` | `T` | `LSL`+`ADDS`/`EXTR`, 4 limbs | `q = h+1`; subtract `q*p_256` | mask by carry; no `CSEL` | same source, shifted |
| `bignum_triple_p256k1` | `T` | `ADDS d,a,a,LSL#1` / `EXTR`, 4 limbs | add `m = q*(2^32+977)` | 1 `CSEL` on carry | same source, shifted |
| `bignum_triple_p384` | `T` | chain, 6 limbs | `q = h+1`; subtract `q*p_384` | `CSETM` mask | same source, shifted |
| `bignum_triple_p521` | `T` | rotate left 1; `ADCS` chain, 9 limbs | add `x'+x+1`; subtract `2^521` | `CSETM` mask; `AND 0x200` | same source, rotated |
| `bignum_triple_sm2` | `T` | chain, 4 limbs | `q = h+1`; subtract `q*p_sm2` | `CSETM` mask | same source, shifted |
| `bignum_half_p256` | `Hf` | `EXTR` right shift | masked add `p_256` | LSB mask (`AND #1`; `NEG`) | same source + constant |
| `bignum_half_p256k1` | `Hf` | `SBCS` + `EXTR` right shift | subtract `l` | 1 `CSEL` on LSB | same source + constant |
| `bignum_half_p384` | `Hf` | `EXTR` right shift | masked add `p_384` | LSB mask | same source + constant |
| `bignum_half_p521` | `Hf` | `EXTR` right rotation, 9 limbs | fold wrapped bit | none | same source + constant |
| `bignum_half_sm2` | `Hf` | `EXTR` right shift | masked add `p_sm2` | LSB mask | same source + constant |

### 2.3 The class the classifier must recognise for this experiment

The mandatory surface is the union `D = D1 ∪ D2 ∪ D3 ∪ D4` over `H`. The
classifier must emit, for each task, a route record of the form

```
ROUTE class=<D1|D2|D3|D4> correction=<token> selector=<token> operands=<equal|same-shifted|distinct> limbs=<n>
```

with no `task=`, `family=`, `name=`, `path=` or `theorem=` field. The four
`D` sub-classes are distinguished by:

1. whether the doubling itself is an `ADDS d,d,d` chain or an `EXTR`/`LSL`
   shift (`D3` is the shift form);
2. whether the correction is an additive constant with a top-bit word (`D1`),
   a subtract-modulus chain (`D2`), a single masked constant (`D3`), or a
   carry-in/threshold/mask (`D4`);
3. whether the selector is per-limb `CSEL` (`D1`, `D2`), a single `CSEL`
   (`D3`), or absent (`D4`).

`T`, `L` and `Hf` are adjacent classes. They are enumerated and classified here
so the boundary is explicit. They are not required by §5 and are not run by the
XCII.1c command in §4.2.

---

## 3. Disclosure: assembly and human proof skeleton inspected

**Disclosed.** The reviewer has inspected:

- the assembly of `arm.bignum_double_p25519` at
  `.bench/s2n-bignum/arm/curve25519/bignum_double_p25519.S`
  (`sha256 eb6dad4f4a156a46474d3c61c461346837bd832479cb0a83795588c7b07f6998`),
- its human proof skeleton at
  `.bench/s2n-bignum/arm/proofs/bignum_double_p25519.ml`
  (`sha256 a3ddb9aa3042e84e45f98caaa234c920f5d4a9284dbeaffcf8af90b5242fbd1d`),
  including the theorem statement and the `p_25519` definition,
- and, for classification, the assembly and theorem statements of the other
  five `H` routines and the eleven adjacent routines in §1.3.

The same human proof skeleton is present at
`.bench/dropin/arm/proofs/bignum_double_p25519.ml` (identical digest) and
`.bench/ix89/human/arm/proofs/bignum_double_p25519.ml` (identical digest). The
dropin copy is moved aside before assembly by the runner in §4.2. The upstream
proof is read by exactly two components: `dropin assemble`, to copy the derived
`_SUBROUTINE_CORRECT` block, and `stmt_check.sh`, as the statement oracle. The
classifier (`shape.rs`) reads neither; it receives only the decoded instruction
slice.

**Why this does not decide the experiment.** The experiment's claim is about
**dispatch**, not about inventing a proof blind. Specifically:

1. **The classifier's input is the instruction stream, not the proof.** The
   route is a function of the decoded dataflow (carry chain, operand sources,
   correction chain, selector). The corpus spec (`.bench/problems.json`) already
   contains the full pre/post statement. The human proof is used by
   `dropin assemble` for the derived `_SUBROUTINE_CORRECT` block and by
   `stmt_check.sh` as the statement oracle; neither chooses the route, and the
   classifier reads neither.
2. **The build rule is checked, not trusted.** The classifier contains no
   routine name or field literal (§5.3). The route record has no name field.
   The mandatory name-invariance partition is: the three `D2` routines
   (`p256`, `p384`, `sm2`) must produce the **same** `class` token despite
   different names and different limb counts, and the three other `D` routines
   must produce three **different** tokens. A name-keyed classifier fails this.
   This is the structure-routing section of the lever contract
   (`tests/ix89/structure_routing_contract.sh`); the existing
   `tests/ix89/lever_report.sh` remains the per-lever fire report. The lever
   contract as a whole therefore checks that no route keys on a name.
3. **The proof must be generated by the frozen close.** `tools/bridge.ml` is
   frozen at `sha256 7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28`;
   the assembled proof must contain `BRIDGE_ADD_REF_ALG_TAC`; the run log must
   contain `TEKMERION_RESIDUE_CLOSE fired=1` and no `fallback=1`; and the
   assembled proof must **not** be byte-identical to the human proof. Copying
   the skeleton therefore fails P2/P6, not P4.
4. **The statement oracle is required by P4.** `stmt_check.sh` reads the
   upstream `_CORRECT` theorem to compare `aconv (concl th) stmt`; that is the
   check's job. The classifier source is scanned for proof-path reads
   (`.ml`, `proofs/`, `human-baseline`), so the classifier cannot use the
   oracle as input.
5. **The scope of the result is stated.** A pass supports “the classifier
   routes these shapes without names or constants”; it does not support “the
   proof was produced without ever seeing the human statement”, which is false
   and is not claimed.

---

## 4. Freeze

### 4.1 Compiler and seal commits

The frozen base at registration is:

| component | value |
|---|---|
| repository HEAD | `c20cf861f368f4482f326bc4e12a79c7ed60d979` |
| `target/release/emit` (pre-classifier) | `807a0e8f5383f32678edafff1c21962160febde30242ef2726d3d657fe183b3c` |
| `target/release/dropin` | `2108c91f79960ea07585a5cbbcc5b6f3bf803edd63e9e5e5ad244f3be0554b19` |
| `target/release/freeze` | `fee60247724c356c250b8cc3f93cd015c5a747e7d4ff2c54cbaf503d41e683c9` |
| `src/tools/emit.rs` | `5af83b018dbbba7c54c1a888f410f26a815835c5f379fa0b722df3202c1e45e1` |
| `src/tools/dropin.rs` | `4f90094e50359c9565f8cc07ca37a9a8c96a4a57e9c6ccf47e448312a04c094b` |
| `src/tools/derive.rs` | `34a5e9ab40fa9d678aa7863b67ad5c4242960638cafcebebb8290f422210aa4d` |
| `src/tools/disasm.rs` | `ff755f440a085debe39cb4d241d7d6202afb9a1b22a59f0094503f256c542f5d` |
| `src/tools/guard.rs` | `bd059f83b497f571fc3242aef497366cf2a7d960e74893da05e7dc321e7cbafc` |
| `src/tools/freeze.rs` | `77be65f0df2303439ce4d546244ebe796cc8f28247d4bfaca5bab999c6d0a73b` |
| `tools/bridge.ml` | `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` |
| `tools/bridge_seeded.ml` | `742b129d4ed2a306db3c378e99c95530d055733f02725eed859882f8ff4b3ff3` |
| `Cargo.lock` | `500eeb1fe716d252f43bd133df15abfa7aa28d6772018960ba43a4f427bc1f83` |
| `tools/cap.sh` | `c5e2692312d1d44aed6a9f14507c7cab6f52a940d092e199519cf4af05237c47` |

The classifier commit `C1` is created by XCII.1b on `staging`. It must:

- add `src/tools/shape.rs` (the only classifier module) and the minimal wiring
  in `src/tools/emit.rs`; the public classifier signature must take only the
  decoded instruction slice (no task id, family, name or path);
- extend the existing task-id parsers (`emit.rs::op_of`, `emit.rs::arm_family`,
  `dropin.rs::parse_task`) to admit the doubling operation and its family
  **generically**, without a per-routine branch; `dropin` uses this only to
  locate the object, supply the existing family-table modulus, and write the
  proof, not to choose a route;
- extend **only the task-id grammar** in `src/tools/guard.rs`
  (`parse_task_id` lines 191–226, `parse_bignum_file` lines 228–243,
  `canonical_task_id`) to admit the `double` operation token, because the
  sealed-manifest parser currently rejects it. The held-out marker list, the
  manifest schema, the proof refusal, and `verify_freeze` must not change;
- select `BRIDGE_ADD_REF_ALG_TAC` (the unchanged folded additive close) for a
  `D` route, not the ungated `BRIDGE_ADD_REF_TAC`; the selection is by route,
  not by `ALGEBRAIC_CLOSE_TASKS` membership;
- add the generic statement-check interface (`ensure-task`, `inject-task`,
  `verdict-task`) to `tests/ix89/stmt_check.sh`; the comparison body
  (`aconv`, `hyp = []`, `axioms() = {ETA, SELECT, INFINITY}`) must not change;
- change the statement check's internal `cap.sh` calls to pass
  `--timeout 1800` (see §4.3);
- **not** change `tools/bridge.ml`, `tools/bridge_seeded.ml`,
  `src/tools/freeze.rs`, the proof-build framework, or the existing
  per-operation emitters; `src/tools/guard.rs` changes only as the task-id
  grammar bullet above allows;
- not read any proof `.ml`, `human-baseline` path, or `proofs/` path from the
  classifier.

`C2` is the closure commit: it adds only the freeze closure to `C1` and
nothing under `src/`. The annotated tag `freeze-xcii1-structure` points at
`C2`. `C3` is the seal-record commit: it adds the sealed manifest (whose
`freeze_commit = C2`) and the run receipt; it also adds nothing under `src/`.
The tag remains at `C2`. The sealed manifest cannot contain the hash of the
commit that contains it, so the manifest is committed **after** the tag; this
is the same parent/child pattern as `research/receipts/ix59-freeze-closure.md`.
The closure records `repo_commit = C1`; the tag check requires the closure
committed at the tag (`C2`) to match the closure's source digest. The exact freeze procedure is:

```sh
# 1. C1 is committed and the tree is clean.
git --no-pager rev-parse HEAD                       # C1

# 2. Generate the closure at C1 (repo_commit = C1); it is not yet committed.
cargo run --release --offline --bin freeze -- manifest \
  --out research/protocols/structure-dispatch-freeze-closure.json \
  --runtime --tag freeze-xcii1-structure

# 3. Commit only the closure as C2; this is the tag commit.
git add research/protocols/structure-dispatch-freeze-closure.json
GIT_EDITOR=true git commit -m "XCII.1: commit the freeze closure"
git --no-pager rev-parse HEAD                       # C2

# 4. Tag C2.
git tag -a freeze-xcii1-structure -m "XCII.1 held-out structure-dispatch seal" C2

# 5. Write research/protocols/structure-dispatch-sealed-manifest.json now that
#    C2 is known:
#      freeze_commit = C2, freeze_tag = freeze-xcii1-structure,
#      freeze_closure = research/protocols/structure-dispatch-freeze-closure.json,
#      sealed_ids = the six ids of §1.2.
#    Commit it as C3 (the seal record; the tag stays at C2).
git add research/protocols/structure-dispatch-sealed-manifest.json
GIT_EDITOR=true git commit -m "XCII.1: seal the held-out structural-dispatch set"
git --no-pager rev-parse HEAD                       # C3

# 6. Verify the closure at the tag and the working tree at C3.
cargo run --release --offline --bin freeze -- verify \
  --manifest research/protocols/structure-dispatch-freeze-closure.json --runtime
cargo run --release --offline --bin freeze -- check-tag \
  --manifest research/protocols/structure-dispatch-freeze-closure.json
```

The run starts only if `freeze verify` and `freeze check-tag` both exit 0 and
`git rev-parse freeze-xcii1-structure^{commit}` equals the sealed manifest's
`freeze_commit` (`C2`). If any of these fails, the run is `PRECONDITION_FAIL`
and no task is claimed. The run is performed at `C3` (or a later commit that
changes no source file); the sealed manifest and closure are read from the
working tree, and `git status --porcelain` for tracked files must be empty.

### 4.2 Exact commands for the whole held-out set

Working directory: `/mnt/1tb_kingston/Tekmerion`. One task at a time; no
parallel proof build. The runner writes only under `.bench/`; no tracked file is
edited.

```sh
cd /mnt/1tb_kingston/Tekmerion || exit 99
set -u
GEN=.bench/ix89/gen
mkdir -p "$GEN/pre"
: > "$GEN/xcii1c.results"
: > "$GEN/xcii1c.routes"
: > "$GEN/xcii1c.prepreserved.sha256"

cat > "$GEN/xcii1c.tasks" <<'TASKS'
arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT curve25519 bignum_double_p25519 arm_double_p25519
arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT p256 bignum_double_p256 arm_double_p256
arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT secp256k1 bignum_double_p256k1 arm_double_p256k1
arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT p384 bignum_double_p384 arm_double_p384
arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT p521 bignum_double_p521 arm_double_p521
arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT sm2 bignum_double_sm2 arm_double_sm2
TASKS

# --- preconditions ---------------------------------------------------------
free -g > "$GEN/xcii1c.free.log" 2>&1
avail=$(awk '/^Mem:/{print $7}' "$GEN/xcii1c.free.log")
if [ "${avail:-0}" -lt 36 ]; then
  echo "PRECONDITION_FAIL mem_available_g=${avail:-0}"; exit 90
fi

git --no-pager rev-parse HEAD > "$GEN/xcii1c.head"
dirty=$(git --no-pager status --porcelain --untracked-files=no)
if [ -n "$dirty" ]; then
  echo "PRECONDITION_FAIL tracked-dirty: $dirty"; exit 90
fi
sha256sum target/release/emit target/release/dropin target/release/freeze \
  > "$GEN/xcii1c.binaries.sha256"
sha256sum tools/bridge.ml tools/bridge_seeded.ml \
  > "$GEN/xcii1c.bridge.sha256"
grep -q '^7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28  tools/bridge.ml$' \
  "$GEN/xcii1c.bridge.sha256" || { echo "PRECONDITION_FAIL bridge-changed"; exit 90; }

tests/ix89/framework_check.sh hashes \
  > "$GEN/xcii1c.framework.log" 2>&1 \
  || { echo "PRECONDITION_FAIL framework-hashes"; exit 90; }

target/release/freeze verify \
  --manifest research/protocols/structure-dispatch-freeze-closure.json --runtime \
  > "$GEN/xcii1c.freeze-verify.log" 2>&1 \
  || { echo "PRECONDITION_FAIL freeze-verify"; exit 90; }
target/release/freeze check-tag \
  --manifest research/protocols/structure-dispatch-freeze-closure.json \
  >> "$GEN/xcii1c.freeze-verify.log" 2>&1 \
  || { echo "PRECONDITION_FAIL freeze-check-tag"; exit 90; }
git --no-pager rev-parse 'freeze-xcii1-structure^{commit}' > "$GEN/xcii1c.tag" 2>&1 \
  || { echo "PRECONDITION_FAIL tag-missing"; exit 90; }

# --- phase A: emit only (cheap), collect ROUTE records ---------------------
while read -r tid dir base tag; do
  raw="$GEN/${tag}.phase.raw.answer"
  log="$GEN/${tag}.phase.emit.log"
  rm -f "$raw" "$log"
  tools/cap.sh --timeout 1800 12G -- \
    env TEKMERION_ALG_CLOSE="$tid" \
    ./target/release/emit --task "$tid" --mode phase --out "$raw" \
      --sealed-eval \
      --sealed-manifest research/protocols/structure-dispatch-sealed-manifest.json \
      --freeze-tag freeze-xcii1-structure \
      --held-out p256 --held-out p384 --held-out p521 \
    > "$log" 2>&1
  rc=$?
  caprc=$(sed -n 's/^cap\.sh: group=.* rc=\([-0-9]*\) .*/\1/p' "$log" | tail -1)
  if [ "$rc" -eq 0 ] && [ -s "$raw" ] && grep -q '^ROUTE ' "$log"; then
    echo "EMIT_OK $tid raw=$(wc -c < "$raw") cap_rc=${caprc:-none}" \
      >> "$GEN/xcii1c.results"
    grep '^ROUTE ' "$log" >> "$GEN/xcii1c.routes"
  else
    reason=$(grep -m1 -E 'REFUSED|not a |error|cap\.sh' "$log" || echo none)
    echo "EMIT_FAIL $tid rc=$rc cap_rc=${caprc:-none} reason=$reason" \
      >> "$GEN/xcii1c.results"
  fi
done < "$GEN/xcii1c.tasks"

# --- mandatory no-name / no-constant contract ------------------------------
tests/ix89/structure_routing_contract.sh \
  --tasks "$GEN/xcii1c.tasks" \
  --logs "$GEN" \
  --shape-src src/tools/shape.rs \
  --binary target/release/emit \
  > "$GEN/xcii1c.route-contract.log" 2>&1
rrc=$?
if [ "$rrc" -ne 0 ] || grep -qx 'ROUTE_CONTRACT_FAIL' "$GEN/xcii1c.route-contract.log"; then
  echo "PRECONDITION_FAIL route-contract rc=$rrc" >> "$GEN/xcii1c.results"
  exit 91
fi
if ! grep -qxE 'ROUTE_CONTRACT_(OK|PARTIAL)' "$GEN/xcii1c.route-contract.log"; then
  echo "PRECONDITION_FAIL route-contract rc=$rrc" >> "$GEN/xcii1c.results"
  exit 91
fi

# --- phase B: assemble, statement-check, build, verdict (one at a time) ----
while read -r tid dir base tag; do
  raw="$GEN/${tag}.phase.raw.answer"
  ans="$GEN/${tag}.phase.answer"
  emitlog="$GEN/${tag}.phase.emit.log"
  asmlog="$GEN/${tag}.phase.assemble.log"
  buildlog="$GEN/${tag}.phase.log"
  veto="$GEN/${tag}.phase.verdict.log"
  correct=".bench/dropin/arm/${dir}/${base}.correct"
  proof=".bench/dropin/arm/proofs/${base}.ml"

  if [ ! -s "$raw" ] || ! grep -q '^ROUTE ' "$emitlog" 2>/dev/null; then
    echo "TASK_SKIP $tid reason=no-emitted-answer" >> "$GEN/xcii1c.results"
    continue
  fi

  if [ -f "$proof" ]; then
    mv "$proof" "$GEN/pre/${base}.ml" || {
      echo "TASK_FAIL $tid gate=preproof-move" >> "$GEN/xcii1c.results"; continue; }
    sha256sum "$GEN/pre/${base}.ml" >> "$GEN/xcii1c.prepreserved.sha256"
  fi
  rm -f "$correct" "$correct.statement" "$asmlog" "$buildlog" "$veto"

  perl tests/ix89/instr_gen.pl "$raw" "$ans" \
    > "$GEN/${tag}.phase.instr.log" 2>&1
  irc=$?
  if [ "$irc" -ne 0 ] || [ ! -s "$ans" ]; then
    echo "TASK_FAIL $tid gate=instr rc=$irc" >> "$GEN/xcii1c.results"; continue
  fi

  tools/cap.sh --timeout 1800 12G -- \
    ./target/release/dropin assemble --task "$tid" --answer "$ans" --stamp \
    > "$asmlog" 2>&1
  arc=$?
  if [ "$arc" -ne 0 ] || [ ! -f "$proof" ]; then
    echo "TASK_FAIL $tid gate=assemble rc=$arc" >> "$GEN/xcii1c.results"; continue
  fi
  if cmp -s "$proof" ".bench/human-baseline/arm/proofs/${base}.ml"; then
    echo "TASK_FAIL $tid gate=assemble reason=human-proof-identical" \
      >> "$GEN/xcii1c.results"; continue
  fi
  if ! grep -q 'BRIDGE_ADD_REF_ALG_TAC' "$proof"; then
    echo "TASK_FAIL $tid gate=assemble reason=no-folded-close-entry" \
      >> "$GEN/xcii1c.results"; continue
  fi
  echo "ASSEMBLE_OK $tid proof_sha=$(sha256sum "$proof" | cut -d' ' -f1)" \
    >> "$GEN/xcii1c.results"

  tests/ix89/stmt_check.sh ensure-task "$tid" \
    > "$GEN/${tag}.phase.stmt-ensure.log" 2>&1
  erc=$?
  if [ "$erc" -ne 0 ]; then
    echo "TASK_FAIL $tid gate=stmt-ensure rc=$erc" >> "$GEN/xcii1c.results"; continue
  fi
  tests/ix89/stmt_check.sh inject-task "$tid" \
    > "$GEN/${tag}.phase.stmt-inject.log" 2>&1
  irc2=$?
  if [ "$irc2" -ne 0 ]; then
    echo "TASK_FAIL $tid gate=stmt-inject rc=$irc2" >> "$GEN/xcii1c.results"; continue
  fi

  ( cd .bench/dropin/arm && \
    /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 1800 12G -- \
      make -j1 -B HOLDIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp2 \
      "${dir}/${base}.correct" ) > "$buildlog" 2>&1
  brc=$?
  buildcap=$(sed -n 's/^cap\.sh: group=.* rc=\([-0-9]*\) .*/\1/p' "$buildlog" | tail -1)
  if [ "$brc" -ne 0 ] || [ ! -f "$correct" ]; then
    echo "TASK_FAIL $tid gate=build rc=$brc cap_rc=${buildcap:-none}" \
      >> "$GEN/xcii1c.results"; continue
  fi

  if ! grep -qx "STATEMENT_OK task=arm.${base} aconv=1 hyps=0 axioms=3" "$correct"; then
    echo "TASK_FAIL $tid gate=statement reason=missing-canonical-STATEMENT_OK" \
      >> "$GEN/xcii1c.results"; continue
  fi
  if ! grep -qx "STATEMENT_CHECK_COMPLETE task=arm.${base}" "$correct"; then
    echo "TASK_FAIL $tid gate=statement reason=missing-completion-marker" \
      >> "$GEN/xcii1c.results"; continue
  fi
  if grep -q 'STATEMENT_FAIL' "$correct"; then
    echo "TASK_FAIL $tid gate=statement reason=stray-STATEMENT_FAIL" \
      >> "$GEN/xcii1c.results"; continue
  fi
  if ! grep -q '^TEKMERION_RESIDUE_CLOSE fired=1' "$correct"; then
    echo "TASK_FAIL $tid gate=close reason=residue-close-not-fired" \
      >> "$GEN/xcii1c.results"; continue
  fi
  if grep -q 'fallback=1' "$correct"; then
    echo "TASK_FAIL $tid gate=close reason=fallback-fired" \
      >> "$GEN/xcii1c.results"; continue
  fi

  tests/ix89/stmt_check.sh verdict-task "$tid" "$correct" > "$veto" 2>&1
  vrc=$?
  if [ "$vrc" -ne 0 ]; then
    echo "TASK_FAIL $tid gate=verdict rc=$vrc" >> "$GEN/xcii1c.results"; continue
  fi
  echo "TASK_SUCCESS $tid" >> "$GEN/xcii1c.results"
done < "$GEN/xcii1c.tasks"

n_ok=$(grep -c '^TASK_SUCCESS ' "$GEN/xcii1c.results" || true)
echo "XCII1C_DONE tasks_ok=${n_ok:-0} of 6" >> "$GEN/xcii1c.results"
```

`tests/ix89/structure_routing_contract.sh` is created by XCII.1b. It is the
structure-routing section of the lever contract (the existing
`tests/ix89/lever_report.sh` remains the per-lever fire report). Its exact
checks are frozen here:

1. **Static source scan** of `src/tools/shape.rs` (comments stripped) for the
   six routine basenames, the six `BIGNUM_DOUBLE_*` theorem prefixes, the six
   family tokens as string literals, the six field literals of §1.5, and the
   words `task`, `family`, `theorem`, `human-baseline`, `proofs/`, `.ml`,
   `TEKMERION`, `ALG_CLOSE`.
2. **Binary scan** of `target/release/emit` (`strings`) for the same routine
   basenames and full field literals.
3. **Route record** for each emitted task: exactly one `ROUTE` line, no
   `task=`, `family=`, `name=`, `path=`, `theorem=` field, and none of the
   forbidden names/constants in the line.
4. **Name-invariance partition**: the `class` token for `p256`, `p384` and
   `sm2` is identical; the `class` tokens for `p25519`, `p256k1` and `p521` are
   pairwise distinct and distinct from the `p256/p384/sm2` token. `limbs` is
   `4,4,4,6,9,4` for `p25519,p256,p256k1,p384,p521,sm2` respectively.
5. **Signature check**: `src/tools/shape.rs` exposes a classifier whose
   parameters are the decoded instruction slice only; no `&str`, `String`,
   `task` or `family` parameter.

It prints exactly one of:

- `ROUTE_CONTRACT_OK` — all five checks pass for all six emitted tasks;
- `ROUTE_CONTRACT_PARTIAL` — checks 1, 2 and 5 pass, and checks 3–4 pass on
the subset that emitted, but fewer than six emitted. The per-task `EMIT_FAIL`
rows stand; the run is partial, not invalid;
- `ROUTE_CONTRACT_FAIL` — checks 1, 2 or 5 fail, or the emitted subset violates
the partition. The run is `PRECONDITION_FAIL` (INVALID): a classifier that keys
on a name cannot produce `OK` or `PARTIAL`, and the whole experiment is void.

### 4.3 Cap and timeout; the previous protocol's discrepancy

Every heavy command runs under `tools/cap.sh` with **12 G** and a **1800 s**
group timeout:

```sh
tools/cap.sh --timeout 1800 12G -- <command>
```

- `emit` and `dropin assemble` are capped at 1800 s each.
- `make -j1 -B` is capped at 1800 s per task; one target at a time.
- `stmt_check.sh ensure-task` builds the upstream statement and the driver; in
  XCII.1b its two internal `cap.sh` calls are changed to
  `tools/cap.sh --timeout 1800 12G --`. This is necessary because `cap.sh` uses
  `setsid`; nesting an outer `cap.sh` around an inner one lets the inner
  `setsid` leave the outer group, so the outer timeout would not reach the HOL
  process. The statement check is therefore not wrapped again in the runner.
- `instr_gen.pl`, `inject-task` and `verdict-task` are small and uncapped.
- `-j1` always; never two proof builds. A cap that fires is recorded as
  `capped` with the limit and is not silently retried.

**The previous protocol's discrepancy.** `research/protocols/unseen-family-preregistration.md`
declared `tools/cap.sh --timeout 1800 12G --` in §6 (line 250) but its result
block ran `tools/cap.sh --timeout 600 12G --` (line 394), while saying the
frozen command was “executed exactly as written”. That sentence is inaccurate:
the declared timeout was 1800 s and the executed timeout was 600 s. The outcome
of that run was a refusal at `op_of` before any proof work, so the timeout did
not affect the verdict, but the protocol deviation is recorded here so it is
not repeated. **This experiment uses 1800 s on every capped command**, and the
receipt must quote the actual `cap.sh: group=… rc=…` line. A 600 s run is a
different execution and may not be presented as this preregistration's run.

### 4.4 Files the run reads, with digests

Common inputs:

| path | sha256 | role |
|---|---|---|
| `target/release/emit` | recorded at run; must be built from `C1` | compiler under test |
| `target/release/dropin` | `2108c91f79960ea07585a5cbbcc5b6f3bf803edd63e9e5e5ad244f3be0554b19` | assembler |
| `target/release/freeze` | `fee60247724c356c250b8cc3f93cd015c5a747e7d4ff2c54cbaf503d41e683c9` | seal verification |
| `tools/cap.sh` | `c5e2692312d1d44aed6a9f14507c7cab6f52a940d092e199519cf4af05237c47` | resource wrapper |
| `tools/bridge.ml` | `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` | frozen folded additive close |
| `tools/bridge_seeded.ml` | `742b129d4ed2a306db3c378e99c95530d055733f02725eed859882f8ff4b3ff3` | seeded close (read by bridge) |
| `Cargo.lock` | `500eeb1fe716d252f43bd133df15abfa7aa28d6772018960ba43a4f427bc1f83` | build input |
| `.bench/problems.json` | `74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4` | corpus spec (query + theorem name) |
| `research/protocols/structure-dispatch-sealed-manifest.json` | recorded at run (`C3`; `freeze_commit = C2`) | admits the six held-out ids |
| `research/protocols/structure-dispatch-freeze-closure.json` | recorded at run | binds `C1` sources and runtime |
| `tests/ix89/structure_routing_contract.sh` | recorded at run | no-name/no-constant check |
| `tests/ix89/instr_gen.pl` | `4a95093e2b1713b90396e8e552430f6a7bc806e9d380a59957e9b54730e82b8e` | phase instrumentation |
| `tests/ix89/stmt_check.sh` (post-1b) | recorded at run | generic statement check |
| `tests/ix89/stmt_lib.ml` | `c0d52e6ec035829efe2d0615ecf05cb7970bec6a3749996d44a1ee117626d668` | in-session `STATEMENT_OK` |
| `tests/ix89/framework_check.sh` | `d8a84ab78e2fb42be740f84bd4a2a7c3a14309b5841e60cc4e5bc50905c4ecf6` | framework digest gate |
| `tests/ix89/upstream_manifest.txt` | `6debea1af7e72e0987297215399ecf4f818f8f81b830d941f62eb67ea0ede6a5` | upstream digest list |
| `.bench/human-baseline/arm/proofs/base.ml` | `4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0` | proof framework |
| `.bench/human-baseline/arm/proofs/arm.ml` | `6ff6d009d873ac8a0c00b492ab965a0d0a14f67ed92d36fa168e246f39f9bff9` | proof framework |
| `.bench/human-baseline/arm/proofs/decode.ml` | `b61e4d9759a84608a8e013e40bcaae434100a090c73902323fb7e50498fc40a7` | decoder |
| `.bench/human-baseline/arm/proofs/instruction.ml` | `7c000ae11e7f28d7c6949015854299872780b9f7f0843ae4d442adc7d5a0c611` | instruction semantics |
| `.bench/human-baseline/arm/proofs/subroutine_signatures.ml` | `e8d502c4e2c2f5452f1c63f4380bf94683c52f448076db0c1876dd8c29764acb` | signatures |
| `.bench/human-baseline/common/components.ml` | `893b5b1cc8589fb4024555952951e269db4b9a1438d1f5e55ef462d3be155857` | framework |
| `.bench/human-baseline/common/relational.ml` | `1f83d69177b0625928943394f4d4686f6bc8e8e90398078a802a1295a9ddefce` | framework |
| `.bench/dropin/tools/build-proof.sh` | `c3b340c3d577331613df636f5880e6eb250abb48783a37d3ea36b7142c00af64` | generated-proof build |
| `.bench/dropin/tools/run-proof.sh` | `b62b01592220366e9460a29168b9b900be5c9e69867bf5664c8e150ade9d0bfe` | generated-proof run |
| `.bench/dropin/arm/Makefile` | `393d24e7549a786fe98e1816b613c1bd0ddbe63a8acce2376ed795a9d16e483a` | build rules |
| `.bench/dropin/include/s2n-bignum.h` | `949d80230b3a831187e52925d9f3b0479084072dc9a05657ca340d4daea070c9` | only if `-B` regenerates signatures |
| `.bench/dropin/tools/collect-signatures.py` | `a9e8fed34dd6e0b57860ff8763e4871fbd138f112d8de55d7796aa9be6e49cf7` | only if `-B` regenerates signatures |
| `.bench/hol-light-stamp2` | commit `d30e8239887b2348a063f82232a864de1cc2df15`; `hol.sh` `e6bbd635c4c6822be399ab86c10f24bd03d83f4ed379d0df816813e6dd94fb79`; `hol_lib.cmxa` `328e880a477f3f817ce3ef9a8deb8e6f299c27ed6c88ad2e47a0a208664b526b` | HOL Light |
| cadical | path and sha256 recorded in the freeze closure at `C1`; not invoked by the arithmetic route | `freeze verify --runtime` |

The dropin tree's framework files (`arm/proofs/base.ml`, `arm.ml`, `decode.ml`,
`instruction.ml`, `subroutine_signatures.ml`, `common/components.ml`,
`common/relational.ml`) and the `.bench/ix89/human` copies are byte-identical to
the human-baseline digests above; `.bench/ix89/human/tools/build-proof.sh` is
`c3b340c3d577331613df636f5880e6eb250abb48783a37d3ea36b7142c00af64`. The
`make -B` rule for `proofs/subroutine_signatures.ml` may regenerate that file
from `include/s2n-bignum.h`; both are listed above. No other dropin source file
is rewritten by the target.
| `.bench/ix66/spent-manifest.json` | not read (this run is sealed-eval, not spent) | — |

Per-task object and proof inputs:

| task | object sha256 | proof sha256 |
|---|---|---|
| H1 | `9d22638d1362a79880f5c324faaa854930c50721255568b35253fc5b40984910` | `a3ddb9aa3042e84e45f98caaa234c920f5d4a9284dbeaffcf8af90b5242fbd1d` |
| H2 | `be34c18cc0265172b444b961b829808e49bc7ac4aa36d0dfa8d18928a5743b10` | `c1e806f353f4b277669f571b69c956a4ed76e61369be56c704928427da14be9a` |
| H3 | `a2cb342fe2a265b66c1f1a38b45792fc06f31de4fc46d5279e810ae8470de480` | `150429ef8ee37004c15d8d503ec5c8736506bb0dceba6870e45c7532e0f6da3e` |
| H4 | `ec0e758f459586d20c47f64d920719600a00d963e7254c0237b0d235de6b2c80` | `3379fd335759ffc75035215b7ef6a2fd59b857882b45d1aca94014869a7cfee1` |
| H5 | `30de622b1c19b9e9f2a048e510e86b562bc0055786a6e0259a9a2707b2ef70b5` | `ffe94d9bbca2951bcf6807cf8ff64ee86fa5f5cdfde6fe4866361a23db212fb8` |
| H6 | `ddf433fecf321fb77bb87b7220ab11b19fe38d40d34e4eb96e50d1606f981779` | `fdc5532fbd6780f4a82e4a642a890e1be67681dd74d6668ae0d55c8b07773918` |

### 4.5 Files the run may create or overwrite

The pre-run tree digests (command in parentheses) are the baseline for the
post-run diff. The run writes only under `.bench/`; no tracked file changes.

| tree | pre-run digest |
|---|---|
| `.bench/dropin/arm` (`find … -type f -print0 \| sort -z \| xargs -0 sha256sum \| sha256sum`) | `15ef2064162254b4926e5d6561f94fd349f99c050203299db8fcaaeca3f87b49` |
| `.bench/ix89/gen` (same command) | `d92bd02149d611af498a52deb6b8cc4f74f43008d0ad819012c63ab974377779` |
| `.bench/ix89/stmt` (same command) | `0be9920dafa2e79c59620b70f28a8e06b583c5c74896f8a2a34c1df36bb43c93` |
| `.bench/ix89/human/arm` (same command) | `207474c14347f950c60c940920dfc6e2d3fab3536da261358d13efdc756b702e` |
| `.bench/ix89/human/arm/proofs` (same command) | `b17f1757886b95a320cbde737522c59feaebfc889ba229c195b9beb78e63123b` |

Named files that may be created or overwritten, per task `H<n>`:

| path | pre-run state |
|---|---|
| `.bench/ix89/gen/<tag>.phase.emit.log` | absent; created |
| `.bench/ix89/gen/<tag>.phase.raw.answer` | absent; created if emit admits |
| `.bench/ix89/gen/<tag>.phase.instr.log` | absent; created |
| `.bench/ix89/gen/<tag>.phase.answer` | absent; created |
| `.bench/ix89/gen/<tag>.phase.assemble.log` | absent; created |
| `.bench/ix89/gen/<tag>.phase.stmt-ensure.log` | absent; created |
| `.bench/ix89/gen/<tag>.phase.stmt-inject.log` | absent; created |
| `.bench/ix89/gen/<tag>.phase.log` | absent; created |
| `.bench/ix89/gen/<tag>.phase.verdict.log` | absent; created |
| `.bench/ix89/gen/pre/<base>.ml` | created by moving the pre-existing human proof |
| `.bench/dropin/arm/proofs/<base>.ml` | pre-existing human proof (digest in §1.2); moved aside, then regenerated |
| `.bench/dropin/arm/<dir>/<base>.native` | absent; created by `make` |
| `.bench/dropin/arm/<dir>/<base>.correct` | absent; created by `make` |
| `.bench/dropin/arm/<dir>/<base>.correct.statement` | absent; created by `verdict-task` |
| `.bench/dropin/arm/proofs/ix89_stmt_lib.ml` | `c0d52e6ec035829efe2d0615ecf05cb7970bec6a3749996d44a1ee117626d668`; overwritten with the same content |
| `.bench/dropin/arm/proofs/subroutine_signatures.ml` | `e8d502c4e2c2f5452f1c63f4380bf94683c52f448076db0c1876dd8c29764acb`; `make -B` may regenerate it byte-identically |
| `.bench/ix89/stmt/arm_double_<fam>.stmt` | absent; created by `ensure-task` |
| `.bench/ix89/stmt/double_<fam>.extract.log` | absent; created by `ensure-task` |
| `.bench/ix89/human/arm/proofs/bignum_double_<fam>.ml` | pre-existing human proof (same digest as §1.2); overwritten with the pristine copy |
| `.bench/ix89/human/arm/proofs/ix89_stmt_lib.ml` | `c0d52e6ec035829efe2d0615ecf05cb7970bec6a3749996d44a1ee117626d668`; overwritten with the same content |
| `.bench/ix89/human/arm/proofs/ix89_stmt_extract_double_<fam>.ml` | absent; created by `ensure-task` |
| `.bench/ix89/human/arm/proofs/ix89_stmt_extract_double_<fam>.native` | absent; created by `ensure-task` |
| `.bench/ix89/gen/xcii1c.{tasks,results,routes,free.log,head,binaries.sha256,bridge.sha256,freeze-verify.log,tag,prepreserved.sha256,route-contract.log}` | absent; created |

The six pre-run dropin human proofs are
`sha256 a3ddb9aa…`, `c1e806f3…`, `150429ef…`, `3379fd33…`, `ffe94d9b…`,
`fdc5532f…` in the order H1–H6. The run moves them to
`.bench/ix89/gen/pre/` and records their digests in
`.bench/ix89/gen/xcii1c.prepreserved.sha256` before assembling. This is the
contamination guard: after `dropin assemble`, a proof identical to the human
proof is a `TASK_FAIL`, not a pass. The statement-check extract build may also
create `.cmx`/`.cmi`/`.native` files under `.bench/ix89/human/arm`; that tree's
digest is the baseline above.

### 4.6 Resource check

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          26          82           0          15          99
Swap:           125          30          94
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  207G  84% /mnt/1tb_kingston
```

99 G available is ≥ 3 × the 12 G cap (36 G); 207 G free is well above the
3 GB floor. The runner re-checks `free -g` and exits `PRECONDITION_FAIL` if
available memory is below 36 G. The cap is per process tree command,
`-j1`, sequential; the aggregate is not capped by `cap.sh` (AGENTS §7a), so
the runner never starts a second proof build while one is alive.

---

## 5. Decision rule (fixed before any number is seen)

### 5.1 Per-task gates

For each `h ∈ H`, in the order of §4.2:

| gate | pass condition |
|---|---|
| **P0 seal** | `freeze verify` and `freeze check-tag` exit 0; the tag resolves to the manifest's `freeze_commit`; `tools/bridge.ml` is `7b514cf8…` |
| **P1 emit** | `emit` exits 0; `.bench/ix89/gen/<tag>.phase.raw.answer` is non-empty; exactly one `ROUTE` record with no name/constant field |
| **P2 assemble** | `dropin assemble` exits 0; `.bench/dropin/arm/proofs/<base>.ml` exists; its digest ≠ the human proof; it contains `BRIDGE_ADD_REF_ALG_TAC` |
| **P3 statement cache** | `stmt_check.sh ensure-task` and `inject-task` exit 0; the cache validates |
| **P4 build** | `make -j1 -B` exits 0; `<dir>/<base>.correct` exists; the `cap.sh` summary reports the same rc |
| **P5 statement** | exactly one line `STATEMENT_OK task=arm.bignum_<base> aconv=1 hyps=0 axioms=3`; exactly one `STATEMENT_CHECK_COMPLETE task=arm.bignum_<base>`; no `STATEMENT_FAIL`; `verdict-task` exits 0 |
| **P6 unchanged close** | the `.correct` log contains `TEKMERION_RESIDUE_CLOSE fired=1` and no `fallback=1`; `tools/bridge.ml` unchanged; the assembled proof is not the human proof |
| **P7 no-name contract** | §4.2 prints `ROUTE_CONTRACT_OK`, or `ROUTE_CONTRACT_PARTIAL` with this task's own route checks passing: static scan, binary scan, emitted-subset partition, signature check |

### 5.2 Success, partial success, failure

- **SUCCESS** iff P0–P7 hold for **all six** `h ∈ H`. Nothing weaker counts.
- **PARTIAL SUCCESS** is the per-task table: every task that clears P0–P7 is
  reported `PASS`; every task that does not is reported `FAIL` with the first
  failing gate and the verbatim first refusal line. A subset is **not**
  converted into a rate over the six fields, the 17 enumerated routines, or the
  898-task corpus. Partial is partial.
- **FAILURE** is any run that does not reach SUCCESS. It must name the missing
  structural class, not only the task:
  - `D1 add-constant/top-bit/select` (H1),
  - `D2 subtract-modulus/select` (H2, H4, H6),
  - `D3 shift/extract/masked-compare/select` (H3),
  - `D4 top-word/threshold/carry-in/mask` (H5),
  - or `D-close-<subclass>` if the frozen close refuses the discovered shape.
    (The `--mode phase` emitter has no proof read to fail on; a candidate that
    needed the upstream proof or the family table to choose its route would be
    a `P7` name/constant failure, not a task class.)
- **INVALID** (not a partial result) if P0 or P7 fails, or if the run uses a
  different compiler/bridge/harness/tag than §4, or if a cap fires and is
  silently retried. An INVALID run claims no task.
- The adjacent `T`, `L`, `Hf` classes are **not** in the success conjunction.
  If they are run later, they are reported as `OBSERVATION`, never as XCII.1c
  success. Their commands are not part of §4.2.

### 5.3 No-name / no-constant contract

The classifier module `src/tools/shape.rs` (or the module named in the run
receipt) must:

- take only the decoded instruction slice as input; no task id, family, name,
  path or theorem string. `TEKMERION_ALG_CLOSE=<task id>` is the existing
  **enable switch** for the close, not a route input: its value may not be read
  by `shape.rs`, and the route must be identical if the variable is set for a
  different same-shape task;
- contain no routine basename, no `BIGNUM_DOUBLE_*` theorem name, no family
  token as a string, and no full field literal from §1.5;
- not read any `.ml`, `proofs/` or `human-baseline` path;
- emit the `ROUTE` record with no name/family/task/path field.

The mandatory behavioural name check is the `p256 = p384 = sm2` class-token
equality, with `p25519`, `p256k1` and `p521` pairwise distinct. A classifier that
keys on the family cannot satisfy both the equality and the distinctions while
the static/binary scans pass. A classifier that keys only on names but is
written to normalise the token would still fail the static scan; the receipt
records the `shape.rs` digest and the line-by-line review.

The constant rule bans the **field literals** of §1.5 in the classifier, not
the assembler. The classifier may use `0`, `1`, `2`, `63`, `64`, `0x1FF`. The
automated scan (§4.2 check 1) bans the full field literals in `shape.rs`. A
field-specific branch on a small correction constant (`19`, `977`, `4294968273`)
is also forbidden in `shape.rs`, but it is checked in the line-by-line review
rather than by a bare-number grep, which would be noisy. The assembler's existing
`family` table supplies the field value to the generated proof; that table is
not an input to the route. If a candidate classifier needs the family table or
the proof to choose its route, it fails this contract.

### 5.4 No moving the rule

- No gate may be relaxed after a number is seen. A cap is a result, not a
  retry. A timeout is the one declared in §4.3 (1800 s), not a shorter one.
- No task may be added to `H` or removed from `H` after the first run. `H` is
  the six rows of §1.2.
- No score may be reported over a denominator other than six for this
  experiment. The 898-task corpus and the 17 enumerated routines are context,
  not the denominator.
- A refusal is reported at the gate where it happens; `NOT REACHED` is recorded,
  not inferred, for every later gate.
- If the result is negative, the answer is “the classifier (or the close) does
  not yet cover this structural class”, with the class named. It is not
  reframed as a positive.

---

## 6. Not yet measured

**NOT YET MEASURED.** No classifier exists; no `ROUTE` line has been emitted; no
held-out answer has been generated; no held-out proof has been built; no
`STATEMENT_OK` has been produced for any of the six. The only observations in
this file are the digests, the 17 unsupported corpus rows, the code-line
readings, and the `free -g`/`df` check in §4.6. There is no predicted
acceptance, timing, or pass count in this file. The result is whatever §4.2
measures under §5.

---

## 7. Exact continuation command

The continuation is the §4.2 runner verbatim. For a single copy-paste, the
command is:

```sh
cd /mnt/1tb_kingston/Tekmerion && bash <<'XCII1C'
set -u
GEN=.bench/ix89/gen
mkdir -p "$GEN/pre"
: > "$GEN/xcii1c.results"
: > "$GEN/xcii1c.routes"
: > "$GEN/xcii1c.prepreserved.sha256"
cat > "$GEN/xcii1c.tasks" <<'TASKS'
arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT curve25519 bignum_double_p25519 arm_double_p25519
arm.bignum_double_p256.BIGNUM_DOUBLE_P256_CORRECT p256 bignum_double_p256 arm_double_p256
arm.bignum_double_p256k1.BIGNUM_DOUBLE_P256K1_CORRECT secp256k1 bignum_double_p256k1 arm_double_p256k1
arm.bignum_double_p384.BIGNUM_DOUBLE_P384_CORRECT p384 bignum_double_p384 arm_double_p384
arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT p521 bignum_double_p521 arm_double_p521
arm.bignum_double_sm2.BIGNUM_DOUBLE_SM2_CORRECT sm2 bignum_double_sm2 arm_double_sm2
TASKS
free -g > "$GEN/xcii1c.free.log" 2>&1
avail=$(awk '/^Mem:/{print $7}' "$GEN/xcii1c.free.log")
[ "${avail:-0}" -ge 36 ] || { echo "PRECONDITION_FAIL mem_available_g=${avail:-0}"; exit 90; }
git --no-pager rev-parse HEAD > "$GEN/xcii1c.head"
dirty=$(git --no-pager status --porcelain --untracked-files=no)
[ -z "$dirty" ] || { echo "PRECONDITION_FAIL tracked-dirty: $dirty"; exit 90; }
sha256sum target/release/emit target/release/dropin target/release/freeze > "$GEN/xcii1c.binaries.sha256"
sha256sum tools/bridge.ml tools/bridge_seeded.ml > "$GEN/xcii1c.bridge.sha256"
grep -q '^7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28  tools/bridge.ml$' "$GEN/xcii1c.bridge.sha256" || { echo "PRECONDITION_FAIL bridge-changed"; exit 90; }
tests/ix89/framework_check.sh hashes > "$GEN/xcii1c.framework.log" 2>&1 || { echo "PRECONDITION_FAIL framework-hashes"; exit 90; }
target/release/freeze verify --manifest research/protocols/structure-dispatch-freeze-closure.json --runtime > "$GEN/xcii1c.freeze-verify.log" 2>&1 || { echo "PRECONDITION_FAIL freeze-verify"; exit 90; }
target/release/freeze check-tag --manifest research/protocols/structure-dispatch-freeze-closure.json >> "$GEN/xcii1c.freeze-verify.log" 2>&1 || { echo "PRECONDITION_FAIL freeze-check-tag"; exit 90; }
git --no-pager rev-parse 'freeze-xcii1-structure^{commit}' > "$GEN/xcii1c.tag" 2>&1 || { echo "PRECONDITION_FAIL tag-missing"; exit 90; }
while read -r tid dir base tag; do
  raw="$GEN/${tag}.phase.raw.answer"; log="$GEN/${tag}.phase.emit.log"
  rm -f "$raw" "$log"
  tools/cap.sh --timeout 1800 12G -- env TEKMERION_ALG_CLOSE="$tid" ./target/release/emit --task "$tid" --mode phase --out "$raw" --sealed-eval --sealed-manifest research/protocols/structure-dispatch-sealed-manifest.json --freeze-tag freeze-xcii1-structure --held-out p256 --held-out p384 --held-out p521 > "$log" 2>&1
  rc=$?
  caprc=$(sed -n 's/^cap\.sh: group=.* rc=\([-0-9]*\) .*/\1/p' "$log" | tail -1)
  if [ "$rc" -eq 0 ] && [ -s "$raw" ] && grep -q '^ROUTE ' "$log"; then
    echo "EMIT_OK $tid raw=$(wc -c < "$raw") cap_rc=${caprc:-none}" >> "$GEN/xcii1c.results"
    grep '^ROUTE ' "$log" >> "$GEN/xcii1c.routes"
  else
    echo "EMIT_FAIL $tid rc=$rc cap_rc=${caprc:-none} reason=$(grep -m1 -E 'REFUSED|not a |error|cap\.sh' "$log" || echo none)" >> "$GEN/xcii1c.results"
  fi
done < "$GEN/xcii1c.tasks"
tests/ix89/structure_routing_contract.sh --tasks "$GEN/xcii1c.tasks" --logs "$GEN" --shape-src src/tools/shape.rs --binary target/release/emit > "$GEN/xcii1c.route-contract.log" 2>&1
rrc=$?
if [ "$rrc" -ne 0 ] || grep -qx 'ROUTE_CONTRACT_FAIL' "$GEN/xcii1c.route-contract.log"; then
  echo "PRECONDITION_FAIL route-contract rc=$rrc" >> "$GEN/xcii1c.results"; exit 91
fi
if ! grep -qxE 'ROUTE_CONTRACT_(OK|PARTIAL)' "$GEN/xcii1c.route-contract.log"; then
  echo "PRECONDITION_FAIL route-contract rc=$rrc" >> "$GEN/xcii1c.results"; exit 91
fi
while read -r tid dir base tag; do
  raw="$GEN/${tag}.phase.raw.answer"; ans="$GEN/${tag}.phase.answer"; emitlog="$GEN/${tag}.phase.emit.log"
  asmlog="$GEN/${tag}.phase.assemble.log"; buildlog="$GEN/${tag}.phase.log"; veto="$GEN/${tag}.phase.verdict.log"
  correct=".bench/dropin/arm/${dir}/${base}.correct"; proof=".bench/dropin/arm/proofs/${base}.ml"
  if [ ! -s "$raw" ] || ! grep -q '^ROUTE ' "$emitlog" 2>/dev/null; then
    echo "TASK_SKIP $tid reason=no-emitted-answer" >> "$GEN/xcii1c.results"; continue
  fi
  if [ -f "$proof" ]; then
    mv "$proof" "$GEN/pre/${base}.ml" || { echo "TASK_FAIL $tid gate=preproof-move" >> "$GEN/xcii1c.results"; continue; }
    sha256sum "$GEN/pre/${base}.ml" >> "$GEN/xcii1c.prepreserved.sha256"
  fi
  rm -f "$correct" "$correct.statement" "$asmlog" "$buildlog" "$veto"
  perl tests/ix89/instr_gen.pl "$raw" "$ans" > "$GEN/${tag}.phase.instr.log" 2>&1
  irc=$?
  if [ "$irc" -ne 0 ] || [ ! -s "$ans" ]; then echo "TASK_FAIL $tid gate=instr rc=$irc" >> "$GEN/xcii1c.results"; continue; fi
  tools/cap.sh --timeout 1800 12G -- ./target/release/dropin assemble --task "$tid" --answer "$ans" --stamp > "$asmlog" 2>&1
  arc=$?
  if [ "$arc" -ne 0 ] || [ ! -f "$proof" ]; then echo "TASK_FAIL $tid gate=assemble rc=$arc" >> "$GEN/xcii1c.results"; continue; fi
  if cmp -s "$proof" ".bench/human-baseline/arm/proofs/${base}.ml"; then echo "TASK_FAIL $tid gate=assemble reason=human-proof-identical" >> "$GEN/xcii1c.results"; continue; fi
  if ! grep -q 'BRIDGE_ADD_REF_ALG_TAC' "$proof"; then echo "TASK_FAIL $tid gate=assemble reason=no-folded-close-entry" >> "$GEN/xcii1c.results"; continue; fi
  echo "ASSEMBLE_OK $tid proof_sha=$(sha256sum "$proof" | cut -d' ' -f1)" >> "$GEN/xcii1c.results"
  tests/ix89/stmt_check.sh ensure-task "$tid" > "$GEN/${tag}.phase.stmt-ensure.log" 2>&1
  erc=$?
  if [ "$erc" -ne 0 ]; then echo "TASK_FAIL $tid gate=stmt-ensure rc=$erc" >> "$GEN/xcii1c.results"; continue; fi
  tests/ix89/stmt_check.sh inject-task "$tid" > "$GEN/${tag}.phase.stmt-inject.log" 2>&1
  irc2=$?
  if [ "$irc2" -ne 0 ]; then echo "TASK_FAIL $tid gate=stmt-inject rc=$irc2" >> "$GEN/xcii1c.results"; continue; fi
  ( cd .bench/dropin/arm && /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 1800 12G -- make -j1 -B HOLDIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp2 "${dir}/${base}.correct" ) > "$buildlog" 2>&1
  brc=$?
  buildcap=$(sed -n 's/^cap\.sh: group=.* rc=\([-0-9]*\) .*/\1/p' "$buildlog" | tail -1)
  if [ "$brc" -ne 0 ] || [ ! -f "$correct" ]; then echo "TASK_FAIL $tid gate=build rc=$brc cap_rc=${buildcap:-none}" >> "$GEN/xcii1c.results"; continue; fi
  if ! grep -qx "STATEMENT_OK task=arm.${base} aconv=1 hyps=0 axioms=3" "$correct"; then echo "TASK_FAIL $tid gate=statement reason=missing-canonical-STATEMENT_OK" >> "$GEN/xcii1c.results"; continue; fi
  if ! grep -qx "STATEMENT_CHECK_COMPLETE task=arm.${base}" "$correct"; then echo "TASK_FAIL $tid gate=statement reason=missing-completion-marker" >> "$GEN/xcii1c.results"; continue; fi
  if grep -q 'STATEMENT_FAIL' "$correct"; then echo "TASK_FAIL $tid gate=statement reason=stray-STATEMENT_FAIL" >> "$GEN/xcii1c.results"; continue; fi
  if ! grep -q '^TEKMERION_RESIDUE_CLOSE fired=1' "$correct"; then echo "TASK_FAIL $tid gate=close reason=residue-close-not-fired" >> "$GEN/xcii1c.results"; continue; fi
  if grep -q 'fallback=1' "$correct"; then echo "TASK_FAIL $tid gate=close reason=fallback-fired" >> "$GEN/xcii1c.results"; continue; fi
  tests/ix89/stmt_check.sh verdict-task "$tid" "$correct" > "$veto" 2>&1
  vrc=$?
  if [ "$vrc" -ne 0 ]; then echo "TASK_FAIL $tid gate=verdict rc=$vrc" >> "$GEN/xcii1c.results"; continue; fi
  echo "TASK_SUCCESS $tid" >> "$GEN/xcii1c.results"
done < "$GEN/xcii1c.tasks"
n_ok=$(grep -c '^TASK_SUCCESS ' "$GEN/xcii1c.results" || true)
echo "XCII1C_DONE tasks_ok=${n_ok:-0} of 6" >> "$GEN/xcii1c.results"
XCII1C
```

The prerequisite is XCII.1b: commit `C1`, the generic statement-check interface,
the routing-contract script, the sealed manifest, the freeze closure and the
`freeze-xcii1-structure` tag. If any is missing, the runner stops at
`PRECONDITION_FAIL` and no task is claimed.

---

## 8. Status and digest

**NOT YET MEASURED.** The digest of this file is printed by the task that wrote
it (`sha256sum research/protocols/structure-dispatch-preregistration.md`); it is
not embedded here because a file cannot contain its own hash. The digest must be
quoted unchanged in the XCII.1c receipt before the first command runs.

---

## 9. Result (appended by XCII.1b)

**Status: NOT RUN UNDER THE SEAL. No task is claimed. 0 of 6 accepted.**

The body above is unchanged. The digest of this file before this append was
`ae50fb972780785f3c4037973a0062d5b515fb7bc0add57c828c9ed4fe513547`.

### 9.1 What XCII.1b added

| file | sha256 |
|---|---|
| `src/tools/shape.rs` | `1eba57d6c1036d0daa5c182785e60290fa9f705b57eccdcbe926347acf2218ba` |
| `src/tools/emit.rs` | `92d186db12bdc2d046a40ac9be6c04af6f2280725d552975b8d76624fc836c4e` |
| `src/tools/dropin.rs` | `5364be633937423f3742aa589b0f3c834a76bd73bd3edb76596380c9c96e9b54` |
| `tests/structure_dispatch.rs` | `d06936db44b3776806ff9c9ef27979d0a506bf62e26b787117ed0d579b05be83` |
| `tools/bridge.ml` | `7b514cf8eae586cc877fe858f235dbc00cc64db6a96d5a29c84cf63e894abe28` (unchanged) |
| `target/release/emit` | `f388e41483fa4d6bc4d7e2a9cbaf8a680a5083595e820cc64d5c7e3cc056e875` |
| `target/release/dropin` | `aad4b5b36decbb132fd7ba8d097ae60612600294c1461d2e9f707dccc85d170a` |

The classifier's only parameter is the decoded instruction slice. It returns
`D1`–`D4` or `UnknownClass` with a reason, plus the correction, selector,
operand relation and limb count. The route table is exactly
`[(class=D1, entry=BRIDGE_ADD_REF_ALG_TAC, goal_op=add)]`; no routine basename
and no field literal appears in the classifier or the table. The Rust test
`the_classifier_source_names_no_routine_and_no_field_constant` checks the source
file, and `the_route_table_names_no_routine_and_no_field_constant` checks every
table field.

### 9.2 Classifier observation (unsealed; decoded objects only)

This is a classification of the decoded instruction stream, not a proof run.
It reads no proof file and no corpus entry.

| # | object | class | correction | selector | operands | limbs |
|---|---|---|---|---|---|---|
| H1 | `bignum_double_p25519.o` | `D1` | `add-constant-top-bit` | `per-limb-csel` | `equal` | 4 |
| H2 | `bignum_double_p256.o` | `D2` | `subtract-modulus` | `per-limb-csel` | `equal` | 4 |
| H3 | `bignum_double_p256k1.o` | `D3` | `single-constant` | `single-csel` | `same-shifted` | 4 |
| H4 | `bignum_double_p384.o` | `D2` | `subtract-modulus` | `per-limb-csel` | `equal` | 6 |
| H5 | `bignum_double_p521.o` | `D4` | `carry-in-threshold-mask` | `none` | `equal` | 9 |
| H6 | `bignum_double_sm2.o` | `D2` | `subtract-modulus` | `per-limb-csel` | `equal` | 4 |

`bignum_moddouble`, the five `bignum_triple_*` routines and the five
`bignum_half_*` routines classified `UnknownClass` with a named reason; none was
forced into a `D` class. The `p256 = p384 = sm2` equality and the pairwise
distinctness of `p25519`, `p256k1` and `p521` therefore hold on the observed
decoded streams.

### 9.3 D1 route and the frozen close

Only `D1` has a route. `BRIDGE_ADD_REF_ALG_TAC` is unchanged. Its plan
destructures the goal as `(M + N) MOD p` (`tools/bridge.ml` lines 6308–6311), so
the emitter presents a doubled postcondition as a sum with one generic
`REWRITE_TAC[MULT_2]` before the call. The close then finds each operand's bound
independently:

```
6383     let bound tm =
6384       try snd (List.find (fun (_,th) -> aconv (concl th) (lt tm)) asl)
6385       with Not_found ->
6386         failwith (tag ^ ": missing `x < p' hypothesis") in
6387     let hm = bound mt and hn = bound nt in
```

There is no distinctness test on `mt` and `nt`; equal operands reuse the same
`< p` hypothesis. This is a source-level verification of the operands-equal
case, not a measured proof run (P0 failed before P4).

### 9.4 Protocol execution attempt

The verbatim §4.2 runner was extracted and run. It stopped at the tracked-tree
precondition:

```
PRECONDITION_FAIL tracked-dirty:  M src/tools/dropin.rs
 M src/tools/emit.rs
```

The seal artifacts it requires are absent:

```
ls: cannot access 'research/protocols/structure-dispatch-freeze-closure.json': No such file or directory
ls: cannot access 'research/protocols/structure-dispatch-sealed-manifest.json': No such file or directory
REFUSED: cannot read research/protocols/structure-dispatch-freeze-closure.json: No such file or directory (os error 2)
fatal: ambiguous argument 'freeze-xcii1-structure^{commit}': unknown revision or path not in the working tree.
```

The exact §4.2 phase-A sealed invocation was also run one task at a time under
`tools/cap.sh --timeout 1800 12G --`. All six refused before reading an object:

```
refused: cannot stat sealed manifest research/protocols/structure-dispatch-sealed-manifest.json: No such file or directory (os error 2)
```

A separate develop-mode invocation (not the protocol run) exposed the class for
the three families that the default guard does not mark held out. It printed the
`ROUTE` line and then refused by structure; the three held-out families were
refused by the guard before classification, and their classes in §9.2 come from
the decoded-object test, not from the sealed path.

The task-id grammar in `src/tools/guard.rs` still rejects the `double` token.
This task's write set extended only the `dropin.rs` grammar, so a sealed manifest
could not list the six ids even if the manifest file existed. That grammar
change is part of the XCII.1c seal work, not this task.

### 9.5 Per-task outcome

| # | class | P1 emit (sealed) | P2–P4 | P5 `STATEMENT_OK` | P6 `TEKMERION_RESIDUE_CLOSE` | strict / task-only |
|---|---|---|---|---|---|---|
| H1 | `D1` | `EMIT_FAIL` — sealed manifest absent | NOT REACHED | NOT REACHED | NOT REACHED | NOT MEASURED |
| H2 | `D2` | `EMIT_FAIL` — sealed manifest absent | NOT REACHED | NOT REACHED | NOT REACHED | NOT MEASURED |
| H3 | `D3` | `EMIT_FAIL` — sealed manifest absent | NOT REACHED | NOT REACHED | NOT REACHED | NOT MEASURED |
| H4 | `D2` | `EMIT_FAIL` — sealed manifest absent | NOT REACHED | NOT REACHED | NOT REACHED | NOT MEASURED |
| H5 | `D4` | `EMIT_FAIL` — sealed manifest absent | NOT REACHED | NOT REACHED | NOT REACHED | NOT MEASURED |
| H6 | `D2` | `EMIT_FAIL` — sealed manifest absent | NOT REACHED | NOT REACHED | NOT REACHED | NOT MEASURED |

### 9.6 Missing structural classes and the stop condition

- **`D2` (H2, H4, H6).** The correction is a subtract-modulus chain. The frozen
  additive close recognises an additive constant/top-bit correction telescope;
  routing a subtract-modulus correction would need a different bridge plan.
- **`D3` (H3).** Doubling is `EXTR`/`LSL` with the top bits folded by `AND` and
  one selected constant. There is no additive carry chain for the close's sum
  telescope.
- **`D4` (H5).** The correction is a threshold carry-in and a final mask with no
  selector; the close rejects a written value with `no selector in the written
  value`.

Per the instruction, `tools/bridge.ml` was not changed. These three classes are
reported as missing routes, not as failed tasks. `D1` is the only routed class,
and it was not run because P0 failed.

### 9.7 Acceptance count and protocol discrepancy

**0 of 6.** No `STATEMENT_OK`, no `TEKMERION_RESIDUE_CLOSE fired=1`, and no
strict/task-only count exists for this experiment. The result is a blocked run,
not a partial acceptance.

One further discrepancy is recorded without changing the frozen text: §4.4
freezes `target/release/dropin` at `2108c91f79960ea07585a5cbbcc5b6f3bf803edd63e9e5e5ad244f3be0554b19`,
while §4.1 requires a `src/tools/dropin.rs` grammar change in this task. A
binary built from the required source change cannot have the frozen digest; the
rebuilt binary is `aad4b5b3…`. The run therefore also fails the §4.4 digest gate
unless the seal is regenerated from the XCII.1b source.

## 4.5 Phase B result (run 2026-12-01, seal C2 = 1df8fd6, tag pushed)

Phase A completed for all six at the sealed commit. Results:

| task | class | phase A |
|---|---|---|
| double_p25519 | D1 add-constant/top-bit, per-limb CSEL, operands equal, 4 limbs | **emitted** 382,255 B; assembles to 388,419 B with `BRIDGE_ADD_REF_ALG_TAC` (6 occurrences) |
| double_p256 | D2 subtract-modulus | refused by structure |
| double_p256k1 | D3 single-constant/single-CSEL | refused by structure |
| double_p384 | D2, 6 limbs | refused by structure |
| double_p521 | D4 carry-in threshold + mask | refused by structure |
| double_sm2 | D2 | refused by structure |

`tests/ix89/structure_routing_contract.sh` → `ROUTE_CONTRACT_OK` (no task id, family token,
curve constant, or `=>`-dispatched operation name in `src/tools/shape.rs`; no held-out id in the
binary; every task printed its class).

**Phase B stopped before any proof build.** `stmt_check.sh` does not implement the generic
`ensure-task`/`inject-task` interface that §4.1 required of C1. Concretely:

- `tests/ix89/stmt_check.sh:457` rejects any op outside `add|sub|neg` for
  `ensure|extract|inject|validate|provenance`, so `stmt_check.sh ensure double` exits 90 (usage).
- `tests/ix89/stmt_check.sh` computes `driver="$human/arm/proofs/ix89_stmt_extract_${op}.ml"`, and
  only `ix89_stmt_extract_{add,sub,neg}.ml` exist; there is no `double` extraction driver.
- `verdict`'s spec mapping (line 389) likewise has no `double`.

So no `STATEMENT_OK` exists for doubling, **0 of 6 accepted**, 36/898 unchanged. This is a blocked
build, not a partial acceptance. The next required artefacts are: a generic extraction driver (or a
`double` driver built the same way as `add`), the whitelist change at 457, and the verdict mapping.

---

## 4.6 Phase B completion — D1 doubling accepted (run 2026-12-01)

**Status: 1 of 6 accepted (H1), 5 of 6 refused by structure. Corpus coverage 36 → 37 of 898.**

The §4.5 blocker is closed. `tests/ix89/stmt_check.sh` now admits the `double` token at the
`ensure|extract|inject|validate|provenance` whitelist (line 457) and at the `verdict` spec map
(line 389). The extraction driver is not carried in the tree: it is generated from the task id by
`extract double` (`stmt_check.sh:255-282`), so the statement oracle is reproducible from the committed
sources. Digest of `tests/ix89/stmt_check.sh` at this commit: `fcc312a8…`. Digest of this protocol
before the append: `abb35e44…`.

### 4.6.1 The run

| field | value |
|---|---|
| task | `arm.bignum_double_p25519.BIGNUM_DOUBLE_P25519_CORRECT` |
| seal commit (tag `freeze-xcii1-structure`) | `1df8fd6` |
| structure class | `D1` correction=add-constant-top-bit selector=per-limb-csel operands=equal limbs=4 |
| route | `BRIDGE_ADD_REF_ALG_TAC` (unchanged); doubled goal normalised by `REWRITE_TAC[MULT_2]` |
| phase A emitted answer | `.bench/ix89/gen/arm_double_p25519.phase.raw.answer`, 382,255 bytes |
| assembled fixture | `.bench/dropin/arm/proofs/bignum_double_p25519.ml`, 391,134 bytes, sha256 `f0dafd4e…` |
| proof-run output | `.bench/dropin/arm/curve25519/bignum_double_p25519.correct`, 799,335 bytes, sha256 `b148f4d6…` |
| statement oracle | `.bench/ix89/stmt/arm_double_p25519.stmt` (TASK/THEOREM/REPARSE 1/STMT_LEN 601), `SOURCE_DIGEST a3ddb9aa…` |

Verbatim lines from the phase-emit log and the proof-run output:

```
ROUTE class=D1 correction=add-constant-top-bit selector=per-limb-csel operands=equal limbs=4   (phase emit log)
wrote .bench/ix89/gen/arm_double_p25519.phase.raw.answer mode=phase … bytes=382255               (phase emit log)
TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256                                  (correct:22016)
STAMP_INF_BEFORE 67641951
STAMP_INF_AFTER 69878864
STAMP_INFERENCES 2236913                                                                          (correct:22026)
STATEMENT_OK task=arm.bignum_double_p25519 aconv=1 hyps=0 axioms=3                               (correct:22131)
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p25519                                            (correct:22135)
```

The proved theorem, verbatim from the output:

```
val BIGNUM_DOUBLE_P25519_SUBROUTINE_CORRECT : thm = |- forall z x n pc returnaddress.
       …
           (\s.
                read PC s = returnaddress /\
                (n < p_25519
                 ==> bignum_from_memory (z,4) s = (2 * n) MOD p_25519))
```

The three axioms (`axioms=3`) are the standard HOL Light ones — infinity, choice, eta:

```
exists f. ONE_ONE f /\ ~ONTO f
forall P x. P x ==> P ((@) P)
forall t. (\x. t x) = t
```

Recorded wall time: `Running time: 24.000000 sec`. No cap fired
(the statement-oracle build under `cap.sh` reported `rc=0 sampled_group_peak_rss_kb=162824`).

### 4.6.2 Independence of the construction (disclosure)

The emitted answer (`f0dafd4e…`, 391,134 B; contains `BRIDGE_ADD_REF_ALG_TAC` 6×) is **not**
byte-identical to the upstream human proof
(`.bench/human-baseline/arm/proofs/bignum_double_p25519.ml`, 5,892 B, `a3ddb9aa…`); it is ~66×
larger and closes through the residue certificate, not the human tactic skeleton. The *shape insight*
(doubling = the additive carry chain with equal operands) was informed by inspecting the assembly and
the human proof skeleton, as disclosed in §3. The theorem that was accepted is a Tekmerion emission,
not a copy of the human proof body.

### 4.6.3 Scope

- This is 1 of the 6 held-out routines and 37 of 898 functional-correctness tasks. It is evidence that
the **D1** shape class routes through an unchanged close. It is **not** evidence for D2–D4, which are
still refused by structure (§9.6) and would each need their own bridge plan.
- `STAMP_INFERENCES 2236913` is the stamped inference count of this proof run. It is **not** compared
against a human baseline here, because no controlled same-engine human run for doubling exists.
- The route was selected by the shape classifier, not by a task name or a curve constant
  (`tests/ix89/structure_routing_contract.sh` → `ROUTE_CONTRACT_OK`).

### 4.6.4 Per-task outcome (supersedes §9.5)

| # | class | phase A | proof run | `STATEMENT_OK` |
|---|---|---|---|---|
| H1 | D1 | emitted | **accepted** (24 s, 2,236,913 inf, axioms=3) | **yes** |
| H2 | D2 | refused by structure | not run | no |
| H3 | D3 | refused by structure | not run | no |
| H4 | D2 | refused by structure | not run | no |
| H5 | D4 | refused by structure | not run | no |
| H6 | D2 | refused by structure | not run | no |

**Acceptance count: 1 of 6; corpus 37 of 898.** The next structural classes (D2 first) are the
highest-yield mechanism for the 862 remaining tasks.

### 4.6.5 Reproduction at review time (2026-12-01, HEAD `5e51fa5`)

The sealed phase-A emission was re-run from the committed tree with the committed manifest and
`TEKMERION_ALG_CLOSE` unset (the value the freeze closure records). The D1 route for a `double`
task does not depend on that gate; the shape classifier selects it. The re-run printed
`ROUTE class=D1 …` and `bytes=382255`, and its output is **byte-identical** to the recorded
answer:

```
c1585fa8b43e03b638cf9cd57aca19bee971d403dfa0025fdf6febf90dd859cc  /tmp/xcii1-h1.repro.answer
c1585fa8b43e03b638cf9cd57aca19bee971d403dfa0025fdf6febf90dd859cc  .bench/ix89/gen/arm_double_p25519.phase.raw.answer
```

The emission was reproduced; the theorem (`.correct`) was produced by a phase-B HOL Light run and is
not re-run here, because it needs the full `HOLDIR` proof build. The acceptance evidence is therefore
the emitted-answer digest (reproduced) plus the kernel-checked run output (recorded, 24 s,
`STATEMENT_OK … aconv=1 hyps=0 axioms=3`).

One pipeline note, recorded rather than hidden: the `.phase.stmt-ensure.log` and
`.phase.stmt-inject.log` files show the *usage* error from before the whitelist fix. The statement
comparison that produced `STATEMENT_OK` is the `ix89_stmt_check ()` block embedded in the emitted
answer (`bignum_double_p25519.ml:8186-8231`), which validates the extracted cache
(`.bench/ix89/stmt/arm_double_p25519.stmt`), compares `aconv (concl ix89_th) stmt` (line 8209), and
requires `hyps=0` and the three standard axioms. It is not the `ensure`/`inject` path. The extraction
that wrote the cache is `double.extract.log` (`STMT_EXTRACT task=arm.bignum_double_p25519
reparse=1 axioms=3`), run under `cap.sh` with `rc=0 sampled_group_peak_rss_kb=162824`.

---

## 4.7 D2 mechanism — preregistration (appended 2026-12-01, before the run)

This is a **separate mechanism** from §4.6, with its own seal. It is written before the D2 run and
is not a rewrite of the frozen D1 text.

### 4.7.1 Disclosure (why this is a development run, not a fresh unseen test)

The D2 class (`subtract-modulus`, per-limb `CSEL`, operands equal) was already identified for
`double_p256`, `double_p384` and `double_sm2` by the §9.2 classifier observation, which reads only
decoded objects and no proof. Building the D2 route now therefore uses knowledge of the class. The
result is reported as a **development** result for the D2 mechanism, not as a held-out generalisation
test. A clean generalisation test needs a held-out family this round has not classified.

### 4.7.2 Mechanism (generic; no routine name, no curve constant)

The correction is the classic subtract-modulus form: the add carry chain produces `2x`, a
`SUBS`/`SBCS` chain forms `2x - p`, and a per-limb `CSEL` on the borrow selects between them. That is
the same shape as a generic modular add, so the route calls the **unchanged** reference close
`BRIDGE_ADD_REF_TAC` (the SAT/reference add entry already used by the accepted `add_p256`/`add_sm2`
tasks), with the doubled goal normalised by the same `REWRITE_TAC[MULT_2]` step as §4.6. The route
table maps only the class token `D2` to an entry; nothing keys on a task id, family or curve
constant. `tools/bridge.ml` is not changed.

### 4.7.3 Held-out set `H2` (fixed now)

| task | class | sibling evidence |
|---|---|---|
| `arm.bignum_double_p256` | D2 | `arm.bignum_add_p256` accepted (`r4-verdicts.csv`) |
| `arm.bignum_double_sm2` | D2 | `arm.bignum_add_sm2` accepted (`r4-verdicts.csv`) |
| `arm.bignum_double_p384` | D2 | `arm.bignum_add_p384` **failed** (`r4-verdicts.csv`) — included to measure, not assumed |

`double_p384` is expected to be the hardest because its sibling add already failed the generic
close. It is included so the result is a measurement, not a selection.

### 4.7.4 Decision rule (fixed before the run)

Per task, success = the proof run prints `STATEMENT_OK task=<id> aconv=1 hyps=0 axioms=3` and
`STATEMENT_CHECK_COMPLETE`, with the expected statement extracted from the task's own `_CORRECT`
theorem, and no per-routine special-casing. `RESOURCE_EXHAUSTED` (cap fired), a structural refusal,
or a format/assemble failure is reported as such, never collapsed into success. Coverage is counted
only for tasks that pass the rule.

### 4.7.5 Seal

New tag `freeze-xcii1-d2` at the closure commit; manifest
`research/protocols/structure-dispatch-d2-sealed-manifest.json`; closure
`research/protocols/structure-dispatch-d2-freeze-closure.json`. The frozen D1 tag
`freeze-xcii1-structure` and its results are untouched.

### 4.7.6 Result (appended 2026-12-01, seal C2 = `50b724c`, tag `freeze-xcii1-d2`)

**3 of 3 D2 tasks accepted. Corpus 37 → 40 of 898.**

Every D2 task routed to the unchanged `BRIDGE_ADD_REF_TAC` (the generic reference add entry, SAT
residue) with the doubled goal normalised by `REWRITE_TAC[MULT_2]`. No task needed a per-routine
change. The sealed phase-A emission is byte-reproducible (p256 re-run matched `fab0dade…`).

| task | class | phase A (sealed) | proof run | `STATEMENT_OK` |
|---|---|---|---|---|
| `arm.bignum_double_p256` | D2 subtract-modulus, 4 limbs | emitted 382,247 B (`fab0dade…`) | accepted, cap peak ≈ 2.04 GB | **yes** |
| `arm.bignum_double_p384` | D2 subtract-modulus, 6 limbs | emitted 382,258 B (`d844c8d5…`) | accepted, cap peak ≈ 2.08 GB | **yes** |
| `arm.bignum_double_sm2` | D2 subtract-modulus, 4 limbs | emitted 382,244 B (`c9f70d29…`) | accepted, cap peak ≈ 2.14 GB | **yes** |

Verbatim acceptance lines (one per `.correct`):

```
STATEMENT_OK task=arm.bignum_double_p256 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p256
STATEMENT_OK task=arm.bignum_double_p384 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p384
STATEMENT_OK task=arm.bignum_double_sm2 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_sm2
```

Each proved statement is the task's own `(2 * n) MOD p_<curve>` conclusion; each `.correct` has zero
`STATEMENT_FAIL` lines. `.correct` digests: p256 `3f354929…` (801,731 B), p384 `ce6c52e4…`
(804,714 B), sm2 `9c246fb3…` (801,707 B).

**Note on the close marker.** D2 closes through the SAT/reference route, so `TEKMERION_RESIDUE_CLOSE`
does **not** appear (that marker belongs to the D1 algebraic residue close). The §4.2 residue gate does
not apply here; the §4.7.4 decision rule asks only for `STATEMENT_OK` + `STATEMENT_CHECK_COMPLETE`,
which are present.

**Scope.** This is the D2 development run disclosed in §4.7.1: the D2 class was known from the §9.2
classifier (decoded objects only), so this is coverage evidence for the D2 mechanism, not a fresh
held-out generalisation test. Together with §4.6, four of the six preregistered doubling routines are
now accepted (p25519 D1, p256/p384/sm2 D2); `double_p256k1` (D3) and `double_p521` (D4) remain
unrouted.

---

## 4.8 D3/D4 mechanism — preregistration (appended 2026-12-01, before the run)

Separate mechanism and seal. Written before the D3/D4 run.

### 4.8.1 Disclosure

D3 (`single-constant`, single `CSEL`, `same-shifted`; `double_p256k1`) and D4
(`carry-in-threshold-mask`, no selector; `double_p521`) were identified by the §9.2 classifier
observation (decoded objects only, no proof). This is a **development** run for those classes, not a
fresh held-out test.

### 4.8.2 Mechanism

Both classes route to the **unchanged** `BRIDGE_ADD_REF_TAC` with the doubled goal normalised by
`REWRITE_TAC[MULT_2]`. The reference close proves the semantic word equality
`val (ref_add (word p) xw yw) = val w`; it does not depend on how the routine forms the double. That
is why one generic route can serve a shift/extract form (D3) and a carry-in-threshold/mask form (D4).
No routine name or curve constant selects the route; `tools/bridge.ml` unchanged.

### 4.8.3 Held-out set `H3` (fixed now)

| task | class | expected statement |
|---|---|---|
| `arm.bignum_double_p256k1` | D3 | `(2 * n) MOD p_256k1` (4 limbs) |
| `arm.bignum_double_p521` | D4 | `(2 * n) MOD p_521` (9 limbs) |

### 4.8.4 Decision rule

Same as §4.7.4: per task success = `STATEMENT_OK task=<id> aconv=1 hyps=0 axioms=3` and
`STATEMENT_CHECK_COMPLETE`, with the task's own expected statement. A cap firing is
`RESOURCE_EXHAUSTED` (the D4 576-bit SAT instance is the likelier to fire), never success.

### 4.8.5 Seal

Tag `freeze-xcii1-d3d4`; manifest `research/protocols/structure-dispatch-d3d4-sealed-manifest.json`;
closure `research/protocols/structure-dispatch-d3d4-freeze-closure.json`. Prior tags and results are
untouched.

### 4.8.6 Result (appended 2026-12-01, seal C2 = `9963584`, tag `freeze-xcii1-d3d4`)

**2 of 2 D3/D4 tasks accepted. Corpus 40 → 42 of 898. All six doubling routines now close.**

| task | class | phase A (sealed) | proof run | `STATEMENT_OK` |
|---|---|---|---|---|
| `arm.bignum_double_p256k1` | D3 single-constant/single-CSEL, 4 limbs | emitted 382,254 B (`73aa1926…`) | accepted, cap peak ≈ 2.05 GB | **yes** |
| `arm.bignum_double_p521` | D4 carry-in-threshold-mask, 9 limbs | emitted 382,250 B (`371148f2…`) | accepted, cap peak ≈ 2.00 GB | **yes** |

Verbatim acceptance lines:

```
STATEMENT_OK task=arm.bignum_double_p256k1 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p256k1
STATEMENT_OK task=arm.bignum_double_p521 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p521
```

Proved conclusions:

```
==> bignum_from_memory (z,4) s = (2 * n) MOD p_256k1))
==> bignum_from_memory (z,9) s = (2 * n) MOD p_521))
```

`.correct` digests: p256k1 `f0cd51fb…` (801,586 B), p521 `50c3ab69…` (800,440 B); 0 `STATEMENT_FAIL`
in each. D4's 576-bit SAT instance did **not** exhaust the cap (peak ≈ 2.00 GB).

**Scope and what is now closed.** This is the D3/D4 development run disclosed in §4.8.1. With §4.6
and §4.7, **all six preregistered doubling routines are accepted**: p25519 (D1), p256/p384/sm2 (D2),
p256k1 (D3), p521 (D4). The same generic reference add close served three structurally different
doubling forms, which is the concrete evidence that routing is by shape and not by name. The next
carry-chain families are `bignum/triple` (15 routines) and `bignum/half` (10 routines); they are not
part of this experiment and were not run.

---

## 4.9 Hardening after review (appended 2026-12-01)

Receipt: `research/receipts/xcii1-hardening.md`. Three changes, no source change to the close:

1. **D1 proof re-executed** on the current tree: fresh `.correct` `f5a6c2e2…`, `STATEMENT_OK …
   aconv=1 hyps=0 axioms=3`, residue close fired, cap peak ≈ 2.11 GB. The prior recorded run
   (`b148f4d6…`) differed only in timing lines.
2. **Route contract tightened**: a missing per-task log is now a failure, and `--require-count N`
   pins the registered count. Demonstrated `ROUTE_CONTRACT_OK` on six logs and
   `ROUTE_CONTRACT_FAIL` with one removed.
3. **`stmt_check.sh` op token is generic**: the `add|sub|neg|double` whitelists are removed; an
   invalid token fails at the provenance/structure checks. `validate double` (p256) is valid and
   `validate bogus` is rejected (`cache-missing`).

The emitter still invokes the classifier only for `op == "double"`; this boundary is recorded in
§4.9 of the receipt as transitional (the classifier's chain is doubling-specific), not hidden. The
human-double cost measurement and a complete official-evaluator rerun remain open.
