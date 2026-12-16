# XCII.664 — fresh-seed held-out cmadd mutation evaluation under the updated engine (P0, T11.107.4)

**Date:** 2026-12-16
**Branch:** `staging` at base commit `82b220f3b49b942d25270b2b3c0cfba95fa8f896` (abbreviated `82b220f`). No commit, push, tag or branch switch was performed; the orchestrator owns git.
**Experiment:** XCII.664 (fresh-seed out-of-sample follow-up to XCII.655 under the post-XCII.661–663 frozen engine).
**Frozen engine:** `target/release/emit_x86` sha256 `358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864` (6,129,200 B), `target/release/emit` sha256 `9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082` (6,035,680 B), pinned in `research/sealed/frozen.json` (sha256 `e681ce072db3335e959dcd9b8282b4924ea47df0c953b428d1eda192e9840615`).

**Outcome up front.** Under the newly built and frozen release engine, the fresh held-out population is **12** distinct schedule-reordering objects (new seed 6642) with **zero** overlap with the 18 XCII.655 object digests or the original object; the two exhaustive controls (5 register permutations, 1 dead-flag-guarded substitution) reproduced XCII.655 objects and were skipped/counted as duplicates. The frozen emitter emitted **12/12** variants (all rc=0). Sequential sealed kernel checking gave **11/12** `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT ... hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=<variant object>` (91.67% overall and for schedule reordering); **1/12** (`schedule_reordering` / 001, move `mov rax, [r8+8*r10]` 2->0) reached the kernel with rc=0 but left `===RESIDUAL===` 1 subgoal, no verdict (`MissingVerdict`). No caps or timeouts fired. All 11 checked rows carry the expected adjudicator identity refusal `ObjectMismatch` (expected object binding is the original object).

Every number below is derived from `research/experiments/xcii664/generator-manifest.json`, `research/experiments/xcii664/variant-manifest.json`, `research/experiments/xcii664/sweep-freeze.json`, `.bench/xcii664/sessions.jsonl`, or a verbatim command output quoted below.

## 0. Resource record

`free -g` and `df -h /mnt/1tb_kingston/Tekmerion` before the run (`.bench/xcii664/resource_before.txt`):

```text
Wed 16 Dec 00:13:56 UTC 2026
               total        used        free      shared  buff/cache   available
Mem:             125          33          88           0           4          92
Swap:            125          81          43
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  152G  89% /mnt/1tb_kingston
```

After the sweep (`.bench/xcii664/resource_after.txt`):

```text
Wed 16 Dec 00:41:48 UTC 2026
               total        used        free      shared  buff/cache   available
Mem:             125          39          74           0          11          86
Swap:            125          79          46
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  151G  89% /mnt/1tb_kingston
```

Gate: before the run available RAM was 92 GiB (>= 3 x 12 GiB = 36 GiB) and disk free was 152 GB (>= 3 GB); after the sweep available RAM was 86 GiB and disk free was 151 GB. Every build/test/generator/kernel command was wrapped by `tools/cap.sh`; the release build and every kernel capture used a 12G per-process cap (`tools/cap.sh --timeout 3600 12G -- cargo build --release --offline`; each kernel variant `tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh ... --cap 12G --timeout 900`). No cap fired; no timeout occurred. The ledger has 54 capped sessions (1 release build + 1 early freeze test + 1 early generator test + 1 generator + 12 x 4 kernel-capture sessions + 1 final freeze test + 1 final generator test); `nonzero_rc=12` are the 12 outer `sealed_capture.sh` wrapper exits (adjudicator identity/MissingVerdict rejection, rc=5), while every inner kernel process exited rc=0 (checked from the cap lines in every transcript).

## 1. Engine build, freeze and artifacts

### 1.1 Release build (capped)

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl \
  tools/cap.sh --timeout 3600 12G -- cargo build --release --offline
```

Verbatim output (`.bench/xcii664/build.out`):

```text
   Compiling tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Finished `release` profile [optimized] target(s) in 1m 10s
cap.sh: group=883388 rc=0 sampled_group_peak_rss_kb=3095732 max_process_vmhwm_kb=2193180 elapsed_s=70.951
```

### 1.2 Freeze and determinism

Fresh freeze runs (twice byte-identical, then committed):

```sh
python3 tools/freeze_sealed_engine.py --out .bench/xcii664/frozen_run1.json
python3 tools/freeze_sealed_engine.py --out .bench/xcii664/frozen_run2.json
cmp .bench/xcii664/frozen_run1.json .bench/xcii664/frozen_run2.json   # exit 0
python3 tools/freeze_sealed_engine.py                                 # writes research/sealed/frozen.json
cmp .bench/xcii664/frozen_run1.json research/sealed/frozen.json       # exit 0
```

Verbatim outputs:

```text
freeze_sealed_engine: wrote .bench/xcii664/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
freeze_sealed_engine: wrote .bench/xcii664/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
FREEZE_RUNS_BYTE_IDENTICAL=yes
freeze_sealed_engine: wrote /mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
COMMITTED_MATCHES_RUN1=yes
```

Post-freeze live verification (`.bench/xcii664/freeze_verify.txt`):

```text
emit_x86: target/release/emit_x86 live_sha256=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 live_bytes=6129200 frozen_sha256=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 frozen_bytes=6129200 match=True
emit: target/release/emit live_sha256=9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082 live_bytes=6035680 frozen_sha256=9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082 frozen_bytes=6035680 match=True
Cargo.lock: live_sha256=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d live_bytes=2392 frozen_sha256=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d frozen_bytes=2392 match=True
git_revision=82b220f3b49b942d25270b2b3c0cfba95fa8f896
frozen_json_sha256=e681ce072db3335e959dcd9b8282b4924ea47df0c953b428d1eda192e9840615
```

Frozen engine/artifacts summary (from `research/sealed/frozen.json`, `sweep-freeze.json` and the store output):

| item | sha256 | bytes |
|---|---|---:|
| `target/release/emit` (release) | `9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082` | 6035680 |
| `target/release/emit_x86` (release) | `358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864` | 6129200 |
| `Cargo.lock` | `259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d` | 2392 |
| `research/sealed/frozen.json` | `e681ce072db3335e959dcd9b8282b4924ea47df0c953b428d1eda192e9840615` | 5663 |
| `research/sealed/artifacts/sha256/9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082.xz` | content id `9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082` | 1740992 |
| `research/sealed/artifacts/sha256/358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864.xz` | content id `358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864` | 1753528 |

Both new artifact blobs are below the 8 MiB limit (1,740,992 B and 1,753,528 B; `chmod 644`). Store and verify outputs (`.bench/xcii664/artifact_store.out`, `.bench/xcii664/artifact_verify.out`):

```sh
python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
chmod 644 research/sealed/artifacts/sha256/*.xz
python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
```

```text
store: emit digest=9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082 uncompressed=6035680 stored=1740992 path=research/sealed/artifacts/sha256/9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082.xz
store: emit_x86 digest=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 uncompressed=6129200 stored=1753528 path=research/sealed/artifacts/sha256/358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864.xz
store=ok stored=2 total_store_bytes=13476108 budget_bytes=20971520
verify: emit ok digest=9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082 bytes=6035680 stored=1740992 path=research/sealed/artifacts/sha256/9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082.xz
verify: emit_x86 ok digest=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 bytes=6129200 stored=1753528 path=research/sealed/artifacts/sha256/358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Pre-run freeze record: `research/experiments/xcii664/sweep-freeze.json` (sha256 `3639060b670867012dc91c91c6b39abe4b2c663f29c265c9b8d4942adb3baddc`), recording commit `82b220f3b49b942d25270b2b3c0cfba95fa8f896`, release binary digests, `Cargo.lock` sha, `frozen.json` sha `e681ce072db3335e959dcd9b8282b4924ea47df0c953b428d1eda192e9840615`, artifact blobs, build cap line and timestamp `2026-12-16T00:16:13Z` — written before generation.

Freeze test (capped, before and after the experiment; both runs passed 5/5; final run shown):

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl \
  tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii228_sealed_freeze
```

```text
    Finished `test` profile [optimized + debuginfo] target(s) in 0.01s
     Running tests/xcii228_sealed_freeze.rs (target/debug/deps/xcii228_sealed_freeze-3d668cacf0b3f41c)

running 5 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test the_frozen_artifacts_are_preserved_by_content_id ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.45s

cap.sh: group=977631 rc=0 sampled_group_peak_rss_kb=27588 max_process_vmhwm_kb=27588 elapsed_s=0.477
```

### 1.3 Pinned inputs and baseline

From `generator-manifest.json` `provenance` and `baseline_original`:

| item | sha256 | bytes |
|---|---|---:|
| original source (`.bench/s2n-bignum/x86/generic/bignum_cmadd.S`) | `01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf` | 3707 |
| original object (`.bench/s2n-bignum/x86/generic/bignum_cmadd.o`) | `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1` | 1480 |
| frozen query (`.bench/xcii522/cmadd.statement.txt`) | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | 893 |
| frozen `emit_x86` (`target/release/emit_x86`) | `358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864` | 6129200 |
| baseline original answer | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4` | 249701 |

Baseline answer re-check after generation:

```sh
sha256sum .bench/xcii664/answer/original.answer
stat -c '%s bytes' .bench/xcii664/answer/original.answer
```

```text
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii664/answer/original.answer
249701 bytes
```

Layout derivation verified on the original: `ret_full = 0x83`, `ret_stripped = 0x7f`, `span = ret_stripped + 1 = 0x80`, `exit = ret_stripped - 1 = 0x7e`; generated original query equals the frozen query. Generator manifest: `freeze_before.match = true`, `freeze_after.match = true`, `freeze_identical_before_after = true`, `git_revision = 82b220f3b49b942d25270b2b3c0cfba95fa8f896`. Sweep manifest: `freeze_unchanged = true`; the sweep printed `sweep: freeze ok emit_x86=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=82b220f3b49b` and `sweep: freeze unchanged after run` in every chunk.

The exact emitter CLI used (same `--task` form as the sealed original):

```sh
target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query <variant.query> --object <variant.object> --mode answer --out <variant.answer>
```

## 2. Fresh held-out population and dedupe against XCII.655

Prior manifest dedupe source: `research/experiments/xcii655/generator-manifest.json` sha256 `7b6f076ebbc53c45893f02f2aa2574fe19b7a0b7b210d3441f5ae0a8ddc2b941`, containing `18` selected object digests. Seeds: `register_permutation = 6641`, `schedule_reordering = 6642`, `instruction_substitution = 6643`, `reorder_window = 3` — distinct from madd dev seeds `{464, 4641, 4661}`, XCII.533/534 seeds `{5331, 5332, 5333, 5334}`, and XCII.655 seeds `{6551, 6552, 6553}`.

| operator | seed | candidates generated | attempts / consumed | assembled ok | distinct selected | skipped total | duplicates skipped | emitted/total | duplicate kinds |
|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| `register_permutation` | 6641 | 5 | 5 / 5 | 5 | 0 | 5 | 5 | 0/0 | {"prior-xcii655": 5} |
| `schedule_reordering` | 6642 | 200 | 24 / 24 | 24 | 12 | 12 | 12 | 12/12 | {"prior-xcii655": 12} |
| `instruction_substitution` | 6643 | 1 | 1 / 1 | 1 | 0 | 1 | 1 | 0/0 | {"prior-xcii655": 1} |

Totals: distinct selected = 12, distinct object digests = 12, `all_distinct = true`, `original_not_in_variants = true`, `prior_overlap_selected = 0`, duplicates skipped by kind = `{"original": 0, "previously-selected-this-run": 0, "prior-xcii655": 18}`.

**Exhaustive controls.** `register_permutation` and `instruction_substitution` are exhaustive for this source: the 5 non-identity free-role permutations and the single dead-flag-guarded `xor r11, r11` substitution site are unchanged from XCII.655. All 5 + 1 generated objects reproduced digests already present in the XCII.655 manifest and were skipped and counted (`prior-xcii655`), never emitted as new. No assemble, source label/target/control-flow, layout or object control-flow failure was recorded for any candidate.

**Fresh schedule set (seed 6642, window 3).** 200 candidates generated; 24 consumed; 12 duplicates against XCII.655 skipped; 12 distinct sound objects selected and emitted. Labels, branch targets and disassembly control-flow edges match the original for all selected variants; all retain original layout (`span 0x80`, `exit 0x7e`) so their generated query is byte-identical to the frozen query.

Mutation markers (operations in `metadata`):

| idx | kind | operations (run_start: from->to, instruction) |
|---:|---|---|
| 000 | single | run 15: 5->6 `mov r10d, 1` |
| 001 | single | run 24: 2->0 `mov rax, [r8+8*r10]` |
| 002 | single | run 15: 5->2 `mov r10d, 1` |
| 003 | single | run 15: 4->5 `mov r11, rdx` |
| 004 | walk | run 24: 7->6 `mov r11, rdx`; run 15: 5->3 `mov r10d, 1` |
| 005 | walk | run 24: 7->6 `mov r11, rdx`; run 15: 5->3 `mov r10d, 1`; run 24: 6->8 `mov r11, rdx` |
| 006 | walk | run 24: 7->6 `mov r11, rdx`; run 15: 5->3 `mov r10d, 1`; run 24: 6->8 `mov r11, rdx`; run 15: 3->4 `mov r10d, 1` |
| 007 | walk | run 24: 7->6 `mov r11, rdx`; run 15: 5->3 `mov r10d, 1`; run 24: 6->8 `mov r11, rdx`; run 15: 3->4 `mov r10d, 1`; run 24: 8->9 `mov r11, rdx` |
| 008 | walk | run 24: 7->6 `mov r11, rdx`; run 15: 5->3 `mov r10d, 1`; run 24: 6->8 `mov r11, rdx`; run 15: 3->4 `mov r10d, 1`; run 24: 8->9 `mov r11, rdx`; run 15: 4->3 `mov r10d, 1` |
| 009 | walk | run 24: 7->6 `mov r11, rdx`; run 15: 5->3 `mov r10d, 1`; run 24: 6->8 `mov r11, rdx`; run 15: 3->4 `mov r10d, 1`; run 24: 8->9 `mov r11, rdx`; run 15: 4->3 `mov r10d, 1`; run 15: 3->2 `mov r10d, 1` |
| 010 | walk | run 24: 7->6 `mov r11, rdx`; run 15: 5->3 `mov r10d, 1`; run 24: 6->8 `mov r11, rdx`; run 15: 3->4 `mov r10d, 1`; run 24: 8->9 `mov r11, rdx`; run 15: 4->3 `mov r10d, 1`; run 15: 3->2 `mov r10d, 1`; run 24: 9->7 `mov r11, rdx`; run 24: 7->9 `mov r11, rdx`; run 15: 0->2 `mov r9, rdx` |
| 011 | walk | run 24: 6->7 `mov [rsi+8*r10], rax`; run 40: 2->1 `inc r10` |

## 3. Emitter results (one frozen run per variant, generated query)

All 12 selected variants emitted with rc=0: **emission rate 12/12 = 100.0%**. Refusal classes: none (`refusal_class_counts = {}`). All generated queries equal the frozen query (`query_equals_frozen = true`) because the selected schedule moves preserve the layout. Object digests are all distinct (12/12) and disjoint from XCII.655. Emitted answer digests/sizes (the emitter emitted different answer scripts across variants; the original answer remains `316f7887…` / 249,701 B):

- 1 variant(s): 249701 B, sha256 `35592c7a0657bf1dd16f2436518e37844b18f78c0ae9d53d3190f1a7103a667c`
- 1 variant(s): 249701 B, sha256 `38eac32f382efcd71407151c7097079aac85f55f96a9962c84e98353850555e9`
- 2 variant(s): 250323 B, sha256 `16a1a17d80fe535b34e561a700d1a3ebebe87da8989df99d9e7fa2127ac93d83`
- 3 variant(s): 250323 B, sha256 `2f3693cc962256cfc80639396504c464413dd135c8fc43f33ccea38abbd54d57`
- 1 variant(s): 250323 B, sha256 `5480231a97c082dbb402cf008819e8e006b826df69b23a488887411c96004b3c`
- 1 variant(s): 250323 B, sha256 `6fe6062a0f95e3bf872178ca8e02ef258c75c835dd461d3543f6f837b267e399`
- 2 variant(s): 250323 B, sha256 `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb`
- 1 variant(s): 250755 B, sha256 `9a8e300eb7ca669a58f330c3184e37f792c6b1d769b9dc2217d77f839402f052`

## 4. Sealed kernel sweep: per-variant table

Each emitted answer was run sequentially one at a time through (absolute statement/object/answer paths and absolute workdir):

```sh
tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement <abs variant.query> --library-dir .bench/xcii34/gen \
  --object <abs variant.object> --answer <abs variant.answer> \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii664/sealed_schedule_reordering_<idx>
```

### 4.1 Variant objects, layouts, queries, answers

| op / idx | object sha256 | ret full/stripped | span / exit | emitter rc | answer sha256 | answer bytes | query sha256 | query==frozen |
|---|---|---|---:|---:|---|---:|---|---|
| schedule_reordering / 000 | `f2e70fa4abb04fa14a5dd88732de5c3e05b085c6179d644bfb999051f9f25810` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `9a8e300eb7ca669a58f330c3184e37f792c6b1d769b9dc2217d77f839402f052` | 250755 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 001 | `08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `38eac32f382efcd71407151c7097079aac85f55f96a9962c84e98353850555e9` | 249701 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 002 | `c18552ac579b19e49dcc7b55f15f56945ea1bfd4d8b22bf3c39ed1f334d135cd` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 003 | `7e2434b3e3f52a3f0d332a7c2dd5ca63a75db4ca906ada123d3f83d453194ecc` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `af93857e6607b6cb98cb20810f178fd619859c8fc1dbd298faea2dc4533c7bcb` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 004 | `b7252b74fa38b377f0dd1b968d6b4f26b00b2d5d1b82fbff9a2ec9fd6f728a42` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `5480231a97c082dbb402cf008819e8e006b826df69b23a488887411c96004b3c` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 005 | `bf87f10cc932e19130a8829413d67b92f31a71519599e195ae57be14bacff43a` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `16a1a17d80fe535b34e561a700d1a3ebebe87da8989df99d9e7fa2127ac93d83` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 006 | `d09a353c578231594839b2852bb33c4c4f8fb5b437d90b180387f9f987c2c59b` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `16a1a17d80fe535b34e561a700d1a3ebebe87da8989df99d9e7fa2127ac93d83` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 007 | `0afcd60d5bf099df396ddc0084d664f32305d1d0adbbe2a11cc8a090d73d5ef2` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `2f3693cc962256cfc80639396504c464413dd135c8fc43f33ccea38abbd54d57` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 008 | `22d1ba32383aa8526b02e6fc353885863d60fb09598eb317f22e63f8891e1cd3` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `2f3693cc962256cfc80639396504c464413dd135c8fc43f33ccea38abbd54d57` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 009 | `1bbb981c5f850f8d4fae82ca7e836515942f940521f43da0658f561e93cb70a8` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `2f3693cc962256cfc80639396504c464413dd135c8fc43f33ccea38abbd54d57` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 010 | `3cf91816cf39bf2cf7f715deaa642b8b6a271413c2a6ee2c61da84ddd472977b` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `6fe6062a0f95e3bf872178ca8e02ef258c75c835dd461d3543f6f837b267e399` | 250323 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |
| schedule_reordering / 011 | `43ef2eae15a07446f4ef818d14d54e92cafdff554a0aca50b4d153f6597a3339` | 0x83 / 0x7f | 0x80 / 0x7e | 0 | `35592c7a0657bf1dd16f2436518e37844b18f78c0ae9d53d3190f1a7103a667c` | 249701 | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | true |

### 4.2 Kernel status, verdict, binding, admission class, elapsed

| op / idx | kernel status | hyp | frees | axiom mask | object bound | checked | admission class | elapsed_s |
|---|---|---|---:|---:|---|---|---|---|---:|
| schedule_reordering / 000 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 122.934 |
| schedule_reordering / 001 | residual-goals | - | - | - | false | false | MissingVerdict | 118.237 |
| schedule_reordering / 002 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 124.485 |
| schedule_reordering / 003 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 124.32 |
| schedule_reordering / 004 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 123.952 |
| schedule_reordering / 005 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 123.774 |
| schedule_reordering / 006 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 124.09 |
| schedule_reordering / 007 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 123.478 |
| schedule_reordering / 008 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 122.848 |
| schedule_reordering / 009 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 124.277 |
| schedule_reordering / 010 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 124.169 |
| schedule_reordering / 011 | checked | 0 | 0 | 1,2,3 | true | true | ObjectMismatch | 124.441 |

Residual: only `schedule_reordering` / 001 has a residual goal (exact block in 4.4); every other row has none.

### 4.3 Per-variant verdict lines (verbatim)

| op / idx | verdict line (verbatim; `-` when no verdict) |
|---|---|
| schedule_reordering / 000 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f2e70fa4abb04fa14a5dd88732de5c3e05b085c6179d644bfb999051f9f25810` |
| schedule_reordering / 001 | - (`===RESIDUAL===` 1 subgoal, no verdict; see 4.4) |
| schedule_reordering / 002 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c18552ac579b19e49dcc7b55f15f56945ea1bfd4d8b22bf3c39ed1f334d135cd` |
| schedule_reordering / 003 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=7e2434b3e3f52a3f0d332a7c2dd5ca63a75db4ca906ada123d3f83d453194ecc` |
| schedule_reordering / 004 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b7252b74fa38b377f0dd1b968d6b4f26b00b2d5d1b82fbff9a2ec9fd6f728a42` |
| schedule_reordering / 005 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=bf87f10cc932e19130a8829413d67b92f31a71519599e195ae57be14bacff43a` |
| schedule_reordering / 006 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d09a353c578231594839b2852bb33c4c4f8fb5b437d90b180387f9f987c2c59b` |
| schedule_reordering / 007 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0afcd60d5bf099df396ddc0084d664f32305d1d0adbbe2a11cc8a090d73d5ef2` |
| schedule_reordering / 008 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=22d1ba32383aa8526b02e6fc353885863d60fb09598eb317f22e63f8891e1cd3` |
| schedule_reordering / 009 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=1bbb981c5f850f8d4fae82ca7e836515942f940521f43da0658f561e93cb70a8` |
| schedule_reordering / 010 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=3cf91816cf39bf2cf7f715deaa642b8b6a271413c2a6ee2c61da84ddd472977b` |
| schedule_reordering / 011 | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=43ef2eae15a07446f4ef818d14d54e92cafdff554a0aca50b4d153f6597a3339` |

All 11 checked rows have `status=checked`, `theorem=BIGNUM_CMADD_CORRECT`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, `object_bound=true` (verdict `object_sha256` equals the variant object digest), and conclusion sha256 `ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e` (the original statement conclusion, unchanged because layout/query is unchanged). Their adjudicator admission class is `ObjectMismatch` (the expected object binding CSV pins the original object `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`); no `ConclusionMismatch` occurred.

### 4.4 Failing variant (exact residual, not re-run or suppressed)

`schedule_reordering` / 001, candidate 4, object `08eda8bdc68861844f094756a2d4e23c151de61ca8a80133e8f0074635706560` (1480 B), emitter rc 0, answer `38eac32f382efcd71407151c7097079aac85f55f96a9962c84e98353850555e9` (249701 B). Mutation: single move run 24: 2->0 `mov rax, [r8+8*r10]`. Kernel status `residual-goals`, `checked=false`, `object_bound=false`, admission `MissingVerdict`, sealed_rc `5`, kernel_rc `0`, kernel cap line `cap.sh: group=895767 rc=0 sampled_group_peak_rss_kb=362724 max_process_vmhwm_kb=362724 elapsed_s=104.472`, outer cap line `cap.sh: group=894905 rc=5 sampled_group_peak_rss_kb=39868 max_process_vmhwm_kb=6280 elapsed_s=118.233`, transcript `.bench/xcii664/logs/kernel_sched_001.log` sha256 `654ea44ec62dbce7d40c801120b4f0c02f06cc206416f1c065616049965b0c26`.

Adjudicator line (verbatim):

```text
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
```

Residual (verbatim excerpt from `.bench/xcii664/logs/kernel_sched_001.log`; full 1-subgoal block is lines of the transcript between `===RESIDUAL===` and `===END===`):

```text
===RESIDUAL===
1 subgoal (1 total)

  0 [`p < 2 EXP 64`]
  1 [`val (word p) = p`]
  2 [`z < 2 EXP 64`]
  3 [`val (word z) = z`]
  4 [`c < 2 EXP 64`]
  5 [`val (word c) = c`]
  6 [`n < 2 EXP 64`]
  7 [`val (word n) = n`]
  8 [`x < 2 EXP 64`]
  9 [`val (word x) = x`]
 10 [`nonoverlapping_modulo (2 EXP 64) (pc,128) (z,8 * p)`]
 11 [`word x = word z \/ nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p)`]
 12 [`~(MIN p n = 0)`]
 13 [`~(MIN p n = 1)`]
 14 [`0 < MIN p n - 1`]

`forall i.
     0 <= i /\
     i < MIN p n - 1 /\
     ~(i = MIN p n - 1) /\
     ~(MIN p n - 1 = 0) /\
     0 < MIN p n - 1
     ==> ensures x86
         (\s.
              bytes_loaded s (word pc) (BUTLAST bignum_cmadd_tmc) /\
... (full subgoal in transcript)
```

## 5. Pass-rate tables and failure classes

| operator | total | emitted | emitted/total | kernel checked | checked/total | checked/emitted | residual-goals | tactic-failed | capped | no-verdict | compile/link failed | not-emitted | not-run |
|---|---:|---:|---|---:|---|---|---:|---:|---:|---:|---:|---:|---:|
| register_permutation | 0 | 0 | 0/0 (0.0%) | 0 | 0/0 (0.0%) | 0/0 (0.0%) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| schedule_reordering | 12 | 12 | 12/12 (100.0%) | 11 | 11/12 (91.67%) | 11/12 (91.67%) | 1 | 0 | 0 | 0 | 0 | 0 | 0 |
| instruction_substitution | 0 | 0 | 0/0 (0.0%) | 0 | 0/0 (0.0%) | 0/0 (0.0%) | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| overall | 12 | 12 | 12/12 (100.0%) | 11 | 11/12 (91.67%) | 11/12 (91.67%) | 1 | 0 | 0 | 0 | 0 | 0 | 0 |

**Overall (fresh selected population):** emitted/total = **12/12 = 100.0%**; kernel-checked/total = **11/12 = 91.67%**; kernel-checked/emitted = **11/12 = 91.67%**. Per operator: `schedule_reordering` 11/12 (91.67%); `register_permutation` and `instruction_substitution` had 0 new selected objects (exhaustive controls, all duplicate-skipped at generation — 0/0 fresh runs, not failures).

Failure/refusal classes:

- Emitter refusals: **0/12** (`refusal_class_counts = {}`).
- Kernel failures: **1/12 residual-goals** (`schedule_reordering` / 001: kernel rc=0, `===RESIDUAL===` 1 subgoal, no `===VERDICT===`/`===CLOSED===`, adjudicator `MissingVerdict`); **0 tactic exceptions**, **0 capped/timeouts**, **0 no-verdict-without-residual**, **0 compile/link failures**, **0 not-run**, **0 not-emitted**.
- Admission classes: `ObjectMismatch` = 11, `MissingVerdict` = 1. No `ConclusionMismatch`.

## 6. Exact commands and verbatim key outputs

Generator unit tests:

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl \
  tools/cap.sh --timeout 600 12G -- python3 research/experiments/xcii664/test_generator.py
```

```text
test_baseline_answer_contract_unchanged (__main__.CmaddGeneratorTests.test_baseline_answer_contract_unchanged) ... ok
test_exhaustive_controls_are_five_and_one (__main__.CmaddGeneratorTests.test_exhaustive_controls_are_five_and_one) ... ok
test_fresh_seeds_and_experiment_tag (__main__.CmaddGeneratorTests.test_fresh_seeds_and_experiment_tag) ... ok
test_frozen_layout_tokens (__main__.CmaddGeneratorTests.test_frozen_layout_tokens) ... ok
test_generated_original_query_is_identical (__main__.CmaddGeneratorTests.test_generated_original_query_is_identical) ... ok
test_generated_query_changes_only_layout_numerals (__main__.CmaddGeneratorTests.test_generated_query_changes_only_layout_numerals) ... ok
test_identity_register_assignment_refused (__main__.CmaddGeneratorTests.test_identity_register_assignment_refused) ... ok
test_prior_xcii655_digests_are_loaded_for_dedupe (__main__.CmaddGeneratorTests.test_prior_xcii655_digests_are_loaded_for_dedupe) ... ok
test_register_permutations_are_five_sound_non_identity (__main__.CmaddGeneratorTests.test_register_permutations_are_five_sound_non_identity) ... ok
test_substitution_helper_finds_xor_site (__main__.CmaddGeneratorTests.test_substitution_helper_finds_xor_site) ... ok

----------------------------------------------------------------------
Ran 10 tests in 0.009s

OK
cap.sh: group=977727 rc=0 sampled_group_peak_rss_kb=23168 max_process_vmhwm_kb=24456 elapsed_s=0.046
```

Generation (capped):

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl \
  tools/cap.sh --timeout 600 12G -- python3 research/experiments/xcii664/generate_cmadd_variants.py
```

Verbatim output (`.bench/xcii664/generate.out`):

```text
register_permutation: 5 non-identity permutations
schedule_reordering: 200 candidates (seed=6642, window=3, target=12)
instruction_substitution: 1 sound site(s), 1 candidate(s)
[schedule_reordering] variant 000 (cand 003): ret=0x7f span=0x80 exit=0x7e object=f2e70fa4abb0 emitted
[schedule_reordering] variant 001 (cand 004): ret=0x7f span=0x80 exit=0x7e object=08eda8bdc688 emitted
[schedule_reordering] variant 002 (cand 007): ret=0x7f span=0x80 exit=0x7e object=c18552ac579b emitted
[schedule_reordering] variant 003 (cand 009): ret=0x7f span=0x80 exit=0x7e object=7e2434b3e3f5 emitted
[schedule_reordering] variant 004 (cand 016): ret=0x7f span=0x80 exit=0x7e object=b7252b74fa38 emitted
[schedule_reordering] variant 005 (cand 017): ret=0x7f span=0x80 exit=0x7e object=bf87f10cc932 emitted
[schedule_reordering] variant 006 (cand 018): ret=0x7f span=0x80 exit=0x7e object=d09a353c5782 emitted
[schedule_reordering] variant 007 (cand 019): ret=0x7f span=0x80 exit=0x7e object=0afcd60d5bf0 emitted
[schedule_reordering] variant 008 (cand 020): ret=0x7f span=0x80 exit=0x7e object=22d1ba32383a emitted
[schedule_reordering] variant 009 (cand 021): ret=0x7f span=0x80 exit=0x7e object=1bbb981c5f85 emitted
[schedule_reordering] variant 010 (cand 022): ret=0x7f span=0x80 exit=0x7e object=3cf91816cf39 emitted
[schedule_reordering] variant 011 (cand 023): ret=0x7f span=0x80 exit=0x7e object=43ef2eae15a0 emitted

register_permutation       attempts=5 generated=5 consumed=5 selected=0 emitted=0 refused=0 duplicates=5 skipped=5 classes={}
schedule_reordering        attempts=24 generated=200 consumed=24 selected=12 emitted=12 refused=0 duplicates=12 skipped=12 classes={}
instruction_substitution   attempts=1 generated=1 consumed=1 selected=0 emitted=0 refused=0 duplicates=1 skipped=1 classes={}
total_variants=12 distinct=12
manifest=research/experiments/xcii664/generator-manifest.json
cap.sh: group=887288 rc=0 sampled_group_peak_rss_kb=198144 max_process_vmhwm_kb=171128 elapsed_s=2.917
```

Kernel sweep was run sequentially in five resumable chunks (one HOL process at a time; resumable via `.bench/xcii664/results.jsonl`):

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl python3 research/experiments/xcii664/run_sweep.py --max 1
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl python3 research/experiments/xcii664/run_sweep.py --max 3
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl python3 research/experiments/xcii664/run_sweep.py --max 3
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl python3 research/experiments/xcii664/run_sweep.py --max 3
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii664/sessions.jsonl python3 research/experiments/xcii664/run_sweep.py --max 2
```

Per-chunk progress and freeze lines (verbatim, `.bench/xcii664/sweep_step1..5.out`):

```text
sweep: ledger=.bench/xcii664/sessions.jsonl records_before=4
sweep: freeze ok emit_x86=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=82b220f3b49b
[  1/12] schedule_reordering      000 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 122.9s
sweep: freeze unchanged after run
sweep: ledger=.bench/xcii664/sessions.jsonl records_before=8
sweep: freeze ok emit_x86=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=82b220f3b49b
[  2/12] schedule_reordering      001 residual-goals hyp=None frees=None mask=None bound=False adm=MissingVerdict 118.2s
[  3/12] schedule_reordering      002 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.5s
[  4/12] schedule_reordering      003 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.3s
sweep: freeze unchanged after run
sweep: ledger=.bench/xcii664/sessions.jsonl records_before=20
sweep: freeze ok emit_x86=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=82b220f3b49b
[  5/12] schedule_reordering      004 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.0s
[  6/12] schedule_reordering      005 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.8s
[  7/12] schedule_reordering      006 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.1s
sweep: freeze unchanged after run
sweep: ledger=.bench/xcii664/sessions.jsonl records_before=32
sweep: freeze ok emit_x86=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=82b220f3b49b
[  8/12] schedule_reordering      007 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.5s
[  9/12] schedule_reordering      008 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 122.8s
[ 10/12] schedule_reordering      009 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.3s
sweep: freeze unchanged after run
sweep: ledger=.bench/xcii664/sessions.jsonl records_before=44
sweep: freeze ok emit_x86=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=82b220f3b49b
[ 11/12] schedule_reordering      010 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.2s
[ 12/12] schedule_reordering      011 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.4s
sweep: freeze unchanged after run
```

Final chunk verbatim output (`.bench/xcii664/sweep_step5.out`):

```text
sweep: ledger=.bench/xcii664/sessions.jsonl records_before=44
sweep: freeze ok emit_x86=358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=82b220f3b49b
[ 11/12] schedule_reordering      010 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.2s
[ 12/12] schedule_reordering      011 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.4s
sweep: freeze unchanged after run
counts: {"instruction_substitution": {"capped": 0, "compile_or_link_failed": 0, "emitted": 0, "kernel_checked": 0, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 0}, "register_permutation": {"capped": 0, "compile_or_link_failed": 0, "emitted": 0, "kernel_checked": 0, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 0}, "schedule_reordering": {"capped": 0, "compile_or_link_failed": 0, "emitted": 12, "kernel_checked": 11, "kernel_not_checked": 1, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 1, "tactic_failed": 0, "total": 12}}
overall: {"capped": 0, "compile_or_link_failed": 0, "emitted": 12, "kernel_checked": 11, "kernel_not_checked": 1, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 1, "tactic_failed": 0, "total": 12}
pass_rates: {"instruction_substitution": {"emitted_over_total": "0/0", "emitted_percent": 0.0, "kernel_checked_over_emitted": "0/0", "kernel_checked_over_emitted_percent": 0.0, "kernel_checked_over_total": "0/0", "kernel_checked_over_total_percent": 0.0}, "overall": {"emitted_over_total": "12/12", "emitted_percent": 100.0, "kernel_checked_over_emitted": "11/12", "kernel_checked_over_emitted_percent": 91.67, "kernel_checked_over_total": "11/12", "kernel_checked_over_total_percent": 91.67}, "register_permutation": {"emitted_over_total": "0/0", "emitted_percent": 0.0, "kernel_checked_over_emitted": "0/0", "kernel_checked_over_emitted_percent": 0.0, "kernel_checked_over_total": "0/0", "kernel_checked_over_total_percent": 0.0}, "schedule_reordering": {"emitted_over_total": "12/12", "emitted_percent": 100.0, "kernel_checked_over_emitted": "11/12", "kernel_checked_over_emitted_percent": 91.67, "kernel_checked_over_total": "11/12", "kernel_checked_over_total_percent": 91.67}}
admission_class_counts: {"MissingVerdict": 1, "ObjectMismatch": 11}
stop: completed all 12 variants
manifest: research/experiments/xcii664/variant-manifest.json
```

Ledger summary and rc counts (`.bench/xcii664/ledger_summary.txt` and JSONL scan):

```sh
python3 tools/session_budget.py --ledger .bench/xcii664/sessions.jsonl
```

```text
kernel_sessions=54 elapsed_s=3035.037 max_session_s=124.481 nonzero_rc=12
ledger_lines 54 rc_counts {0: 42, 5: 12}
```

Checks not touching generated docs:

```sh
git --no-pager diff --stat -- research/experiments/xcii655 research/experiments/xcii464   # empty: historical XCII.655/464 untouched
python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json             # verify=ok artifacts=2
python3 tools/research_dashboard.py --check
```

`research_dashboard.py --check` exits 1 with `DRIFT: research/DASHBOARD.md ...` and `DRIFT: research/dashboard.json ...`; the canonical dashboard derives its open-item tables from `TODO.md`, and commit `82b220f` added the T11.107.4 TODO entry after the last dashboard regeneration. This is unrelated TODO drift; generated docs were not hand-edited, per the brief.

Blob-size check: no file under `research/sealed/artifacts/sha256/` exceeds 8,388,608 bytes (largest is 1,753,528 B); the new blobs are 1,740,992 B and 1,753,528 B.

## 7. Changed files

Orchestrator handles git (no commit/push/tag/branch):

- `research/sealed/frozen.json` (modified; new engine digests, same schema/toolchain/Cargo.lock)
- `research/sealed/artifacts/sha256/9dc24b3080e23e1ba495324284727002aad4a2c551950b740f0c493c72eb3082.xz` (new, 1,740,992 B)
- `research/sealed/artifacts/sha256/358f5c764b2e410db9fa5d7d0e010d072ab3d74aebd44b1886d29bf3db324864.xz` (new, 1,753,528 B)
- `research/experiments/xcii664/README.md` (new)
- `research/experiments/xcii664/generate_cmadd_variants.py` (new; adapted from XCII.655)
- `research/experiments/xcii664/run_sweep.py` (new; adapted from XCII.655, absolute paths/workdir)
- `research/experiments/xcii664/test_generator.py` (new; 10 tests)
- `research/experiments/xcii664/sweep-freeze.json` (new)
- `research/experiments/xcii664/generator-manifest.json` (new)
- `research/experiments/xcii664/variant-manifest.json` (new)
- `research/receipts/xcii664-cmadd-fresh-seed.md` (new)

Not touched: `research/experiments/xcii655/**` (scripts and manifests unchanged), `research/experiments/xcii464/**`, `src/**`, `TODO.md`, root `README.md`, `CHANGELOG.md`, coverage/evidence ledger cells, historical receipts/manifests, `.bench/xcii655/**`. Scratch `.bench/xcii664/**` and staged variant objects `.bench/s2n-bignum/x86/generic/bignum_cmadd_xcii664_*.o` are git-ignored. No source code change was made, so the cmadd implementation, `tools_arith_derive`, `tools_emit`, lib and clippy suites were not re-run beyond the release build and the freeze test.

## 8. Honesty, limits and boundary

- **Out-of-sample schedule-mutation robustness only.** This measures whether the newly frozen `cmadd` emitter/template closes fresh, independence-checked schedule reorderings of the same algorithm under the frozen statement/layout. It is **NOT benchmark coverage**, **NOT blind synthesis**, and **NOT independent construction**.
- **Scope of the fresh population.** The genuinely new out-of-sample population is the 12 schedule-reordering variants from seed 6642 (disjoint from the original object and all 18 XCII.655 digests). `register_permutation` (5 non-identity permutations) and `instruction_substitution` (1 dead-flag-guarded site) are exhaustive for this source and identical to XCII.655; their 6 objects were skipped as prior duplicates and are not new out-of-sample evidence. No claim is made for register/substitution re-testing beyond confirming exhaustiveness/unchanged digests.
- **Result.** 11/12 fresh schedule variants closed with a checked verdict bound to the variant object (`hyp=0`, `frees=0`, `axiom_mask=1,2,3`); 1/12 (the 2->0 move of `mov rax, [r8+8*r10]`) left a single residual subgoal. This is scoped to this engine, seed set and population; it is not a general impossibility claim. It does show the XCII.661–663 order-sensitivity fix generalizes to 11 of 12 unseen single/multi-move schedules here, compared with 2/12 for the pre-fix engine on the XCII.655 schedule population.
- The generated-query arm changes only the two layout numerals `(word pc,span)` and `pc + exit`; for all 12 selected schedule variants the layout is unchanged, so the generated query is byte-identical to the frozen query (`query_equals_frozen = true`). This is a specification-layout adaptation, not an official benchmark pass@1 result.
- Adjudicator identity refusals are expected for mutated objects and are **not proof failures**: the expected object binding CSV pins the original `bignum_cmadd` object. Checked rows are counted only with `status=checked`, `theorem=BIGNUM_CMADD_CORRECT`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, and `object_sha256 == variant object`. The 11 checked rows report `ObjectMismatch`; the residual row reports `MissingVerdict`. No `ConclusionMismatch` occurred because all queries equal the frozen statement.
- **No caps/timeouts, no unreached variants.** All 12 selected variants were emitted and kernel-checked; `not-run = 0`, `not-emitted = 0`, `capped = 0`. Stop point: `completed all 12 variants`. Seed 6642 (and 6641/6643) are now development-exposed and should not be reused as held-out seeds later.
- The no-argument XCII.664 generator defaults write only to `.bench/xcii664/**` and `research/experiments/xcii664/*-manifest.json`; historical XCII.655 scripts/manifests were left untouched (`git diff --stat` empty).
- No Rust/source change occurred in this task; the release engine was rebuilt from committed `src/**` at base commit `82b220f` and frozen. Live binaries/lock matched `research/sealed/frozen.json` before and after generation and before and after the kernel sweep.

## 9. Automatic session footer

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=54 elapsed_s=3035.037 max_session_s=124.481 nonzero_rc=12
<!-- END TEKMERION_HARNESS_SESSIONS -->
