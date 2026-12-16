# XCII.665 — cmadd moved-load schedule canonicalization (T11.107.5)

## 0. Outcome

- **Closed:** the fresh-seed XCII.664 failure `schedule_reordering/001`, object
  `08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560`
  (1480 B), now emits and kernel-checks with
  `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT ... hyp=0 frees=0
  axiom_mask=1,2,3 object_sha256=08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560`
  and a closed goal (no residual goal stack).
- **Original answer unchanged:** `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`,
  249,701 bytes, byte-identical after the change.
- **XCII.655 regression:** all 18 manifest variants were re-emitted and
  kernel-checked sequentially; **18/18** closed with checked verdicts
  (`hyp=0 frees=0 axiom_mask=1,2,3`, object-bound to the variant object). All
  18 emitted answer digests equal the current XCII.663 “after” answer digests;
  none changed under this patch.
- **No coverage or synthesis claim is made.** This is mutation robustness on
  development-exposed variants only.

## 1. Exact defect and root cause

`cmadd_order_roles` accepts the mutated principal body where
`mov rax, [r8+8*r10]` was moved from body position 3 to position 1:

```text
body_load_rax=1 body_adc_h=2 body_sbb=3 body_mul=4 body_sub_rdx=5
body_add_rax_h=6 body_store=7 body_mov_h=8 body_inc_i=9 body_dec_counter=10
```

The pre-fix emitter produced a 249,701-byte answer
`38eac32f382efcd71407151c7097079aac85f55f96a9962c84e98353850555e9`.  The sealed
kernel run exited rc=0 but left one subgoal and
`CMADD_PRES_FAIL: Failure("EQ_MISS")` at the `R11VAL` step
(`tools/cmadd_tactic_template.ml` around lines 2695–2704).

The exact failing lookup (`.bench/xcii664/logs/kernel_sched_001.log:22919`) is:

```text
EQ_MISS: read RBX s4 =
word_neg
(word
(bitval
(2 EXP 64 <=
 val (read R11 s0) +
 val
 (read
  (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1))))))
 s0) +
 bitval (read CF s0))))
```

Instrumenting a scratch copy of the answer
(`.bench/xcii665/debug/sched_001_debug2.answer`, transcript
`.bench/xcii665/debug_work2/verdict.transcript`) showed the actual assumption
had the destination-limb memory read at **`s1`**, not `s0`:

```text
ASM_RBX[]: read RBX s4 =
word_neg
(word
(bitval
(2 EXP 64 <=
 val (read R11 s0) +
 val
 (read
  (memory :> bytes64 (word_add (word z) (word (8 * (MIN p n - (i + 1))))))
 s1) +
 bitval (read CF s0))))
```

Root cause:

1. The moved load at body step 1 writes only `RAX` (and its event); the `adc`
   at body step 2 therefore reads the destination limb at state `s1`.
2. The template's canonical lookups hardcode the destination-limb read at
   `s0` (e.g. `R11VAL`, `ADC`, the `BIGNUM` invariant steps), because in the
   original order `adc` is body step 1.
3. `X86_STEP_KEEP_TAC` / `X86_VSTEPS_KEEP_TAC` only emitted register/flag
   read-preservation equations (`CMADD_REGS`); it emitted no preservation for
   the destination-limb memory component.  Thus intervening no-op reads were
   not canonicalized from `s1` back to `s0` before `adc`, and the decoded
   `adc`/`sbb` formulas kept the memory read at `s1`.
4. The later `VALJ` normalization rewrites
   `val (word (MIN p n - (i + 1)))` to `MIN p n - (i + 1)` inside
   assumptions, so the final term differs from the lookup only by the state
   index (`s1` versus `s0`); exact `aconv` misses even though the two are
   provably equal from the sound preservation equations.

## 2. Fix

All changes are in the existing emitter architecture; no new diagnostic
subsystem, lemma library, or routine-specific template was added.

### 2.1 `src/tools/arith_derive/cmadd.rs`

- `cmadd_body_memory_component` (line 932) builds the destination-limb memory
  component from the decoded statement roles (`z`, `p`, `n`), matching the
  operand expression the template already uses.
- `cmadd_body_steps` (line 977):
  - if `body_adc_h <= 1`, returns exactly
    `X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (1--10)` (the original
    emitted bytes);
  - otherwise emits per-step `X86_STEP_KEEP_TAC` calls, appending the
    destination-limb memory component to the preservation register list only
    for steps before `body_adc_h`.  This makes `X86_STEP_KEEP_TAC` emit the
    sound preservation equation
    `read DEST_LIMB s_k = read DEST_LIMB s_{k-1}` (derived from the actual
    instruction state-update equation and component orthogonality).  Those
    pre-`adc` instructions cannot write the destination limb because the
    decoded order invariant places the store after `add`/`sub`/`sbb`/`adc`.
- `cmadd_body_read_normalization` (line 947): a small inline tactic emitted
  only for `body_adc_h > 1`.  It builds the list of destination-limb reads
  `read DEST_LIMB s0 ... read DEST_LIMB s_(adc_h-1)`, finds in the goal
  context, **by shape** (not label, order, task id, path, or literal register
  name), the equations `read DEST_LIMB s_i = read DEST_LIMB s0` produced by
  the preservation pass, and rewrites assumptions and the goal with
  `RULE_ASSUM_TAC rule THEN CONV_TAC (REWRITE_CONV rules)`.  If no such
  equations are present the rewrite leaves the term unchanged and the
  canonical lookup fails closed.
- `cmadd_route_tactic_from_repo` (lines 1183–1196) expands two new
  order-conditioned placeholders `@@CMADD_BODY_STEPS@@` and
  `@@CMADD_BODY_NORM@@`; the latter is the empty string when `body_adc_h <= 1`
  and is placed after the template's `VALJ` normalization (so the address
  form `val (word (...))` has already been canonicalized before matching).

### 2.2 `tools/cmadd_tactic_template.ml`

- Line 2580: `X86_VSTEPS_KEEP_TAC @@CMADD_EXEC@@ CMADD_REGS (1--10) THEN`
  → `@@CMADD_BODY_STEPS@@ THEN`.
- Line 2586: ` CMADD_LABEL_SUFFIX_TAC "SUFF" THEN`
  → ` @@CMADD_BODY_NORM@@CMADD_LABEL_SUFFIX_TAC "SUFF" THEN`.

For the canonical order and every `adc`-first schedule the placeholders expand
to the original text exactly, so canonical emission remains byte-identical.

### 2.3 `tests/tools_arith_derive.rs`

Added `xcii665_cmadd_late_adc_preserves_destination_limb_steps` (line 7915):
canonical and `adc`-first reordered orders keep the batched stepping call and
emit no normalization; the late-`adc` order emits the memory-preserving step
and the normalization tactic with no unexpanded placeholders.

### Soundness and limits

- Every added fact is a read-preservation equation derived from the decoded
  instruction state-update equation by `X86_STEP_KEEP_TAC`; the rewrite only
  replaces `read COMP s_i` by an equal `read COMP s0` using a theorem already
  in the assumption context.  No axiom, lemma, or proof obligation is
  weakened; the kernel checked the result.
- Generality is over schedules accepted by `cmadd_order_roles` where the
  principal `adc` is not the first body instruction, for the decoded
  destination-limb component and statement roles.  It does not alter
  `adc`-first schedules, including the original and all current XCII.655
  variants.  It does not claim to cover other schedule classes outside the
  decoded order invariants; if the preservation conversion cannot prove
  orthogonality, the proof fails closed.

## 3. Commands, checks and verbatim key outputs

### 3.1 Resources before

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          40          71           0          12          84
Swap:            125          78          46

$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  151G  89% /mnt/1tb_kingston
```

### 3.2 Build and emission

```bash
tools/cap.sh --timeout 3600 12G -- cargo build --release --offline
```
```text
    Finished `release` profile [optimized] target(s) in 1m 11s
cap.sh: group=1041745 rc=0 sampled_group_peak_rss_kb=2150996 max_process_vmhwm_kb=2192380 elapsed_s=71.035
```

Original answer check:

```bash
target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query .bench/xcii522/cmadd.statement.txt \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --mode answer --out .bench/xcii665/answer/original.answer
sha256sum .bench/xcii665/answer/original.answer
wc -c .bench/xcii665/answer/original.answer
```
```text
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii665/answer/original.answer
249701 .bench/xcii665/answer/original.answer
```

Failing-variant emission (after the fix):

```bash
target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query .bench/xcii664/query/schedule_reordering_001.query \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd_xcii664_schedule_reordering_001.o \
  --mode answer --out .bench/xcii665/answer/schedule_reordering_001.generated.answer
sha256sum .bench/xcii665/answer/schedule_reordering_001.generated.answer
wc -c .bench/xcii665/answer/schedule_reordering_001.generated.answer
```
```text
6ad025f83588e5b2d1bd962725c43c689e4953207ad4dfef36542e3102e8af2a  .bench/xcii665/answer/schedule_reordering_001.generated.answer
251056 .bench/xcii665/answer/schedule_reordering_001.generated.answer
```

### 3.3 Failing-variant sealed kernel check

```bash
tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement /mnt/1tb_kingston/Tekmerion/.bench/xcii664/query/schedule_reordering_001.query \
  --library-dir .bench/xcii34/gen \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_cmadd_xcii664_schedule_reordering_001.o \
  --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii665/answer/schedule_reordering_001.generated.answer \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii665/sealed_sched_001
```

Manifest binding (`.bench/xcii665/sealed_sched_001/manifest.txt`):

```text
exec_ctor=X86_MK_CORE_EXEC_RULE
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_cmadd_xcii664_schedule_reordering_001.o sha256=08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560
statement=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/query/schedule_reordering_001.query sha256=662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii665/answer/schedule_reordering_001.generated.answer sha256=6ad025f83588e5b2d1bd962725c43c689e4953207ad4dfef36542e3102e8af2a
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii665/sealed_sched_001/answer.fed sha256=6ad025f83588e5b2d1bd962725c43c689e4953207ad4dfef36542e3102e8af2a
```

Kernel transcript `.bench/xcii665/sealed_sched_001/verdict.transcript`
(sha256 `861a779c86a584f8374ec36ba07a04c8cd50daf22cf708d037f1f01976d264f5`):

```text
23128:===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560
23129:===RESIDUAL===
23130:===CLOSED===
```

The `===RESIDUAL===` sentinel is immediately followed by `===CLOSED===` with
no residual goal text (the same transcript shape as the passing historical
XCII.664 variants).  The wrapper exit code is 5 because the adjudicator's
expected identity refusal for a mutated object is `ObjectMismatch`; the kernel
verdict itself is checked and bound to `08eda8bd…`.

### 3.4 XCII.655 18-variant regression

All 18 variants were emitted with the rebuilt release binary into
`.bench/xcii665/regression/answer/<operator>_<idx>.generated.answer` and
checked sequentially with new workdirs
`.bench/xcii665/regression/sealed_<operator>_<idx>` using the manifest query
and object paths, `X86_MK_CORE_EXEC_RULE`, absolute `--workdir`, and a 12G cap.
Emission used the manifest's 18 entries from
`research/experiments/xcii655/generator-manifest.json`; that file was not
modified.

Every variant's emitted answer hash/size equals the current XCII.663 “after”
answer hash/size (verified against the table in
`research/receipts/xcii663-cmadd-order-sensitivity.md`); no answer hash
changed under this patch.  (The older XCII.655 manifest `answer_sha256` fields
and `.bench/xcii655/answer` files predate the register/order/span route work
and are not the current expected hashes.)

| variant | object sha256 | answer sha256 / bytes | XCII.663 current match | kernel status | hyp | frees | axiom_mask | object_bound | residual | admission class |
|---|---|---|---|---:|---:|---|---|---|---|---|
| register_permutation / 000 | `9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d` | `c2c53d2f4a0e44146f5823e1e3488aebda57a963bb9af080a6443023ad816841` / 249701 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| register_permutation / 001 | `c58e0315c71e815f592a94fa0215901e11e0c001682a067ff6ef86cd512b20b6` | `0f8be7325c4a69779172ba54a89ca56fed63578a0a7abe65ff43613cdd32f57c` / 250286 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ConclusionMismatch` |
| register_permutation / 002 | `edb074c2edace6cbfc431fba6ac54b8178dfa5ada8899c45ce36c0f67869bcab` | `73fc3c02ead308e6658dc7781858aa2df1fec154dfde80b8210aae99eb04863e` / 250286 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ConclusionMismatch` |
| register_permutation / 003 | `37cbf45dd65653732983b87f36a027ddc9e41b409f0eccad0117ac7214a59f75` | `792dd46c22a88f8916079b63f08798fd89d32372d0717782d6cc50e90704c658` / 250286 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ConclusionMismatch` |
| register_permutation / 004 | `f1d4b44379913436c86beb9b8449cf26073b3fa45452d948ce1d3aa67e749815` | `eb5d8640a7c398aa4402e40e306352e52eaed11cdd5023bbaf3fd74633d8648d` / 250286 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ConclusionMismatch` |
| schedule_reordering / 000 | `5b20d4ee1ced540f1496b9381dd7d634fc1b54e2bc6ad5f813e5b4697a3a042f` | `49477352599af57713de3c2073e742efc93dd6319fd2c504010c811bbe34a0df` / 249701 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 001 | `934a9a185395936ca5ed2e235ea1b0a794bc152bc50cc5a086e6c24e9321cc50` | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` / 249701 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 002 | `63cdb24c00ce3260b538875f0a8933197c9632bb2a6677fece055979cf2b9f01` | `9a8e300eb7ca669a58f330c3184e37f792c6b1d769b9dc2217d77f839402f052` / 250755 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 003 | `6b677efd4bce43244bdbf27f6cbe188c7c965b9a851f8bedc2f1a89d8604821a` | `78257b15a8d83e75d4855fc89210f1b0d0942ff9cdac952d6c00f105daf6f3e8` / 249701 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 004 | `b130b29b7b7528bf821cfcfd8cce10dcfc3e85b3fb5601d9fca89a96f8617d64` | `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb` / 250323 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 005 | `d301245bc97a8674dbc28d02e76f9ca7f1998debc87efab3842e60d673839b6e` | `3426f7dffd176f61adc6eaa44dc05ff9d10777d4854af5fc9d597b377ee0c74e` / 249701 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 006 | `da8b3b807f215bcd7ce79632ff5867c768a7843cc1cbf49366f7bec088c92aa2` | `35592c7a0657bf1dd16f2436518e37844b18f78c0ae9d53d3190f1a7103a667c` / 249701 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 007 | `a85d9146eacaa10d046fff0c1d7173beb8f6c4a2ab1481139c9fea59d1841d4f` | `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb` / 250323 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 008 | `33041e95f500058c433747c14e978a107a77de7d9a4af48bae1914bf5ae2d056` | `c9dd90c7a30d16716347a28218229c2cfc6e1209d36bcb81fd8568f0ed3a59b9` / 250755 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 009 | `3c40545f1c602ab12a9086bc45c26bf301f7f1ffa80fc59475bef5e1c9019be6` | `013335ad804842ee4e56eda72f0d744f228dee8275f6c6768ce3628d573d7e01` / 250323 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 010 | `03775790faec7674f38aadea18d99e559a9c77792e134ac800c802b1d19d42db` | `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb` / 250323 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| schedule_reordering / 011 | `d13a7fe7796a3ef2f25047b7396224b915dd02e9b9c909069c85d8a78f645206` | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` / 249701 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ObjectMismatch` |
| instruction_substitution / 000 | `49998f56365b2a4958a689ffd541090ab77b381333ec08339944f9dceed5e95a` | `97c2a1dea2cacf4b6717349548e73c2dafc4319f1622e1d84f86bdcd0aa441a2` / 250286 | true | checked / closed | 0 | 0 | 1,2,3 | true | none | `ConclusionMismatch` |

All 18 rows: `status=checked`, `closed=true`, no residual goal text,
`hyp=0`, `frees=0`, `axiom_mask=1,2,3`, `object_sha256` equals the variant
object digest (object_bound=true).  Admission classes: 13 `ObjectMismatch`
(register 000; schedule 000–011), 5 `ConclusionMismatch` (register 001–004;
instruction_substitution 000).  Verbatim checked verdict lines:

```text
- register_permutation / 000: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d`
- register_permutation / 001: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c58e0315c71e815f592a94fa0215901e11e0c001682a067ff6ef86cd512b20b6`
- register_permutation / 002: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=edb074c2edace6cbfc431fba6ac54b8178dfa5ada8899c45ce36c0f67869bcab`
- register_permutation / 003: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=37cbf45dd65653732983b87f36a027ddc9e41b409f0eccad0117ac7214a59f75`
- register_permutation / 004: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=a1e68293f7cb6b1acbdfe6d49d92d41eb1f76e5cd78d080e43007a39c54d6d46 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f1d4b44379913436c86beb9b8449cf26073b3fa45452d948ce1d3aa67e749815`
- schedule_reordering / 000: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5b20d4ee1ced540f1496b9381dd7d634fc1b54e2bc6ad5f813e5b4697a3a042f`
- schedule_reordering / 001: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=934a9a185395936ca5ed2e235ea1b0a794bc152bc50cc5a086e6c24e9321cc50`
- schedule_reordering / 002: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=63cdb24c00ce3260b538875f0a8933197c9632bb2a6677fece055979cf2b9f01`
- schedule_reordering / 003: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=6b677efd4bce43244bdbf27f6cbe188c7c965b9a851f8bedc2f1a89d8604821a`
- schedule_reordering / 004: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b130b29b7b7528bf821cfcfd8cce10dcfc3e85b3fb5601d9fca89a96f8617d64`
- schedule_reordering / 005: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d301245bc97a8674dbc28d02e76f9ca7f1998debc87efab3842e60d673839b6e`
- schedule_reordering / 006: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=da8b3b807f215bcd7ce79632ff5867c768a7843cc1cbf49366f7bec088c92aa2`
- schedule_reordering / 007: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=a85d9146eacaa10d046fff0c1d7173beb8f6c4a2ab1481139c9fea59d1841d4f`
- schedule_reordering / 008: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=33041e95f500058c433747c14e978a107a77de7d9a4af48bae1914bf5ae2d056`
- schedule_reordering / 009: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=3c40545f1c602ab12a9086bc45c26bf301f7f1ffa80fc59475bef5e1c9019be6`
- schedule_reordering / 010: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=03775790faec7674f38aadea18d99e559a9c77792e134ac800c802b1d19d42db`
- schedule_reordering / 011: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d13a7fe7796a3ef2f25047b7396224b915dd02e9b9c909069c85d8a78f645206`
- instruction_substitution / 000: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=1e8937f310f7b45ca8701f1bdeb5bdf2bac3b36557c9e32018f0e7159f1c205b hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=49998f56365b2a4958a689ffd541090ab77b381333ec08339944f9dceed5e95a`
```

Per-variant transcripts are under
`.bench/xcii665/regression/sealed_<operator>_<idx>/verdict.transcript`; per-run
stdout/adjudicator lines are under `.bench/xcii665/regression/logs/`.

### 3.5 Focused tests, clippy and invariant tools

```bash
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_arith_derive
```
```text
test result: ok. 184 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.26s
cap.sh: group=1191910 rc=0 sampled_group_peak_rss_kb=403272 max_process_vmhwm_kb=185808 elapsed_s=1.321
```

```bash
tools/cap.sh --timeout 1200 12G -- cargo test --offline --test tools_emit
```
```text
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
```

```bash
tools/cap.sh --timeout 1200 12G -- cargo test --offline --lib tools::emit
```
```text
test result: ok. 249 passed; 0 failed; 0 ignored; 0 measured; 787 filtered out; finished in 0.30s
cap.sh: group=1192249 rc=0 sampled_group_peak_rss_kb=129648 max_process_vmhwm_kb=113052 elapsed_s=0.316
```

```bash
tools/cap.sh --timeout 1200 12G -- cargo clippy --offline --all-targets -- -D warnings
```
```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
cap.sh: group=1059926 rc=0 sampled_group_peak_rss_kb=70984 max_process_vmhwm_kb=43984 elapsed_s=0.056
```

`hand_choices.py` (records untouched):

```text
x86 cmadd: 4 routine-specific hand-authored texts + 0 still-hand-supplied historical items (4 derived, 0 no longer needed of 4)
x86 madd: 1 routine-specific hand-authored text + 0 still-hand-supplied historical items (13 derived, 5 no longer needed of 18)
TOTAL: 5 hand choice(s) across 2 record(s) (5 routine-specific hand-authored texts + 0 still hand-supplied historical items; 17 derived, 5 no longer needed; historical 15 premises + 7 terminal-stitch facts)
```

The cmadd record still reports **4** routine-specific hand-authored texts; the
script's total is 5 because the separate x86 madd record contributes 1 and no
construction records were edited in this task.

`evidence_dimensions.py --check-construction-record` (record untouched, so the
two changed source-file evidence hashes are stale for the orchestrator):

```text
construction_record x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.construction.json
  sha256 191cd38d0510fbfc5bdf2089b9dc1d2d694498af866b842b8aea0e67be29f7a4
refused 1
  refuse evidence[10]-sha256-mismatch:tools/cmadd_tactic_template.ml:claimed=8db363ad91a628b1eebb4d00f0db9ed628624b506daf25702c24f15888982d6e:actual=b1c7391becbac3f70964692104fb1ddd22b8e51d2402b1aafdb76e38a477d1b2
  refuse evidence[13]-sha256-mismatch:src/tools/arith_derive/cmadd.rs:claimed=98e331309db50c4b459895a683faf98f9178ef69ed2c3a2154e3681598f004af:actual=88ba7044611ff978263f05b0c950b2af16ca8bd4b491115cc5b10e61ac4757b4
```

The construction record was **not** hand-edited.  The stale entries are:
`evidence[10]` (`tools/cmadd_tactic_template.ml`) and `evidence[13]`
(`src/tools/arith_derive/cmadd.rs`), with the claimed/actual digests above.

### 3.6 Resources after and session footer

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          37          57           0          30          87
Swap:            125          90          34

$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  150G  89% /mnt/1tb_kingston
```

The automatic session footer is appended below by
`python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii665/sessions.jsonl --receipt research/receipts/xcii665-cmadd-moved-load.md`.
The ledger covers every capped build/test/emission/kernel invocation with
`TEKMERION_CAP_LEDGER` set, including exploratory debug runs and the 18
sequential regression kernel runs (and their `sealed_capture.sh` compile/link
and retry invocations); it is capped harness sessions, not a separate count of
kernel verdict attempts.

## 4. Changed files

- `src/tools/arith_derive/cmadd.rs` — destination-limb preservation stepping
  and post-`VALJ` read normalization for late-`adc` schedules.
- `tools/cmadd_tactic_template.ml` — two conditional placeholders with
  byte-identical canonical expansion.
- `tests/tools_arith_derive.rs` — focused unit test for the new behaviour.
- `research/receipts/xcii665-cmadd-moved-load.md` — this new receipt.

Scratch-only artifacts are under `.bench/xcii665/` (git-ignored).  No
historical receipt, `research/experiments/xcii655/**` or
`research/experiments/xcii464/**` manifest, generated dashboard/ledger cell,
`TODO.md`, `README.md`, or `CHANGELOG.md` was modified.  No construction
record was modified.

## 5. Honesty, limits and boundary

- The repair is fail-closed: if the preservation equalities are absent or the
  component conversion cannot prove orthogonality, the emitted proof leaves
  the state read unchanged and the lookup fails; it does not add an axiom or
  weaken a goal.
- The repair is general over decoded schedules whose `adc` is not the first
  body instruction, using decoded statement roles rather than literal register
  names, task ids, paths, or variant identifiers.  The canonical and all
  `adc`-first schedules expand byte-identically to the prior emitter.
- The XCII.665 regression confirms 18/18 XCII.655 variants still close with
  checked verdicts and unchanged current answer hashes.  This is mutation
  robustness on development-exposed variants, not a coverage or synthesis
  claim.
- The only stale artifacts are the two construction-record evidence hashes
  reported above; they require orchestrator regeneration of the construction
  record (not hand-edited here).  The hand_choices total is 5 at this base
  because the separate x86 madd record contributes 1; the cmadd record itself
  remains 4.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=140 elapsed_s=6516.387 max_session_s=125.062 nonzero_rc=30
<!-- END TEKMERION_HARNESS_SESSIONS -->
