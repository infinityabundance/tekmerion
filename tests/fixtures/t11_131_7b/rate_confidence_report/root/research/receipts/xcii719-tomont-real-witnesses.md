# XCII.719 — T11.115.2 real-arithmetic private `tomont` witnesses

T11.115.2 (P0). This receipt records the rebuilt private `tomont` development
corpus that performs the reserve targets' real forward-Montgomery arithmetic
(not the old `p = 2^(64n) - 3` multiply-by-3 collapse), the generic decoded
close, the three kernel-checked private witnesses (ARM p384-like, ARM
p521-like, x86 p384-like), the v4 metadata/eligibility result for the three
`tomont` reserve ids, the mandatory `src/**` refreeze evidence, and the actual
check outputs.

No benchmark proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` remains 0 lines), no reserve id was
spent, and no coverage/admission claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, base commit `11d735f9` (this receipt precedes its commit)
- supersedes: []
- superseded_by: null

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=11d735f95ea7c647af9c4ac699126abae616775e branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Private real-arithmetic corpus

Generator: `tools/dev_corpus_tomont_real.py` (deterministic, Python standard
library, 1211 lines). Committed sources/queries/manifests:
`research/dev-corpus/tomont-real/`. The compiled `.o`, `.cmi`, `.cmx` objects
remain git-ignored per convention; their digests are recorded in the manifest,
the sealed manifest, and below.

Two target-like modulus/witness classes are generated:

1. **p384-like multi-limb** (`p_tomont_real_p384`, width `n=6`, unguarded):
   `p = 2^384 - C`, `C = 2^128 + 2^96 - 2^32 + 1`
   (`C_hex = 0x100000000ffffffffffffffff00000001`), so
   `2^384 MOD p = C = 340282367000166625977638945021017194497` (129 bits,
   `residue_class=multi_limb`).  The routine computes the 9-limb product
   `T = C*a`, folds `P = C*H` with `H = T[6..8]`, forms `X = T_low + P`, adds
   `C` on the `2^384` carry, and performs one conditional subtraction of `p`.
   ARM routine: 225 instructions (`bignum_tomont_real_p384`).  x86_64 routine:
   354 instructions (`bignum_tomont_real_x86_p384`), loading all six input
   limbs into registers before the first store so the query's lack of an
   `x`/`z` non-overlap assumption is respected; the output buffer is scratch
   for `T0..T5`, then `X0..X5`.
2. **p521-like shift** (`p_tomont_real_p521`, width `n=9`, unguarded):
   `p = 2^521 - 1`; `2^576 MOD p = 2^55 = 36028797018963968` (56 bits,
   `residue_class=power_of_two_shift`).  The routine forms the 10-limb
   `a * 2^55`, folds at bit 521 using `2^521 = p + 1`, and performs one
   conditional subtraction of `p`.  ARM routine: 168 instructions
   (`bignum_tomont_real_p521`).

Queries keep the shape `bignum_from_memory (z,n) s = (2 EXP (64*n) * a) MOD p`,
unguarded, with the real private routines implementing the forward
multiplication/reduction.

Generator/selfcheck actual output (capped 4G):

```text
$ tools/cap.sh --timeout 300 4G -- python3 tools/dev_corpus_tomont_real.py --assemble --selfcheck --trials 32
cap.sh: preflight memory available_gb=79 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
wrote /mnt/1tb_kingston/Tekmerion/research/dev-corpus/tomont-real/manifest.json (3 routines)
  arm n=6 bignum_tomont_real_p384 instr=225 exec=224 span=0x384 exit=0x380
  arm n=9 bignum_tomont_real_p521 instr=168 exec=167 span=0x2a0 exit=0x29c
  x86 n=6 bignum_tomont_real_x86_p384 instr=354 exec=340 span=0x556 exit=0x54b
tomont-real arm n=6 symbol=bignum_tomont_real_p384 instructions=225 cases=43 ok=43
tomont-real arm n=9 symbol=bignum_tomont_real_p521 instructions=168 cases=43 ok=43
tomont-real x86 n=6 symbol=bignum_tomont_real_x86_p384 instructions=354 cases=43 ok=all
cap.sh: group=441858 rc=0 sampled_group_peak_rss_kb=27576 max_process_vmhwm_kb=104848 elapsed_s=0.169
```

Boundary/random cases include `0, 1, 2, 3, p-2, p-1, p, p+1, R-1, R-2,
R/2` plus 32 seeded random `a in [0, 2^(64n))`, checked against
`(2^(64n) * a) MOD p` by the ARM interpreter and native x86 harness.

Digests:

- `research/dev-corpus/tomont-real/manifest.json` sha256
  `3991d3e0a23a55b3518b7d33ab3f9579516dde9a80f496d0c8d09e02b271262e`
- `research/dev-corpus/tomont-real/sealed-manifest.json` sha256
  `602b24ed5f0deeb4b160cc8a1c78ca0c7caa606f10015c53bb9cb73593de8a0a`
- `research/dev-corpus/tomont-real/dev_moduli_tomont_real.ml` sha256
  `5c4eec544cf435f4e085ef8d9e05fe8255337dc5b29018c8954bcf801e3c53e5`
- ARM p384: object `b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338`,
  query `804d5bacb40d7af41da7f40c8c3b8ab6fc5b817586626650ec534bfa43ba5428`
- ARM p521: object `cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10`,
  query `a2a4149325ead6e9b753eed10718a470253979a2e576953bdac2fd3e093e0f5c`
- x86 p384: object `5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93`,
  query `d375ac8e34fbdf70e15ca450852f8400c35a09f5e4e29cfab13da40b1d1c1c01`

## 2. Generic decoded constructor

`src/tools/emit.rs` adds `arm_forward_mont_accumulate` and
`x86_forward_mont_accumulate`: the accumulator set is derived from the decoded
carry chain plus every `mul/umulh/adds/adcs/adc/subs/sbcs/add/sub` (ARM) or
`mul/add/adc/sub/sbb` (x86) step in the simulated span; guarded
`NatForwardMont` queries are refused in both `parse_spec` and the x86/ARM build
routes.  No task id, modulus, limb count or register name participates.

`tools/bridge_fwd_mont.ml` keeps the old small-constant reference route and
dispatches structurally when `1 <= 2^W - p <= 4096`; otherwise the decoded
linear-certificate close proves the goal from the decoded machine rows.  The
close derives the residue factor from the modulus by kernel numeric reduction,
builds exact integer linear rows from the simulated state (with a finite-range
bound/contradiction propagation and unit elimination/quotient extraction), and
uses the pure arithmetic lemmas `FWD_MOD_UNIQ_CURRY`, `FWD_FACTOR_SPLIT`,
`FWD_WORD_FLAG_TRUE`, etc.  The x86 accumulator encodes some carry conditions
as `bitval (2^64 <= val w)`; the generic word-bound rewrites `FWD_NUM_LE_64`,
`FWD_NUM_LT_64`, `FWD_INT_LE_64`, `FWD_INT_LT_64`, `FWD_BITVAL_NE0`,
`FWD_BITVAL_NE1` decide those from `VAL_BOUND_64`.  No task-id, modulus
literal, register name, theorem name, or private symbol is referenced by the
route; the modulus theorem is the parsed argument.

Guard/negative controls: `tests` in `emit.rs` cover guarded forward-Montgomery
refusal and structural accumulation; the v4 witness validation rejects wrong
modulus classes and wrong guard/reduction metadata (existing v4 negative tests
and the new witness metadata check).  The old reference route (C=3) was
re-captured after the wrapper refactor and still checks (section 3).

## 3. Kernel captures (sequential, capped, fresh replay)

Each run used `tools/sealed_capture.sh` with the kernel library (fresh replay,
no preloaded image), one process at a time, under
`tools/cap.sh --timeout 900 8G`; `free -g` and
`tools/mem_guard.sh capture --cap 8G` were checked before each run
(available 79G, verdict=allow).  No cap fired.  All three final answers were
re-emitted from the final bridge source and checked.

### ARM p384-like multi-limb (width 6)

```text
$ tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
    --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm \
    --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
    --library-dir .bench/t111152/lib --extra-module dev_moduli_tomont_real \
    --answer .bench/t111152/arm_p384_final.answer \
    --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
    --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
    --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json \
    --cap 8G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111152/work_arm_p384_final
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=1d565801011f01335c85e44ef3ac55f9e9ab0682c76012d3a52a71ee9a77ff58 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
CheckedVerdict theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=1d565801011f01335c85e44ef3ac55f9e9ab0682c76012d3a52a71ee9a77ff58 answer_sha256=1324f2af3fee5e9867530ba8f5bc869b680cb0a0472c1b5f9617ac95164c2928 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=442127 rc=0 sampled_group_peak_rss_kb=39852 max_process_vmhwm_kb=6244 elapsed_s=50.419
```

### ARM p521-like shift (width 9)

```text
$ tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
    --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --arch arm \
    --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt \
    --library-dir .bench/t111152/lib --extra-module dev_moduli_tomont_real \
    --answer .bench/t111152/arm_p521_final.answer \
    --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o \
    --mc-name bignum_tomont_real_p521_mc --exec-name P_TOMONT_REAL_P521_EXEC \
    --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json \
    --cap 8G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111152/work_arm_p521_final
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=e7edeff3cc82602e793065430a48b8dd9eab333fc730df350cdc66e266b96bc3 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10
CheckedVerdict theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=e7edeff3cc82602e793065430a48b8dd9eab333fc730df350cdc66e266b96bc3 answer_sha256=5e5e8faedf73bc6a5461c9758d7383fbb9fab8548b7347a887cd8f7544a53b95 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=445205 rc=0 sampled_group_peak_rss_kb=39868 max_process_vmhwm_kb=6220 elapsed_s=46.488
```

### x86 p384-like multi-limb (width 6)

```text
$ tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
    --task x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT --arch x86 \
    --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt \
    --library-dir .bench/t111152/lib --extra-module dev_moduli_tomont_real \
    --answer .bench/t111152/x86_p384_final.answer \
    --object research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o \
    --mc-name bignum_tomont_real_x86_p384_mc --exec-name P_TOMONT_REAL_X86_P384_EXEC \
    --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json \
    --cap 8G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111152/work_x86_p384_final
===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=9cde5c82e1e35f821939e7d995d7c9261c418466609dead2e8743d286387d3ee hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93
CheckedVerdict theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=9cde5c82e1e35f821939e7d995d7c9261c418466609dead2e8743d286387d3ee answer_sha256=499314a570b3013eb3402f1530dacd941f6793d804dc148455b6aee2702a3522 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=448421 rc=0 sampled_group_peak_rss_kb=44428 max_process_vmhwm_kb=6212 elapsed_s=141.911
```

The old small-constant reference route was re-verified after the wrapper
refactor on the original ARM `n=6` dev witness (C=3):

```text
$ tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh --task arm.bignum_tomont_dev_n6.P_TOMONT_DEV_N6_CORRECT --arch arm ... 
===VERDICT=== status=checked theorem=P_TOMONT_DEV_N6_CORRECT conclusion_sha256=05f0145393c4ef37b18e4b15f825094bfb935312a1b3b171715547613740a646 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=04b3571a737780fe0444be83bfad979d9503186c6c91f2c290ccbb6477e42a4e
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=457508 rc=0 sampled_group_peak_rss_kb=40064 max_process_vmhwm_kb=6256 elapsed_s=416.982
```

Helper library (same `.bench/t111152/lib` for all captures):
`dev_moduli_tomont_real.cmx` sha256
`a5de93d498d31b2117ce1e054b5666684bb7d1e0a1ecf5f67bd929b3072b6cba`,
`.cmi` `b2930f7b8b7d0be2510de34e6f5a02361ac768f9fb2c5eb67109fab503ae6eba`,
`.ml` `5c4eec544cf435f4e085ef8d9e05fe8255337dc5b29018c8954bcf801e3c53e5`.

## 4. Construction level and hand choices (honest accounting)

This is **not** zero hand choices and is not independent synthesis.

- **Proof construction method:** hand-written generic OCaml tactic template /
  engine in `tools/bridge_fwd_mont.ml` (1108 lines; 75 top-level `let`
  definitions, including 31 `prove` lemmas; heuristic caps/limits at 4096
  reference steps, 1000 propagation iterations, and graph-growth bounds 4/6/8).
  The engine is handwritten, not learned, not derived from a benchmark proof.
- **Routine-specific specialisation:** zero.  The route never matches a task id,
  modulus symbol/literal, register name, theorem name, or private symbol.  The
  residue factor and modulus are obtained by kernel reduction from the parsed
  modulus definition theorem.  The x86 additions are generic 64-bit word facts
  (`VAL_BOUND_64` comparison and `bitval` normalization), analogous to the
  pre-existing `FWD_VAL_HI_64`, not curve/task constants.
- **Private corpus:** `tools/dev_corpus_tomont_real.py` (1211 lines) is a
  hand-authored deterministic synthetic routine generator; the two target
  classes and the x86 sibling are hand-written instruction schedules.  These
  are private synthetic witnesses, not benchmark proofs.
- **Quantified hand choices:** the hand-authored generic proof template text
  (`tools/bridge_fwd_mont.ml`) counts as 1 template text with 75 definitions /
  31 lemmas / 5 heuristic limits; routine-specific hand choices inside the
  constructor are 0.  No claim of zero hand choices is made.
- **Evidence construction records:** one `tekmerion.construction-record/1`
  record per private witness was added under
  `research/dev-corpus/tomont-real/construction-records/`
  (`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT.construction.json`,
  `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT.construction.json`,
  `x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT.construction.json`)
  with `method=templated`, `independently_constructed=false`,
  `emitter_reproduces=true` and `hand_choices.count=3` (1 routine-specific
  hand-authored template text + 2 documented historical premises/terminal
  stitch facts).  They are kept outside the accepted-task
  `research/axis-a/construction-records/` ledger because `tools/marginal_cost.py`
  strictly requires that directory to contain only accepted coverage rows; the
  canonical 7 accepted-task records remain unchanged in scope.
  `tools/evidence_dimensions.py --check-construction-record` reports
  `admitted 1` for each private record;
  `tools/hand_choices.py --records research/dev-corpus/tomont-real/construction-records`
  reports `TOTAL: 9 hand choice(s) across 3 record(s)` and each private record
  reports `3 (1 routine-specific hand-authored text + 2 still-hand-supplied
  historical items)`; the default accepted-task ledger still reports
  `TOTAL: 3 hand choice(s) across 7 record(s)`.  These records do not enter the
  279-row accepted-task census or any sealed/coverage claim.

## 5. v4 metadata and eligibility for the three `tomont` ids

`tools/reserve_v4_metadata.py` now also indexes `research/dev-corpus/tomont-real`
and deterministically annotates the three new witnesses.  `--check` passes.
Derived witness metadata matches the target contracts exactly:
- `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT`:
  `operation_class=forward_montgomery_conversion`, `limb_count=6`,
  `guard_shape=unguarded`, `reduction_requirement=forward_multiply_mod_reduction`,
  `residue_class=multi_limb` (`340282367000166625977638945021017194497`,
  129 bits), `word_boundary_mersenne=false`, `arch=arm`.
- `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT`:
  `limb_count=9`, unguarded, `residue_class=power_of_two_shift`
  (`36028797018963968`, 56 bits), `word_boundary_mersenne=false`, `arch=arm`.
- `x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT`:
  `limb_count=6`, unguarded, `residue_class=multi_limb`
  (`340282367000166625977638945021017194497`), `word_boundary_mersenne=false`,
  `arch=x86`.

Deterministic v4 eligibility (`tools/reserve_populations.py
--rederive-v4-report`; report only, no preregistration/spend; the final
versioned preregistration for any spend belongs to T11.115.4):

```text
$ python3 tools/reserve_populations.py --rederive-v4-report research/sealed/reserve-populations-v4-eligibility.json
wrote research/sealed/reserve-populations-v4-eligibility.json
counts total=33 v4_eligible=3 v4_ineligible=30 v3_eligible_previously=5 still_v4_eligible=3 now_v4_ineligible=2 reserve_spent_this_operation=0
previously_v3_eligible arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT v4_eligible=true reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
previously_v3_eligible arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT v4_eligible=true reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
previously_v3_eligible x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT v4_eligible=false reason=no valid v4 witness: ... guard_shape target='a_lt_p' witness='a_lt_2exp_k' ... reduction_requirement target='full_modular_reduction' witness='product_below_modulus' ... residue_class target='multi_limb' witness='single_small_limb' ...
previously_v3_eligible x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT v4_eligible=false reason=no valid v4 witness: ... guard_shape target='a_lt_p' witness='a_lt_2exp_k' ... reduction_requirement target='full_modular_reduction' witness='product_below_modulus' ... residue_class target='power_of_two_shift' witness='single_small_limb' ...
previously_v3_eligible x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT v4_eligible=true reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
$ python3 tools/reserve_scope.py --schema-version v4 --class forward_montgomery_conversion
eligible_target_count 3; eligible_targets = [arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT, arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT, x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT]
$ python3 tools/reserve_scope.py --class forward_montgomery_conversion
valid_witness_count 6 (the three original witness-by-3 entries plus the three new real witnesses)
```

Reserve registry bytes for v1–v4 were not edited and their `--check` remains
green via the committed historical witness snapshots.

## 6. Refreeze / identity protocol (`src/**` changed)

`src/tools/emit.rs` changed, so the mandatory refreeze protocol was performed.

- Release build: `cargo build --release --offline` capped 6G, rc=0.
  - Release hashes (final build after removing the temporary test include):
  `target/release/emit`
  `0bdff6fbebb542eae060d216069e9d1161430303013222ea79dc56431b72a142`
  (6,169,144 B), `target/release/emit_x86`
  `f44546607867d408656c82e4bcfbf5736afe12dbe32b7f8d993abd1cb630a7c2`
  (6,314,576 B), `Cargo.lock` unchanged
  `1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1`;
  `src/tools/emit.rs` final sha256
  `15018c13f2e3f4b62ce8d3e0cfcff321d31caeca8e47af1ef6e2518df947f037`.
- Deterministic double freeze: `.bench/t111152/frozen_run3.json` and
  `frozen_run4.json` byte-identical, sha256
  `72e6efc58412a0ca3656b6257546c01d6a1961cb4a1a2a4a2bc59e0f87ea0578`;
  `research/sealed/frozen.json` identical.
- `frozen_artifact.py store`/`verify` (capped 6G, rc=0):
  new `.xz` artifacts:
  `research/sealed/artifacts/sha256/0bdff6fbebb542eae060d216069e9d1161430303013222ea79dc56431b72a142.xz`
  (stored 1,777,196 B),
  `research/sealed/artifacts/sha256/f44546607867d408656c82e4bcfbf5736afe12dbe32b7f8d993abd1cb630a7c2.xz`
  (stored 1,805,720 B); verify `verify=ok artifacts=2 store=research/sealed/artifacts`.
  Both are under 8,388,608 B.  (The earlier temporary-build blobs were
  removed and never committed.)
- Debug emitters rebuilt: `target/debug/emit`
  `a5440a535de8066b0b015a4b3f6f18463384910f574f4356f962b3078d94827d`,
  `target/debug/emit_x86`
  `5899dd3becb7bcd224f8ea508db4c6b67ad72ab06ef5e0216e824718d2a68a24`.
- Baseline `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`: sha256
  `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`,
  249,701 B (both release and debug emitters).
- 30-case non-regression: `total=30 diff=0` (log
  `.bench/t111152/nonreg30_2.log`, capped run, rc=0).
- 279-row census refreshed (`tools/emission_census.py` under cap 6G, rc=0):
  before/after 279 rows, task order identical, `emitted_sha256`,
  `audit_sha256`, `matches`, `command` changed=0, matches before/after
  `{'yes': 233, 'no': 46}`; only `compiler_revision` (279 rows, now
  `11d735f9...`), `emitter_sha256`, `emitter_bytes_sha256`,
  `emitter_source_sha256` (all 279 rows, debug emitters; source now
  `d8573f55ebe5383211fefe7e7f2c6aba95c96e91f921ec5f376414a5523dfe41`) changed.
  cmadd emitted/audit `316f7887...`, madd emitted
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`.
- Construction-record identity refresh: `refresh_construction_record_hashes.py`
  updated 5 existing records' `src/tools/emit.rs` evidence digest to
  `15018c13...f037` and regenerated `hand-choices.csv`; the three new private
  records live under `research/dev-corpus/tomont-real/construction-records/`
  (outside the accepted-task ledger, which remains 7 records).

## 7. Checks and tests

```text
$ python3 tools/reserve_v4_metadata.py --check
check: OK contracts and witness v4 metadata match deterministic derivation
$ python3 tools/reserve_v4_metadata.py --write-witnesses
wrote research/axis-a/reserve-shape-witnesses.json
witnesses annotated=16
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v4.json --check
schema tekmerion.reserve-populations/v4
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v2.json --check
schema tekmerion.reserve-populations/v2
check: OK total=33 assigned_A=3 assigned_B=30 eligible_A=3 eligible_B=0 spendable_total=3 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --registry research/sealed/reserve-populations-v3.json --check
schema tekmerion.reserve-populations/v3
check: OK total=33 assigned_A=5 assigned_B=28 eligible_A=5 eligible_B=0 spendable_total=5 reserve_spent_this_operation=0
$ python3 tools/reserve_populations.py --check
check: OK total=33 assigned_A=0 assigned_B=33 eligible_A=0 eligible_B=0 spendable_total=0 reserve_spent_this_operation=0
$ python3 -m unittest tests.test_reserve_scope tests.test_reserve_populations -v
Ran 30 tests in 0.370s
OK
$ tools/cap_cargo.sh --timeout 1800 6G -- cargo test --offline --no-fail-fast
206 suites, 2610 passed, 0 failed, 9 ignored (cap 6G, rc=0)
$ tools/cap_cargo.sh --timeout 1800 6G -- cargo clippy --all-targets --offline -- -D warnings
Finished dev profile; rc=0
$ tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 222 tests in 23.614s
OK (skipped=1)
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 279
  changed 0
  emitter_source_sha256 d8573f55ebe5383211fefe7e7f2c6aba95c96e91f921ec5f376414a5523dfe41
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
$ tools/provenance_profiles.sh --check
OK: inference_profiles is fresh (29 measured, 249 unmeasured, 278 accepted)
$ python3 tools/arith_boundary.py --check
arith_boundary: baseline proof_string_blocks=82 proof_string_bytes=385893 emit_lines=44357 emit_bytes=2017370 delta_lines=466 delta_bytes=18412
arith_boundary: refusals=0
arith_boundary: check=ok
$ python3 research/experiments/xcii708/report.py --check
report: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii708/report.md
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (41161 bytes), research/dashboard.json (66696 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/evidence_dimensions.py --check-construction-record research/dev-corpus/tomont-real/construction-records/arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT.construction.json
... admitted 1
$ python3 tools/hand_choices.py
TOTAL: 3 hand choice(s) across 7 record(s) (3 routine-specific hand-authored texts + 0 still hand-supplied historical items; 47 derived, 5 no longer needed; historical 35 premises + 17 terminal-stitch facts)
$ python3 tools/hand_choices.py --records research/dev-corpus/tomont-real/construction-records
TOTAL: 9 hand choice(s) across 3 record(s) (3 routine-specific hand-authored texts + 6 still hand-supplied historical items; historical 3 premises + 3 terminal-stitch facts)
```

The `sha256=` field printed by `--write-witnesses` identifies the witness table
after its `verdict_receipt_sha256` fields are pinned to this receipt; it is
omitted from the quoted output above to avoid a receipt/witness hash cycle and
is validated by `--check`.

## 8. Scope and honesty

This receipt records private synthetic-corpus witnesses, not benchmark coverage
or admission.  No reserve target was spent; no reserve coverage or sealed claim
is made.  `research/axis-a/proof-consultations.jsonl` remains 0 lines.  The
construction is a hand-written generic template (non-zero hand choices), as
stated in §4.  V1–v4 frozen registry bytes were not edited; the v4 eligibility
report is report-only and any spend/preregistration belongs to T11.115.4.
