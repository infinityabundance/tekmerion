# XCII.704 — cmadd fresh seed 6923 register sweep on the final frozen engine (T11.112.5)

- **Date:** 2026-12-17
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`
- **Base commit:** `0b5bf6e4b52ebb1af6be1e1f58024ee68066fe01` (short `0b5bf6e4`)
- **State at write time (`tools/receipt_state.sh`):**
  `base=0b5bf6e4b52ebb1af6be1e1f58024ee68066fe01 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty`
- **supersedes:** `[]`
- **superseded_by:** `null`
- **Deliverable:** T11.112.5 second half — run a fresh seed (`6923`) cmadd
  `register_permutation` sweep of 8 variants once on the final frozen engine
  after XCII.703 fixed the cmadd instruction-substitution gap and refroze the
  engine; report honest per-variant emission and sealed kernel verdicts, storage
  under a new experiment directory `research/experiments/xcii704/`.
- **Result in one line:** against the final frozen engine (`emit` `04f3aac9…`,
  `emit_x86` `7c916d32…`, `frozen.json` `144f28c7…`, baseline answer
  `316f7887…`/249,701 B unchanged), seed `6923` generated 24 ABI-safe fresh
  assignments, skipped 16 prior-manifest duplicate objects, selected 8 fresh
  distinct register variants; all 8 emitted (`8/8`) and all 8 were sequentially
  kernel-checked (`8/8`, `status=checked hyp=0 frees=0 axiom_mask=1,2,3`,
  object-bound, 0 caps, 0 residual goals, `admission_class=ConclusionMismatch`
  expected from the adapted statement); no coverage/synthesis claim.

Seed `6923` and these 8 variants are development-exposed by this run. The
substitution variants fixed/run in XCII.703 are development-exposed controls and
are **not** part of this rate. No human proof file was read and the proof tree
was never accessed. Scratch is under the git-ignored `.bench/xcii704/**`.

## 0. Resources, caps and limits

Resource preflight before generation (verbatim):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          59          42           1          17          66
Swap:            125           8         117
$ tools/mem_guard.sh --cap 8G
mem_guard: available_gb=66 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=22 chosen_gb=8 verdict=allow reason=ok
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T  112G  92% /mnt/1tb_kingston
```

Before the sweep started, `run_sweep.py` checked `free -g` and
`tools/mem_guard.sh --cap 8G` and recorded in `sweep-freeze.json`:

```text
mem_guard: available_gb=65 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=21 chosen_gb=8 verdict=allow reason=ok
Mem:             125          59          41           1          17          65
Swap:            125           8         117
```

Before each of the 8 variants the sweep re-checked the memory guard; all 8
returned `verdict=allow` (available 65, 65, 66, 66, 66, 65, 65, 65 GB). Each
kernel ran one at a time under `tools/cap.sh --timeout 900 8G -- ...` (8G cap,
900 s timeout, never raised); all 8 capped kernel runs reported `rc=0` and no
timeout/cap fired (`capped=0`). The cap ledger is
`.bench/xcii704/sessions.jsonl` (`records_before=2`, `records_after=34`,
32 records added by the 8 sequential kernel runs; the 2 pre-sweep records are
the capped generator and generator-test invocations). Disk free at preflight
was 112G, above the 3 GB floor.

## 1. Before-state and frozen engine

The frozen engine at the current HEAD (unchanged from XCII.703):

```text
$ sha256sum research/sealed/frozen.json target/release/emit target/release/emit_x86 Cargo.lock
144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d  research/sealed/frozen.json
04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb  target/release/emit
7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
$ stat -c '%s %n' target/release/emit target/release/emit_x86 research/sealed/frozen.json .bench/xcii522/cmadd.statement.txt
6136960 target/release/emit
6282952 target/release/emit_x86
5663 research/sealed/frozen.json
893 .bench/xcii522/cmadd.statement.txt
```

`generate_cmadd_variants.py` verified the live freeze against
`research/sealed/frozen.json` before and after generation
(`freeze_identical_before_after=True`), and confirmed the baseline original
answer before generating variants (`rc=0`,
`answer_sha256=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`,
`answer_bytes=249701`); `run_sweep.py` re-verified baseline and freeze before
the first kernel.

`sweep-freeze.json` was written before any kernel check with:

```text
experiment XCII.704 base_commit 0b5bf6e4b52ebb1af6be1e1f58024ee68066fe01
frozen_json {'path': 'research/sealed/frozen.json', 'sha256': '144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d'}
engine_binaries [('emit_x86', '7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425', 6282952, True), ('emit', '04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb', 6136960, True), ('Cargo.lock', '1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1', 2392, True)]
cargo_lock {'path': 'Cargo.lock', 'sha256': '1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1', 'bytes': 2392}
baseline_answer {'path': '.bench/xcii704/answer/original.answer', 'sha256': '316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4', 'bytes': 249701, 'expected_sha256': '316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4', 'expected_bytes': 249701, 'match': True}
mem_guard {'mem_guard_rc': 0, 'mem_guard': 'mem_guard: available_gb=65 full_avg10=0.00 class=custom class_cap_gb=8 recommended_gb=21 chosen_gb=8 verdict=allow reason=ok', 'free_g': 'total        used        free      shared  buff/cache   available\nMem:             125          59          41           1          17          65\nSwap:            125           8         117', 'allow': True}
caps {'cap': '8G', 'timeout_s': 900} library_dir .bench/xcii34/gen ledger .bench/xcii704/sessions.jsonl
written_before_any_kernel_check True
```

## 2. Generator, dedupe, statement adaptation and emission

New experiment directory `research/experiments/xcii704/` contains
`generate_cmadd_variants.py` (derived from
`research/experiments/xcii692/generate_cmadd_variants.py`, left untouched),
`run_sweep.py`, `test_generator.py`, and the generated manifests. Fresh seed
`6923` is added with `PRIOR_SEEDS` containing all prior seeds including `6911`,
`6912`, `6921`, `6922`; no seed is reused. Output root is `.bench/xcii704`;
object-digest dedupe scans every JSON manifest under
`research/experiments/xcii*/` excluding `xcii704`, including `xcii691`,
`xcii692` and `xcii703`, plus the original object.

Generator command and output (verbatim):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii704/sessions.jsonl \
    tools/cap.sh --timeout 1800 6G -- python3 research/experiments/xcii704/generate_cmadd_variants.py
cap.sh: preflight memory available_gb=66 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
register_permutation: pool=['rbx', 'r10', 'r11', 'r12', 'r13', 'r14', 'r15'] caller=['r10', 'r11'] callee=['rbx', 'r12', 'r13', 'r14', 'r15'] safe_total=30 fresh=24 entry=0x1 frozen_entry=0x1
[register_permutation] variant 000 (cand 004): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R12'] object=f20025f4e0ea emitted
[register_permutation] variant 001 (cand 007): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R15'] object=0e3831027e87 emitted
[register_permutation] variant 002 (cand 013): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R14'] object=9aaa00a84aec emitted
[register_permutation] variant 003 (cand 017): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R15'] object=f05821fdae7f emitted
[register_permutation] variant 004 (cand 020): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R13'] object=92773289fa0c emitted
[register_permutation] variant 005 (cand 021): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R15'] object=b8249f3fcf26 emitted
[register_permutation] variant 006 (cand 022): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R14'] object=361ffe24672b emitted
[register_permutation] variant 007 (cand 023): ret=0x81 span=0x82 entry=0x2 exit=0x7f maychange_add=['R15'] object=0e3243064c26 emitted

register_permutation       attempts=24 generated=24 consumed=24 selected=8 emitted=8 refused=0 duplicates=16 skipped=16 classes={}
total_variants=8 distinct=8
manifest=research/experiments/xcii704/generator-manifest.json
cap.sh: group=612628 rc=0 sampled_group_peak_rss_kb=183412 max_process_vmhwm_kb=186228 elapsed_s=2.149
```

Generator manifest identity/dedupe summary (actual command output):

```text
seeds {'register_permutation': 6923, 'prior_seeds': [464, 4641, 4661, 5331, 5332, 5333, 5334, 5335, 5336, 6551, 6552, 6553, 6641, 6642, 6643, 6661, 6662, 6663, 6691, 6692, 6721, 6911, 6912, 6921, 6922], 'fresh_seed_note': 'seed 6923 distinct from all prior madd/cmadd seeds in the experiment manifests and the brief: {464, 4641, 4661, 5331-5336, 6551-6553, 6641-6643, 6661-6663, 6691, 6692, 6721, 6911, 6912, 6921, 6922}'}
baseline 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 249701 0
freeze_identical True
provenance emitter 7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425 6282952
dedupe files_scanned 53 files_with_digests 35
prior_digests_count 635 union 635
total_selected 8 distinct 8 all_distinct True
original_not_in_variants True prior_overlap_selected 0
duplicates_skipped_by_kind {'original': 0, 'prior-manifest': 16, 'previously-selected-this-run': 0}
```

All 24 candidates were attempted/consumed because the fresh seed shuffle placed
all 16 objects that duplicate prior-manifest selections before the 8 remaining
fresh objects; the duplicates are skipped, with `prior_overlap_selected=0`.
No post-hoc replacement was done; the 8 selected variants are exactly the
sound distinct fresh objects produced by seed `6923` (candidate indices 4, 7,
13, 17, 20, 21, 22, 23; 0 refused, 0 assemble/layout/label failures).

Per-variant emission and statement adaptation (`generator-manifest.json`;
all 8 `emitted`, all answers 250,286 B; queries adapt entry `pc + 0x2`, span
`0x82`, exit `pc + 0x7f`, and widen `MAYCHANGE` by the save-slot register only,
preserving the original allowed registers; all other statement terms are
unchanged and reverse-round-trip checked):

| idx | roles i/h/r | slot | object sha256 | query sha256 | answer sha256 | bytes | emitted | statement adaptation |
|---:|---|---|---|---|---|---:|---|---|
| 000 | r10/r11/r12 | r12 | `f20025f4e0ea8bc4a944d2f0a77c35c425c5690504ff34261bdfc8a5a8293bbe` | `9ce82768f661614393598861ee8398dd478b3c1173ab422519b4eb237f7b4c58` | `f6438122d552eb008e1e6b085f9ee5ef8a3fdb609a68d418eaa0176e36573599` | 250286 | yes | entry `0x2`, span `0x82`, exit `0x7f`, MAYCHANGE `+['R12']` |
| 001 | r11/r15/r10 | r15 | `0e3831027e8798f375a1a74d073232ddbbd821b16913676522c91ce1e6c010b6` | `129efdfd04faf7928bd2661c9e1281f05ea4d77c85065d75f65a14df3427f7de` | `f4dd47f87902c696dfc0e4bd5269698023811a122ffedd153d017e30a04a6256` | 250286 | yes | entry `0x2`, span `0x82`, exit `0x7f`, MAYCHANGE `+['R15']` |
| 002 | r10/r11/r14 | r14 | `9aaa00a84aecd8be80911047192b19e3c403e4045ddf5eb412be2e916e48fe15` | `88464ebcdbccf8f3b3299fa93964e25f9d1290ca72e057bd0b07f6d0f854dfdd` | `a1abc32bceb2ac52faa0db3a3af03fac61a946bed24add4d10ac04a83229ec3c` | 250286 | yes | entry `0x2`, span `0x82`, exit `0x7f`, MAYCHANGE `+['R14']` |
| 003 | r10/r15/r11 | r15 | `f05821fdae7f8751dbe513f11a34615f762cbd581ad24dbe983047f97db5fd67` | `129efdfd04faf7928bd2661c9e1281f05ea4d77c85065d75f65a14df3427f7de` | `136324ab83eeab0a35250d529f0c5891720408b86d1f32b2b0e28e47afcf1252` | 250286 | yes | entry `0x2`, span `0x82`, exit `0x7f`, MAYCHANGE `+['R15']` |
| 004 | r13/r10/r11 | r13 | `92773289fa0cea59e63acb90e1bcf3db3fc44e415bd20fefc4986cb288e76777` | `1e8068c8be46d4317f0ac3727726dcd2ad97fb26bbcf998be58bc45828584626` | `92af947945af914c9dc32f7bdb6b6a0de7a28728dcc1fe13c5a083afc276cd5f` | 250286 | yes | entry `0x2`, span `0x82`, exit `0x7f`, MAYCHANGE `+['R13']` |
| 005 | r15/r10/r11 | r15 | `b8249f3fcf26c4d25495814803c9a6b0b1a7dece0d61f9970e5e8acbdd73ee48` | `129efdfd04faf7928bd2661c9e1281f05ea4d77c85065d75f65a14df3427f7de` | `6ede8e807f67ef2bc5f6dbf9f11aca919ac484203f42fdc6c2a2edb7ea9b6784` | 250286 | yes | entry `0x2`, span `0x82`, exit `0x7f`, MAYCHANGE `+['R15']` |
| 006 | r14/r11/r10 | r14 | `361ffe24672b38e945f8e203122432acebe8320a0bfd12e3248d2d5cd9b41d19` | `88464ebcdbccf8f3b3299fa93964e25f9d1290ca72e057bd0b07f6d0f854dfdd` | `73ceb0417e56a0b557f8437a0405711168a07738b5f91a036bc686a7ee0fa3a9` | 250286 | yes | entry `0x2`, span `0x82`, exit `0x7f`, MAYCHANGE `+['R14']` |
| 007 | r10/r11/r15 | r15 | `0e3243064c269d8f40a9a174bc3b61349f13028c52e283887095463e9b2ab8a1` | `129efdfd04faf7928bd2661c9e1281f05ea4d77c85065d75f65a14df3427f7de` | `f56938825c5a7c181bc7dc17a7e9466fa161ff0c48fd9ddfa6f79d8d0685ad9e` | 250286 | yes | entry `0x2`, span `0x82`, exit `0x7f`, MAYCHANGE `+['R15']` |

## 3. Sequential sealed kernel sweep

`run_sweep.py` wrote `sweep-freeze.json` before any kernel check, then ran one
variant at a time with exactly:

```text
$ tools/cap.sh --timeout 900 8G -- tools/sealed_capture.sh \
    --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
    --statement /mnt/1tb_kingston/Tekmerion/.bench/xcii704/query/register_permutation_000.query \
    --library-dir .bench/xcii34/gen \
    --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_cmadd_xcii704_register_permutation_000.o \
    --answer /mnt/1tb_kingston/Tekmerion/.bench/xcii704/answer/register_permutation_000.generated.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE --cap 8G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii704/sealed_reg_000
```

The same command shape was used for indices `000`–`007` (each variant's
`--statement`, `--object`, `--answer`, and `--workdir` path recorded in
`variant-manifest.json`), never two kernels at once.

Sweep command and output (verbatim):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii704/sessions.jsonl \
    python3 research/experiments/xcii704/run_sweep.py
sweep: ledger=.bench/xcii704/sessions.jsonl records_before=2
sweep: freeze ok emit_x86=7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425 Cargo.lock=1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1 rev=0b5bf6e4b52e
sweep: baseline ok sha256=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 bytes=249701
sweep: sweep-freeze=research/experiments/xcii704/sweep-freeze.json variants=8
[01/08] register_permutation 000 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 133.2s
[02/08] register_permutation 001 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.8s
[03/08] register_permutation 002 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.6s
[04/08] register_permutation 003 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.2s
[05/08] register_permutation 004 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.9s
[06/08] register_permutation 005 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.2s
[07/08] register_permutation 006 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.6s
[08/08] register_permutation 007 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ConclusionMismatch 123.0s
counts: {"register_permutation": {"capped": 0, "compile_or_link_failed": 0, "emitted": 8, "kernel_checked": 8, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 8}}
overall: {"capped": 0, "compile_or_link_failed": 0, "emitted": 8, "kernel_checked": 8, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 8}
pass_rates: {"overall": {"emitted_over_total": "8/8", "emitted_percent": 100.0, "kernel_checked_over_emitted": "8/8", "kernel_checked_over_emitted_percent": 100.0, "kernel_checked_over_total": "8/8", "kernel_checked_over_total_percent": 100.0}, "register_permutation": {"emitted_over_total": "8/8", "emitted_percent": 100.0, "kernel_checked_over_emitted": "8/8", "kernel_checked_over_emitted_percent": 100.0, "kernel_checked_over_total": "8/8", "kernel_checked_over_total_percent": 100.0}}
admission_class_counts: {"ConclusionMismatch": 8}
normalisation_groups: {"register_permutation": {"distinct_answer_hashes": 8, "groups": {"136324ab83eeab0a35250d529f0c5891720408b86d1f32b2b0e28e47afcf1252": {"indices": [3], "size": 1}, "6ede8e807f67ef2bc5f6dbf9f11aca919ac484203f42fdc6c2a2edb7ea9b6784": {"indices": [5], "size": 1}, "73ceb0417e56a0b557f8437a0405711168a07738b5f91a036bc686a7ee0fa3a9": {"indices": [6], "size": 1}, "92af947945af914c9dc32f7bdb6b6a0de7a28728dcc1fe13c5a083afc276cd5f": {"indices": [4], "size": 1}, "a1abc32bceb2ac52faa0db3a3af03fac61a946bed24add4d10ac04a83229ec3c": {"indices": [2], "size": 1}, "f4dd47f87902c696dfc0e4bd5269698023811a122ffedd153d017e30a04a6256": {"indices": [1], "size": 1}, "f56938825c5a7c181bc7dc17a7e9466fa161ff0c48fd9ddfa6f79d8d0685ad9e": {"indices": [7], "size": 1}, "f6438122d552eb008e1e6b085f9ee5ef8a3fdb609a68d418eaa0176e36573599": {"indices": [0], "size": 1}}}}
stop: completed all 8 variants
manifest: research/experiments/xcii704/variant-manifest.json
```

Exact per-variant results (`variant-manifest.json`; all `object_bound=true`,
`status=checked`, `hyp=0`, `frees=0`, `axiom_mask=1,2,3`,
`admission_class=ConclusionMismatch`):

| idx | roles i/h/r | slot | object sha256 | answer sha256 | verdict line |
|---:|---|---|---|---|---|
| 000 | r10/r11/r12 | r12 | `f20025f4e0ea8bc4a944d2f0a77c35c425c5690504ff34261bdfc8a5a8293bbe` | `f6438122d552eb008e1e6b085f9ee5ef8a3fdb609a68d418eaa0176e36573599` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=99fbbdda0130c9bd5ce03b76f49738156437e0631a8fdfdc42900da4e6f20b79 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f20025f4e0ea8bc4a944d2f0a77c35c425c5690504ff34261bdfc8a5a8293bbe` |
| 001 | r11/r15/r10 | r15 | `0e3831027e8798f375a1a74d073232ddbbd821b16913676522c91ce1e6c010b6` | `f4dd47f87902c696dfc0e4bd5269698023811a122ffedd153d017e30a04a6256` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8074c5733b1f497121f16bde2b6c085fd080b92ef18c27d9a81fb6395be5b336 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0e3831027e8798f375a1a74d073232ddbbd821b16913676522c91ce1e6c010b6` |
| 002 | r10/r11/r14 | r14 | `9aaa00a84aecd8be80911047192b19e3c403e4045ddf5eb412be2e916e48fe15` | `a1abc32bceb2ac52faa0db3a3af03fac61a946bed24add4d10ac04a83229ec3c` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=166cad466d0e2fcd55171f5dff42e2b26164e0e274bca2f0aedd72f41b962e1a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9aaa00a84aecd8be80911047192b19e3c403e4045ddf5eb412be2e916e48fe15` |
| 003 | r10/r15/r11 | r15 | `f05821fdae7f8751dbe513f11a34615f762cbd581ad24dbe983047f97db5fd67` | `136324ab83eeab0a35250d529f0c5891720408b86d1f32b2b0e28e47afcf1252` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8074c5733b1f497121f16bde2b6c085fd080b92ef18c27d9a81fb6395be5b336 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f05821fdae7f8751dbe513f11a34615f762cbd581ad24dbe983047f97db5fd67` |
| 004 | r13/r10/r11 | r13 | `92773289fa0cea59e63acb90e1bcf3db3fc44e415bd20fefc4986cb288e76777` | `92af947945af914c9dc32f7bdb6b6a0de7a28728dcc1fe13c5a083afc276cd5f` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=e652cd0d2285789da9a0183c0753c9682c4356be54bffb7053a909132d721afe hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=92773289fa0cea59e63acb90e1bcf3db3fc44e415bd20fefc4986cb288e76777` |
| 005 | r15/r10/r11 | r15 | `b8249f3fcf26c4d25495814803c9a6b0b1a7dece0d61f9970e5e8acbdd73ee48` | `6ede8e807f67ef2bc5f6dbf9f11aca919ac484203f42fdc6c2a2edb7ea9b6784` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8074c5733b1f497121f16bde2b6c085fd080b92ef18c27d9a81fb6395be5b336 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b8249f3fcf26c4d25495814803c9a6b0b1a7dece0d61f9970e5e8acbdd73ee48` |
| 006 | r14/r11/r10 | r14 | `361ffe24672b38e945f8e203122432acebe8320a0bfd12e3248d2d5cd9b41d19` | `73ceb0417e56a0b557f8437a0405711168a07738b5f91a036bc686a7ee0fa3a9` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=166cad466d0e2fcd55171f5dff42e2b26164e0e274bca2f0aedd72f41b962e1a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=361ffe24672b38e945f8e203122432acebe8320a0bfd12e3248d2d5cd9b41d19` |
| 007 | r10/r11/r15 | r15 | `0e3243064c269d8f40a9a174bc3b61349f13028c52e283887095463e9b2ab8a1` | `f56938825c5a7c181bc7dc17a7e9466fa161ff0c48fd9ddfa6f79d8d0685ad9e` | `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=8074c5733b1f497121f16bde2b6c085fd080b92ef18c27d9a81fb6395be5b336 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=0e3243064c269d8f40a9a174bc3b61349f13028c52e283887095463e9b2ab8a1` |

Exact kernel cap lines (inner kernel process) and outer adjudicator cap lines
and elapsed time (from `variant-manifest.json`):

```text
000 kernel: cap.sh: group=616118 rc=0 sampled_group_peak_rss_kb=364736 max_process_vmhwm_kb=364736 elapsed_s=119.574
000 outer : cap.sh: group=613402 rc=5 sampled_group_peak_rss_kb=39800 max_process_vmhwm_kb=6180 elapsed_s=133.166
001 kernel: cap.sh: group=650727 rc=0 sampled_group_peak_rss_kb=365344 max_process_vmhwm_kb=365344 elapsed_s=110.253
001 outer : cap.sh: group=649799 rc=5 sampled_group_peak_rss_kb=40092 max_process_vmhwm_kb=6204 elapsed_s=123.814
002 kernel: cap.sh: group=658835 rc=0 sampled_group_peak_rss_kb=364576 max_process_vmhwm_kb=364576 elapsed_s=110.047
002 outer : cap.sh: group=657900 rc=5 sampled_group_peak_rss_kb=39808 max_process_vmhwm_kb=6196 elapsed_s=123.601
003 kernel: cap.sh: group=666220 rc=0 sampled_group_peak_rss_kb=363920 max_process_vmhwm_kb=363920 elapsed_s=109.430
003 outer : cap.sh: group=665298 rc=5 sampled_group_peak_rss_kb=40012 max_process_vmhwm_kb=6284 elapsed_s=123.158
004 kernel: cap.sh: group=673520 rc=0 sampled_group_peak_rss_kb=367500 max_process_vmhwm_kb=367500 elapsed_s=110.125
004 outer : cap.sh: group=672594 rc=5 sampled_group_peak_rss_kb=40092 max_process_vmhwm_kb=6268 elapsed_s=123.881
005 kernel: cap.sh: group=682059 rc=0 sampled_group_peak_rss_kb=364180 max_process_vmhwm_kb=364180 elapsed_s=109.494
005 outer : cap.sh: group=681126 rc=5 sampled_group_peak_rss_kb=39848 max_process_vmhwm_kb=6272 elapsed_s=123.220
006 kernel: cap.sh: group=689457 rc=0 sampled_group_peak_rss_kb=361888 max_process_vmhwm_kb=361888 elapsed_s=109.921
006 outer : cap.sh: group=688523 rc=5 sampled_group_peak_rss_kb=40176 max_process_vmhwm_kb=6264 elapsed_s=123.607
007 kernel: cap.sh: group=697037 rc=0 sampled_group_peak_rss_kb=365016 max_process_vmhwm_kb=365016 elapsed_s=109.279
007 outer : cap.sh: group=696058 rc=5 sampled_group_peak_rss_kb=40044 max_process_vmhwm_kb=6280 elapsed_s=122.953
```

Elapsed times: 133.17, 123.819, 123.605, 123.163, 123.885, 123.224, 123.611,
122.958 s. All 8 kernel cap lines report `rc=0`; the outer `rc=5` lines are the
expected adjudicator identity refusal (`sealed: REFUSED: adjudicator rejected the
capture`), not a proof failure or cap. Exact rejection lines (all 8):

```text
000: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "99fbbdda0130c9bd5ce03b76f49738156437e0631a8fdfdc42900da4e6f20b79" }
001: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "8074c5733b1f497121f16bde2b6c085fd080b92ef18c27d9a81fb6395be5b336" }
002: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "166cad466d0e2fcd55171f5dff42e2b26164e0e274bca2f0aedd72f41b962e1a" }
003: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "8074c5733b1f497121f16bde2b6c085fd080b92ef18c27d9a81fb6395be5b336" }
004: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "e652cd0d2285789da9a0183c0753c9682c4356be54bffb7053a909132d721afe" }
005: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "8074c5733b1f497121f16bde2b6c085fd080b92ef18c27d9a81fb6395be5b336" }
006: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "166cad466d0e2fcd55171f5dff42e2b26164e0e274bca2f0aedd72f41b962e1a" }
007: Rejection: ConclusionMismatch { expected: "ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e", found: "8074c5733b1f497121f16bde2b6c085fd080b92ef18c27d9a81fb6395be5b336" }
```

Exact residual goals/cap lines: **none** — `residual_goals=0`,
`tactic_failed=0`, `capped=0`, `no_verdict=0`,
`compile_or_link_failed=0`, `not_run=0`, `not_emitted=0`.

**Rates and grouping:** emitted **8/8 (100%)**; kernel-checked/emitted
**8/8 (100%)**; kernel-checked/total **8/8 (100%)**; distinct answer hashes
**8** (all groups size 1: `f6438122…` idx 0, `f4dd47f8…` idx 1,
`a1abc32b…` idx 2, `136324ab…` idx 3, `92af9479…` idx 4, `6ede8e80…`
idx 5, `73ceb041…` idx 6, `f5693882…` idx 7). Verdict conclusion hashes have
4 distinct values grouped by the adapted save-slot frame
(`R12` idx 0 `99fbbdda…`; `R13` idx 4 `e652cd0d…`; `R14` idx 2/6
`166cad46…`; `R15` idx 1/3/5/7 `8074c573…`); the emitted answers themselves
are all distinct.

Before/after freeze verification after the last kernel (verbatim):

```text
$ sha256sum research/sealed/frozen.json target/release/emit target/release/emit_x86 Cargo.lock
144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d  research/sealed/frozen.json
04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb  target/release/emit
7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425  target/release/emit_x86
1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1  Cargo.lock
freeze_unchanged True stop completed all 8 variants capped False written_before_any_kernel_check True
freeze_after match 144f28c7dc86ccd0ffbbee8a7f9298e0e665aa3c465c18083db29264364a2f4d [('emit_x86', '7c916d3214292b61481e46d2f8bbd2f5568ca350cda5babe3b5fa9175b3bb425', True), ('emit', '04f3aac95a6333fc807150b04dd975b718ee6a6c286ea381409eca8229ee1feb', True), ('Cargo.lock', '1df1d98ace4ace5772ccd69bc71c708f55b18936e26519cb91efd58cab4d00e1', True)]
```

## 4. Tests and validation

Generator tests (capped 6G, verbatim):

```console
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii704/sessions.jsonl \
    tools/cap.sh --timeout 600 6G -- python3 research/experiments/xcii704/test_generator.py
cap.sh: preflight memory available_gb=65 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
test_all_prior_manifests_loaded_including_xcii691_692_703 (__main__.FreshCmaddGeneratorTests.test_all_prior_manifests_loaded_including_xcii691_692_703) ... ok
test_baseline_answer_contract_and_frozen_engine_unchanged (__main__.FreshCmaddGeneratorTests.test_baseline_answer_contract_and_frozen_engine_unchanged) ... ok
test_exact_layout_decodes_original_and_wide_push_entry (__main__.FreshCmaddGeneratorTests.test_exact_layout_decodes_original_and_wide_push_entry) ... ok
test_fresh_seed_6923_and_prior_disjointness (__main__.FreshCmaddGeneratorTests.test_fresh_seed_6923_and_prior_disjointness) ... ok
test_frozen_layout_and_query_determinism (__main__.FreshCmaddGeneratorTests.test_frozen_layout_and_query_determinism) ... ok
test_prior_manifest_version_reproduces_prior_digest_and_is_deduped (__main__.FreshCmaddGeneratorTests.test_prior_manifest_version_reproduces_prior_digest_and_is_deduped) ... ok
test_refusal_classification (__main__.FreshCmaddGeneratorTests.test_refusal_classification) ... ok
test_register_pool_is_widened_and_decoded_from_object (__main__.FreshCmaddGeneratorTests.test_register_pool_is_widened_and_decoded_from_object) ... ok
test_register_rewrite_rebinds_define_alias_and_save_slot (__main__.FreshCmaddGeneratorTests.test_register_rewrite_rebinds_define_alias_and_save_slot) ... ok
test_register_rewrite_refusals (__main__.FreshCmaddGeneratorTests.test_register_rewrite_refusals) ... ok
test_seed_6923_selects_eight_fresh_distinct_prior_disjoint_objects (__main__.FreshCmaddGeneratorTests.test_seed_6923_selects_eight_fresh_distinct_prior_disjoint_objects) ... ok
test_statement_adaptation_entry_and_maychange_for_variant (__main__.FreshCmaddGeneratorTests.test_statement_adaptation_entry_and_maychange_for_variant) ... ok
test_targets_and_dedupe_scope (__main__.FreshCmaddGeneratorTests.test_targets_and_dedupe_scope) ... ok

----------------------------------------------------------------------
Ran 13 tests in 0.402s

OK
cap.sh: group=613212 rc=0 sampled_group_peak_rss_kb=24940 max_process_vmhwm_kb=27808 elapsed_s=0.448
```

Python unittest discovery (capped 6G, verbatim tail):

```console
$ tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
cap.sh: preflight memory available_gb=65 requested_cap_kb=6291456 required_available_kb=18874368 safety_factor=3 verdict=allow override=0
./mnt/1tb_kingston/Tekmerion/tests/test_answer_version.py:164: ResourceWarning: unclosed file <_io.TextIOWrapper name='/tmp/tmpdguvfgig/versions.json' mode='r' encoding='UTF-8'>
  registry = json.load(open(self.out))
ResourceWarning: Enable tracemalloc to get the object allocation traceback
..../mnt/1tb_kingston/Tekmerion/tests/test_answer_version.py:183: ResourceWarning: unclosed file <_io.TextIOWrapper name='/tmp/tmp5e8i69g0/versions.json' mode='r' encoding='UTF-8'>
  record = json.load(open(self.out))["versions"][0]
ResourceWarning: Enable tracemalloc to get the object allocation traceback
./mnt/1tb_kingston/Tekmerion/tests/test_answer_version.py:191: ResourceWarning: unclosed file <_io.TextIOWrapper name='/tmp/tmpkc7dne08/verdict.txt' mode='w' encoding='utf-8'>
  open(self.transcript, "w", encoding="utf-8").write("no verdict here\n")
ResourceWarning: Enable tracemalloc to get the object allocation traceback
........../mnt/1tb_kingston/Tekmerion/tests/test_answer_version.py:286: ResourceWarning: unclosed file <_io.TextIOWrapper name='/mnt/1tb_kingston/Tekmerion/research/experiments/xcii548/variant-manifest.json' mode='r' encoding='utf-8'>
  self.doc = json.loads(open(MANIFEST, encoding="utf-8").read())
ResourceWarning: Enable tracemalloc to get the object allocation traceback
..............................extract_sealed_queries: wrote /tmp/tmpniid4cpn/queries.json (extracted=0, absent=1, targets=1)
.extract_sealed_queries: wrote /tmp/tmpuf4repeo/queries.json (extracted=1, absent=0, targets=1)
.....................................................................................
----------------------------------------------------------------------
Ran 132 tests in 24.509s

OK
cap.sh: group=703585 rc=0 sampled_group_peak_rss_kb=203356 max_process_vmhwm_kb=234632 elapsed_s=24.567
```

Dashboard refresh and checks (verbatim):

```console
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (23794 bytes), research/dashboard.json (40791 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

Receipt lint and pre-commit marginal-cost check (verbatim):

```console
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=33 measured_kernel_sessions=2195 measured_elapsed_s=93690.011 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

Because `marginal_cost.py` hashes committed HEAD content, this receipt's
footer changes `measured_receipts`/`measured_kernel_sessions`; after the main
commit `python3 tools/marginal_cost.py` is rerun and its derived outputs are
committed separately, as in XCII.703. The receipt footer below is generated by
`tools/session_budget.py --ledger .bench/xcii704/sessions.jsonl --receipt ...`.

## 5. Changed files

New files:

- `research/experiments/xcii704/generate_cmadd_variants.py`
- `research/experiments/xcii704/run_sweep.py`
- `research/experiments/xcii704/test_generator.py`
- `research/experiments/xcii704/generator-manifest.json`
- `research/experiments/xcii704/sweep-freeze.json`
- `research/experiments/xcii704/variant-manifest.json`
- `research/receipts/xcii704-cmadd-fresh-seed-6923.md` (this receipt)

Modified tracked files: `TODO.md` (T11.112.5 checkbox only) and derived
dashboard outputs if refreshed (`research/DASHBOARD.md`, `research/dashboard.json`,
`research/CLAIMS.md`); `research/axis-a/marginal-cost.{json,md}` committed
separately after the main commit if the receipt changes counts. No production
source, emitter, prior experiment directory (`xcii691`, `xcii692`, `xcii703`),
frozen engine or proof tree was touched. Scratch under `.bench/xcii704/**` is
git-ignored.

## 6. Honesty and limits

- **Fresh seed, final engine:** seed `6923` is disjoint from prior seeds
  (including `6911`, `6912`, `6921`, `6922`) and was run once against the final
  frozen release engine (`emit` `04f3aac9…`, `emit_x86` `7c916d32…`,
  `frozen.json` `144f28c7…`), with baseline `316f7887…`/249,701 B confirmed
  before generation and unchanged. Seed `6923`, its 8 selected objects and
  emitted answers are development-exposed by this run; no blind, held-out,
  generalisation, official pass@1, coverage or synthesis claim is made.
- **Dedupe scope and population:** object-digest dedupe scanned 53 prior JSON
  manifests (35 with digests; 635 union digests) including `xcii691`, `xcii692`
  and `xcii703`; 16 of the 24 ABI-safe assignments produced objects already in
  prior manifests and were skipped (all 24 candidates consumed; no post-hoc
  replacement); 8 fresh distinct objects were selected with
  `prior_overlap_selected=0`. The 8 fresh objects are the remaining
  unselected objects of the 24-assignment ABI-safe set after the prior
  experiments' selections, not a new assignment family.
- **Statement adaptation:** for the widened 2-byte `push r12`–`push r15` save
  slot the post-push entry is `pc + 0x2`, span `0x82`, exit `pc + 0x7f`, and
  `MAYCHANGE` is widened conservatively to the original allowed registers plus
  the save-slot register (sound superset; no original register removed); all
  other terms are unchanged and reverse-round-trip checked. Because the
  adapted conclusion differs from the original task statement, the independent
  adjudicator records `ConclusionMismatch` on all 8; the kernel verdicts
  themselves are `status=checked hyp=0 frees=0 axiom_mask=1,2,3` bound to each
  own object, not task-admitted results.
- **Substitution gap:** the XCII.703 substitution fixes and re-emitted
  development-exposed substitution controls are reported separately in
  `research/receipts/xcii703-cmadd-substitution-gap.md`; they are not part of
  this fresh-seed register rate.
- **Failure reporting:** no variant failed to emit and none had a residual goal
  or cap; if any had failed it would be reported as returned. No source or
  emitter change was made in this task; no genuine bug was found.
- No human proof file was read and no proof tree was opened; the locked proof
  tree remained untouched. All heavy commands ran one at a time under
  `tools/cap.sh` with the 6G/8G caps recorded above; no cap was raised and no
  cap fired. All committed evidence blobs are well below 8,388,608 B (receipt,
  scripts and JSON manifests; no binary blobs added).

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=34 elapsed_s=1996.388 max_session_s=133.166 nonzero_rc=8
<!-- END TEKMERION_HARNESS_SESSIONS -->
