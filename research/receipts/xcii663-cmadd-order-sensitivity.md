# XCII.663 — reducing order sensitivity in the `x86.bignum_cmadd` emitter route (P0, T11.107.2)

**Date:** 2026-12-16
**Branch:** `staging` at commit `62f099ec7692d26d0ac1c726d91fa615b1d4da02` (abbreviated `62f099e`). No commit, push, tag or branch switch was performed; the orchestrator owns git.
**Experiment:** XCII.663 (T11.107.2 order sensitivity follow-up to XCII.655/661/662).
**Emitter used for the final answers:** `target/debug/emit_x86` (debug build from the current source tree; the frozen release engine in `research/sealed/frozen.json` was not rebuilt), sha256 `f93ef8d7b6accf13d6f1fc8bc2a538f007f52952187a1438889f1a578ada29af`, 116,749,960 bytes. Rebuilt with `tools/cap.sh --timeout 1200 12G -- cargo build --offline` (`.bench/xcii663/logs/build_final.log`, rc=0).

**Outcome up front.** The original answer is byte-identical: sha256 `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`, 249,701 bytes, `cmp` identical to `research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed`. All **18/18** variants of the XCII.655 held-out mutation population now produce a sealed kernel verdict bound to the variant object: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT … hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=<variant object>`. Pass rates per operator move from XCII.655's **2/18** (schedule-reordering 001 and 011 checked) to **18/18** under the XCII.663 emitter: register permutation **5/5**, schedule reordering **12/12**, instruction substitution **1/1**. Admission refusals remain expected and are recorded separately (the adjudicator pins the original object/statement): 13 `ObjectMismatch` (register 000 and all 12 schedule-reordering variants) and 5 `ConclusionMismatch` (register 001–004 and substitution 000). No coverage, synthesis, or independence claim is made; this is development-corpus mutation robustness only.

Every number below is derived from a command output, a file in `.bench/xcii663/`, or a cited historical receipt. Scratch and logs live under the git-ignored `.bench/xcii663/`.

## 0. Resource record

Before the work (initial check at task dispatch):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          29          88           0           8          95
Swap:            125          83          42
Filesystem     1G-blocks  Used Available Use% Mounted on
/dev/nvme0n1p1     1329G 1110G      152G  88% /mnt/1tb_kingston
```

After the work (`.bench/xcii663/` logs; `date -u`, `free -g`, `df -BG /mnt/1tb_kingston/Tekmerion` at 2026-12-16 00:08:53 UTC):

```text
Wed 16 Dec 00:08:53 UTC 2026
               total        used        free      shared  buff/cache   available
Mem:             125          31          90           0           4          93
Swap:            125          84          41
Filesystem     1G-blocks  Used Available Use% Mounted on
/dev/nvme0n1p1     1329G 1110G      152G  89% /mnt/1tb_kingston
```

Gate: available RAM was at least 93 GiB throughout (>= 3 × 12 GiB = 36 GiB); disk free remained 152 GB (>= 3 GB). Every build, test, emitter run, and kernel check was wrapped by `tools/cap.sh --timeout … 12G` with `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii663/sessions.jsonl`; kernel checks ran sequentially one at a time. No cap fired and no timeout occurred. Ledger at the time of writing: 185 capped sessions; `python3 tools/session_budget.py --check --ledger .bench/xcii663/sessions.jsonl` reports `kernel_sessions=185 elapsed_s=11740.145 max_session_s=195.692 nonzero_rc=45` (the 45 non-zero exits are expected admission-refusal `sealed_capture.sh` exits and earlier probe/failed-variant exits during development; every inner kernel process exited rc=0).

## 1. Root-cause diagnosis and fixes

### 1.1 Schedule reordering failures

The 12 schedule variants move single instructions inside the principal preamble or principal loop body (XCII.655 §3.2). The failures were not mathematical: they were hard-coded simulation-state names/checkpoints in `tools/cmadd_tactic_template.ml` (the tactic assumed the instruction at the original position produced the needed equation at the original state name), plus two order-dependent tactic behaviors (M1 ZF assertion and PINIT rewrite explosion). Under the current template, all state names are expanded from the decoded instruction-order roles computed by `cmadd_order_roles`; unsupported orders fail closed.

| variant | XCII.655 residual (verbatim from `.bench/xcii655/logs/kernel_sched_*.log`) | root cause | fix |
|---:|---|---|---|
| 000 | `CMADD_PRES_FAIL: Failure("EQ_MISS")`, `EQ_MISS: read R11 s10 = read RDX s7` | body `mov h,rdx` moved after `inc`/`dec`; template fixed `s10`/`s7` state names | body roles from `cmadd_order_roles`; `BODY_MOVH_IN`/`BODY_STORE_IN`/`BODY_STORE_OUT`; preservation block uses decoded states |
| 001 | checked (`ObjectMismatch`) | — | unchanged; still checked |
| 002 | `CMADD_M1_R0_FAIL: Failure("RCXASSERT")` (pre-order-fix template additionally left `M1` ZF `EQT_ELIM` / `val (word 0) = 0`) | `dec rcx` moved from step 13 to step 12: pre-dec RCX checkpoint and ZF assertion at `q13` were fixed; M1 ZF proof used the dec defining iff rewritten at `s0` | `PRE_DEC_Q` = `q11`; `M1_DEC_STATE` = `q12`; canonical M1 ZF rewrite list expanded with `VAL_WORD_0; WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_1` only for noncanonical dec position |
| 003 | `EQ_MISS: read RAX s3 = …` (pre-order-fix `ACCEPT_TAC`) | `mov rax` and `sbb` swapped: body load output state changed from `s3` to `s2`, but `rax3` was anchored at the load-output state instead of the mul-input state | `rax3` uses `BODY_MUL_IN` (`s3`), memory read at `BODY_SRC_X` (`s1` for the swapped body); propagates through the non-modifying `sbb` |
| 004 | `CMADD_PINIT_FAIL: Stack overflow` | preamble `mov i`/`add` moved; `ASM_REWRITE_TAC[]` over ~1,080 propagated state equalities diverges; pre-add destination read canonicalises to the fixed step-10 boundary | `PINIT_FINAL_REWRITE`: canonical `ASM_REWRITE_TAC[]`, noncanonical context-preserving filtered rewrite of final-state/labeled facts only; `PRE_ADD_Q` fixed at boundary `q9` (`PRE_ADD_S = s9`) |
| 005 | `CMADD_PRES_FAIL: Failure("EQ_MISS")`, `EQ_MISS: read R11 s10 = read RDX s7` | body `mov h,rdx` moved before `dec` (step 9) | `BODY_MOVH_IN` and decoded body checkpoints |
| 006 | `CMADD_PRES_FAIL: Failure("MATCH_MP_TAC: No match")` | store moved before `mov h` (steps 7/8 swapped) | `BODY_STORE_IN/OUT` and `BODY_MOVH_IN` from decoded body positions |
| 007 | `CLOSE_FAIL_ARITH: Failure("ARITH_RULE …")` (source-x states hard-coded at `s7`/`s9`/`s11`/`s14`) | preamble `mov h`/`mov i`/`add` reordered; fixed source-x and pre-add states | `SRC_X_Q/S`, `PRE_ADD_Q/S`, `PINIT_FINAL_REWRITE`; decoded states appear in the closure |
| 008 | `CMADD_M1_R0_FAIL: Failure("RCXASSERT")` | `dec rcx` moved from step 13 to step 11 | `PRE_DEC_Q` = `q10`, `M1_DEC_STATE` = `q11`, M1 ZF eval rewrite list for noncanonical dec |
| 009 | `ASM_EXACT_MISS: read (memory :> bytes64 (word z)) s0 = …` | preamble `load rax` moved before `mov r9`; source-x state hard-coded at `q7`/`s7` | `SRC_X_Q`/`SRC_X_S` from `preamble_load_rax - 1` (`q6`/`s6`) |
| 010 | `CMADD_PINIT_FAIL: Stack overflow` | preamble `mov h`/`add` reordered (same as 004) | filtered `PINIT_FINAL_REWRITE` and decoded pre-add boundary |
| 011 | checked (`ObjectMismatch`) | — | unchanged; still checked |

### 1.2 Instruction substitution (`xor r11,r11` -> `mov r11,0`)

XCII.655's log `.bench/xcii655/logs/kernel_subst_000.log` shows `CMADD_M1_R0/R1/R2_FAIL: Failure("tryfind")` and `CMADD_PRES_FAIL: Failure("tryfind")`. That log predates the XCII.661/662 register-role and span-bound placeholders: the frozen XCII.655 template still had literal `R10`/`R11`/`RBX` and literal `127`/`117`/`78`/`128` tokens, so the substitution variant's shorter 131-byte layout and fixed-name facts were missing at those checkpoints. The zeroing instruction itself is not matched syntactically by the template: x86 simulation steps the decoded instruction semantics from the object. `cmadd_order_roles` now classifies the preamble zeroing role `ZeroH` in both decoded forms:

- `xor h,h` (original: `original_steps[4].mnemonic == "xor"`), and
- `mov h,0` / `movq h,0` with a zero immediate (`sub_steps[4].mnemonic == "mov"`).

The substitution variant decodes to the canonical order roles and emits the same answer bytes as before the order work (`97c2a1dea2cacf4b6717349548e73c2dafc4319f1622e1d84f86bdcd0aa441a2`, 250,286 B), with the span-127 helper; its sealed kernel run is `status=checked … conclusion_sha256=1e8937f3… object_sha256=49998f56…` and admission refuses it as the expected `ConclusionMismatch` (expected original conclusion `ee62603c…`).

### 1.3 Decoded-order pass and fail-closed rules (`src/tools/arith_derive/cmadd.rs`)

`cmadd_order_roles` decodes the two phases' step streams and returns a `CmaddOrderRoles` with 16 positions (6 preamble movable roles, preamble dec, and 10 body roles; the fixed guard prefix and suffix branch are checked). Fail-closed checks (each returns `Err`):

- architecture must be x86; register roles must validate (no empty, non-canonical, fixed-ABI, or colliding roles);
- exactly two decoded phases; first decoded step is the entry `push` at address 0; principal `head_step == 15` (14 preamble steps before the loop head); body length exactly 10;
- preamble roles must equal the fixed guard prefix `[cmp, cmovb, sub RDI,RCX, ZeroH, test, branch]` (steps 1–6), then exactly the seven movable roles `{mov r9,rdx; load rax,[mem]; mul; add [mem],rax; mov h,rdx; mov i,imm; dec counter}` in steps 7–13, and a `branch` at step 14;
- `load rax < mul`, `mul < add`, `mul < mov_h`, `add_mem >= 10` (the fixed memory-preservation checkpoint), and after `dec` only `branch`/`mov_h`/`mov_i` may follow;
- body roles must each appear exactly once and satisfy `adc < sbb`, `load < mul`, `mul < sub`, `sbb < sub`, `sub < add`, `add < store`, `sub < mov_h`, `add < mov_h`, `inc < dec`, and after `dec` only `mov_h` may follow;
- any instruction outside the role catalog or a duplicated/missing role is refused.

The route emitter (`src/tools/emit.rs` `cmadd_principal_answer_tactic`) calls `cmadd_order_roles(arch, plan, steps, &registers)?` before expansion, so an unsupported order refuses emission instead of emitting a mismatched tactic.

### 1.4 Header changes, placeholders, and byte-identity

`tools/cmadd_tactic_template.ml` remains 3,567 lines (line numbers used by the construction record unchanged). Its state-name tokens were parameterised by placeholders (earlier and this session), all expanded by `cmadd_route_tactic_from_repo`:

| placeholder | original expansion | noncanonical role |
|---|---|---|
| `@@CMADD_M1_DEC_STATE@@` | `q13` | `q{preamble_dec_counter}` (e.g. `q12`, `q11`) |
| `@@CMADD_M1_ZF_SIM@@` | empty string → `ASM_REWRITE_TAC[]` | `VAL_WORD_0; WORD_SUB_REFL; WORD_ZX_1; VAL_WORD_1` |
| `@@CMADD_PINIT_FINAL_REWRITE@@` | `ASM_REWRITE_TAC[]` | filtered rule function (final-state/labeled facts only, context preserved) |
| `@@CMADD_SRC_X_Q@@` | `q7` | `q{preamble_load_rax - 1}` |
| `@@CMADD_PRE_ADD_Q@@` | `q9` | fixed `q9` (HOL canonical pre-add destination-read boundary; original add is step 10) |
| `@@CMADD_PRE_DEC_Q@@` | `q12` | `q{preamble_dec_counter - 1}` |
| `@@CMADD_SRC_X_S@@` | `s7` | `s{preamble_load_rax - 1}` |
| `@@CMADD_PRE_ADD_S@@` | `s9` | fixed `s9` |
| `@@CMADD_BODY_SRC_X@@` | `s2` | `s{body_load_rax - 1}` |
| `@@CMADD_BODY_MUL_IN@@` | `s3` | `s{body_mul - 1}` (also used for `rax3`; the old `BODY_SRC_X_OUT` placeholder was removed) |
| `@@CMADD_BODY_SUB_IN@@` | `s4` | `s{body_sub_rdx - 1}` |
| `@@CMADD_BODY_ADD_IN@@` | `s5` | `s{body_add_rax_h - 1}` |
| `@@CMADD_BODY_STORE_IN@@` | `s6` | `s{body_store - 1}` |
| `@@CMADD_BODY_STORE_OUT@@` | `s7` | `s{body_store}` |
| `@@CMADD_BODY_MOVH_IN@@` | `s7` | `s{body_mov_h - 1}` |

For the original object every placeholder expands to the exact literal token the template previously carried; the canonical PINIT and M1 rewrite expansions are the original `ASM_REWRITE_TAC[]`; the `rax3` line expands to `read RAX s3 = … s2` as before. The ZF assertion still steps `"q13"` and `"s0"` (the stepping-name strings are unchanged); only the state variable consulted for the dec ZF iff follows the decoded dec position. Therefore the original answer is byte-identical, verified repeatedly after each edit and finally:

```text
$ sha256sum .bench/xcii663/ans/final_original.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii663/ans/final_original.answer
$ wc -c .bench/xcii663/ans/final_original.answer
249701 .bench/xcii663/ans/final_original.answer
$ cmp .bench/xcii663/ans/final_original.answer research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/answer.fed && echo CMP_OK
CMP_OK
```

Template and source hashes/sizes:
- `tools/cmadd_tactic_template.ml`: before (XCII.662) `ff4ea0139c6b73d2ded2bd03f8f672fcae6eaf4cba033dfd4f098173516620e1`, 242,519 B; after `8db363ad91a628b1eebb4d00f0db9ed628624b506daf25702c24f15888982d6e`, 248,252 B, 3,567 lines.
- `src/tools/arith_derive/cmadd.rs`: after `98e331309db50c4b459895a683faf98f9178ef69ed2c3a2154e3681598f004af`, 47,993 B.
- No changes to `tools/cmadd_library_check.ml` or `tools/cmadd_m1_library_check.ml`; no new axioms or hypotheses; all library/route proofs remain kernel-checked with mask `1,2,3`.

## 2. Full 18-variant kernel results (final emitter, sequential sealed capture)

Commands used per variant (run sequentially, one HOL session at a time; `.bench/xcii663/run_variants.sh`):

```sh
tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement .bench/xcii655/query/<op>_<idx>.query \
  --library-dir .bench/xcii34/gen \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd_xcii655_<op>_<idx>.o \
  --answer .bench/xcii663/ans/final_<op>_<idx>.answer \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
  --workdir .bench/xcii663/sealed_final_<op>_<idx>
```

All 18 final answers were emitted with `target/debug/emit_x86` sha `f93ef8d7…`; logs are `.bench/xcii663/logs/final_kernel_<op>_<idx>.log`, sealed workdirs `.bench/xcii663/sealed_final_<op>_<idx>`. `===VERDICT===` lines below are verbatim from those logs; each verdict's `object_sha256` equals the variant object digest (bound to the variant object). Residuals are empty for all 18 (no `===RESIDUAL===` / no tactic failure). Admission classes are the expected identity refusals from the pinned original statement/object rows.

| variant | object sha256 (bound) | after answer sha256 / bytes | before (XCII.655) | after verdict (verbatim) | admission class |
|---|---|---|---|---|---|
| register_permutation 000 | `9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d` | `c2c53d2f4a0e44146f5823e1e3488aebda57a963bb9af080a6443023ad816841` / 249701 | residual-goals (`CMADD_M1_R0_FAIL: Failure("find")`; admission `MissingVerdict`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d` | `ObjectMismatch` |
| register_permutation 001 | `c58e0315c71e815f592a94fa0215901e11e0c001682a067ff6ef86cd512b20b6` | `0f8be7325c4a69779172ba54a89ca56fed63578a0a7abe65ff43613cdd32f57c` / 250286 | residual-goals (`CMADD_M1_R0_FAIL: Failure("tryfind")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c58e0315c71e815f592a94fa0215901e11e0c001682a067ff6ef86cd512b20b6` | `ConclusionMismatch` |
| register_permutation 002 | `edb074c2edace6cbfc431fba6ac54b8178dfa5ada8899c45ce36c0f67869bcab` | `73fc3c02ead308e6658dc7781858aa2df1fec154dfde80b8210aae99eb04863e` / 250286 | residual-goals (`CMADD_M1_R0_FAIL: Failure("tryfind")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=edb074c2edace6cbfc431fba6ac54b8178dfa5ada8899c45ce36c0f67869bcab` | `ConclusionMismatch` |
| register_permutation 003 | `37cbf45dd65653732983b87f36a027ddc9e41b409f0eccad0117ac7214a59f75` | `792dd46c22a88f8916079b63f08798fd89d32372d0717782d6cc50e90704c658` / 250286 | residual-goals (`CMADD_M1_R0_FAIL: Failure("tryfind")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=37cbf45dd65653732983b87f36a027ddc9e41b409f0eccad0117ac7214a59f75` | `ConclusionMismatch` |
| register_permutation 004 | `f1d4b44379913436c86beb9b8449cf26073b3fa45452d948ce1d3aa67e749815` | `eb5d8640a7c398aa4402e40e306352e52eaed11cdd5023bbaf3fd74633d8648d` / 250286 | residual-goals (`CMADD_M1_R0_FAIL: Failure("tryfind")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f1d4b44379913436c86beb9b8449cf26073b3fa45452d948ce1d3aa67e749815` | `ConclusionMismatch` |
| schedule_reordering 000 | `5b20d4ee1ced540f1496b9381dd7d634fc1b54e2bc6ad5f813e5b4697a3a042f` | `49477352599af57713de3c2073e742efc93dd6319fd2c504010c811bbe34a0df` / 249701 | residual-goals (`EQ_MISS: read R11 s10 = read RDX s7`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5b20d4ee1ced540f1496b9381dd7d634fc1b54e2bc6ad5f813e5b4697a3a042f` | `ObjectMismatch` |
| schedule_reordering 001 | `934a9a185395936ca5ed2e235ea1b0a794bc152bc50cc5a086e6c24e9321cc50` | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` / 249701 | checked (`ObjectMismatch`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=934a9a185395936ca5ed2e235ea1b0a794bc152bc50cc5a086e6c24e9321cc50` | `ObjectMismatch` |
| schedule_reordering 002 | `63cdb24c00ce3260b538875f0a8933197c9632bb2a6677fece055979cf2b9f01` | `9a8e300eb7ca669a58f330c3184e37f792c6b1d769b9dc2217d77f839402f052` / 250755 | residual-goals (`CMADD_M1_R0_FAIL: Failure("RCXASSERT")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=63cdb24c00ce3260b538875f0a8933197c9632bb2a6677fece055979cf2b9f01` | `ObjectMismatch` |
| schedule_reordering 003 | `6b677efd4bce43244bdbf27f6cbe188c7c965b9a851f8bedc2f1a89d8604821a` | `78257b15a8d83e75d4855fc89210f1b0d0942ff9cdac952d6c00f105daf6f3e8` / 249701 | residual-goals (`EQ_MISS: read RAX s3 = …`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=6b677efd4bce43244bdbf27f6cbe188c7c965b9a851f8bedc2f1a89d8604821a` | `ObjectMismatch` |
| schedule_reordering 004 | `b130b29b7b7528bf821cfcfd8cce10dcfc3e85b3fb5601d9fca89a96f8617d64` | `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb` / 250323 | residual-goals (`CMADD_PINIT_FAIL: Stack overflow`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b130b29b7b7528bf821cfcfd8cce10dcfc3e85b3fb5601d9fca89a96f8617d64` | `ObjectMismatch` |
| schedule_reordering 005 | `d301245bc97a8674dbc28d02e76f9ca7f1998debc87efab3842e60d673839b6e` | `3426f7dffd176f61adc6eaa44dc05ff9d10777d4854af5fc9d597b377ee0c74e` / 249701 | residual-goals (`EQ_MISS: read R11 s10 = read RDX s7`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d301245bc97a8674dbc28d02e76f9ca7f1998debc87efab3842e60d673839b6e` | `ObjectMismatch` |
| schedule_reordering 006 | `da8b3b807f215bcd7ce79632ff5867c768a7843cc1cbf49366f7bec088c92aa2` | `35592c7a0657bf1dd16f2436518e37844b18f78c0ae9d53d3190f1a7103a667c` / 249701 | residual-goals (`CMADD_PRES_FAIL: Failure("MATCH_MP_TAC: No match")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=da8b3b807f215bcd7ce79632ff5867c768a7843cc1cbf49366f7bec088c92aa2` | `ObjectMismatch` |
| schedule_reordering 007 | `a85d9146eacaa10d046fff0c1d7173beb8f6c4a2ab1481139c9fea59d1841d4f` | `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb` / 250323 | residual-goals (`CLOSE_FAIL_ARITH: Failure("ARITH_RULE …")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=a85d9146eacaa10d046fff0c1d7173beb8f6c4a2ab1481139c9fea59d1841d4f` | `ObjectMismatch` |
| schedule_reordering 008 | `33041e95f500058c433747c14e978a107a77de7d9a4af48bae1914bf5ae2d056` | `c9dd90c7a30d16716347a28218229c2cfc6e1209d36bcb81fd8568f0ed3a59b9` / 250755 | residual-goals (`CMADD_M1_R0_FAIL: Failure("RCXASSERT")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=33041e95f500058c433747c14e978a107a77de7d9a4af48bae1914bf5ae2d056` | `ObjectMismatch` |
| schedule_reordering 009 | `3c40545f1c602ab12a9086bc45c26bf301f7f1ffa80fc59475bef5e1c9019be6` | `013335ad804842ee4e56eda72f0d744f228dee8275f6c6768ce3628d573d7e01` / 250323 | residual-goals (`ASM_EXACT_MISS: read (memory :> bytes64 (word z)) s0 = …`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=3c40545f1c602ab12a9086bc45c26bf301f7f1ffa80fc59475bef5e1c9019be6` | `ObjectMismatch` |
| schedule_reordering 010 | `03775790faec7674f38aadea18d99e559a9c77792e134ac800c802b1d19d42db` | `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb` / 250323 | residual-goals (`CMADD_PINIT_FAIL: Stack overflow`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=03775790faec7674f38aadea18d99e559a9c77792e134ac800c802b1d19d42db` | `ObjectMismatch` |
| schedule_reordering 011 | `d13a7fe7796a3ef2f25047b7396224b915dd02e9b9c909069c85d8a78f645206` | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` / 249701 | checked (`ObjectMismatch`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d13a7fe7796a3ef2f25047b7396224b915dd02e9b9c909069c85d8a78f645206` | `ObjectMismatch` |
| instruction_substitution 000 | `49998f56365b2a4958a689ffd541090ab77b381333ec08339944f9dceed5e95a` | `97c2a1dea2cacf4b6717349548e73c2dafc4319f1622e1d84f86bdcd0aa441a2` / 250286 | residual-goals (`CMADD_M1_R0/R1/R2_FAIL: Failure("tryfind")`) | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=1e8937f310f7b45ca8701f1bdeb5bdf2bac3b36557c9e32018f0e7159f1c205b hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=49998f56365b2a4958a689ffd541090ab77b381333ec08339944f9dceed5e95a` | `ConclusionMismatch` |

Pass-rate summary:

| operator | XCII.655 before | final after | after checked/total | admission classes |
|---|---:|---:|---:|---|
| register_permutation | 0/5 | **5/5** | 100% | 1 `ObjectMismatch`, 4 `ConclusionMismatch` |
| schedule_reordering | 2/12 (001, 011) | **12/12** | 100% | 12 `ObjectMismatch` |
| instruction_substitution | 0/1 | **1/1** | 100% | 1 `ConclusionMismatch` |
| **overall** | **2/18** | **18/18** | 100% | 13 `ObjectMismatch`, 5 `ConclusionMismatch` |

Intermediate XCII.662 state (register/span fixes before this order work): register 5/5; schedule 2/12 (001, 011); the substitution `tryfind` was already an artifact of the pre-XCII.661/662 literal register/span template; under the XCII.663 emitter all 18 are checked. No variant was left unreached or failed; all 18 were run sequentially under the final emitter.

## 3. Tests and checks

All commands were run through `tools/cap.sh --timeout … 12G` with the ledger. Verbatim key outputs:

`cargo test --offline --test tools_arith_derive` (`.bench/xcii663/logs/test_arith3.log`):

```text
running 183 tests
...
test result: ok. 183 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.26s
cap.sh: group=872604 rc=0 sampled_group_peak_rss_kb=611184 max_process_vmhwm_kb=447768 elapsed_s=4.751
```

`cargo test --offline --test tools_emit` (`.bench/xcii663/logs/test_emit.log`):

```text
running 18 tests
...
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s
cap.sh: group=864867 rc=0 sampled_group_peak_rss_kb=289936 max_process_vmhwm_kb=282140 elapsed_s=86.092
```

`cargo test --offline --lib tools::emit` (`.bench/xcii663/logs/test_lib_emit.log`):

```text
running 249 tests
...
test result: ok. 249 passed; 0 failed; 0 ignored; 0 measured; 787 filtered out; finished in 0.41s
cap.sh: group=864715 rc=0 sampled_group_peak_rss_kb=4630912 max_process_vmhwm_kb=4753728 elapsed_s=79.059
```

`cargo clippy --offline --all-targets -- -D warnings` (`.bench/xcii663/logs/clippy2.log`):

```text
    Checking tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.55s
cap.sh: group=871742 rc=0 sampled_group_peak_rss_kb=351416 max_process_vmhwm_kb=272672 elapsed_s=0.599
```

Focused test added in `tests/tools_arith_derive.rs`: `xcii663_cmadd_order_roles_decode_zeroing_and_reordered_objects` — decodes the original, substitution and all 12 schedule objects with `disassemble`/`analyze_loop`/`cmadd_register_roles`/`cmadd_order_roles`, asserts every expected order map, asserts both `xor` and `mov` zeroing idioms decode to the same canonical roles, checks canonical vs reordered template expansions (`read ZF q13`/`q12`, `ASM_REWRITE_TAC[]` vs filtered/eval list, `rax3` at mul input), checks fail-closed refusals for an add-memory before step 10 and a body add-before-sub swap, and asserts the emitted original answer sha256 `316f7887…`/249,701 B. The existing live test also retains its sha/size assertions.

Construction record refreshed through the sanctioned scripted path (`.bench/xcii663/refresh_construction_record.py`; deterministic update of evidence digests, line references and the summary mention of decoded order roles; no hand-choice state/count changed):

```text
evidence_updated [('tools/cmadd_tactic_template.ml', 'ff4ea0139c6b73d2ded2bd03f8f672fcae6eaf4cba033dfd4f098173516620e1', '8db363ad91a628b1eebb4d00f0db9ed628624b506daf25702c24f15888982d6e'), ('src/tools/arith_derive/cmadd.rs', '8b2c91e8aa381dd14fae9ff10ba9ed4ed002a994e4052e01f5f05ad5af4b21ab', '98e331309db50c4b459895a683faf98f9178ef69ed2c3a2154e3681598f004af')]
hand_choices_count 4
hand_choices_ledger_regenerated
```

`python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json` (rc=0):

```text
construction_record x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
  sha256 191cd38d0510fbfc5bdf2089b9dc1d2d694498af866b842b8aea0e67be29f7a4
  method templated
  object_sha256 88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
  statement_frozen_sha256 662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8
  expected_conclusion_sha256 ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
  answer_sha256 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
  conclusion_sha256 ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
  answer_binding differs=false binds=sealed_verdict_answer_sha256
  emitter_reproduces yes
  hand_choices_count 4
  hand_choices_items 4 derived=4 no_longer_needed=0 still_hand_supplied=0
  hand_authored_texts 8 routine_specific=4
  ...
admitted 1
```

`python3 tools/hand_choices.py --records research/axis-a/construction-records` (rc=0; count stays 4 for cmadd):

```text
x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
  hand-authored: CMADD_TACTIC_TEMPLATE (tools/cmadd_tactic_template.ml, 3567 lines, ...)
  hand-authored: CMADD_LIBRARY_CHECK (...)
  hand-authored: CMADD_M1_LIBRARY_CHECK (...)
  hand-authored: CMADD_ANSWER_ASSEMBLY (...)
  historical: 3 premises + 1 terminal-stitch facts retained as input (4 items; 4 derived + 0 no longer needed + 0 still hand-supplied)
```

`research/axis-a/construction-records/hand-choices.csv` regenerated: sha256 `f2a76e3294d877e47f5b1ce680332e4ffe2ba096928913715f76c021aa460646`, 442 bytes.

`python3 tools/research_dashboard.py --check` (rc=1; **unrelated TODO drift only**, generated docs not hand-edited):

```text
DRIFT: research/DASHBOARD.md does not match canonical sources (run tools/research_dashboard.py)
DRIFT: research/dashboard.json does not match canonical sources (run tools/research_dashboard.py)
```

In-memory comparison of the derived dashboard against the committed files shows only the `TODO.md` open-item counts differ (`total_items` 3259 → 3262, `total_open_items` 1904 → 1905 in `research/dashboard.json`; the `**TODO open summary:** 1904 open items` line in `research/DASHBOARD.md`). No construction-record or cmadd metric differs, and neither generated document was edited.

## 4. Files changed

Tracked edits (orchestrator handles git; no commit/push/tag/branch):

- `src/tools/arith_derive/cmadd.rs` — `CmaddOrderRoles` struct, `cmadd_order_roles` decoded-order pass (including both zeroing idioms), order placeholders and conditional ZF/PINIT expansion.
- `src/tools/arith_derive/mod.rs` — export `cmadd_order_roles` / `CmaddOrderRoles`.
- `src/tools/emit.rs` — `cmadd_principal_answer_tactic` computes the decoded order roles and passes them to template expansion.
- `tools/cmadd_tactic_template.ml` — state/checkpoint tokens parameterised by `@@CMADD_*@@` placeholders for preamble/body/M1/PINIT (3,567 lines preserved; original expansion byte-identical).
- `tests/tools_arith_derive.rs` — focused order/zeroing/refusal test and updated `CmaddTacticParams` literals.
- `research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json` — evidence sha256/line-reference refresh and summary note (count remains 4).
- `research/axis-a/construction-records/hand-choices.csv` — regenerated via `evidence_dimensions._regenerate_hand_choices_ledger`.
- `research/receipts/xcii663-cmadd-order-sensitivity.md` — this receipt.

Not changed: `tools/cmadd_library_check.ml`, `tools/cmadd_m1_library_check.ml`, `src/tools/arith_derive/schedule.rs`, `TODO.md`, README/CHANGELOG, canonical coverage/evidence ledger cells, historical receipts, `research/sealed/frozen.json`, or any `.bench` tracked files. Scratch `.bench/xcii663/**` is git-ignored.

## 5. Honesty, scope and limits

- **Scope of the result:** this establishes robustness of the `x86.bignum_cmadd` emitter route across the **development-corpus held-out mutation population** from XCII.655 (5 register permutations, 12 schedule reorderings, 1 instruction substitution). It is not a coverage assertion, not independent synthesis, and not evidence for arbitrary schedules or instruction substitutions outside the role set.
- **Expected admission refusals:** all 18 kernel verdicts are `status=checked hyp=0 frees=0 axiom_mask=1,2,3` bound to the variant object, but the adjudicator pins the original statement/object rows, so 13 variants are refused as `ObjectMismatch` (register 000 plus all 12 schedule reorderings, whose objects differ while the query/conclusion is the original) and 5 as `ConclusionMismatch` (register 001–004 with span-127 query conclusion digest `a1e68293…`, and substitution 000 with conclusion digest `1e8937f3…`). These are identity refusals, not proof failures.
- **Fail-closed behavior:** `cmadd_order_roles` refuses unsupported phase counts, step counts, role catalogs, duplicate/missing roles, moves that break the justified dependency constraints, moves before the fixed memory-preservation checkpoint, instructions after the counter decrement other than the allowed flag-preserving roles, and non-canonical register roles. No kernel check, hypothesis set, or axiom mask was weakened.
- **Original answer:** preserved byte-for-byte (`316f7887…`, 249,701 B, `cmp` identical); all canonical expansions of the new placeholders reproduce the old literal tokens/rewrite lists.
- **No unreached or failed variants:** all 18 were emitted and run sequentially under the final debug emitter; no cap or timeout fired; there are no named residual failures remaining for this population.
- **Historical logs:** the XCII.655 residual quotes are from the old frozen template (before XCII.661/662); the note in §1.1 for variants 002/003/008 also records the intermediate pre-order-fix residuals observed under the current template before the order fixes. They are diagnosis, not final results.
- **Generated documents:** `research_dashboard.py --check` remains rc=1 only for the pre-existing/unrelated TODO open-count drift noted above; it was not hand-edited.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=185 elapsed_s=11740.181 max_session_s=195.692 nonzero_rc=45
<!-- END TEKMERION_HARNESS_SESSIONS -->

## Orchestrator independent re-check (same date)

The orchestrator independently re-ran the substitution variant through the sealed
kernel from the final emitted answer (absolute workdir, 12G cap):

```text
statement .bench/xcii655/query/instruction_substitution_000.query sha256=22acb90b...
object    ...bignum_cmadd_xcii655_instruction_substitution_000.o sha256=49998f56...
answer    .bench/xcii663/ans/final_instruction_substitution_000.answer sha256=97c2a1de...
===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=1e8937f310f7b45ca8701f1bdeb5bdf2bac3b36557c9e32018f0e7159f1c205b hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=49998f56365b2a4958a689ffd541090ab77b381333ec08339944f9dceed5e95a
Rejection: ConclusionMismatch { expected: "ee62603c...", found: "1e8937f3..." }
cap.sh: group=875416 rc=5 sampled_group_peak_rss_kb=39656 max_process_vmhwm_kb=6196 elapsed_s=123.441
```

The kernel verdict matches the receipt; the adjudicator refusal is the expected
identity mismatch against the original statement, not a proof failure. A first
attempt with a relative `--workdir` failed at process launch (`rc=127`), the
harness-relative-path caveat noted in XCII.661; the absolute-workdir rerun above
is the verification.
