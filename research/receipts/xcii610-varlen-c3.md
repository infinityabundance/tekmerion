# XCII.610 — correction-constant generalisation for variable-length mod (`C = 1` and `C = 3`)

Task **T11.102.9 correction-constant half (P0-adjacent)**. Repository
`/mnt/1tb_kingston/Tekmerion`, branch `staging`, based on `fdc3ca0`. Git
history was left to the orchestrator; changes are in the working tree.

**Result in one line:** the variable-length digit-serial reduction rows
`c3_n4` (L = 4), `c3_n6` (L = 6) and `c3_n8` (L = 8) all close with
`status=checked`, `hyp=0`, `frees=0` in capped kernel captures
(`sealed: ADMITTED: kernel rc=0, adjudicator rc=0`), and the `c1_n4`
regression row still closes with the same verdict. The OCaml helper
derivations and the emitted tactic calls are now parameterised by the
correction constant `C`; the generator remains byte-identical.

## 1. What differed for `C = 3`

XCII.609 generalised the helper derivations over the limb count `L` and the
result-register list, but every connection assumed `C = 1`: the initial chain
added/masked `1`, the body fold added `t` directly, the carry term absorbed was
`h`, the add-one stage added `1`, and the correction algebra used `B^L - 1`.

At `C = 3` (modulus `n = 2^(64L) - 3`), the body shape differs structurally:

- The initial chain adds `3` to the top digit (`add r8,3; adc ...`), masks with
  `and rbp,3`, and the restore subtracts the `0/3` mask word.
- The loop body multiplies the outgoing top limb `t` by `3` before folding:
  `mov rax,r15; mov rdx,3; mul rdx; add r8,rax; adc r9,rdx; adc r10,0; ...;
  adc rbp,0`. The fold therefore adds a two-word product `lo + B*hi = t*3`,
  with carry `h` accumulated in `RBP`.
- The carried overflow is multiplied by `3` before being folded back:
  `mov rax,rbp; imul rax,rax,3; add r8,rax; adc r9,0; ...`.
- The add-constant stage adds `3` (`add r8,3; adc r9,0; ...`), the mask is
  `word_and (word_not (word_neg (word (bitval carry_s24)))) (word 3)`, and the
  correction algebra is `B^L - 3` with `mask + 3*a = 3`, `F2 + E*a = F1 + 3`.
- These extra `mul`/`imul` instructions and the extra carry registers shift the
  simulator state numbering. For L = 4 the observed body states in the
  diagnostic capture were: fold product states 10..13, `adc rbp` 14,
  `mov rax,rbp` 15, `imul` 16, absorb-`h*3` states 17..20, add-`3` states
  21..24, mask states 25..27, restore states 28..31, `dec rsi` 32 (body length
  32). This matches the parameterisation in `dvg_pres_stage1` with
  `prep_extra = 3`, `absorb_extra = 2`:
  `a0 = L+6`, `a_last = 2L+5`, `b0 = 2L+9`, `b_last = 3L+8`,
  `c0 = 3L+9`, `c_last = 4L+8`, `d0 = 4L+12`, `d_last = 5L+11`.
  The emitted routes confirm the corresponding bodies for L = 6 and L = 8:
  `test - head` is 42 and 52 respectively (5L+12), while the emitted C = 3
  route reasons record `head=28 test=70` and `head=34 test=86` (C = 1 rows
  record `head=22 test=49`, `head=28 test=65`, `head=34 test=81`).
- In the C = 3 body the fold states satisfy the two-word multiplication split
  `read RAX s9 = word_zx (word (val (read R11 s0) * 3))` and
  `read RDX s9 = word_zx (word_ushr (word (val (read R11 s0) * 3)) 64)`, and
  the absorb state uses
  `read RAX s16 = word_mul (word (bitval carry_s13)) (word 3)`.
- The first carry flag of the absorb stage is recorded as
  `read CF s17 <=> carry_s17` (a variable equality) rather than a comparison,
  while the subsequent limbs are comparison expressions with nested
  comparisons. The preservation code therefore derives `bitval carry_s17`
  through `dvg_div_ident` and rewrites the later CF expressions using the
  previous quotient.
- The simulator emits extra cancelable terms in the stage-C `t_of` equations
  (`(val sum_s21 + B*bitval carry_s17) + B*bitval carry_s21 = ...`); the
  existing `dev_cancel_add`/`add1_next` cancellation handles this form once
  the fold/absorb/word-mul equations are supplied.

## 2. How the construction was generalised over `C`

All changes are in `research/dev-corpus/mod/dev_moduli_mod.ml` (synced to
`tools/dev_corpus_mod.py`) and `src/tools/emit.rs`.

### Helper module (`dev_moduli_mod.ml`)

- **Correction-parameterised modulus and ground facts:**
  `dvg_pow2_minus_c_term`, `dvg_NC_term L C = 2^(64L) - C`,
  `dvg_modulus_def L C` / `dvg_check_modulus L C` (accepts only the matching
  `n_dev_c{C}_n{L}` definition), `dvg_ndef_for_goal L C`, `dvg_mod_const_for L C`,
  plus ground facts `dvg_NC_pos`, `dvg_NC_eq_EMC`, `dvg_C_lt_B`, `dvg_C_le_E`,
  `dvg_C_le_N`, `dvg_CB_le_E`. The C = 1 definitions
  (`dvg_N_term`, `dvg_c1_modulus_def`, `dvg_check_c1_modulus`,
  `dvg_N_pos`, `dvg_N_eq_EM1`) remain for compatibility.
- **Correction algebra and bounds generalised over `C`:**
  `dvg_corr_algebra` now states
  `mask + C*a = C /\ A + E*a = D + C ==> G + (E-C)*a = D`; added
  `dvg_mask_le_F2_rule`, `dvg_fin_lt_rule`, `dvg_terminal_bound_C`,
  `dvg_bC_C_le_E`, `dvg_div_ident`, `dvg_sum_scaled_bound`,
  `dvg_word_mul_small C`, `dvg_mul_split_val C xterm`,
  `dvg_val_word_rule C`, `dvg_mask_val_gen/rule`, `dvg_mask_add_gen/rule`.
  The mask lemmas are parameterised by the mask word `word C`; the word
  product rule `val(word_mul (word (bitval b)) (word C)) = bitval b * C`
  is built from `VAL_WORD_MUL` and `MOD_LT`.
- **Header / init / k = L / short path:** `dvg_header_core L C regs asms`,
  `dvg_init_bignum_goal/tac L C`, `dvg_k4_goal/tac L C`,
  `dvg_short_tactic/tac L C kv`, `dvg_sc_bound_rule L C kv`,
  `dvg_zero_mod_rule L C` now take `C` and use `dvg_NC_term L C` and `word C`
  in the chain/mask/restore equations.
- **Preservation (`dvg_pres_stage1 L C regs asms goal`):**
  - `has_mul = C <> 1`; `prep_extra = 3` and `absorb_extra = 2` for `C <> 1`
    give the shifted state map above; the C = 1 case reduces to the XCII.609
    map.
  - Stage A folds the split product: for `C <> 1`, `t_of a0` is converted via
    `mem_val_digit` and the low product word is extracted from `RAX`; the
    `j = 1` `adc r9,rdx` equation includes the high product word; the weighted
    telescope is rewritten with `low_val + B*high_val = val(b_last)*C` from
    `dvg_mul_split_val C` to `tlo + b_last*C`.
  - The terminal bound for `C <> 1` uses `dvg_terminal_bound_C` with
    `tlo < E`, `w1 < E`, `w1 + E*h = tlo + b_last*C`, and
    `b_last*C + C <= E` (from `dvg_bC_C_le_E`); for `C = 1` the existing
    `DEV_TERMINAL_BOUND` path is retained.
  - Stage B absorbs `h*C`: `wB0` uses the `R8/Rax` word equation; the split
    rule is `dvg_word_mul_small C`; the CF chain entry at the first absorb limb
    uses `dvg_div_ident` when the CF assumption is `read CF s17 <=> carry_s17`,
    otherwise the comparison/`BITVAL_LE_DIV` branch as before.
  - Stage C adds `word C` (`add r8,C`) and uses `cnum = C` in the add-chain
    telescope; the mask is parameterised by `dvg_mask_val_rule C` /
    `dvg_mask_add_rule C`, the correction/final-bound lemmas by `C`, and the
    digit recurrence `DEV_DIGIT_RECURRENCE` is instantiated with `C` and
    `SYM (dvg_NC_eq_EMC L C)`.
- **No monolithic arithmetic solver on expanded goals:** the new helper
  lemmas use the same small case-split / linear arithmetic steps as
  XCII.607–609; the preservation construction is built from the proved
  telescope/word equations, not `ARITH_TAC`/`REAL_ARITH`/`MESON_TAC` on the
  expanded goal.

### Emitter (`src/tools/emit.rs`)

- Added `varlen_correction_constant(modulus: &str) -> Option<usize>` parsing
  `n_dev_c{C}_n{L}` (rejects `C = 0` and non-matching names).
- `varlen_mod_x86_tactic` derives `corr` from the declaration's modulus and
  emits the correction constant to all four helper calls:
  `dvg_init_bignum_tac {limbs} {corr} [regs]`,
  `dvg_pres_stage1_tac {limbs} {corr} [regs]`,
  `dvg_k4_tac {limbs} {corr} [regs]`,
  `dvg_short_tac {limbs} {corr} {kv}`.
- Added the regression test
  `varlen_generic_tests::correction_constant_parses_dev_moduli`, asserting
  `c1_n4/c1_n6/c1_n8 -> 1`, `c3_n4/c3_n6/c3_n8 -> 3`, and rejecting
  `n_dev_c0_n4` / unrelated names.
- `varlen_short_steps::short_path_step_counts_cover_generalised_widths` remains
  unchanged.

### Generator

`tools/dev_corpus_mod.py`'s `MODULI_EXT` was replaced with the new tail of
`research/dev-corpus/mod/dev_moduli_mod.ml` (the block beginning
`(* XCII.608: supporting lemmas for the corpus close. *)`). Regeneration is
byte-identical as recorded below. No other generated file or source was
touched.

## 3. Resource record

Before the release build/captures:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          56           0          44          99
Swap:            125          14         110
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.2T   73G  95% /mnt/1tb_kingston
```

After the final captures and tests:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          25          70           0          30          99
Swap:            125          15         109
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.2T   73G  95% /mnt/1tb_kingston
```

All builds, helper compiles, kernel captures and tests ran through
`tools/cap.sh`; one kernel process was run at a time. No memory cap fired.
The c3_n8 capture needs more than the default 900 s timeout for the outer
obligations; the final c3_n8 capture used `--timeout 1500` (within the 3G cap)
and completed. (An earlier c3_n8 attempt under `--timeout 900` was stopped by
the harness after printing `PRES_CLOSED` and was not used for a claim; it was
killed before any final capture.)

## 4. Build and generator identity

```text
$ tools/cap.sh 12G -- cargo build --release --offline
Finished `release` profile [optimized] target(s) in 0.01s
cap.sh: group=980721 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

(Same artifact from the full rebuild earlier in the task; the final invocation
was incremental.)

```text
$ python3 -c "import tools.dev_corpus_mod as m; from pathlib import Path; rendered = m.render_moduli([m.modulus_constants(n,C) for n in m.WIDTHS for C in m.C_VARIANTS]); disk = Path('research/dev-corpus/mod/dev_moduli_mod.ml').read_text(); print('byte_identical=', rendered == disk, 'rendered_len=', len(rendered), 'disk_len=', len(disk))"
byte_identical= True rendered_len= 157253 disk_len= 157253
```

The final captures used a clean copy of the module in `.bench/xcii610/gen`
(no debug prints); the captured manifest records:

```text
helper_library=/mnt/1tb_kingston/Tekmerion/.bench/xcii610/gen/dev_moduli_mod.ml sha256=28ec1b250c8062d1ecd84ead6483f5856a217da3d1285db42631bd24579c4e41
```

`sha256sum` of the working-tree files and final emitted answers:

```text
4c3867d871c257a781e8ea9f3d387a2a5a5b1613d40f7177ea38c1c9fd23bda8  target/release/emit_x86
28ec1b250c8062d1ecd84ead6483f5856a217da3d1285db42631bd24579c4e41  research/dev-corpus/mod/dev_moduli_mod.ml
4a222a3c899709dd7b5233380631188e8229669d8ccb866d8898fb8b4b1b9411  tools/dev_corpus_mod.py
39530c9ca80d1ff750aa7a9592b641e8a7507904358bcea7839cb7cc96a4a210  src/tools/emit.rs
15ef544fcadde240c7eeb9880274c31577bf9a12098f604f233654793efefd10  .bench/xcii610/out/c3_n4.answer
4ae4cfc4814b2af668796a46b8a97fe769cd0ef93ffe3dfc7e6c2ef73996c6f4  .bench/xcii610/out/c3_n6.answer
7076cb0062ec7926f7844523b3df692735fc9662a221e46b11c142bd044e46e1  .bench/xcii610/out/c3_n8.answer
237e314847e2fceb0d235a97748cafab42b3502a8b68e4d3020f9ad8e5cbb0d7  .bench/xcii610/out/c1_n4.answer
```

## 5. Eval: emit commands and outputs

```text
$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c3_n4.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c3_n4.txt --theorem BIGNUM_MOD_VARLEN_DEV_C3_N4_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii610/out/c3_n4.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=4 chain=[9, 10, 11, 12] flag=12 mask=13 restore=[16, 17, 18, 19] head=22 test=54 tail=54 counter=RSI result=["R8", "R9", "R10", "R11"] input=RCX
wrote .bench/xcii610/out/c3_n4.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C3_N4_CORRECT entry=10 last=77 neg=false accumulate=[3, 9, 10, 11, 12, 16, 17, 18, 19, 31, 32, 33, 34, 35, 38, 39, 40, 41, 42, 43, 44, 45, 49, 50, 51, 52] bytes=29557

$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c3_n6.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c3_n6.txt --theorem BIGNUM_MOD_VARLEN_DEV_C3_N6_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii610/out/c3_n6.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=6 chain=[11, 12, 13, 14, 15, 16] flag=16 mask=17 restore=[20, 21, 22, 23, 24, 25] head=28 test=70 tail=70 counter=RSI result=["R8", "R9", "R10", "R11", "RBX", "R12"] input=RCX
wrote .bench/xcii610/out/c3_n6.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C3_N6_CORRECT entry=10 last=105 neg=false accumulate=[3, 11, 12, 13, 14, 15, 16, 20, 21, 22, 23, 24, 25, 39, 40, 41, 42, 43, 44, 45, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 63, 64, 65, 66, 67, 68] bytes=48673

$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c3_n8.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c3_n8.txt --theorem BIGNUM_MOD_VARLEN_DEV_C3_N8_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii610/out/c3_n8.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=8 chain=[13, 14, 15, 16, 17, 18, 19, 20] flag=20 mask=21 restore=[24, 25, 26, 27, 28, 29, 30, 31] head=34 test=86 tail=86 counter=RSI result=["R8", "R9", "R10", "R11", "RBX", "R12", "R13", "R14"] input=RCX
wrote .bench/xcii610/out/c3_n8.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C3_N8_CORRECT entry=10 last=133 neg=false accumulate=[3, 13, 14, 15, 16, 17, 18, 19, 20, 24, 25, 26, 27, 28, 29, 30, 31, 47, 48, 49, 50, 51, 52, 53, 54, 55, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 77, 78, 79, 80, 81, 82, 83, 84] bytes=75668

$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii610/out/c1_n4.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=4 chain=[9, 10, 11, 12] flag=12 mask=13 restore=[16, 17, 18, 19] head=22 test=49 tail=49 counter=RSI result=["R8", "R9", "R10", "R11"] input=RCX
wrote .bench/xcii610/out/c1_n4.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT entry=10 last=72 neg=false accumulate=[3, 9, 10, 11, 12, 16, 17, 18, 19, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 44, 45, 46, 47] bytes=28957
```

## 6. Eval: capped kernel captures

Each final capture used `--library-dir .bench/xcii610/gen` (clean helper
module), `--extra-module x25_bridge`, `--extra-module dev_moduli_mod`,
`--sealed-manifest .bench/xcii610/x86-mod-manifest.json`,
`--exec-ctor X86_MK_CORE_EXEC_RULE`, and `--cap 3G`. Full logs are
`.bench/xcii610/final_c3n4.log`, `final_c3n6.log`, `final_c3n8.log`,
`final_c1n4.log`; all four contain an empty `===RESIDUAL===` and
`===CLOSED===`.

```text
$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c3_n4.BIGNUM_MOD_VARLEN_DEV_C3_N4_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c3_n4.txt --library-dir .bench/xcii610/gen --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii610/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c3_n4.o --answer .bench/xcii610/out/c3_n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii610/final_c3n4 --cap 3G --timeout 900
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C3_N4_CORRECT conclusion_sha256=d7d1016ee0eda44fc3797cebee6a4d946c7493e3ee0ae39a718760663f7274b6 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f02737feaa709b4e6292660ebe30f78b39babc5bd389d68b87b1ecf9174059e6
===RESIDUAL===
===CLOSED===
cap.sh: group=948567 rc=0 sampled_group_peak_rss_kb=422644 max_process_vmhwm_kb=422644
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C3_N4_CORRECT conclusion_sha256=d7d1016ee0eda44fc3797cebee6a4d946c7493e3ee0ae39a718760663f7274b6 answer_sha256=15ef544fcadde240c7eeb9880274c31577bf9a12098f604f233654793efefd10 object_sha256=f02737feaa709b4e6292660ebe30f78b39babc5bd389d68b87b1ecf9174059e6 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c3_n4.BIGNUM_MOD_VARLEN_DEV_C3_N4_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0

$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c3_n6.BIGNUM_MOD_VARLEN_DEV_C3_N6_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c3_n6.txt --library-dir .bench/xcii610/gen --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii610/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c3_n6.o --answer .bench/xcii610/out/c3_n6.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii610/final_c3n6 --cap 3G --timeout 900
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
SHORT4_CLOSED
SHORT5_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C3_N6_CORRECT conclusion_sha256=68c0f713ed108e8b237b4b325ac145be4b6074d83290b68d827a9d8ad78ef48f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=a087de5ed76230f5581d8e2113f98dfa5878db2765aa09d1c94a0dfb43d7ca14
===RESIDUAL===
===CLOSED===
cap.sh: group=950897 rc=0 sampled_group_peak_rss_kb=607528 max_process_vmhwm_kb=607528
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C3_N6_CORRECT conclusion_sha256=68c0f713ed108e8b237b4b325ac145be4b6074d83290b68d827a9d8ad78ef48f answer_sha256=4ae4cfc4814b2af668796a46b8a97fe769cd0ef93ffe3dfc7e6c2ef73996c6f4 object_sha256=a087de5ed76230f5581d8e2113f98dfa5878db2765aa09d1c94a0dfb43d7ca14 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c3_n6.BIGNUM_MOD_VARLEN_DEV_C3_N6_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0

$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c3_n8.BIGNUM_MOD_VARLEN_DEV_C3_N8_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c3_n8.txt --library-dir .bench/xcii610/gen --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii610/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c3_n8.o --answer .bench/xcii610/out/c3_n8.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii610/final_c3n8 --cap 3G --timeout 1500
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
SHORT4_CLOSED
SHORT5_CLOSED
SHORT6_CLOSED
SHORT7_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C3_N8_CORRECT conclusion_sha256=ee0a5f21d0003c74a349689be38dc71ab7544b32dfca3ce2d17b7b082a521a03 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=4e299d8eb7fa821dbecfa8fc5d069048c39a7c6933150a0f8e80c231b7368a64
===RESIDUAL===
===CLOSED===
cap.sh: group=959517 rc=0 sampled_group_peak_rss_kb=903648 max_process_vmhwm_kb=903648
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C3_N8_CORRECT conclusion_sha256=ee0a5f21d0003c74a349689be38dc71ab7544b32dfca3ce2d17b7b082a521a03 answer_sha256=7076cb0062ec7926f7844523b3df692735fc9662a221e46b11c142bd044e46e1 object_sha256=4e299d8eb7fa821dbecfa8fc5d069048c39a7c6933150a0f8e80c231b7368a64 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c3_n8.BIGNUM_MOD_VARLEN_DEV_C3_N8_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0

$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt --library-dir .bench/xcii610/gen --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii610/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o --answer .bench/xcii610/out/c1_n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii610/final_c1n4 --cap 3G --timeout 900
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37
===RESIDUAL===
===CLOSED===
cap.sh: group=957598 rc=0 sampled_group_peak_rss_kb=385988 max_process_vmhwm_kb=385988
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 answer_sha256=237e314847e2fceb0d235a97748cafab42b3502a8b68e4d3020f9ad8e5cbb0d7 object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

## 7. Tests and receipt lint

Library suite (the new occurrence carries the added correction-constant test;
the log records `test tools::emit::varlen_generic_tests::correction_constant_parses_dev_moduli ... ok`
and `test tools::emit::varlen_generic_tests::short_path_step_counts_cover_generalised_widths ... ok`):

```text
$ tools/cap.sh 12G -- cargo test --offline --lib 2>&1 | tail -10
test tools::proof_object::tests::frontier_releases_theorems_on_their_last_consumer ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok
test tools::config::tests::declared_binary_vars_match_the_source ... ok
test tools::proof_object::tests::alpha_eq_oracle_generated_corpus ... ok
test tools::emit::backend_tests::the_madd_query_declares_the_trimmed_code_span ... ok
test tools::emit::backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag ... ok

test result: ok. 1002 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s

cap.sh: group=994992 rc=0 sampled_group_peak_rss_kb=10088 max_process_vmhwm_kb=1360
```

Full test suite; the only failure is the known pre-existing
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`
(no new failure):

```text
$ tools/cap.sh 12G -- cargo test --offline 2>&1 | tail -30
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=271 no=1 unknown=0
evidence_key: available=0 unavailable=272
proof_key: available=0 unavailable=272
construction_key: available=0 unavailable=272
observation_key: available=0 unavailable=272
collection_key: unknown reason=unavailable-observation-key n=272 type=ordered-log
evidence_key_admitted 0 refused 272
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 46 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=0 unavailable=0 current_artifact_superseded=0
freeze_authenticity: no
bindings: statement=272/272 executable=272/272 certificate=226/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=0/272 engine=0/272 configuration=0/272 ledger=272/272 observation=272/272 transcript=0/272 verdict=272/272
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=1583f4212060bcd17365fa4769c870fd7eade3dcca8d077cb66735dda30326b7
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=4c3867d871c257a781e8ea9f3d387a2a5a5b1613d40f7177ea38c1c9fd23bda8
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.59s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=996066 rc=101 sampled_group_peak_rss_kb=202432 max_process_vmhwm_kb=146180
```

## 8. Files changed

Tracked working-tree changes (scratch under `.bench/xcii610/**` is git-ignored):

- `research/dev-corpus/mod/dev_moduli_mod.ml` — correction-constant
  parameterisation of the helper derivations (modulus/ground facts, mask,
  correction/final-bound lemmas, word-product/multiply-split helpers, header,
  short path, preservation; C = 1 path retained).
- `tools/dev_corpus_mod.py` — `MODULI_EXT` synced to the new module tail;
  `render_moduli` byte-identical (recorded above).
- `src/tools/emit.rs` — `varlen_correction_constant` parser, correction argument
  passed to `dvg_init_bignum_tac`, `dvg_pres_stage1_tac`, `dvg_k4_tac`,
  `dvg_short_tac`, and the parser unit test.
- `research/receipts/xcii610-varlen-c3.md` — this receipt (new).

No benchmark target, `research/axis-a/**`, coverage ledger (`272/898`), or
published claim was touched; no sealed benchmark claim is made.

## 9. Unverified / not reached

- Only the `c1_n4` regression row was re-captured in this task; `c1_n6` and
  `c1_n8` answers were regenerated with the new emitter (showing the `C = 1`
  argument) but were not re-captured. The C = 1 code path is unchanged apart
  from the added `C` argument and the C = 3 branches guarded by `has_mul`.
- The final captures and emitted answers live under `.bench/xcii610/**`
  (git-ignored); only the helper module, generator, emitter changes, test and
  this receipt are in the working tree.
- The c3_n8 capture took longer than the default 900 s timeout; the admitted
  final run used `--timeout 1500` under the same 3G memory cap. No memory cap
  fired.
- The diagnostic dump used to derive the C = 3 state map/output-shape facts
  lives in git-ignored scratch `.bench/xcii610/diag/c3n4.log`; the final
  captures used the clean helper module without dumps.

## 10. Repository check and receipt lint

Run after this receipt was written:

```text
$ git --no-optional-locks status --short
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M src/tools/emit.rs
 M tools/dev_corpus_mod.py
?? research/receipts/xcii610-varlen-c3.md
$ git --no-pager diff --stat
 research/dev-corpus/mod/dev_moduli_mod.ml | 642 +++++++++++++++++++++++++++++++++++++-------------
 src/tools/emit.rs                         |  45 +++-
 tools/dev_corpus_mod.py                   | 642 +++++++++++++++++++++++++++++++++++++-------------
 3 files changed, 990 insertions(+), 339 deletions(-)
```

Receipt lint (the new receipt is not an offender; the five listed offenders are
pre-existing):

```text
$ python3 tools/receipt_lint.py 2>&1 | tail -12
334: [no-commit-claim] tactics plus `p256_alt.answer` / `madd.answer`, and the test log. No commit or push.
REFUSED receipts/xcii589-montmul-core.md
  361: [no-commit-claim] `residual-n4*.txt`, and `arm-manifest.json`. No commit or push.
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 5 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```
