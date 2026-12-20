# XCII.720 — T11.115.3 real-reduction private `cmul` witnesses

T11.115.3 (P0; tracked as T11.116.18). This receipt records the rebuilt private
constant-multiply-mod development corpus that performs the reserve targets'
full modular reduction for arbitrary unguarded `a < p` and arbitrary 64-bit
constant `c` (not the old `p = 2^(64n) - 1`, `a < 2^(64(n-1))` product-below-
modulus shortcut), the generic decoded close, the two kernel-checked x86
private witnesses, construction-level accounting, v4 eligibility, the mandatory
`src/**` refreeze evidence, and the actual check outputs.

No benchmark proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` remains 0 lines), no reserve id was
spent, and no coverage/admission claim is made.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, base commit `fa2183cd` (this receipt precedes its commit)
- supersedes: []
- superseded_by: null

Repository state line generated with `tools/receipt_state.sh`:

```text
base=fa2183cdc656fac416c5dbf9fed0c55d02a08302 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Private full-reduction cmul corpus

Generator: `tools/dev_corpus_cmul_real.py` (deterministic, Python standard
library, 681 lines, sha256 `d486b82b3432d9891b5b9a22049896d9a4388b79a784c404cd9e68a1d2dce0d6`).
Committed sources/queries/manifests: `research/dev-corpus/cmul-real/`. The
compiled `.o` objects remain git-ignored per convention; their digests are
recorded in the manifest, sealed manifest, and below.

Two target-like modulus/witness classes are generated:

1. **p384-like multi-limb** (`p_cmul_real_p384`, width `n=6`, guard `a < p`):
   the public p384 pseudo-Mersenne modulus `p = 2^384 - C` with
   `C = 2^128 + 2^96 - 2^32 + 1`, so `2^384 MOD p = C =
   340282367000166625977638945021017194497` (`residue_class=multi_limb`). The
   routine multiplies `T = c*a` (7 limbs), folds `P = C*T6`, forms
   `X = T_low + P`, handles the `2^384` carry by `+C` and performs one
   conditional subtraction of `p`. x86_64 routine `bignum_cmul_real_x86_p384`:
   218 instructions (216 executed).
2. **p521-like power-of-two shift** (`p_cmul_real_p521`, width `n=9`, guard
   `a < p`): public p521 `p = 2^521 - 1`; `2^576 MOD p = 2^55 =
   36028797018963968` (`residue_class=power_of_two_shift`). The routine forms
   the 10-limb product `T = c*a`, splits `T = L + H*2^521` with
   `H = (T8 >> 9) + T9*2^55`, forms `S = L + H`, and performs one conditional
   subtraction of `p`. x86_64 routine `bignum_cmul_real_x86_p521`: 211
   instructions (209 executed).

Queries keep the shape `bignum_from_memory (z,n) s = (val c * a) MOD p` with
`a < p` and arbitrary unguarded `a < p`; the routine performs full multiply and
reduction. Generator/selfcheck actual output (capped 4G):

```text
$ tools/cap.sh --timeout 300 4G -- python3 tools/dev_corpus_cmul_real.py --assemble --selfcheck --trials 32
cap.sh: preflight memory available_gb=47 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
wrote /mnt/1tb_kingston/Tekmerion/research/dev-corpus/cmul-real/manifest.json (2 routines)
  x86 n=6 bignum_cmul_real_x86_p384 instr=218 exec=216 span=0x360 exit=0x35f
  x86 n=9 bignum_cmul_real_x86_p521 instr=211 exec=209 span=0x328 exit=0x327
cmul-real x86 n=6 symbol=bignum_cmul_real_x86_p384 instructions=218 cases=400 ok=all
cmul-real x86 n=9 symbol=bignum_cmul_real_x86_p521 instructions=211 cases=390 ok=all
cap.sh: group=1788111 rc=0 sampled_group_peak_rss_kb=26244 max_process_vm_hwm_kb=110996 elapsed_s=0.196
```

Boundary/random cases include `0, 1, 2, 3, p-2, p-1, p, p+1, R-1, R-2, R/2`
plus seeded random unguarded `a < 2^(64n)` and arbitrary constants including
max 64-bit, checked against `(val c * a) MOD p` by a native x86 harness.

Digests:

- `research/dev-corpus/cmul-real/manifest.json` sha256 `9fe8ec6781657f25cba141e053395cd8c89efce3e0abc3a09ab81804e6cf1c07`
- `research/dev-corpus/cmul-real/sealed-manifest.json` sha256 `7d0b569a45894a2b030e48de38eeb78937779f968a383a9fbff8d2304cbbb9eb`
- `research/dev-corpus/cmul-real/dev_moduli_cmul_real.ml` sha256 `fe9b26f10569f50673bd357e59a4b2d06e520ed557dde3d99c79dbfd6d2fc77d`
- p384: source `10ededb1fee940ecd6092c25c704d5639ee3533f110ebdd84cbd6fc00973f395`,
  object `fba2f67a45bfcd16c596d5216c62ccd76645b8be5ca47158f8068027ca7346d1`
  (1376 B), query `0ab1682f37e880770a254ef7d2f349cb94c708edf7c3c4f3690738c5293c80c2`
- p521: source `cc91c7e9e8849e4b1b90354351a2d8d5cf949f9fb0f330e459be00616a61351c`,
  object `c5d1a0cdec83f9b5951696d831479a15e018399e17ede50c37f217b21c90c2a8`
  (1320 B), query `99c372e73b929c845d738fb481d2221c977e5dc0869840c929b27030ca34f40f`

## 2. Generic decoded constructor

`src/tools/emit.rs` (sha256 `f714791d711c3b894dfe14441ad510d4c516eb0de1e45228945cc66e4207e9ef`):

- `parse_spec` now requires the explicit full-reduction guard `a < p` for every
  `NatConstantMulMod` query; a guarded `a < 2^k` product-below-modulus witness
  is refused with `constant-multiply-mod query requires full-reduction guard
  `a < p`; ...`.  New unit tests cover refusal of a guarded `a < 2 EXP 320`
  query and of a long multiply without modular reduction.
- The x86 and ARM `NatConstantMulMod` routes now use the generic
  `x86_forward_mont_accumulate` / `arm_forward_mont_accumulate` row sets;
  nothing matches a task id, modulus literal, limb count constant, register, or
  private symbol.
- `post_text_cmul` orients the goal like the forward-Montgomery close and
  emits `BRIDGE_CMUL_TAC <modulus>` from the parsed modulus theorem.

`tools/bridge_cmul.ml` (sha256 `afaba16b768fec63eb021aee018b44b63a0e617a3053c9ad252fca14175ff107`, 1623
lines, 111 top-level `let` definitions, 32 `prove` lemmas) is a generic
decoded linear-certificate close:

- Parses `(val c * a) MOD p = bignum_of_wordlist ...` and requires an explicit
  `a < p` guard; refuses any other guard.
- Rewrites the product through the decoded digit relation and decoded product
  rows; derives product hi-word bounds for both word and numeral factors;
  converts decoded bitval comparison atoms to arithmetic comparisons; splits
  undecided conditions; solves the residual with exact rational elimination and
  `CMR_MOD_UNIQ`; derives generic shift/mask arithmetic facts from decoded
  `B*h + l = x*K` / `B*h2 + l2 = h*M` / `-B*c + s = x - l2` rows and word
  bounds; closes infeasible branches by a generic contradiction closure; proves
  the output bound via a generic `a < p` contradiction; and uses
  `CMR_BITVAL_*` lemma families to decide bitval atoms from strict inequalities.
- No task id, modulus literal, register name, limb count, or routine symbol
  participates; modulus and numeral come from the supplied definition theorem.

## 3. Kernel captures (sequential, capped, fresh replay)

Both final answers were re-emitted from the final bridge source and checked
sequentially (one process at a time), with no preloaded image, via
`tools/sealed_capture.sh` kernel replay.  `free -g` showed 47G available and
`tools/mem_guard.sh capture --cap 12G` allowed the run (16G would require 48G
available, so 12G was used; peak RSS was 800 MB for p384 and 5.96 GB for p521).
No cap fired.  The proof-exposure log remains 0 lines.

### x86 p384-like multi-limb (width 6)

```text
$ tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT --arch x86 \
    --statement research/dev-corpus/cmul-real/query_bignum_cmul_real_x86_p384.txt \
    --library-dir .bench/t111153/lib --extra-module dev_moduli_cmul_real \
    --answer .bench/t111153/x86_p384_final.answer \
    --object research/dev-corpus/cmul-real/bignum_cmul_real_x86_p384.o \
    --mc-name bignum_cmul_real_x86_p384_mc --exec-name P_CMUL_REAL_X86_P384_EXEC \
    --exec-ctor X86_MK_CORE_EXEC_RULE \
    --sealed-manifest research/dev-corpus/cmul-real/sealed-manifest.json \
    --cap 12G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111153/work_x86_p384_final
===VERDICT=== status=checked theorem=P_CMUL_REAL_X86_P384_CORRECT conclusion_sha256=d5c56d4812d436ff64254818080f7dc2fe4838a689b8ef00b2b7d50614757df9 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=fba2f67a45bfcd16c596d5216c62ccd76645b8be5ca47158f8068027ca7346d1
CheckedVerdict theorem=P_CMUL_REAL_X86_P384_CORRECT conclusion_sha256=d5c56d4812d436ff64254818080f7dc2fe4838a689b8ef00b2b7d50614757df9 answer_sha256=eae4fb9e6dcc720a620a48ba1bd9b82d8db5ee1dc6ece6849072d3c4bffc930b object_sha256=fba2f67a45bfcd16c596d5216c62ccd76645b8be5ca47158f8068027ca7346d1 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=1789117 rc=0 sampled_group_peak_rss_kb=800004 max_process_vmhwm_kb=800004 elapsed_s=66.125
```

### x86 p521-like power-of-two shift (width 9)

```text
$ tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT --arch x86 \
    --statement research/dev-corpus/cmul-real/query_bignum_cmul_real_x86_p521.txt \
    --library-dir .bench/t111153/lib --extra-module dev_moduli_cmul_real \
    --answer .bench/t111153/x86_p521_final.answer \
    --object research/dev-corpus/cmul-real/bignum_cmul_real_x86_p521.o \
    --mc-name bignum_cmul_real_x86_p521_mc --exec-name P_CMUL_REAL_X86_P521_EXEC \
    --exec-ctor X86_MK_CORE_EXEC_RULE \
    --sealed-manifest research/dev-corpus/cmul-real/sealed-manifest.json \
    --cap 12G --timeout 900 --workdir /mnt/1tb_kingston/Tekmerion/.bench/t111153/work_x86_p521_final
===VERDICT=== status=checked theorem=P_CMUL_REAL_X86_P521_CORRECT conclusion_sha256=fc4cb3a3d5a793484b6011b278a2d3428d505056f191c9dcbb1a34aad2d1ef7f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c5d1a0cdec83f9b5951696d831479a15e018399e17ede50c37f217b21c90c2a8
CheckedVerdict theorem=P_CMUL_REAL_X86_P521_CORRECT conclusion_sha256=fc4cb3a3d5a793484b6011b278a2d3428d505056f191c9dcbb1a34aad2d1ef7f answer_sha256=3e7a0fa5eb5e53b87fe1f5b0ddf75d2e4d215c47dd0640fec30ef31a5fd574a6 object_sha256=c5d1a0cdec83f9b5951696d831479a15e018399e17ede50c37f217b21c90c2a8 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=1794011 rc=0 sampled_group_peak_rss_kb=5956344 max_process_vmhwm_kb=5956344 elapsed_s=218.299
```

Helper library (same `.bench/t111153/lib` for both captures):
`dev_moduli_cmul_real.cmx` sha256
`a3e6f67babde2816bbb7544c1ae73191793e60208d4086d9d895218de8980568`,
`.cmi` `69ac80d214d05241faed8e8c1071191422adf3dbe870295d6f62832ca3e2ac9a`,
`.ml` `fe9b26f10569f50673bd357e59a4b2d06e520ed557dde3d99c79dbfd6d2fc77d`.

## 4. Construction level and hand choices (honest accounting)

This is **not** zero hand choices and is not independent synthesis.

- **Proof construction method:** hand-written generic OCaml tactic / proof
  engine in `tools/bridge_cmul.ml` (1623 lines; 111 top-level `let`
  definitions; 32 `prove` lemmas; heuristic limits: closure attempt schedule
  sizes 2/3/4/6/8/10/12, propagation iteration limit 1000).  The engine is
  handwritten, not learned, not derived from a benchmark proof.
- **Routine-specific specialisation:** zero in the constructor/route.  It
  never matches a task id, modulus symbol/literal, register name, limb count
  constant, theorem name, or private symbol.  The modulus and numeral are
  derived from the parsed definition theorem.  The x86 additions are generic
  64-bit word/bitval facts and generic linear arithmetic rules (product
  hi-bounds, bitval-comparison facts, shift-row arithmetic, contradiction).
- **Private corpus:** `tools/dev_corpus_cmul_real.py` (681 lines) is a
  hand-authored deterministic synthetic routine generator; the two target
  classes are hand-written x86_64 instruction schedules.  These are private
  synthetic witnesses, not benchmark proofs.
- **Quantified hand choices:** the hand-authored generic proof template text
  (`tools/bridge_cmul.ml`) counts as 1 routine-specific hand-authored text; it
  contains 111 definitions / 32 prove lemmas / heuristic limits.  Adding the
  two documented hand-supplied premises/terminal-stitch facts gives
  `hand_choices.count=3` (the same accounting convention as the tomont-real
  private records).  Routine-specific hand choices inside the constructor logic
  are 0; no claim of zero hand choices is made.
- **Evidence construction records:** one `tekmerion.construction-record/1`
  record per private witness is stored under
  `research/dev-corpus/cmul-real/construction-records/` (outside the accepted
  task ledger), with `method=templated`,
  `independently_constructed=false`, `emitter_reproduces=true` and
  `hand_choices.count=3`.

## 5. v4 metadata and eligibility

The two new `private_dev_corpus` witnesses were appended to
`research/axis-a/reserve-shape-witnesses.json` class `constant_multiply_mod`
(the four pre-existing guarded witnesses are preserved) and annotated with
deterministic v4 metadata by
`python3 tools/reserve_v4_metadata.py --write-witnesses`.  The committed
`research/axis-a/reserve-target-contracts-v4.json` was not edited; the frozen
v1–v4 population registry bytes were not edited.  The v4 metadata for the two
witnesses matches the contracts exactly:

- `x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT`: limb_count 6,
  guard_shape `a_lt_p`, guard_bound_bits null, reduction_requirement
  `full_modular_reduction`, residue_class `multi_limb`, residue
  `340282367000166625977638945021017194497` (bit length 129),
  word_boundary_mersenne false.
- `x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT`: limb_count 9,
  guard_shape `a_lt_p`, guard_bound_bits null, reduction_requirement
  `full_modular_reduction`, residue_class `power_of_two_shift`, residue
  `36028797018963968` (bit length 56), word_boundary_mersenne false.

Actual checks:

```text
$ python3 tools/reserve_v4_metadata.py --check
check: OK contracts and witness v4 metadata match deterministic derivation

$ python3 tools/reserve_scope.py --schema-version v4 --class constant_multiply_mod
eligible_target_count: 2
eligible_targets: ["x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT",
                   "x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT"]
reason: "2 of 2 target(s) have a v4-matching witness"
# per target (full JSON output is 11,206 bytes; key fields below)
# x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT:
#   valid_witness_count=1  valid_witness=
#     x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT
#   old guarded witnesses rejected, e.g. x86.bignum_cmul_x86_n6.P_CMUL_X86_N6_CORRECT:
#     "v4 witness/target contract mismatch: preconditions.guard_shape target='a_lt_p'
#      witness='a_lt_2exp_k'; preconditions.guard_bound_bits target=None witness=320;
#      preconditions.reduction_requirement target='full_modular_reduction'
#      witness='product_below_modulus'; modulus_class.residue_class target='multi_limb'
#      witness='single_small_limb'; modulus_class.word_boundary_mersenne target=False
#      witness=True"
#   the p521 real witness is rejected for p384: limb_count target=6 witness=9;
#     modulus_class.residue_class target='multi_limb' witness='power_of_two_shift'
# x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT:
#   valid_witness_count=1  valid_witness=
#     x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT
#   old guarded witnesses rejected with guard_shape/reduction/mersenne mismatch; the
#     p384 real witness rejected: limb_count target=9 witness=6;
#     residue_class target='power_of_two_shift' witness='multi_limb'

$ python3 tools/reserve_populations.py --rederive-v4-report research/sealed/reserve-populations-v4-eligibility.json
wrote research/sealed/reserve-populations-v4-eligibility.json
counts total=33 v4_eligible=5 v4_ineligible=28 v3_eligible_previously=5 still_v4_eligible=5 now_v4_ineligible=0 reserve_spent_this_operation=0
previously_v3_eligible arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT v4_eligible=true reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
previously_v3_eligible arm.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT v4_eligible=true reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
previously_v3_eligible x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT v4_eligible=true reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for constant_multiply_mod
previously_v3_eligible x86.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT v4_eligible=true reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for constant_multiply_mod
previously_v3_eligible x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT v4_eligible=true reason=1 valid v4 kernel-checked witness(es) matching public-query preconditions and modulus class for forward_montgomery_conversion
```

Negative controls: the parser refuses a guarded `a < 2 EXP 320` query (test
`constant_multiply_mod_guarded_product_query_is_refused`) and an unreduced
`val c * a` long multiply (test
`constant_multiply_mod_unreduced_product_query_is_refused`); the v4 evaluator
refuses the old `single_small_limb`/`word_boundary_mersenne` witnesses and a
wrong residue class (existing `tests/test_reserve_scope.py` mismatch tests and
the rejection reasons above), so no wrong-modulus-class or guarded witness is
eligible or emits success.

## 6. Refreeze / identity protocol (`src/**` changed)

`src/tools/emit.rs` changed, so the mandatory refreeze protocol was performed.

- Release build: `tools/cap_cargo.sh --timeout 1800 6G -- cargo build --release --offline`, rc=0.
  - `target/release/emit` sha256
    `d87c42a2e8486bad5ab6fbbcf3b5dbba52288409fd3ba332d0f4e30c9f4bd87b`
    (6,170,320 B); `target/release/emit_x86` sha256
    `263912c64160d08a25dfb1f210d9b4388b497d7454502f75b6c0b5296c9d62b9`
    (6,316,816 B); `src/tools/emit.rs` sha256
    `f714791d711c3b894dfe14441ad510d4c516eb0de1e45228945cc66e4207e9ef`.
- Deterministic double freeze: `.bench/t111153/frozen_run1.json` and
  `frozen_run2.json` byte-identical, sha256
  `5f05c2f9186b1034a267a84fbed8ef85ad5255f4359cae7d0272fb7664512444`;
  `research/sealed/frozen.json` identical.
- `frozen_artifact.py store`/`verify` (capped 6G, rc=0): new `.xz` artifacts
  `research/sealed/artifacts/sha256/d87c42a2e8486bad5ab6fbbcf3b5dbba52288409fd3ba332d0f4e30c9f4bd87b.xz`
  (stored 1,777,780 B, sha256 `7f71547669c1bef732f4129842d9f9870188f29b6ed39637fdd8eb2929a5c6f2`)
  and
  `research/sealed/artifacts/sha256/263912c64160d08a25dfb1f210d9b4388b497d7454502f75b6c0b5296c9d62b9.xz`
  (stored 1,806,016 B, sha256 `88537fbf169324f8f5ac91fb08196e1e67b2b4bb70447a0c3eacd6c87d8f2d87`);
  verify `verify=ok artifacts=2 store=research/sealed/artifacts`.  Both under
  8,388,608 B.
- Debug emitters rebuilt: `target/debug/emit` sha256
  `ffc46a1cdb0dbb64ee3b7e9a8de237b42875db01026023bfcd0dd0c0c7a80ca1`,
  `target/debug/emit_x86` sha256
  `0a9f8cf79bfcfed72b5bd7188cfd3593b8ba6eebc93a617c427c27f29df4220d`.
- Baseline `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT`: both release and debug
  emitters produce sha256
  `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`,
  249,701 B.
- 30-case non-regression: `total=30 diff=0` (log
  `.bench/t111153/nonreg30.log`, capped run, rc=0).
- The sealed performance gate candidate
  `research/sealed/perf-gate-candidate-incremental-dsfb.json` advanced its
  `base_ref` from `34b442a7...` to the refrozen commit `d5133567...` in the
  following commit so the gate's pinned dependency check matches the new
  `frozen.json` (the reduced end-to-end gate test passes).
- 279-row census refreshed (`tools/emission_census.py`, capped 6G, rc=0):
  before/after 279 rows; `emitted_sha256`, `audit_sha256`, `matches`,
  `emission_path`, `command` changed=0; matches before/after
  `{'yes': 233, 'no': 46}`; changed fields only `compiler_revision` (279),
  `emitter_sha256`, `emitter_bytes_sha256`, `emitter_source_sha256` (279;
  debug emitters, source sha256 `3bd5bd3afc1e4aac7b54768ab18c42cfa9eb458a91c870e40528ef19227790de`).
  cmadd emitted/audit `316f7887...`, madd emitted
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`.
- Construction-record identity refresh: `.bench/xcii700/refresh_construction_record_hashes.py`
  updated 5 existing accepted records' `src/tools/emit.rs` evidence digest to
  `f714791d...e9ef` and regenerated `hand-choices.csv`; three accepted records
  whose `research/axis-a/sealed-reserve-spent.json` evidence digest drifted
  were refreshed to `a8c0fde6840958ee28b47f91c64e16b1684e00bf79eb5809c5868883d9c3a9f4`
  and the ledger regenerated.  The accepted ledger remains 7 records.

## 7. Checks and tests

All Python tests use the capped wrapper; Rust builds/tests/clippy use
`tools/cap_cargo.sh --timeout 1800 6G -- cargo ...`.

- `tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'`:
  `Ran 384 tests` `OK` (1 skipped), 0 failures (log
  `.bench/t111153/python_tests_final.log`).  Targeted suites
  `tests.test_reserve_scope`, `tests.test_reserve_populations`,
  `tests.test_xcii708_report`, `tests.test_sealed_perf_gate` pass.
- `tools/cap_cargo.sh --timeout 1800 6G -- cargo test --offline --no-fail-fast`:
  rc=0, all unit/integration/doc tests pass (`test result: ok`; doc-tests 8
  passed, 1 ignored).  `cargo clippy --all-targets --offline -- -D warnings`:
  rc=0.  `cargo build --offline` restores the debug emitter hashes matching the
  census (`ffc46a1c...` / `0a9f8cf7...`).
- `python3 tools/arith_boundary.py --check`: `refusals=0`, `check=ok`.
- `python3 tools/frozen_artifact.py verify`:
  `verify=ok artifacts=2 store=research/sealed/artifacts`.
- `python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv`:
  `rows 279`, `dimensions_checked 2511`, `policy_differences_recorded 0`,
  `allowed_transitions 0`, `policy_regressions 0`.
- `python3 tools/current_evidence.py --check`: `ACCEPTED_TASKS 279`,
  `RESOLVED_IDENTITIES 279`, `MISSING 0`, `REJECTIONS 0`.
- `python3 tools/research_dashboard.py --check`: OK after refresh (the refresh
  only updates the two emission-identity rows in `research/DASHBOARD.md`,
  `research/dashboard.json`, and `research/CLAIMS.md`).
- `python3 tools/marginal_cost.py --check`: `check=ok` after refresh
  (`accepted=279/898 windows=9 measured_receipts=59
  measured_kernel_sessions=2700 measured_elapsed_s=104837.710
  construction_linked_rows=5 unmeasured_rows=274 construction_records=7`).
- `tools/provenance_profiles.sh --check`: `OK: inference_profiles is fresh`.
- `python3 tools/receipt_lint.py`: `0 offender(s)` (12 historical corrected
  receipts).
- `python3 tools/evidence_dimensions.py --check-construction-record
  research/dev-corpus/cmul-real/construction-records/<record>`: `admitted 1`
  for both private records (`method templated`, `independently_constructed no`,
  `emitter_reproduces yes`, `hand_premises 1`, `hand_terminal_stitch_facts 1`).
- `python3 tools/hand_choices.py --records
  research/dev-corpus/cmul-real/construction-records`: total 6 choices across
  2 records (3 each: 1 routine-specific hand-authored text + 2 historical
  premises/terminal-stitch facts); `research/axis-a/construction-records`
  ledger remains 7 accepted records.
- Proof exposure: `wc -l research/axis-a/proof-consultations.jsonl` = `0`.
- Blob check: all new/changed evidence blobs are well under 8,388,608 B;
  the two new sealed artifacts are 1,777,780 B and 1,806,016 B, and this
  receipt is under 32 KiB.
- Frozen registries: `git --no-optional-locks status --short` showed no changes
  to `research/axis-a/reserve-target-contracts-v4.json` or
  `research/sealed/reserve-populations-v1.json`..`v4.json`;
  `research/axis-a/sealed-reserve.json` is unchanged by this task.
- `python3 tools/reserve_v4_metadata.py --check`: `check: OK` (re-run after
  witness receipt-hash re-pinning).

## 8. Scope and honesty

This receipt records private synthetic-corpus witnesses, not benchmark coverage
or admission.  No reserve target was spent; no reserve coverage or sealed claim
is made.  `research/axis-a/proof-consultations.jsonl` remains 0 lines.  The
construction is a hand-written generic template (non-zero hand choices), as
stated in §4.  V1–v4 frozen registry bytes were not edited; the v4 eligibility
report is report-only and any spend/preregistration belongs to T11.115.4.
