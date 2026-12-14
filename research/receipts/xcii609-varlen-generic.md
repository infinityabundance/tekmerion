# XCII.609 — width-generic variable-length modular reduction helpers

Task **T11.102.9 / remainder of T11.102.5 (P0)**. Repository
`/mnt/1tb_kingston/Tekmerion`, branch `staging`. Git history was left to the
orchestrator; changes are in the working tree.

**Result in one line:** the variable-length digit-serial reduction rows
`c1_n4` (L = 4), `c1_n6` (L = 6), and `c1_n8` (L = 8) all close with
`status=checked`, `hyp=0`, `frees=0` in the capped kernel capture
(`sealed: ADMITTED: kernel rc=0, adjudicator rc=0`). `c1_n4` remains closed
under the new width-generic path. The `c3_*` correction-constant rows were
not reached; their residual status is recorded under "Unverified".

## 1. What was specialised in XCII.608 and how it is parameterised now

The XCII.608 helper block put the initial/k4/short/preservation derivations in
`research/dev-corpus/mod/dev_moduli_mod.ml` but wrote the L = 4 numbering
literally (`sum_s7..sum_s19`, `chain = [9..12]`, `restore = [16..19]`,
`c16..c26`, 4-limb `DEV_BIGNUM4_NUM`/`DEV_BIGNUM4_BOUND`, `DEV_HEAD_BRANCH`
with offsets 250/96, `DEV_WORD_SUB4`, `DEV_K4_DIV`, `DEV_TERMINAL_CARRY_ZERO`,
`DEV_BORROW_C26_ZERO`, `DEV_CORR_TELESCOPE`, `DEV_LOW1..3`,
`DEV_SC_BOUND1..3`, and the fixed 4-case short dispatch in `emit.rs`).

The appended XCII.609 block (identical in
`research/dev-corpus/mod/dev_moduli_mod.ml` and the raw `MODULI_EXT` literal
of `tools/dev_corpus_mod.py`) parameterises the same construction by the limb
count `L` and the result-register list `regs`:

- **Generic term layer:** `dvg_read64`, `dvg_read_cf`, `dvg_wadd`, `dvg_wsub`,
  `dvg_word_bitval`, `dvg_mem64`, plus generic weighted-sum and degree/`E`
  constants (`dvg_E_term L = 2^(64L)`, `dvg_N_term L = 2^(64L)-1`,
  `dvg_weighted`). No concrete state/sum/carry numeral is written into the
  generic derivations; all state indices are computed as
  `c(j) = L+5+j`, mask `= 2L+5`, `r(j) = 2L+8+j`, head `= 3L+10`,
  body stages `a0 = L+3`, `b0 = 2L+4`, `c0 = 3L+4`, `d0 = 4L+7`, final body
  state `= 5L+7`.
- **Generic verified lemmas** (all loaded lemmas have no hypotheses; the
  probe checked `hyp=0` for each width):
  `dvg_bignum_num_rule L`, `dvg_bignum_bound_rule L` / `dvg_bignum_bound_at L`,
  `dvg_highdigits_rule L`, `dvg_p1_id_rule L`, `dvg_word_sub_rule L` /
  `dvg_val_sub_rule L`, `dvg_head_branch_rule L wb hd`,
  `dvg_idx0_lt L`, `dvg_idxj_lt L`, `dvg_i_lt_k L`, `dvg_i1_lt_b L`,
  `dvg_k4_div_rule L`, `dvg_pow2_rules L`, `dvg_bexp_L_rule L`,
  `dvg_bexp_rules L`, `dvg_B_lt_E`, `dvg_one_lt_E`, `dvg_one_le_E`,
  `dvg_N_pos`, `dvg_N_eq_EM1`, `dvg_L_pos`, `dvg_L_lt_64`.
- **Weighted-carry chains over arbitrary L:**
  `dvg_carry_tel_n B n eqs` instantiates the proved
  `dev_weighted_carry_chain` and rewrites `B^2..B^n` with `dvg_bexp_rules n`.
  Stage A, stage B, add-one stage C and the restore borrow chain are each
  built as an L-equation telescope rather than the fixed 4-limb
  `DEV_*_4`/`DEV_CORR_TELESCOPE` lemmas. Terminal carry zero uses
  `DEV_CARRY_ZERO_BOUND`; the borrow zero uses `dvg_borrow_zero`; the final
  correction uses `dvg_corr_algebra` with `DEV_MASK_VAL`, `DEV_MASK_ADD`,
  `DEV_MASK_LE1`, `DEV_MASK_LE_F2`, `DEV_FIN_LT`, `DEV_FIN_MOD` (all symbolic
  in `B,E,F1,F2,c`).
- **Generic header `/` init `/` k = L:** `dvg_header_core L regs asms`
  (`dvg_t_eq`, weighted add/restore telescopes, correction, `dvg_ndef_for_goal`
  checks `B^L - 1`), `dvg_initial_relation L`, `dvg_digit_bigdigit L`,
  `dvg_init_elem_eq L regs`, `dvg_init_bignum_goal L regs`,
  `dvg_k4_goal L regs`, wrapped as `dvg_init_bignum_tac L regs` and
  `dvg_k4_tac L regs`.
- **Generic short path:** `dvg_low_rule kv`, `dvg_sc_bound_rule L kv`,
  `dvg_zero_mod_rule L`, `dvg_short_digit L`, `dvg_short_tactic L kv`,
  wrapped as `dvg_short_tac L kv`, using the same proved low-digit and
  `DEV_K0_N0` facts for every `kv < L` and the modulus `B^L - 1`.
- **Generic preservation:** `dvg_pres_stage1 L regs asms goal`. It mirrors the
  XCII.608 preservation proof without concrete indices:
  - digit-pointer normalisation via `DEV_VAL_WORD_EQ_64`,
    `DEV_WORD_LOAD_PTR`, `BIGDIGIT_BIGNUM_FROM_MEMORY`,
    `dvg_i_lt_k L`;
  - stage A word equations for `a0..a_last` and `val` rewrites for
    `cf` equations; stage B word equations `b0..b_last` and CF/carry chain
    `k_0..k_{L-2}` with `DEV_SUM_BITVAL_BOUND`,
    `BITVAL_LE_DIV`; split carry equations via `dev_split_word_eq`
    (`DEV_WORDADD_SPLIT`) and an L-term fold-2 telescope;
  - terminal fold-2 carry zero via `dvg_carry_tel_n` +
    `DEV_TERMINAL_BOUND` + `DEV_CARRY_ZERO_BOUND`;
  - add-one stage C via `dev_cancel_add` and L-step chain, mask facts via
    `DEV_MASK_VAL`/`DEV_MASK_ADD`, restore telescope via `dvg_carry_tel_n`,
    last borrow zero via `dvg_borrow_zero`, correction via
    `dvg_corr_algebra`, final `<`/mod facts via `DEV_FIN_LT`/`DEV_FIN_MOD`;
  - digit recurrence via `DEV_DIGIT_RECURRENCE` with `C = 1`,
    `dvg_bexp_L_rule L`, `SYM (dvg_N_eq_EM1 L)`, and the
    `DEV_P1_ID`/`dvg_p1_id_rule L` rotation identity; high-digit transport
    via `DEV_HIGHDIGIT_STEP` / `DEV_HIGHDIGIT_MOD`;
  - final goal limbs matched per limb by deriving `sum_s(d0+j) = g_j` from
    the live restore/read context (no fixed limb positions), then rewriting
    the generic `dvg_bignum_num_rule L` theorem.
  No monolithic `ARITH_TAC`/`REAL_ARITH`/`MESON_TAC` is applied to an expanded
  goal; small isolated arithmetic facts inside the proved helper lemmas are
  the same kind used by XCII.607/608.
- **Emitter (`src/tools/emit.rs`, `varlen_mod_x86_tactic`):**
  - all simulator keep lists are built from `plan.result_regs` plus the
    required temporaries (`init`: `RBP,RSI,RCX,RDI`; body:
    `R15,RBP,RSI`; `k=L`/init share; short: `RDI,RCX,RSI`; exit: `RDI`);
  - the loop-head guard target offset is read from the decoded branch
    (`branch_target_index`) rather than hard-coded 250/96, and the generic
    theorem/tactics are invoked as
    `(dvg_head_branch_rule L wb hd)`, `(dvg_word_sub_rule L)`,
    `(dvg_init_bignum_tac L [regs])`, `(dvg_pres_stage1_tac L [regs])`,
    `(dvg_k4_tac L [regs])`, `(dvg_short_tac L kv)`;
  - expanded-goal power rewrites use `REWRITE_TAC(dvg_pow2_rules L)` and the
    exit/k4 bignum equality uses `GSYM (dvg_bignum_num_rule L)`;
  - the `k < limbs` dispatch is generated for every `kv` in
    `0..L-1`, with step counts from `varlen_short_steps(limbs, kv)`.
- **Regression guard:** `varlen_short_steps` is a top-level Rust function and
  `varlen_generic_tests::short_path_step_counts_cover_generalised_widths`
  asserts the L = 4 counts `[13, 17, 21, 24]` (unchanged from XCII.608) and
  the computed L = 6 and L = 8 counts. A byte-for-byte emitted-tactic test was
  not added because the arithmetic derivations live in the loaded OCaml
  helper functions parameterised by `L`/register list rather than being
  emitted as OCaml text; the three kernel captures are the end-to-end check.
- **Generator sync:** the new block was appended to both
  `research/dev-corpus/mod/dev_moduli_mod.ml` and `tools/dev_corpus_mod.py`'s
  `MODULI_EXT`; byte-identity verified below.

## 2. Resource record

Observed before the release build:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          30          60           0          36          95
Swap:            125           7         118
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme0n1p1  1.3T  1.2T   73G  95% /mnt/1tb_kingston
```

Observed after the final captures/tests:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          24          69           0          32         100
Swap:            125          14         110
$ df -h /mnt/1tb_kingston/Tekmerion | tail -1
/dev/nvme0n1p1  1.3T  1.2T   73G  95% /mnt/1tb_kingston
```

All builds, module compiles, captures, and tests ran through `tools/cap.sh`,
one kernel capture at a time. No cap fired; no timeout occurred (cap lines are
quoted with the commands below).

## 3. Build and generator identity

```text
$ tools/cap.sh 12G -- cargo build --release --offline 2>&1 | tail -20
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 07s
cap.sh: group=860983 rc=0 sampled_group_peak_rss_kb=3709048 max_process_vmhwm_kb=2162264
$ sha256sum target/release/emit_x86 research/dev-corpus/mod/dev_moduli_mod.ml
60c74b2dd12cd6495cae8aaa0f79a606aa05ce6bddbef7b7bae321a71854a10f  target/release/emit_x86
c1926fb60f3d63e5bdc527ba4b8dff07ada78018bb241659e0f8cd8609c51ff5  research/dev-corpus/mod/dev_moduli_mod.ml
$ python3 -c "import sys, tools.dev_corpus_mod as m; from pathlib import Path; rendered = m.render_moduli([m.modulus_constants(n,C) for n in m.WIDTHS for C in m.C_VARIANTS]); disk = Path('research/dev-corpus/mod/dev_moduli_mod.ml').read_text(); print('byte_identical=', rendered == disk, 'rendered_len=', len(rendered), 'disk_len=', len(disk))"
byte_identical= True rendered_len= 143762 disk_len= 143762
```

The helper library used by the captures was rebuilt from the checked
`research/dev-corpus/mod/dev_moduli_mod.ml` into `.bench/xcii609/gen`; the
capture manifest in the logs records
`helper_library=.../dev_moduli_mod.ml sha256=c1926fb60f3d63e5bdc527ba4b8dff07ada78018bb241659e0f8cd8609c51ff5`.

## 4. Eval: emit and capped kernel captures

Emit commands and verbatim outputs:

```text
$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii609/out/c1n4.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=4 chain=[9, 10, 11, 12] flag=12 mask=13 restore=[16, 17, 18, 19] head=22 test=49 tail=49 counter=RSI result=["R8", "R9", "R10", "R11"] input=RCX
wrote .bench/xcii609/out/c1n4.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT entry=10 last=72 neg=false accumulate=[3, 9, 10, 11, 12, 16, 17, 18, 19, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 44, 45, 46, 47] bytes=28943

$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n6.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n6.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii609/out/c1n6.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=6 chain=[11, 12, 13, 14, 15, 16] flag=16 mask=17 restore=[20, 21, 22, 23, 24, 25] head=28 test=65 tail=65 counter=RSI result=["R8", "R9", "R10", "R11", "RBX", "R12"] input=RCX
wrote .bench/xcii609/out/c1n6.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT entry=10 last=100 neg=false accumulate=[3, 11, 12, 13, 14, 15, 16, 20, 21, 22, 23, 24, 25, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 58, 59, 60, 61, 62, 63] bytes=47985

$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n8.o --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n8.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii609/out/c1n8.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=8 chain=[13, 14, 15, 16, 17, 18, 19, 20] flag=20 mask=21 restore=[24, 25, 26, 27, 28, 29, 30, 31] head=34 test=81 tail=81 counter=RSI result=["R8", "R9", "R10", "R11", "RBX", "R12", "R13", "R14"] input=RCX
wrote .bench/xcii609/out/c1n8.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT entry=10 last=128 neg=false accumulate=[3, 13, 14, 15, 16, 17, 18, 19, 20, 24, 25, 26, 27, 28, 29, 30, 31, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 72, 73, 74, 75, 76, 77, 78, 79] bytes=74906

$ sha256sum .bench/xcii609/out/c1n4.answer .bench/xcii609/out/c1n6.answer .bench/xcii609/out/c1n8.answer
71a6504282595c650165e7ebe5bc424aa272d5f1b63d2ed593de4d5e18cd1a8b  .bench/xcii609/out/c1n4.answer
fdf1446f05e22166c7cf40d6c09c10101a5d4be8633bdfcb6eb4e7806014c0e7  .bench/xcii609/out/c1n6.answer
d8c5c6a84a9c3149ca9e82f570df28d2c49d4ef484361697c3fd6ae3b6a105f2  .bench/xcii609/out/c1n8.answer
```

Capture commands and verbatim verdict/diagnostic lines (full logs are
`.bench/xcii609/final-c1n4.log`, `.bench/xcii609/final-c1n6.log`,
`.bench/xcii609/final-c1n8.log`; all three logs contain an empty
`===RESIDUAL===` and `===CLOSED===`):

```text
$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt --library-dir .bench/xcii609/gen --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii598/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o --answer .bench/xcii609/out/c1n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii609/final-c1n4 --cap 3G --timeout 900
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37
cap.sh: group=836218 rc=0 sampled_group_peak_rss_kb=385868 max_process_vmhwm_kb=385868
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 answer_sha256=71a6504282595c650165e7ebe5bc424aa272d5f1b63d2ed593de4d5e18cd1a8b object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0

$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n6.BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n6.txt --library-dir .bench/xcii609/gen --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii598/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n6.o --answer .bench/xcii609/out/c1n6.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii609/final-c1n6 --cap 3G --timeout 900
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
SHORT4_CLOSED
SHORT5_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT conclusion_sha256=0ed346101cccce947981c20ad9a3be00a2e3bcfd41d5a66ef67bb7f1ac7c7b6b hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0d1c2d08db4158baf28823e5dece4b2a9ba683909a3f0eeef4c7284838b56407
cap.sh: group=838182 rc=0 sampled_group_peak_rss_kb=523228 max_process_vmhwm_kb=523228
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT conclusion_sha256=0ed346101cccce947981c20ad9a3be00a2e3bcfd41d5a66ef67bb7f1ac7c7b6b answer_sha256=fdf1446f05e22166c7cf40d6c09c10101a5d4be8633bdfcb6eb4e7806014c0e7 object_sha256=0d1c2d08db4158baf28823e5dece4b2a9ba683909a3f0eeef4c7284838b56407 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c1_n6.BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0

$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n8.BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n8.txt --library-dir .bench/xcii609/gen --extra-module x25_bridge --extra-module dev_moduli_mod --sealed-manifest .bench/xcii598/x86-mod-manifest.json --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n8.o --answer .bench/xcii609/out/c1n8.answer --exec-ctor X86_MK_CORE_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii609/final-c1n8 --cap 3G --timeout 900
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
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT conclusion_sha256=918ebc01830413249a5b16b8f85fd62408020674fd0ebc1b382785fe4325f0c1 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9da5c8e79d7992c8732954d64a6c6fabb5d8e5c6d032a0afa4eca5a16fc4e7b1
cap.sh: group=842963 rc=0 sampled_group_peak_rss_kb=760316 max_process_vmhwm_kb=760316
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT conclusion_sha256=918ebc01830413249a5b16b8f85fd62408020674fd0ebc1b382785fe4325f0c1 answer_sha256=d8c5c6a84a9c3149ca9e82f570df28d2c49d4ef484361697c3fd6ae3b6a105f2 object_sha256=9da5c8e79d7992c8732954d64a6c6fabb5d8e5c6d032a0afa4eca5a16fc4e7b1 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c1_n8.BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

## 5. Tests and receipt lint

Required full test command tail (the one failure is the known pre-existing
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`;
no new failure appeared):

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
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=3bce262557855219099a4b60ef17909ca6203d49a6d2ed1aac23e506ab15590e
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=60c74b2dd12cd6495cae8aaa0f79a606aa05ce6bddbef7b7bae321a71854a10f
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.60s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=863729 rc=101 sampled_group_peak_rss_kb=8844512 max_process_vmhwm_kb=5455476
```

Library suite (includes the new `varlen_generic_tests` regression guard; all
passed):

```text
$ tools/cap.sh 12G -- cargo test --offline --lib 2>&1 | tail -30
test tools::verdict::tests::a_name_only_marker_is_not_a_structured_verdict ... ok
test tools::residual::tests::direction_is_read_from_the_body_not_a_branch ... ok
test tools::verdict::tests::a_recorded_answer_digest_that_differs_from_the_file_is_refused ... ok
test tools::verdict::tests::a_tactic_exception_is_rejected_even_with_a_verdict ... ok
test tools::verdict::tests::a_verdict_for_a_different_theorem_is_refused ... ok
test tools::verdict::tests::a_verdict_binding_the_three_identities_is_accepted ... ok
test tools::verdict::tests::a_verdict_with_a_caller_supplied_object_digest_is_refused ... ok
test tools::verdict::tests::a_verdict_with_free_variables_is_refused ... ok
test tools::verdict::tests::a_verdict_with_a_different_conclusion_hash_is_refused ... ok
test tools::verdict::tests::a_verdict_without_an_axiom_mask_is_refused ... ok
test tools::verdict::tests::a_verdict_with_hypotheses_is_refused ... ok
test tools::verdict::tests::a_verdict_without_the_object_identity_is_not_checked ... ok
test tools::verdict::tests::diagnostic_and_verdict_are_different_types ... ok
test tools::verdict::tests::prose_only_with_zero_exit_is_rejected ... ok
test tools::verdict::tests::prose_only_with_nonzero_exit_is_rejected ... ok
test tools::dropin::tests::json_writer_emits_a_parseable_stamp_record ... ok
test tools::dropin::tests::measure_json_records_label_tree_and_shares_the_task_shape ... ok
test tools::config::tests::declared_test_vars_match_the_recorder ... ok
test tools::dropin::tests::json_writer_shape_on_two_results ... ok
test tools::proof_object::tests::g1_6_finalize_buffers_one_payload_not_the_object ... ok
test tools::proof_object::tests::frontier_releases_theorems_on_their_last_consumer ... ok
test tools::arith_derive::linear_certificate::tests::the_montmul_product_reduction_telescope_is_an_integer_certificate ... ok
test tools::config::tests::declared_binary_vars_match_the_source ... ok
test tools::proof_object::tests::alpha_eq_oracle_generated_corpus ... ok
test tools::emit::backend_tests::the_madd_query_declares_the_trimmed_code_span ... ok
test tools::emit::backend_tests::the_default_madd_answer_is_byte_identical_without_the_baseline_flag ... ok

test result: ok. 1001 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s

cap.sh: group=875493 rc=0 sampled_group_peak_rss_kb=128492 max_process_vmhwm_kb=127648
```

Receipt lint (run after this receipt was written):

```text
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

## 6. Files changed

Tracked working-tree changes (scratch under `.bench/xcii609/**` is git-ignored
and not listed):

- `research/dev-corpus/mod/dev_moduli_mod.ml` — appended the XCII.609
  width-generic helper block (also synced into `tools/dev_corpus_mod.py`).
- `tools/dev_corpus_mod.py` — `MODULI_EXT` now includes the same block;
  `render_moduli` remains byte-identical to the module on disk.
- `src/tools/emit.rs` — generic result-register keep lists, decoded head
  branch target, `dvg_*` parameterised calls, generic power/bignum rewrites,
  `L`-case short dispatch, `varlen_short_steps` plus its unit test.
- `research/receipts/xcii609-varlen-generic.md` — this receipt (new).

At the tree check before writing this receipt:

```text
$ git --no-optional-locks status --short
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M src/tools/emit.rs
 M tools/dev_corpus_mod.py
$ git --no-pager diff --stat
 research/dev-corpus/mod/dev_moduli_mod.ml | 1413 +++++++++++++++++++++++++++++++++++++++++++++++++
 src/tools/emit.rs                         |  164 ++++--
 tools/dev_corpus_mod.py                   | 1413 +++++++++++++++++++++++++++++++++++++++++++++++++
 3 files changed, 2946 insertions(+), 44 deletions(-)
```

No benchmark target, `research/axis-a/**`, coverage ledger (`272/898`), or
published claim was touched; no sealed benchmark claim is made.

## 7. Unverified / not reached

- **`c3_*` correction-constant rows (`C = 3`) were NOT reached and were not
  captured or sealed.**
  Their emitted route still selects the digit-serial class, but the C = 3
  bodies differ materially from C = 1: the initial chain adds and masks by
  `3` (`add r8,3` / `and rbp,3`), the body contains `mov rax,r15; mov rdx,3;
  mul rdx` and `mov rax,rbp; imul rax,rax,3` plus extra result-register
  carries, shifting the body state numbering, and the correction algebra uses
  `B^L - 3` with `C = 3` mask/restore/final-bound facts. The XCII.609 helper
  checks (`dvg_check_c1_modulus`, `dvg_ndef_for_goal`) explicitly accept only
  `n = B^L - 1`, and the preservation/header derivations use `C = 1` stage
  equations (`+1` add-one stage and `DEV_FIN_LT`/`DEV_FIN_MOD` instantiated
  with `C = 1`). Generalising those to arbitrary odd `C` (plus the
  multiply/imul body stages and state map) is remaining work; no residual
  capture for `c3_n4`/`c3_n6`/`c3_n8` was taken in this task. An emit-only
  check for `c3_n4` showed the route recognised
  `limbs=4 ... head=22 test=54 tail=54` but was not used for any claim.
- The kernel captures and emitted answers live under `.bench/xcii609/**`
  (git-ignored); only the helper module, generator, emitter changes, test, and
  this receipt are in the working tree. The final capture workdirs/logs are
  `.bench/xcii609/final-c1n{4,6,8}.{log}` and `.bench/xcii609/out/c1n{4,6,8}.answer`.
- A byte-for-byte Rust test of the L = 4 emitted tactic string was not added:
  the tactic text only calls OCaml helper tactics parameterised by
  `L`/registers, while the arithmetic derivations are evaluated inside the
  loaded `dev_moduli_mod` module. The added `varlen_short_steps` unit test and
  the three kernel captures are the regression guards.
- No cap fired and no timeout was hit; all cap lines are quoted above. The
  only test failure observed is the pre-existing
  `evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`.
