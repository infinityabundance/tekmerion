# XCII.716 — private constant-multiply-mod (`cmul`) constructor and witness

T11.114.2.  This receipt records the private synthetic `cmul` development
corpus, the typed generic emitter constructor for the
`bignum_from_memory (z,L) s = (val c * a) MOD p` query shape, four
kernel-checked private witnesses, the named blocker for the variable-length
Montgomery-reduction reserve id, and the v3 reserve-population preregistration.
No benchmark proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` is 0 lines); the captures replayed
the kernel library rather than the development preloaded image.  The preloaded
`Mont_help` trust fence remains the separate pending T11.114.3 item.

## 1. Private corpus

Generator: `tools/dev_corpus_cmul.py` (deterministic, Python stdlib).
Committed artifacts: `research/dev-corpus/cmul/` (`manifest.json`,
`sealed-manifest.json`, `dev_moduli_cmul.ml`, ARM/x86 `.S` sources and public-
style HOL queries; `.o` objects are assembled locally and recorded by digest,
with `.o` kept git-ignored per repository convention).

For each width `n` in `6, 9` the synthetic odd modulus family is

    p_n = 2^(64 n) - 1          (Mersenne family offset constant C = 1)

and every query has the constant-multiply-mod shape

    bignum_from_memory (z,n) s = (val c * a) MOD p_n    when a < 2^(64*(n-1))

with `val c` a 64-bit word argument (`C_ARGUMENTS [z; c; x]`).  The routine is
a scalar schoolbook product: for each limb `i`,
`(lo,hi) = a_i * c`, `lo' = lo + carry`, `carry = hi + CF`, and the low word is
stored; all input limbs are loaded before the first store so overlapping `z/x`
is safe.  The range guard makes `val c * a < 2^(64n) - 2^(64(n-1)) < p_n`, so
the `n`-limb product is already the canonical residue and no modular fold or
subtraction is needed.  The manifest field `C_decimal: 1` is the modulus family
offset in `p_n = 2^(64n) - C`, not a fixed multiplier value; `c` remains a
general word argument in every query.

Deterministic regeneration and numeric self-check (cap 4G, rc=0):

```text
tools/cap.sh 4G -- python3 tools/dev_corpus_cmul.py --assemble --selfcheck
wrote /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul/manifest.json (4 routines)
  arm n=6 bignum_cmul_dev_n6 instr=44 exec=43 span=0xb0 exit=0xac
  x86 n=6 bignum_cmul_x86_n6 instr=45 exec=43 span=0x94 exit=0x93
  arm n=9 bignum_cmul_dev_n9 instr=65 exec=64 span=0x104 exit=0x100
  x86 n=9 bignum_cmul_x86_n9 instr=66 exec=64 span=0xdc exit=0xdb
cmul arm n=6 instructions=44 cases=126 ok=126
cmul arm n=9 instructions=65 cases=126 ok=126
cmul x86 n=6 cases=126 ok=all
cmul x86 n=9 cases=126 ok=all
```

Recorded digests and exact assembler commands:

- `dev_moduli_cmul.ml` sha256
  `8f972617e6beed1c8d1ccc5a3d329bb8bae1efbebb7df35c2408ef19491dac57`
- `manifest.json` sha256
  `03495afd97aca2d7e74e9458846c4d535d4b7d58f4d90dfc08db8f798af0a5e6`
- `sealed-manifest.json` sha256
  `067210f871a7a074c56b1bdeba4ac043841bb4488c121a7d964e681f6c5d1cb3`
- ARM n=6: source `7f260140d022aa11e2ec86eed04598f6a000fa4dc72f442febad6bc6f1cbcafd`,
  query `d46ed343f8384fa9d78b3ae11f1b3b1e60a3a3170f066253743a06c3e81e2b11`,
  object `0cfb7f91a2bda3da5e1a59d1a4a956104ca2c4ad01e3e166d0773fe7151f98bc`
  (`clang --target=aarch64-linux-gnu -c research/dev-corpus/cmul/bignum_cmul_dev_n6.S -o research/dev-corpus/cmul/bignum_cmul_dev_n6.o`)
- x86 n=6: source `d29dde6001f386f907a1bf329c9d952cc16b46e9f632279a570679e8d8a428da`,
  query `7c1fe272fd7e82a9b93683804a9d5aba0b525e9e8eddeffd4726fd826d7ff752`,
  object `b72cc0797a34c90f86d906bfb45e2878beb3d71f25e43a85f82e8961ef6e3ee6`
  (`clang --target=x86_64-linux-gnu -c research/dev-corpus/cmul/bignum_cmul_x86_n6.S -o research/dev-corpus/cmul/bignum_cmul_x86_n6.o`)
- ARM n=9: source `06c53f4ba0d2f88183d240500bfb4f227502255ca6ec2d2d03dda659fa80c3b9`,
  query `e4357a8f5f585f3761826e963568f75870fc5b855bf3e5a460129fefb9deaffe`,
  object `5c7dc3b6a4a76af4bb0569a6e9443c8f9eb7c200a5af2c123cba91c7648f3a0d`
  (`clang --target=aarch64-linux-gnu -c research/dev-corpus/cmul/bignum_cmul_dev_n9.S -o research/dev-corpus/cmul/bignum_cmul_dev_n9.o`)
- x86 n=9: source `2b7c82066778b5bf1bd8c044b6a9c9695cb1137f9b926576a8710dc9e1140b97`,
  query `8a43ade25dbb2836690b2b838aebef8cb3f821b6a2ff591b817cfbcced73c81a`,
  object `1000a87e95d51f3842a90eb0c001b70679bafe3d6c6ccda3acb33a097d8a600f`
  (`clang --target=x86_64-linux-gnu -c research/dev-corpus/cmul/bignum_cmul_x86_n9.S -o research/dev-corpus/cmul/bignum_cmul_x86_n9.o`)

## 2. Generic decoded constructor

`src/tools/emit.rs` parses `(val <ident> * <ident>) MOD p` as
`Conclusion::NatConstantMulMod { constant, operand, modulus }` (kind
`nat_constant_mul_mod`).  `constant` must be a quantified variable and is typed
`int64`; `operand` keeps the bignum type.  The route is selected from the
conclusion (`ROUTE_SELECTION basis=conclusion class=const-mul-mod`) with no
task-id, modulus-numeral, or register-name branch.  The ARM accumulate set
(`arm_schoolbook_accumulate`) collects decoded `mul`/`umulh`/`adds`/`adcs`/`adc`
steps in the simulated span, matching the x86 schoolbook accumulation rule.

The close lives in `tools/bridge_cmul.ml` (inlined through
`route_support_sources`).  It reads the limb count from the goal, takes the
modulus numeral from the supplied definition theorem (verifying the structural
family `p = 2^(64n) - 1`), finds the guard structurally as
`a < 2 EXP (64*(n-1))`, derives `val c * a < p` from the guard and the 64-bit
word bound, and removes the residue with `MOD_LT`.  It then derives the product
high-word bound and carry/sum zeros from the decoded product and accumulator
rows, expands the bignum, and solves an exact linear system over the numeric
machine atoms: rational Gaussian elimination over `num`, clearing denominators
to integer weights, then `MK_COMB`/`AP_TERM` weighted proof combination closed
with `prove(mk_imp(concl folded, w), ARITH_TAC)`.  The earlier failure
`BRIDGE_CMUL_TAC: no integral quotient certificate` came from seeking a
rational quotient certificate with fractional coefficients; the final close
uses the guard-bound `MOD_LT` and an exact integer linear certificate, so no
non-integral weights are required and no task/modulus/register specialisation
exists.  Emitted answers are not claimed to be checked; only the kernel
verdicts below are `status=checked`.

## 3. Kernel captures (sequential, capped, kernel replay)

Each run was performed alone under `tools/cap.sh --timeout 900 8G`, with the
wrapper preflight reporting `available_gb=85` against the 8G cap (above the 3×
safety threshold).  No cap fired.  `tools/sealed_capture.sh` compiles and loads
the kernel library (`hol_lib.cmxa`) and replays the helper definitions; no
preloaded `Mont_help` image was used.  All four final answers were reproduced
byte-for-byte by the final debug emitters (answer and accumulate digests
identical; route `const-mul-mod`).

The helper library used by the captures was
`.bench/t111142/lib/dev_moduli_cmul.ml` sha256
`8f972617e6beed1c8d1ccc5a3d329bb8bae1efbebb7df35c2408ef19491dac57` (matching the
corpus module) with `dev_moduli_cmul.cmx` sha256
`3438ac6b469bdd782a35b92f7c82e5a6b9a2aadb7378d0cf9ce5edb171a79fb3`.

### x86 width 6

```
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task x86.bignum_cmul_x86_n6.P_CMUL_X86_N6_CORRECT --arch x86 \
  --statement research/dev-corpus/cmul/query_x86_cmul_n6.txt \
  --library-dir .bench/t111142/lib --extra-module dev_moduli_cmul \
  --answer .bench/t111142/emit_x86_n6.answer \
  --object research/dev-corpus/cmul/bignum_cmul_x86_n6.o \
  --mc-name bignum_cmul_x86_n6_mc --exec-name P_CMUL_X86_N6_EXEC \
  --exec-ctor X86_MK_CORE_EXEC_RULE \
  --sealed-manifest research/dev-corpus/cmul/sealed-manifest.json \
  --cap 8G --timeout 600 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111142/final_x86_n6
```

Actual verdict line:

```
===VERDICT=== status=checked theorem=P_CMUL_X86_N6_CORRECT conclusion_sha256=343de3c587fa6d453c6cef1a790a5607405e76e4e37ded5666a0cc317b9bd28a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b72cc0797a34c90f86d906bfb45e2878beb3d71f25e43a85f82e8961ef6e3ee6
```

`answer_sha256=7de5cf93227d9bfe4f1b31c3dcef1ccf977ac09a367aaf1bb624ad721eff6afc`;
kernel elapsed `56.229 s` (`group=2271272 rc=0`); `upstream_proof ... reachable=no read=no`.

### x86 width 9

```
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task x86.bignum_cmul_x86_n9.P_CMUL_X86_N9_CORRECT --arch x86 \
  --statement research/dev-corpus/cmul/query_x86_cmul_n9.txt \
  --library-dir .bench/t111142/lib --extra-module dev_moduli_cmul \
  --answer .bench/t111142/emit_x86_n9.answer \
  --object research/dev-corpus/cmul/bignum_cmul_x86_n9.o \
  --mc-name bignum_cmul_x86_n9_mc --exec-name P_CMUL_X86_N9_EXEC \
  --exec-ctor X86_MK_CORE_EXEC_RULE \
  --sealed-manifest research/dev-corpus/cmul/sealed-manifest.json \
  --cap 8G --timeout 600 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111142/final_x86_n9
```

Actual verdict line:

```
===VERDICT=== status=checked theorem=P_CMUL_X86_N9_CORRECT conclusion_sha256=6b922ae41e92d6d3d718c61df3bff4e2a1d8a70e00bf5eb1b422a366c4838d51 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=1000a87e95d51f3842a90eb0c001b70679bafe3d6c6ccda3acb33a097d8a600f
```

`answer_sha256=4176b1a3c1f60b9b52fc5e0e705567d66acd7fe47672ee7076f7b330874e331a`;
kernel elapsed `57.465 s` (`group=2275827 rc=0`); `upstream_proof ... reachable=no read=no`.

### ARM width 6

```
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT --arch arm \
  --statement research/dev-corpus/cmul/query_cmul_dev_n6.txt \
  --library-dir .bench/t111142/lib --extra-module dev_moduli_cmul \
  --answer .bench/t111142/emit_arm_n6.answer \
  --object research/dev-corpus/cmul/bignum_cmul_dev_n6.o \
  --mc-name bignum_cmul_dev_n6_mc --exec-name P_CMUL_DEV_N6_EXEC \
  --sealed-manifest research/dev-corpus/cmul/sealed-manifest.json \
  --cap 8G --timeout 600 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111142/final_arm_n6
```

Actual verdict line:

```
===VERDICT=== status=checked theorem=P_CMUL_DEV_N6_CORRECT conclusion_sha256=373134efc8dd56db9df57838ab6995c696ab62301ae0192394c128a75320ed48 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0cfb7f91a2bda3da5e1a59d1a4a956104ca2c4ad01e3e166d0773fe7151f98bc
```

`answer_sha256=ebffdb9fb1897702a87835eb0986602e2948edb8be50036528b64f5eccf78009`;
kernel elapsed `31.886 s` (`group=2280550 rc=0`); `upstream_proof ... reachable=no read=no`.

### ARM width 9

```
tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
  --task arm.bignum_cmul_dev_n9.P_CMUL_DEV_N9_CORRECT --arch arm \
  --statement research/dev-corpus/cmul/query_cmul_dev_n9.txt \
  --library-dir .bench/t111142/lib --extra-module dev_moduli_cmul \
  --answer .bench/t111142/emit_arm_n9.answer \
  --object research/dev-corpus/cmul/bignum_cmul_dev_n9.o \
  --mc-name bignum_cmul_dev_n9_mc --exec-name P_CMUL_DEV_N9_EXEC \
  --sealed-manifest research/dev-corpus/cmul/sealed-manifest.json \
  --cap 8G --timeout 600 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111142/final_arm_n9
```

Actual verdict line:

```
===VERDICT=== status=checked theorem=P_CMUL_DEV_N9_CORRECT conclusion_sha256=690fc071d40394317b5c534f6aa0d7c04b158991688f3b39925c9cceec9daf37 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5c7dc3b6a4a76af4bb0569a6e9443c8f9eb7c200a5af2c123cba91c7648f3a0d
```

`answer_sha256=139862942671c6120d61d3d73b8e25e0a4b94a52bb2144864bd475ab38e983c7`;
kernel elapsed `32.827 s` (`group=2283680 rc=0`); `upstream_proof ... reachable=no read=no`.

All four verdicts are `status=checked`, `hyp=0`, `frees=0`,
`axiom_mask=1,2,3`.

## 4. Witness registry and emontredc named blocker

`research/axis-a/reserve-shape-witnesses.json` records the four private
witnesses under `constant_multiply_mod`, each with
`source_class: "private_dev_corpus"`, `human_proof_consulted: false`, arch,
verdict line, this receipt and its digest.  Verification with
`python3 tools/reserve_scope.py --class constant_multiply_mod` (exit 0) reports
the JSON fields `witness_present: true`, `valid_witness_count: 4`,
`arches: ["arm", "x86"]`, `invalid_witnesses: []`, and
`reason: "4 valid kernel-checked witness(es) for constant_multiply_mod"`.  The
x86 witnesses cover the two x86 reserve ids `x86.bignum_cmul_p384` and
`x86.bignum_cmul_p521` by shape and arch (widths 6 and 9 respectively).

The variable-length Montgomery-reduction row
`x86.bignum_emontredc_8n.BIGNUM_EMONTREDC_8N_CORRECT` has no witness and its
`variable_length_montgomery_reduction` reason records an explicit named
blocker: the query requires dynamic-length Montgomery reduction with factor
`inverse_mod p (2 EXP (64 * val k))` and result `bignum_from_memory (z,2*val k)`
for symbolic `val k`.  Neither the private variable-length mod routines
(digit-serial `x MOD n`) nor the fixed-width `cmul` constructor with static
width and constant word `c` constructs that inverse or handles the dynamic
`2*val k` result span.  No route or witness is invented; the id remains out of
scope / Population B.

## 5. Reserve population v3 (witness-backed, no spend)

The frozen v1 (`research/sealed/reserve-populations.json`, SHA-256
`3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329`) and v2
(`research/sealed/reserve-populations-v2.json`, SHA-256
`7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25`) registries
were not modified.  Their byte snapshots
`research/sealed/reserve-populations-v1-witnesses.json` and the new
`research/sealed/reserve-populations-v2-witnesses.json` preserve the witness
source digests recorded by v1 and v2, so both `--check` paths still verify
against their historical witness tables after the live table grew.

A new deterministic versioned preregistration was generated by
`python3 tools/reserve_populations.py --write --schema-version v3 --registry
research/sealed/reserve-populations-v3.json` (`schema`
`tekmerion.reserve-populations/v3`, `protocol_version`
`reserve-populations/v3`).  Tool changes in `tools/reserve_populations.py` are
additive (`SCHEMA_V3`, `build_registry_v3`, schema-dispatched verification for
v1/v2/v3 and `--schema-version v3`); v1/v2 write paths remain frozen and
refuse cross-version overwrite.

Actual tool outputs (selection only; no spend, `research/axis-a/sealed-reserve-spent.json`
is unmodified with SHA-256
`7cd706d5fec353156ee2b76dba6f8b56a8c9c58ca37d938cb82162ad18fadfe3`):

```text
$ python3 tools/reserve_populations.py --check
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v2.json --check
schema tekmerion.reserve-populations/v2
check: OK total=33 assigned_A=3 assigned_B=30 eligible_A=3 eligible_B=0 spendable_total=3 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v3.json --check
schema tekmerion.reserve-populations/v3
check: OK total=33 assigned_A=5 assigned_B=28 eligible_A=5 eligible_B=0 spendable_total=5 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v3.json --select A
population A
# registry_sha256 line omitted from this receipt: it depends on this receipt's
# digest through the witness table; the recorded digest is in
# research/sealed/reserve-populations.md section 13.
cap 4 max_targets 4
assigned_ids_sorted arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT,x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
eligible_ids_sorted arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT,x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
selected_task_ids arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT,x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT
spend_permitted true
spended false
spend_statement 4 witness-backed Population A id(s) selected; no spend occurs in select mode and a preregistered run is still required
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v2.json --select A
population A
registry_sha256 7ebd3342cb8e4046dd4b7b0fb4184ee2213a8d79aab011648dedb28dd8c48a25
cap 4 max_targets 4
assigned_ids_sorted arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
eligible_ids_sorted arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
selected_task_ids arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT,arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT,x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
spend_permitted true
spended false
spend_statement 3 witness-backed Population A id(s) selected; no spend occurs in select mode and a preregistered run is still required
```

Eligibility before/after: v1 A=0/eligible=0; v2 A=3/eligible=3 (tomont only);
v3 A=5/eligible=5 (3 tomont + 2 x86 cmul), B=28, eligible_B=0,
`reserve_spent_this_operation=0`.  The v3 selection is capped at 4, so the
sorted first four are selected and `x86.bignum_tomont_p384` is eligible but not
selected in the default dry-run; no reserve id is spent and any actual run
still requires the anchored preregistration/preflight sequence.

## 6. Refreeze / identity protocol (src/tools/emit.rs changed)

Release build under 6G cap (rc=0; before/after):

```text
before: aea052ba1f921e587fd419219fd2a093e26d87e2d067cb6d8d977895d10079ed target/release/emit
        021c623bdb0823cb85a8d2378c9471f28057ad4eaa29885e87c5a3a599d5e0bf target/release/emit_x86
after:  c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f target/release/emit
        aab601d1d655d1de8d79fb8b566df4305a8d7488a27a5f8a8f7bdabf345030bd target/release/emit_x86
Cargo.lock 1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1 (unchanged)
src/tools/emit.rs 09e6d807ab0fc66575f43bea8dd49958df9b7a6bb96cee7dba7dc356cd2f5762
```

Double freeze was byte-identical, and `research/sealed/frozen.json` was
refreshed to the same bytes:

```text
$ python3 tools/freeze_sealed_engine.py --out .bench/t111142/frozen_run1.json
freeze_sealed_engine: wrote .bench/t111142/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out .bench/t111142/frozen_run2.json
freeze_sealed_engine: wrote .bench/t111142/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
byte_identical=yes
99f050fe3cf5b152b54f34db773416da7292f648749a7da3b6931da234c300d6  .bench/t111142/frozen_run1.json
99f050fe3cf5b152b54f34db773416da7292f648749a7da3b6931da234c300d6  .bench/t111142/frozen_run2.json
99f050fe3cf5b152b54f34db773416da7292f648749a7da3b6931da234c300d6  research/sealed/frozen.json
$ tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f uncompressed=6167128 stored=1776332 path=research/sealed/artifacts/sha256/c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f.xz
store: emit_x86 digest=aab601d1d655d1de8d79fb8b566df4305a8d7488a27a5f8a8f7bdabf345030bd uncompressed=6312592 stored=1804424 path=research/sealed/artifacts/sha256/aab601d1d655d1de8d79fb8b566df4305a8d7488a27a5f8a8f7bdabf345030bd.xz
store=ok stored=2 total_store_bytes=73783784 budget_bytes=20971520
$ tools/cap.sh --timeout 600 6G -- python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f bytes=6167128 stored=1776332 path=research/sealed/artifacts/sha256/c4dee837b1164968441e13f8c0ab5a63cc4a2bd68a5e72b444563845932e0f9f.xz
verify: emit_x86 ok digest=aab601d1d655d1de8d79fb8b566df4305a8d7488a27a5f8a8f7bdabf345030bd bytes=6312592 stored=1804424 path=research/sealed/artifacts/sha256/aab601d1d655d1de8d79fb8b566df4305a8d7488a27a5f8a8f7bdabf345030bd.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Baseline cmadd answer unchanged (`316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`,
249701 B) and the non-regression suite reported `total=30 diff=0` (all 30 rows
MATCH, cap 6G, rc=0).  Debug emitters were rebuilt (`target/debug/emit`
`4483b76781861c0af3241ffe045236f7d7a51d341f674834a21c34a68a0f0b24`,
`target/debug/emit_x86`
`7a86d9499d92490450d0a47149fd83e5a3cc7eef2506385ae292541915a0a814`).  The
identity-only 279-row census refresh reported:

```text
wrote research/axis-a/current-emission.csv rows=279
compiler_revision 0d7db387b4af6610c97f96ca25b9a9662c068bde
emitter_source_sha256 c692561e381a830c309b8be0d62690b73c54a942e0bf7ea4a65bbb7171560943
before_rows 279
after_rows 279
task_order_identical True
task changed=0
emission_path changed=0
emitted_sha256 changed=0
audit_sha256 changed=0
matches changed=0
command changed=0
compiler_revision changed=279
emitter_sha256 changed=279
emitter_bytes_sha256 changed=279
emitter_source_sha256 changed=279
before_matches {'yes': 233, 'no': 46}
after_matches {'yes': 233, 'no': 46}
```

Derived checks (all under 6G cap unless read-only):

```text
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 c692561e381a830c309b8be0d62690b73c54a942e0bf7ea4a65bbb7171560943
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 279
dimensions_checked 2511
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ sh tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
$ python3 .bench/xcii700/refresh_construction_record_hashes.py
updated_records 5
... src/tools/emit.rs old 33fdc3a7d92e25942fb93294e36701d8f2fbc10c04323f519f53ec5f4dd30c4f new 09e6d807ab0fc66575f43bea8dd49958df9b7a6bb96cee7dba7dc356cd2f5762
regenerated hand-choices.csv
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (28372 bytes), research/dashboard.json (47802 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/arith_boundary.py --check
arith_boundary: baseline proof_string_blocks=82 proof_string_bytes=385893 emit_lines=44357 emit_bytes=2017370 delta_lines=342 delta_bytes=14133
arith_boundary: refusals=0
arith_boundary: check=ok
$ python3 research/experiments/xcii708/report.py --check
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
```

## 7. Tests, lint and checks

```text
$ tools/cap_cargo.sh --timeout 1800 6G -- cargo test --offline --no-fail-fast
rc=0 suites=206 passed=2608 failed=0 ignored=9
test tools::emit::backend_tests::constant_multiply_mod_postcondition_is_typed_and_generic ... ok
test tools::emit::backend_tests::constant_multiply_mod_public_query_types_the_word_constant ... ok
test tools::emit::backend_tests::constant_multiply_mod_route_support_is_registered_and_task_free ... ok
test tools::emit::backend_tests::forward_montgomery_exponent_is_checked_against_result_limbs ... ok
test tools::emit::backend_tests::forward_montgomery_postcondition_is_typed_and_generic ... ok
test tools::emit::backend_tests::forward_montgomery_route_support_is_registered_and_task_free ... ok
$ tools/cap_cargo.sh --timeout 1800 6G -- cargo clippy --offline --all-targets -- -D warnings
rc=0
$ tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 207 tests in 30.157s
OK (skipped=1)
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Focused reserve tests (`tests.test_reserve_scope` + `tests.test_reserve_populations`)
ran 21 tests, OK, including the committed v3 and selector expectations.

## 8. Honest limitations

- This is a private synthetic-corpus witness, not a benchmark coverage or
  admission claim.  The modulus family is `2^(64n) - 1` and the guard
  `a < 2^(64(n-1))` makes the product already below the modulus, so the routine
  performs a schoolbook product but no general modular reduction; `val c` is a
  general 64-bit word argument, while `C_decimal=1` in the manifest is the
  family offset in `p_n = 2^(64n) - C`.
- Reserve scope matches typed query shape and arch, not width; the x86 private
  witnesses are widths 6 and 9, covering both x86 cmul reserve queries.
- `x86.bignum_emontredc_8n.BIGNUM_EMONTREDC_8N_CORRECT` remains a named blocker
  (variable-length Montgomery reduction with `inverse_mod p (2 EXP (64 * val k))`);
  no route or witness was invented.
- No reserve target was spent; v3 is a preregistration artifact and selection
  is report-only.  Any actual run still requires the anchored preregistration
  and preflight sequence.
- Emitted answers are distinct from kernel verdicts; only the four cited
  `===VERDICT=== status=checked ... hyp=0 frees=0` lines are checked.
- No benchmark proof file was read or listed; `proof-consultations.jsonl`
  remains 0 lines.
