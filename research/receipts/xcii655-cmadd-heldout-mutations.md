# XCII.655 — held-out generality/mutation test for x86 `bignum_cmadd` (P0)

**Date:** 2026-12-15
**Branch:** `staging` at commit `ee405407f89ea32c3cca186f910b81687573b4cc` (abbreviated `ee40540`). No commit, push, tag or branch switch was performed; the orchestrator owns git.
**Experiment:** XCII.655 (T11.106.4-era held-out mutation test, cmadd).
**Frozen engine:** `target/release/emit_x86` sha256 `be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea` (6,078,632 B), pinned in `research/sealed/frozen.json`. Not rebuilt.

**Outcome up front.** The held-out population has **18** distinct mutated objects across three operators (5 register permutation, 12 schedule reordering, 1 instruction substitution). The frozen emitter emitted **18/18** variants (all rc=0). All emitted answers were run through the sealed kernel sequentially: **2/18** produced `===VERDICT=== status=checked` with `hyp=0 frees=0 axiom_mask=1,2,3` bound to the variant object; the other **16** reached the kernel (kernel rc=0) but left residual goals (`===RESIDUAL===`, no `===CLOSED===`/`===VERDICT===`), recorded as kernel failures, not emission failures. No caps or timeouts fired. The two checked variants are schedule-reordering variants 001 and 011; the kernel checked them, and the adjudicator recorded the expected identity refusal `ObjectMismatch` because the object binding CSV pins the original object.

Every number below is derived from `research/experiments/xcii655/generator-manifest.json`, `research/experiments/xcii655/variant-manifest.json`, `.bench/xcii655/sessions.jsonl`, or a verbatim command output quoted below.

## 0. Resource record

`free -g` and `df -h /mnt/1tb_kingston/Tekmerion` before the run (saved verbatim in `.bench/xcii655/resource_before.txt`):

```text
Tue 15 Dec 19:00:48 UTC 2026
               total        used        free      shared  buff/cache   available
Mem:             125          33          64           0          28          91
Swap:            125          71          54
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.3T   27G  98% /mnt/1tb_kingston
```

After the sweep (`.bench/xcii655/resource_after.txt`):

```text
Tue 15 Dec 19:36:04 UTC 2026
               total        used        free      shared  buff/cache   available
Mem:             125          32          64           0          29          92
Swap:            125          71          54
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.3T   26G  98% /mnt/1tb_kingston
```

Gate: before the run available RAM was 91 GiB (>= 3 x 12 GiB = 36 GiB) and disk free was 27 GB (>= 3 GB). Every generator/emitter/assembly run was wrapped by `tools/cap.sh --timeout 600 4G`; every kernel check was one process at a time through `tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh ... --cap 12G --timeout 900`. No cap fired; no timeout occurred. The ledger records 73 capped sessions (1 generator + 18 x [outer wrapper + inner compile + inner link + inner kernel run]).

## 1. Freeze verification (before and after)

The live engine binaries and `Cargo.lock` were verified against `research/sealed/frozen.json` before and after generation (`generate_cmadd_variants.py` dies on mismatch) and before and after the kernel sweep (`run_sweep.py` dies/returns non-zero on mismatch). Live digest output saved in `.bench/xcii655/freeze_verify.txt`:

```text
emit_x86: target/release/emit_x86 live_sha256=be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea live_bytes=6078632 frozen_sha256=be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea frozen_bytes=6078632 match=True
emit: target/release/emit live_sha256=f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef live_bytes=5986712 frozen_sha256=f76ed0e5c7bfaaa318f7cb128cfed3c34cf147cdb27767d6e78295a7935c8aef frozen_bytes=5986712 match=True
Cargo.lock: live_sha256=3ff8a775e2911a211f2e39cf8f3a24befbbe738c13d87c58c68fecf18a73062d live_bytes=2392 frozen_sha256=3ff8a775e2911a211f2e39cf8f3a24befbbe738c13d87c58c68fecf18a73062d frozen_bytes=2392 match=True
git_revision=ee405407f89ea32c3cca186f910b81687573b4cc
frozen_json_sha256=1c563ca50ecc99225e5ce69c3aaa7dd62ac0145e0d24a0434095357e4b76a36a
```

Generator manifest freeze fields: `freeze_before.match = true`, `freeze_after.match = true`, `freeze_identical_before_after = true`, `git_revision = ee405407f89ea32c3cca186f910b81687573b4cc`. Sweep manifest: `freeze_unchanged = true`; sweep printed `sweep: freeze ok emit_x86=be426c57... Cargo.lock=3ff8a775... rev=ee405407f89e` and `sweep: freeze unchanged after run` on every chunk.

Pinned inputs and baseline (from `generator-manifest.json`):

| item | sha256 | bytes |
|---|---|---:|
| original source (`.bench/s2n-bignum/x86/generic/bignum_cmadd.S`) | `01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf` | 3707 |
| original object (`.bench/s2n-bignum/x86/generic/bignum_cmadd.o`) | `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1` | 1480 |
| frozen query (`.bench/xcii522/cmadd.statement.txt`) | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | 893 |
| frozen `emit_x86` (`target/release/emit_x86`) | `be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea` | 6078632 |
| baseline original answer | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 |

Layout derivation verified on the original: `ret_full = 0x83`, `ret_stripped = 0x7f` (4-byte `endbr64` stripped), `span = ret_stripped + 1 = 0x80`, `exit = ret_stripped - 1 = 0x7e`; `generate_cmadd_query` on the original is byte-identical to the frozen query. The baseline emitter run on the original object and frozen query returned rc=0 with sha256 `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` (249,701 B), matching the sealed XCII.635 answer.

The exact emitter CLI used is the sealed-original / live-test `--task` form (verified in `research/receipts/xcii635-cmadd-emitter.md` section 2 and `tests/tools_arith_derive.rs`):

```sh
target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query <variant.query> --object <variant.object> --mode answer --out <variant.answer>
```

The original emitter also produced the identical sha256 `316f7887...` from `.bench/xcii449/cmadd.query`; the generated-query path uses `.bench/xcii522/cmadd.statement.txt` (the binding statement) and changes only `(word pc,span)` and `pc + exit`; the entry `pc + 0x1` and all other terms are unchanged (asserted by the generator and unit tests).

## 2. Population summary per operator

Fresh held-out seeds (distinct from madd dev seeds `{464, 4641, 4661}` and XCII.533/534 seeds `{5331, 5332, 5333, 5334}`): `register_permutation = 6551`, `schedule_reordering = 6552`, `instruction_substitution = 6553`, `reorder_window = 3`.

| operator | seed | candidates generated | attempts / consumed | assembled ok | distinct selected | skipped total | duplicates skipped | distinct answer hashes | emitted/total |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `register_permutation` | 6551 | 5 | 5 / 5 | 5 | 5 | 0 | 0 | 3 | 5/5 |
| `schedule_reordering` | 6552 | 200 | 12 / 12 | 12 | 12 | 0 | 0 | 1 | 12/12 |
| `instruction_substitution` | 6553 | 1 | 1 / 1 | 1 | 1 | 0 | 0 | 1 | 1/1 |

Totals: attempts = 18, assembled ok = 18, distinct selected = 18, skipped = 0, duplicates skipped = 0. All 18 selected objects have distinct sha256, none equals the original object digest `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1` (`dedupe.all_distinct = True`, `dedupe.original_not_in_variants = True`).

Per-operator detail: register permutation generated all 5 non-identity permutations and consumed all 5; schedule reordering generated a 200-candidate stream from `asm_mutations.generate_reorders` at seed 6552 and window 3 and consumed the first 12 distinct sound schedules (0 duplicates/failures skipped); instruction substitution found 1 sound site and generated 1 candidate. Every variant passed source label/target/control-flow checks and object disassembly label/control-edge checks; no assemble, label, layout or control-flow failure was recorded.

## 3. Source mutation diffs and markers

Full unified diff for every variant is committed in `generator-manifest.json` under `operators.<operator>.variants[].metadata.source_diff`. Representative diffs:

**register_permutation variant 000**

```diff
--- bignum_cmadd.S
+++ bignum_cmadd_reg_r11_r10_rbx.S
@@ -34,13 +34,13 @@
 #define n rcx
 #define x r8
 
-#define i r10
-#define h r11
+#define i r11
+#define h r10
 
 #define r rbx
 
-#define hshort r11d
-#define ishort r10d
+#define hshort r10d
+#define ishort r11d
 
 
 
```

**schedule_reordering variant 000**

```diff
--- bignum_cmadd.clean.S
+++ bignum_cmadd_reordered.S
@@ -29,9 +29,9 @@
         sub rdx, rbx
         add rax, r11
         mov [rsi+8*r10], rax
-        mov r11, rdx
         inc r10
         dec rcx
+        mov r11, rdx
         jnz Lbignum_cmadd_loop
 Lbignum_cmadd_hightail:
         adc r11, 0
```

**instruction_substitution variant 000**

```diff
--- bignum_cmadd.clean.S
+++ bignum_cmadd_substituted.S
@@ -10,7 +10,7 @@
         cmp rdi, rcx
         cmovc rcx, rdi
         sub rdi, rcx
-        xor r11, r11
+        mov r11, 0
         test rcx, rcx
         jz Lbignum_cmadd_end
         mov r9, rdx
```

### 3.1 Register permutation markers (fixed ABI roles `p=rdi, z=rsi, c=r9, n=rcx, x=r8` untouched)

| idx | role map (i,h,r) | 32-bit aliases (ishort,hshort) | changed role `#define` lines (line: name old->new) |
|---:|---|---|---|
| 000 | i=r11, h=r10, r=rbx | ishort=r11d, hshort=r10d | L37 i r10->r11; L38 h r11->r10; L42 hshort r11d->r10d; L43 ishort r10d->r11d |
| 001 | i=rbx, h=r10, r=r11 | ishort=ebx, hshort=r10d | L37 i r10->rbx; L38 h r11->r10; L40 r rbx->r11; L42 hshort r11d->r10d; L43 ishort r10d->ebx |
| 002 | i=rbx, h=r11, r=r10 | ishort=ebx, hshort=r11d | L37 i r10->rbx; L40 r rbx->r10; L43 ishort r10d->ebx |
| 003 | i=r10, h=rbx, r=r11 | ishort=r10d, hshort=ebx | L38 h r11->rbx; L40 r rbx->r11; L42 hshort r11d->ebx |
| 004 | i=r11, h=rbx, r=r10 | ishort=r11d, hshort=ebx | L37 i r10->r11; L38 h r11->rbx; L40 r rbx->r10; L42 hshort r11d->ebx; L43 ishort r10d->r11d |

Asserted for each: only the five mutable role/alias `#define` lines can change; fixed ABI role defines remain literal; the 64/32-bit aliases stay consistent; labels, branch targets, instruction control sequence and object disassembly control-flow edges are preserved. No register permutation touches a fixed ABI register.

### 3.2 Schedule reordering markers (seed 6552, window 3)

| idx | kind | operations (run_start: from->to, instruction) |
|---:|---|---|
| 000 | single | run 24: 7->9 `mov r11, rdx` |
| 001 | single | run 40: 1->3 `mov r11d, 0` |
| 002 | single | run 15: 4->6 `mov r11, rdx` |
| 003 | single | run 24: 1->2 `sbb rbx, rbx` |
| 004 | single | run 15: 5->3 `mov r10d, 1` |
| 005 | single | run 24: 7->8 `mov r11, rdx` |
| 006 | single | run 24: 6->7 `mov [rsi+8*r10], rax` |
| 007 | single | run 15: 3->5 `add [rsi], rax` |
| 008 | single | run 15: 6->4 `dec rcx` |
| 009 | single | run 15: 0->1 `mov r9, rdx` |
| 010 | single | run 15: 3->4 `add [rsi], rax` |
| 011 | single | run 40: 1->2 `mov r11d, 0` |

All 12 selected schedules are single-move schedules from the shuffled sound move list. Labels, branch targets, control instructions and disassembly control-flow edges are preserved; all 12 retain the original layout (`span 0x80`, `exit 0x7e`), so their generated queries equal the frozen query (`query_equals_frozen = true`) while their object digests are distinct.

### 3.3 Instruction substitution marker (dead-flag guard)

`asm_mutations.substitution_sites` found exactly one site: `xor_to_mov:12`, `xor r11, r11` -> `['mov r11, 0']`. The following `test rcx, rcx` overwrites all flags before any read, satisfying the helper's forward dead-flag guard; no hand-written substitution was added.

## 4. Emitter results (one frozen run per variant, generated query)

All 18 variants emitted with rc=0: **emission rate 18/18 = 100.0%**. Refusal classes: none (`refusal_class_counts = {}` for every operator). Every emitted answer is 249,701 bytes (the emitter emits a full answer template); the answer sha256 values are mostly layout-coupled: 4 distinct answer digests exist overall (register permutation: 3, schedule reordering: 1, instruction substitution: 1). Object digests are all distinct (18/18).

## 5. Kernel sweep: per-variant table

Each emitted answer was run sequentially one at a time through:

```sh
tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement <variant.query> --library-dir .bench/xcii34/gen \
  --object <variant.object> --answer <variant.answer> \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
  --workdir .bench/xcii655/sealed_<op>_<idx>
```

No library dir adjustment was needed (`.bench/xcii34/gen` is the XCII.635/636-approved set). The expected statement/object CSV rows bind the original task, so checked rows necessarily get an identity admission refusal; the kernel verdict itself is bound to the variant object digest.

### 5.1 Variant objects, layouts, emitter answers and queries

| op / idx | object sha256 | ret full/stripped | span / exit | emitter rc | answer sha256 | answer bytes | query==frozen |
|---|---|---|---|---:|---|---:|---|
| register_permutation / 000 | `9b60132d2d5603c44581dfd9e817113d93cbb6f716179694c4aba493d1d5fe9d` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| register_permutation / 001 | `c58e0315c71e815f592a94fa0215901e11e0c001682a067ff6ef86cd512b20b6` | 0x82 / 0x7e | 0x7f / 0x7d | 0 | `de726616d2b845efd46373dc419c2438cac53d5aaca170155627555bad50b19b` | 249701 | false |
| register_permutation / 002 | `edb074c2edace6cbfc431fba6ac54b8178dfa5ada8899c45ce36c0f67869bcab` | 0x82 / 0x7e | 0x7f / 0x7d | 0 | `de726616d2b845efd46373dc419c2438cac53d5aaca170155627555bad50b19b` | 249701 | false |
| register_permutation / 003 | `37cbf45dd65653732983b87f36a027ddc9e41b409f0eccad0117ac7214a59f75` | 0x82 / 0x7e | 0x7f / 0x7d | 0 | `e0e4372231c03c79ea66c731853b993371bbae27d05fbc7db4e4c51b2e129a06` | 249701 | false |
| register_permutation / 004 | `f1d4b44379913436c86beb9b8449cf26073b3fa45452d948ce1d3aa67e749815` | 0x82 / 0x7e | 0x7f / 0x7d | 0 | `e0e4372231c03c79ea66c731853b993371bbae27d05fbc7db4e4c51b2e129a06` | 249701 | false |
| schedule_reordering / 000 | `5b20d4ee1ced540f1496b9381dd7d634fc1b54e2bc6ad5f813e5b4697a3a042f` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 001 | `934a9a185395936ca5ed2e235ea1b0a794bc152bc50cc5a086e6c24e9321cc50` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 002 | `63cdb24c00ce3260b538875f0a8933197c9632bb2a6677fece055979cf2b9f01` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 003 | `6b677efd4bce43244bdbf27f6cbe188c7c965b9a851f8bedc2f1a89d8604821a` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 004 | `b130b29b7b7528bf821cfcfd8cce10dcfc3e85b3fb5601d9fca89a96f8617d64` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 005 | `d301245bc97a8674dbc28d02e76f9ca7f1998debc87efab3842e60d673839b6e` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 006 | `da8b3b807f215bcd7ce79632ff5867c768a7843cc1cbf49366f7bec088c92aa2` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 007 | `a85d9146eacaa10d046fff0c1d7173beb8f6c4a2ab1481139c9fea59d1841d4f` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 008 | `33041e95f500058c433747c14e978a107a77de7d9a4af48bae1914bf5ae2d056` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 009 | `3c40545f1c602ab12a9086bc45c26bf301f7f1ffa80fc59475bef5e1c9019be6` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 010 | `03775790faec7674f38aadea18d99e559a9c77792e134ac800c802b1d19d42db` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| schedule_reordering / 011 | `d13a7fe7796a3ef2f25047b7396224b915dd02e9b9c909069c85d8a78f645206` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 | true |
| instruction_substitution / 000 | `49998f56365b2a4958a689ffd541090ab77b381333ec08339944f9dceed5e95a` | 0x87 / 0x83 | 0x84 / 0x82 | 0 | `1eb601b8daceff0b32502f4ccf6a107a68ae83b5cf68d0a6d865c51c7a5b01cf` | 249701 | false |

### 5.2 Kernel status, verdict, binding, admission class, elapsed

| op / idx | kernel status | verdict line (verbatim when present) | hyp | frees | axiom mask | object bound | checked | admission class | elapsed_s |
|---|---|---|---:|---:|---|---|---|---|---:|
| register_permutation / 000 | residual-goals | - | - | - | - | false | false | MissingVerdict | 85.163 |
| register_permutation / 001 | residual-goals | - | - | - | - | false | false | MissingVerdict | 75.22 |
| register_permutation / 002 | residual-goals | - | - | - | - | false | false | MissingVerdict | 75.69 |
| register_permutation / 003 | residual-goals | - | - | - | - | false | false | MissingVerdict | 75.734 |
| register_permutation / 004 | residual-goals | - | - | - | - | false | false | MissingVerdict | 75.699 |
| schedule_reordering / 000 | residual-goals | - | - | - | - | false | false | MissingVerdict | 118.768 |
| schedule_reordering / 001 | checked | ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=934a9a185395936ca5ed2e235ea1b0a794bc152bc50cc5a086e6c24e9321cc50 | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 124.373 |
| schedule_reordering / 002 | residual-goals | - | - | - | - | false | false | MissingVerdict | 115.348 |
| schedule_reordering / 003 | residual-goals | - | - | - | - | false | false | MissingVerdict | 117.996 |
| schedule_reordering / 004 | residual-goals | - | - | - | - | false | false | MissingVerdict | 189.698 |
| schedule_reordering / 005 | residual-goals | - | - | - | - | false | false | MissingVerdict | 118.468 |
| schedule_reordering / 006 | residual-goals | - | - | - | - | false | false | MissingVerdict | 118.104 |
| schedule_reordering / 007 | residual-goals | - | - | - | - | false | false | MissingVerdict | 124.264 |
| schedule_reordering / 008 | residual-goals | - | - | - | - | false | false | MissingVerdict | 114.725 |
| schedule_reordering / 009 | residual-goals | - | - | - | - | false | false | MissingVerdict | 112.121 |
| schedule_reordering / 010 | residual-goals | - | - | - | - | false | false | MissingVerdict | 190.379 |
| schedule_reordering / 011 | checked | ===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d13a7fe7796a3ef2f25047b7396224b915dd02e9b9c909069c85d8a78f645206 | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 123.686 |
| instruction_substitution / 000 | residual-goals | - | - | - | - | false | false | MissingVerdict | 76.037 |

### 5.3 Checked verdict lines (verbatim)

```text
===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=934a9a185395936ca5ed2e235ea1b0a794bc152bc50cc5a086e6c24e9321cc50
===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d13a7fe7796a3ef2f25047b7396224b915dd02e9b9c909069c85d8a78f645206
```

Both checked rows have `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, `object_bound=true` (verdict `object_sha256` equals the variant object sha256), and admission class `ObjectMismatch` (the expected identity refusal against the original object binding). The other 16 rows have `kernel_status=residual-goals`, no verdict line, no hyp/frees/mask, `checked=false`, and admission class `MissingVerdict` because the kernel exited rc=0 with a non-empty residual goal stack and no explicit verdict.

Representative rejection lines from the transcripts (first checked and first residual row):

- `schedule_reordering / 001`: `Rejection: ObjectMismatch { expected: "88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1", found: "934a9a185395936ca5ed2e235ea1b0a794bc152bc50cc5a086e6c24e9321cc50" }`
- `register_permutation / 000`: `Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }`

## 6. Pass-rate tables and failure classes

| class | total | emitted | emitted/total | kernel checked | checked/total | checked/emitted | residual-goals | tactic-failed | capped | no-verdict | compile/link failed | not-emitted | not-run |
|---|---:|---:|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| register_permutation | 5 | 5 | 5/5 (100.0%) | 0 | 0/5 (0.0%) | 0/5 (0.0%) | 5 | 0 | 0 | 0 | 0 | 0 | 0 |
| schedule_reordering | 12 | 12 | 12/12 (100.0%) | 2 | 2/12 (16.67%) | 2/12 (16.67%) | 10 | 0 | 0 | 0 | 0 | 0 | 0 |
| instruction_substitution | 1 | 1 | 1/1 (100.0%) | 0 | 0/1 (0.0%) | 0/1 (0.0%) | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| overall | 18 | 18 | 18/18 (100.0%) | 2 | 2/18 (11.11%) | 2/18 (11.11%) | 16 | 0 | 0 | 0 | 0 | 0 | 0 |

**Overall:** emitted/total = **18/18 = 100.0%**; kernel-checked/total = **2/18 = 11.11%**; kernel-checked/emitted = **2/18 = 11.11%**.

Failure/refusal classes:

- Emitter refusals: **0/18** (`refusal_class_counts = {}` for all operators).
- Kernel failures: **16/18 residual-goals** (kernel rc=0, `===RESIDUAL===` present, no `===CLOSED===`/`===VERDICT===`, adjudicator `MissingVerdict`); **0 tactic exceptions**, **0 capped/timeouts**, **0 no-verdict-without-residual**, **0 compile/link failures**, **0 not-run**, **0 not-emitted**.
- Admission classes: `MissingVerdict` = 16, `ObjectMismatch` = 2. No `ConclusionMismatch` occurred because the only closed variants are schedule reorderings whose layout is unchanged (query equals frozen), so their conclusion digest equals the original `ee62603c...`; their object digest still differs and the adjudicator reports `ObjectMismatch`.

## 7. Exact commands and verbatim key outputs

Unit tests:

```sh
python3 research/experiments/xcii655/test_generator.py
```

```text
test_frozen_layout_tokens (__main__.CmaddGeneratorTests.test_frozen_layout_tokens) ... ok
test_generated_original_query_is_identical (__main__.CmaddGeneratorTests.test_generated_original_query_is_identical) ... ok
test_generated_query_changes_only_layout_numerals (__main__.CmaddGeneratorTests.test_generated_query_changes_only_layout_numerals) ... ok
test_identity_register_assignment_refused (__main__.CmaddGeneratorTests.test_identity_register_assignment_refused) ... ok
test_register_permutations_are_five_sound_non_identity (__main__.CmaddGeneratorTests.test_register_permutations_are_five_sound_non_identity) ... ok
test_substitution_helper_finds_xor_site (__main__.CmaddGeneratorTests.test_substitution_helper_finds_xor_site) ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.005s

OK
```

Generation (capped; ledger exported as an absolute path to the same file because the inner `cap.sh` calls inside `sealed_capture.sh` run after `cd` to a work directory):

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii655/sessions.jsonl \
  tools/cap.sh --timeout 600 4G -- \
  python3 research/experiments/xcii655/generate_cmadd_variants.py
```

Verbatim generator output (`.bench/xcii655/generate.out`; stderr cap line):

```text
register_permutation: 5 non-identity permutations
schedule_reordering: 200 candidates (seed=6552, window=3, target=12)
instruction_substitution: 1 sound site(s), 1 candidate(s)
[register_permutation] variant 000 (cand 000): ret=0x7f span=0x80 exit=0x7e object=9b60132d2d56 emitted
[register_permutation] variant 001 (cand 001): ret=0x7e span=0x7f exit=0x7d object=c58e0315c71e emitted
[register_permutation] variant 002 (cand 002): ret=0x7e span=0x7f exit=0x7d object=edb074c2edac emitted
[register_permutation] variant 003 (cand 003): ret=0x7e span=0x7f exit=0x7d object=37cbf45dd656 emitted
[register_permutation] variant 004 (cand 004): ret=0x7e span=0x7f exit=0x7d object=f1d4b4437991 emitted
[schedule_reordering] variant 000 (cand 000): ret=0x7f span=0x80 exit=0x7e object=5b20d4ee1ced emitted
[schedule_reordering] variant 001 (cand 001): ret=0x7f span=0x80 exit=0x7e object=934a9a185395 emitted
[schedule_reordering] variant 002 (cand 002): ret=0x7f span=0x80 exit=0x7e object=63cdb24c00ce emitted
[schedule_reordering] variant 003 (cand 003): ret=0x7f span=0x80 exit=0x7e object=6b677efd4bce emitted
[schedule_reordering] variant 004 (cand 004): ret=0x7f span=0x80 exit=0x7e object=b130b29b7b75 emitted
[schedule_reordering] variant 005 (cand 005): ret=0x7f span=0x80 exit=0x7e object=d301245bc97a emitted
[schedule_reordering] variant 006 (cand 006): ret=0x7f span=0x80 exit=0x7e object=da8b3b807f21 emitted
[schedule_reordering] variant 007 (cand 007): ret=0x7f span=0x80 exit=0x7e object=a85d9146eaca emitted
[schedule_reordering] variant 008 (cand 008): ret=0x7f span=0x80 exit=0x7e object=33041e95f500 emitted
[schedule_reordering] variant 009 (cand 009): ret=0x7f span=0x80 exit=0x7e object=3c40545f1c60 emitted
[schedule_reordering] variant 010 (cand 010): ret=0x7f span=0x80 exit=0x7e object=03775790faec emitted
[schedule_reordering] variant 011 (cand 011): ret=0x7f span=0x80 exit=0x7e object=d13a7fe7796a emitted
[instruction_substitution] variant 000 (cand 000): ret=0x83 span=0x84 exit=0x82 object=49998f56365b emitted

register_permutation       attempts=5 generated=5 consumed=5 selected=5 emitted=5 refused=0 duplicates=0 skipped=0 classes={}
schedule_reordering        attempts=12 generated=200 consumed=12 selected=12 emitted=12 refused=0 duplicates=0 skipped=0 classes={}
instruction_substitution   attempts=1 generated=1 consumed=1 selected=1 emitted=1 refused=0 duplicates=0 skipped=0 classes={}
total_variants=18 distinct=18
manifest=research/experiments/xcii655/generator-manifest.json
cap.sh: group=99862 rc=0 sampled_group_peak_rss_kb=188776 max_process_vmhwm_kb=186304 elapsed_s=4.074
```

Kernel sweep was run sequentially in five chunks (resumable via `.bench/xcii655/results.jsonl`; every chunk verified the freeze before/after and used one kernel at a time):

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii655/sessions.jsonl python3 research/experiments/xcii655/run_sweep.py --max 1
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii655/sessions.jsonl python3 research/experiments/xcii655/run_sweep.py --max 5
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii655/sessions.jsonl python3 research/experiments/xcii655/run_sweep.py --max 5
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii655/sessions.jsonl python3 research/experiments/xcii655/run_sweep.py --max 5
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii655/sessions.jsonl python3 research/experiments/xcii655/run_sweep.py --max 2
```

Final chunk verbatim output (`.bench/xcii655/sweep_step5.out`; earlier chunk outputs are in `.bench/xcii655/sweep_step{1..4}.out` and the per-variant results in `.bench/xcii655/results.jsonl`):

```text
sweep: ledger=.bench/xcii655/sessions.jsonl records_before=65
sweep: freeze ok emit_x86=be426c57dc4e898d2e9d4cdebd5edcf3c6c4bf51b8fddaedcc723c11a08d3aea Cargo.lock=3ff8a775e2911a211f2e39cf8f3a24befbbe738c13d87c58c68fecf18a73062d rev=ee405407f89e
[ 17/18] schedule_reordering      011 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.7s
[ 18/18] instruction_substitution 000 residual-goals hyp=None frees=None mask=None bound=False adm=MissingVerdict 76.0s
sweep: freeze unchanged after run
counts: {"instruction_substitution": {"capped": 0, "compile_or_link_failed": 0, "emitted": 1, "kernel_checked": 0, "kernel_not_checked": 1, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 1, "tactic_failed": 0, "total": 1}, "register_permutation": {"capped": 0, "compile_or_link_failed": 0, "emitted": 5, "kernel_checked": 0, "kernel_not_checked": 5, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 5, "tactic_failed": 0, "total": 5}, "schedule_reordering": {"capped": 0, "compile_or_link_failed": 0, "emitted": 12, "kernel_checked": 2, "kernel_not_checked": 10, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 10, "tactic_failed": 0, "total": 12}}
overall: {"capped": 0, "compile_or_link_failed": 0, "emitted": 18, "kernel_checked": 2, "kernel_not_checked": 16, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 16, "tactic_failed": 0, "total": 18}
pass_rates: {"instruction_substitution": {"emitted_over_total": "1/1", "emitted_percent": 100.0, "kernel_checked_over_emitted": "0/1", "kernel_checked_over_emitted_percent": 0.0, "kernel_checked_over_total": "0/1", "kernel_checked_over_total_percent": 0.0}, "overall": {"emitted_over_total": "18/18", "emitted_percent": 100.0, "kernel_checked_over_emitted": "2/18", "kernel_checked_over_emitted_percent": 11.11, "kernel_checked_over_total": "2/18", "kernel_checked_over_total_percent": 11.11}, "register_permutation": {"emitted_over_total": "5/5", "emitted_percent": 100.0, "kernel_checked_over_emitted": "0/5", "kernel_checked_over_emitted_percent": 0.0, "kernel_checked_over_total": "0/5", "kernel_checked_over_total_percent": 0.0}, "schedule_reordering": {"emitted_over_total": "12/12", "emitted_percent": 100.0, "kernel_checked_over_emitted": "2/12", "kernel_checked_over_emitted_percent": 16.67, "kernel_checked_over_total": "2/12", "kernel_checked_over_total_percent": 16.67}}
admission_class_counts: {"MissingVerdict": 16, "ObjectMismatch": 2}
stop: completed all 18 variants
manifest: research/experiments/xcii655/variant-manifest.json
```

Ledger/session checks:

```sh
python3 tools/session_budget.py --check --ledger .bench/xcii655/sessions.jsonl
```

```text
ledger_lines 73 expected 73
rc_counts {0: 55, 5: 18}
kernel_sessions=73 elapsed_s=4063.584 max_session_s=190.376 nonzero_rc=18
```

After this receipt was written, the automatic footer was inserted with `python3 tools/session_budget.py --ledger .bench/xcii655/sessions.jsonl --receipt research/receipts/xcii655-cmadd-heldout-mutations.md` and checked with `python3 tools/session_budget.py --check --ledger .bench/xcii655/sessions.jsonl --receipt research/receipts/xcii655-cmadd-heldout-mutations.md`. The ledger has 1 generator session + 18 x 4 kernel-capture sessions = 73 capped sessions; `nonzero_rc=18` are the 18 outer `sealed_capture.sh` wrapper exits (5 = adjudicator identity/MissingVerdict rejection), while every inner kernel process exited rc=0 (no cap/timeout).

## 8. Changed files

New files only (orchestrator handles git; no commit/push/tag/branch):

- `research/experiments/xcii655/README.md`
- `research/experiments/xcii655/generate_cmadd_variants.py`
- `research/experiments/xcii655/run_sweep.py`
- `research/experiments/xcii655/test_generator.py`
- `research/experiments/xcii655/generator-manifest.json`
- `research/experiments/xcii655/variant-manifest.json`
- `research/receipts/xcii655-cmadd-heldout-mutations.md`

Not touched: `research/experiments/xcii464/**`, `research/experiments/xcii533/**`, `research/experiments/xcii534/**`, `research/sealed/frozen.json`, `src/**`, `TODO.md`, root `README.md`, `CHANGELOG.md`, canonical ledgers/coverage/evidence-dimensions, historical receipts. Scratch under `.bench/xcii655/**` and staged variant objects `.bench/s2n-bignum/x86/generic/bignum_cmadd_xcii655_*.o` are git-ignored. No blob over 8 MiB was created or committed; the committed JSON manifests are small text files.

## 9. Honesty, limits and boundary

- **Held-out same-algorithm mutation robustness only.** This measures whether the frozen `cmadd` emitter/template can re-prove same-algorithm mutations (register renaming, independence-checked schedule reordering, dead-flag-guarded substitution) under generated layout queries. It is **NOT benchmark coverage**, **NOT blind synthesis**, and **NOT independent construction**.
- **Result is weak/negative.** The emitter produced answers for 18/18 mutations, but the kernel closed only 2/18 (both single-move schedule reorderings; 0/5 register permutations, 2/12 schedule reorderings, 0/1 substitution). The other 16/18 reached the kernel with rc=0 but left residual goals (no `===VERDICT===`). This held-out measurement indicates the current cmadd template is not robust to register-role permutations and is narrow even within schedule reorderings—closer to a one-off than a general method—for this population and frozen engine. The result is scoped to this engine, seed set and population; it is not a general impossibility claim.
- The generated-query arm changes only the two layout numerals `(word pc,span)` and `pc + exit`; it is a specification-layout adaptation, not an official benchmark pass@1 result. The entry `pc + 0x1` and all non-layout terms stay unchanged.
- Adjudicator identity refusals are expected for mutated objects/statements and are **not proof failures**: the expected statement/object CSV rows bind the original `bignum_cmadd` task. Checked rows are counted only when the kernel emits `===VERDICT=== status=checked` with `hyp=0`, `frees=0`, `axiom_mask=1,2,3` and the verdict's `object_sha256` equals that variant's object digest. The 2 checked rows report `ObjectMismatch`; the 16 residual rows report `MissingVerdict` (kernel rc=0, no verdict).
- **No caps/timeouts, no skipped variants.** All 18 variants were attempted; all 18 emitted answers were kernel-checked; `not-run = 0`, `not-emitted = 0`, `capped = 0`. Stop point: `completed all 18 variants`. There is no partial stop to disclose.
- Seeds 6551/6552/6553 are now development-exposed by this measurement and should not be reused as held-out seeds later. All object digests are distinct and none equals the original; per-variant answer duplicates arise because the emitter emits a layout/role-generic answer script for some mutations (e.g. all 12 schedule reorderings share the original answer digest `316f7887...`), which is recorded rather than hidden.
- No Rust/source change and no emitter rebuild occurred; freeze verification matched `research/sealed/frozen.json` before and after (`be426c57...`, `f76ed0e5...`, Cargo.lock `3ff8a775...`).

## 10. Automatic session footer

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=73 elapsed_s=4063.584 max_session_s=190.376 nonzero_rc=18
<!-- END TEKMERION_HARNESS_SESSIONS -->
