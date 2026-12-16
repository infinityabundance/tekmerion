# XCII.666 — fresh-seed held-out cmadd mutation evaluation after the XCII.665 fix

Task T11.107.6. This run evaluates genuinely new out-of-sample schedule-reordering
mutations of x86 `bignum_cmadd` under a newly built and refrozen release engine
that includes the XCII.665 late-`adc` schedule canonicalization fix
(base commit `31bb06f5f090bcb61e9db0a9f5d3cf48a4c5dd37`, branch `staging`).

## Outcome

- Fresh schedule-reordering population: **20 distinct objects**
  selected from a 200-candidate budget (seed 6662, window 3), all emitted
  (20/20) and all kernel-checked
  (20/20, 100%).
- Kernel verdict for every variant: `status=checked theorem=BIGNUM_CMADD_CORRECT`,
  `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, verdict `object_sha256` equals the
  variant object; 0 residual goals, 0 tactic failures, 0 caps, 0 timeouts,
  0 compile/link failures.
- Admission class: `{"ObjectMismatch": 20}` — the outer
  sealed wrapper exits rc=5 on the expected adjudicator identity refusal
  (expected object is the original object `88cf174a...`). Every inner kernel
  process exited rc=0; `===EXEC CTOR=== ... retried=0`.
- Controls: the exhaustive register-permutation set (5 objects) and
  instruction-substitution set (1 object) all duplicated XCII.655 objects and
  were skipped/counted as duplicates; 0 control variants were selected.
- Distinct answer hashes: 12 across
  20 distinct objects; duplicate answer groups are reported below. Distinct
  objects may emit identical answer bytes.

## Inputs and fresh-seed provenance

Frozen inputs (verified by the generator):

- `.bench/s2n-bignum/x86/generic/bignum_cmadd.S` — sha256
  `01ac6659eab10b656c00859cd14ccd699d525aca3d06e7210913845973904abf`
- `.bench/s2n-bignum/x86/generic/bignum_cmadd.o` — sha256
  `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`
- `.bench/xcii522/cmadd.statement.txt` — sha256
  `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8`
- Prior population manifests (both used for object-digest dedupe):
  - `research/experiments/xcii655/generator-manifest.json` — sha256 `7b6f076ebbc53c45893f02f2aa2574fe19b7a0b7b210d3441f5ae0a8ddc2b941`, 18 selected object digests (`prior-xcii655`)
  - `research/experiments/xcii664/generator-manifest.json` — sha256 `c6cf6268579349788db8ff9f7921e16a3aff49aaea73589c5fe8b329040a71cb`, 12 selected object digests (`prior-xcii664`)
- Union of prior digests: 30 (18 XCII.655 + 12 XCII.664, disjoint);
  plus the original object digest `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`.

Fresh seeds (none equals any prior seed):

| operator | seed | role |
|---|---:|---|
| `register_permutation` | 6661 | exhaustive 5 non-identity permutations (control) |
| `schedule_reordering` | 6662 | `asm_mutations.generate_reorders`, window 3, target 20 |
| `instruction_substitution` | 6663 | exhaustive sound substitution set (control) |

Prior seed sets excluded: madd dev `{464, 4641, 4661}`, XCII.533/534
`{5331, 5332, 5333, 5334}`, XCII.655 `{6551, 6552, 6553}`, XCII.664
`{6641, 6642, 6643}`.

Candidate / attempt / dedupe counts:

| operator | candidates generated | attempts | consumed | selected | emitted | duplicates skipped | duplicate kinds |
|---|---:|---:|---:|---:|---:|---:|---|
| `register_permutation` | 5 | 5 | 5 | 0 | 0 | 5 | `{"prior-xcii655": 5}` |
| `schedule_reordering` | 200 | 36 | 36 | 20 | 20 | 16 | `{"prior-xcii655": 12, "prior-xcii664": 4}` |
| `instruction_substitution` | 1 | 1 | 1 | 0 | 0 | 1 | `{"prior-xcii655": 1}` |

Total selected: 20 distinct object digests (20 distinct, all_distinct=True, original_not_in_variants=True, prior_overlap_selected=0).
Duplicates skipped by kind (all operators): `{"original": 0, "previously-selected-this-run": 0, "prior-xcii655": 18, "prior-xcii664": 4}`.
The schedule operator reached its target of 20 at candidate index 35 (36
attempts); the remaining candidates in the 200-candidate budget were not
consumed.

### Table of schedule-reordering mutations

Each row is a selected variant. Operations are the generator's recorded
conservative independence-checked moves (`instruction from->to`, indices into
the preprocessed clean instruction stream); full source diffs and metadata are
in `research/experiments/xcii666/generator-manifest.json`.

| idx | cand | ops | mutations |
|---:|---:|---:|---|
| 000 | 16 | 2 | `sbb rbx, rbx` 1->2; `mov [rsi+8*r10], rax` 6->7 |
| 001 | 17 | 2 | `inc r10` 2->1; `sbb rbx, rbx` 1->2 |
| 002 | 18 | 2 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1 |
| 003 | 19 | 5 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6 |
| 004 | 20 | 6 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6 |
| 005 | 21 | 7 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7 |
| 006 | 22 | 9 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1 |
| 007 | 23 | 10 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4 |
| 008 | 24 | 12 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0 |
| 009 | 25 | 14 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1 |
| 010 | 26 | 15 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5 |
| 011 | 27 | 16 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6 |
| 012 | 28 | 17 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6; `inc r10` 1->2 |
| 013 | 29 | 18 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6; `inc r10` 1->2; `add [rsi], rax` 3->4 |
| 014 | 30 | 19 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6; `inc r10` 1->2; `add [rsi], rax` 3->4; `mov r9, rdx` 1->0 |
| 015 | 31 | 20 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6; `inc r10` 1->2; `add [rsi], rax` 3->4; `mov r9, rdx` 1->0; `mov r10d, 1` 3->0 |
| 016 | 32 | 21 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6; `inc r10` 1->2; `add [rsi], rax` 3->4; `mov r9, rdx` 1->0; `mov r10d, 1` 3->0; `mov rax, [r8]` 2->1 |
| 017 | 33 | 22 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6; `inc r10` 1->2; `add [rsi], rax` 3->4; `mov r9, rdx` 1->0; `mov r10d, 1` 3->0; `mov rax, [r8]` 2->1; `mov r11d, 0` 1->3 |
| 018 | 34 | 23 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6; `inc r10` 1->2; `add [rsi], rax` 3->4; `mov r9, rdx` 1->0; `mov r10d, 1` 3->0; `mov rax, [r8]` 2->1; `mov r11d, 0` 1->3; `mov r10d, 1` 0->1 |
| 019 | 35 | 24 | `mov r11, rdx` 7->8; `mov r9, rdx` 0->1; `mov rax, [r8]` 0->1; `dec rcx` 9->8; `mov r10d, 1` 5->6; `mov r11, rdx` 4->6; `mov r11, rdx` 9->7; `mov r11, rdx` 7->9; `mov r9, rdx` 0->1; `mov r11, rdx` 6->4; `mov r11, rdx` 4->6; `mov rax, [r8+8*r10]` 2->0; `mov rax, [r8+8*r10]` 0->2; `inc r10` 2->1; `dec rcx` 4->5; `mov r11, rdx` 9->6; `inc r10` 1->2; `add [rsi], rax` 3->4; `mov r9, rdx` 1->0; `mov r10d, 1` 3->0; `mov rax, [r8]` 2->1; `mov r11d, 0` 1->3; `mov r10d, 1` 0->1; `dec rdi` 2->3 |

## Frozen engine, artifacts and baseline

- Git revision: `31bb06f5f090bcb61e9db0a9f5d3cf48a4c5dd37` (branch `staging`).
- `research/sealed/frozen.json`: 5663 bytes, sha256
  `84ad7d6a2f8f5a4b3132948286c4bb4b27435afe3deb88d7bbd2013532b9195a`
- Release binaries and lock:

| artifact | path | bytes | sha256 |
|---|---|---:|---|
| `emit` | `target/release/emit` | 6039488 | `db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1` |
| `emit_x86` | `target/release/emit_x86` | 6133008 | `02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29` |
| `Cargo.lock` | `Cargo.lock` | 2392 | `259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d` |
| `frozen.json` | `research/sealed/frozen.json` | 5663 | `84ad7d6a2f8f5a4b3132948286c4bb4b27435afe3deb88d7bbd2013532b9195a` |

- Freeze determinism: two runs `.bench/xcii666/frozen_run1.json` and
  `frozen_run2.json` are byte-identical (sha256 `84ad7d6a2f8f5a4b3132948286c4bb4b27435afe3deb88d7bbd2013532b9195a`;
  `cmp` produced `CMP_IDENTICAL`).
- New compressed evidence blobs (both under 8,388,608 bytes):

| blob | stored bytes | content sha256 |
|---|---:|---|
| `research/sealed/artifacts/sha256/db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1.xz` | 1741680 | `db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1` |
| `research/sealed/artifacts/sha256/02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29.xz` | 1755536 | `02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29` |

- Freeze equality: generator manifest `freeze_before`/`freeze_after` match and
  `freeze_identical_before_after=True`; sweep
  manifest `freeze_unchanged=True`; final live
  `emit_x86`/`emit`/`Cargo.lock`/`frozen.json` hashes are unchanged from the
  values above after the sweep.
- Baseline original emission with the frozen release emitter on
  `.bench/xcii522/cmadd.statement.txt` and
  `.bench/s2n-bignum/x86/generic/bignum_cmadd.o`:
  answer sha256 `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`,
  size **249,701 bytes** (byte-identical to the sealed original).

## Emitter and kernel results

Emitter invocation per selected variant (frozen release `target/release/emit_x86`):

```
target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query <variant.query> --object <variant.object> --mode answer --out <variant.answer>
```

All 20 selected schedule variants emitted rc=0 (20/20, 100%); no emitter
refusals. All 20 variants had the same decoded layout as the original
(`ret_full=0x83`, `ret_stripped=0x7f`, `span=0x80`, `exit=0x7e`); each generated
query is byte-identical to the frozen statement (query sha256
`662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8`).

Kernel invocation per variant (sequential, one at a time):

```
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii666/sessions.jsonl \
  tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement <abs variant.query> --library-dir .bench/xcii34/gen \
  --object <abs variant.object> --answer <abs variant.answer> \
  --exec-ctor X86_MK_CORE_EXEC_RULE --cap 12G --timeout 900 \
  --workdir <abs /mnt/1tb_kingston/Tekmerion/.bench/xcii666/sealed_sched_<idx>>
```

### Per-variant table

| idx | obj sha256 | query sha256 | answer sha256 | ans B | emitter | verdict | bound | admission | sealed/kernel rc | residual | elapsed s | transcript sha256 |
|---:|---|---|---|---:|---:|---|---:|---|---|---|---:|---|
| 000 | `5b045af7f9d0f5ffe3cf88085f88513d5ba319d9804c36eddc7e07e4f0c4d6f3` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `878b4079414747a7edd4d1c29d6e27b1728e2cef7b32d8f304a23519657259ab` | 249701 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 122.681 | `14af6b5b67cdc015cf43c708ccf4ef623979c82d0699d5acbc0ab513e31dd1f5` |
| 001 | `d4dfe67dd72f78f13428b3036f85ca8544d0367450ad042886df87703fb37053` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `78257b15a8d83e75d4855fc89210f1b0d0942ff9cdac952d6c00f105daf6f3e8` | 249701 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 122.535 | `d02fba45d568c05f3192485e44c9caaa38a9d594c0a40135d92b8b91db6921c4` |
| 002 | `812379d1763863b1e99b95c58de06e87f712e840cd4123aad85d48e8c218ca22` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `276dc3c03b99e681bdb9cfabf75017f5dbd0264252df6131551096e64e80e5f0` | 250323 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 124.705 | `50bda1d593e92e0398dbd8b8bb8ae9d007fdc4b144b92d5bcafaf74d746f5eb9` |
| 003 | `9ae542d2b859baab1a65afc6bb2b66c6055404e0bb13827f4613bf76b917d0fa` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `f2efc5e53b982919d46f5c72c3dd9df800cd628135e113fb1798c95884d71d55` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.121 | `dcc7ca4658bda1543f70f955281c8dbbbde4ad805859a32de7a48461c0253e4d` |
| 004 | `6585f0acd06e5b7201988a29287ad8dd31999216479479690e33a8f3bcd87979` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `517252c25dd59c969c79141ae9c1395b47bd1bdbc2ca0309da7befc183ab306a` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.709 | `77b82c6f6e273eac2c887aa419b4b59cad99f31f3cbf2c02f006023bac8cbb91` |
| 005 | `a657c044bca0d87ca34075c9f8fc2d1d58232d448fa21e81be1c37fa078582b6` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `c9dd90c7a30d16716347a28218229c2cfc6e1209d36bcb81fd8568f0ed3a59b9` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.712 | `79a667e77ab26847801d1988338a64b1c4b6b31cde2fd9cb6924ffe926dff48d` |
| 006 | `b565a506f33e08bdfb713800f4fdffc901c97862f5871faa0061df37db3c01ed` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `95a57494b5d9a64bdb7c928d299a471ac0c025f1741c30b55672d0f9b06507ff` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 122.878 | `e950b1a04afca23605b34da22cc2bfc79d5bedb39ad6461297f823c3be19c81d` |
| 007 | `88da9c2655b156abfde36cf35d240de8d13ad95351decf69ad4fafef3ba6e2a1` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `6db63e85a8cdb257756c4b298144aac2409bc20689cf09d85869f48747f78efc` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.437 | `553a973c4dd8ac73324250a25e3fbaf675b940781eaa9558cfd7046c03b5587d` |
| 008 | `36b2e7f207df4e742173b080c4afe6cd4e9e8fc53dce1e3585c3cab92df864a8` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `abd4e3b52b94237dfe5d2e6256394c1ceb7238f731f42e3c3daa4d99ec7502fc` | 252110 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.160 | `a1a798efec9fd8b413a65139ada12a6ca755d574e1b94eced0a8f4fa36e9cb74` |
| 009 | `f810b918dd45bf4e636740ca1cd470ae46a49c6876c5433ccdf800454db0bdb5` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `95a57494b5d9a64bdb7c928d299a471ac0c025f1741c30b55672d0f9b06507ff` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.314 | `bbab5b406a62aee79f6fd1b778171edcc1f4d7d7ac4bf6425543f622e5ea1e84` |
| 010 | `9ff33ee04a741da1217def313ffb2a13c255565a01c87fb69763e675283c108f` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `6db63e85a8cdb257756c4b298144aac2409bc20689cf09d85869f48747f78efc` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.107 | `645d0af34be2f5a5c769cef299f8f471a09c2f2005e62d9fe53799c3488138a9` |
| 011 | `a8158853d882df0a1fca418b9d4a4c6ef659c582bd05232a0fbdc7892bea04c7` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `038b9348f86c290f6a03176360f15a79dca409e387f9b3d65f3a3d4f88a9fdc4` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.552 | `c1792b9629c8bb2e19244712f609b42fbc3aaf96dea0ac56fe091fe2ed09dc87` |
| 012 | `1a85ed7a47c0a9db4d2122c79d6e81fd977faa469a920e9a76f84f19089a45e1` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `038b9348f86c290f6a03176360f15a79dca409e387f9b3d65f3a3d4f88a9fdc4` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.776 | `77e1e6e3039b44ecdbc8f83691a98cd355db408b6ec9daa6d1f7d8622b591ab6` |
| 013 | `6a8fcee0d6824f6caff11ba1665bf225fb17987b6e62714d07379910ae0ea2af` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `038b9348f86c290f6a03176360f15a79dca409e387f9b3d65f3a3d4f88a9fdc4` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.129 | `021482fc7b7da193b35b8790d34b7992fbff97e0b6497c797086f810b7507714` |
| 014 | `68bbcdb82b6eb90eaf6fcd29c49abf66b40dcb8b55dbcb45da093df6b67e254d` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `5e7c6660a87a72d92da50327d8050fb434a9b4e360ffeffb92109904dfde0ab3` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.951 | `bcca570875a71a7bf933e240a908041744b4a9ba9ad7bfe7c4154ee9e73131f3` |
| 015 | `9b21a80fd6f46d29a9db65bf589389e121c4f46cc58d2fd6029d4469ae9d29bb` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `cd2b47454e8895759cbd1990fb8a74c329a2334843b92dfabe2504b25125235b` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.522 | `590e019f7baafb5c70500fc0274a23b6822dbc011c03a55d9e381c9605b633e4` |
| 016 | `1b4d61113e3a6ed728117ccd670fce12d6dc4c2a4ab4e01fd7389e95839232f0` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `5e7c6660a87a72d92da50327d8050fb434a9b4e360ffeffb92109904dfde0ab3` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 124.114 | `a1d068bfc306814928130eb5b777800a81f61e09e4c81a9adafb4adb6c81ebfb` |
| 017 | `c9f223ef4ca40a49105d951f3ef74cfcd67e451a7e63a9ac7ef3c8882a7662f9` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `5e7c6660a87a72d92da50327d8050fb434a9b4e360ffeffb92109904dfde0ab3` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.887 | `7cef9a6bbe86a0dd86a2e7926d2fcf820e0ac916e975eab07b571f6e3ca77872` |
| 018 | `e8038e0c7fd145d296494bce230bf411c3148032896908cea830a6f6c7c9fbde` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `038b9348f86c290f6a03176360f15a79dca409e387f9b3d65f3a3d4f88a9fdc4` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 123.392 | `995514d233698dd8fcbddb04293fbc84dbb04f3ac9de4b3a1be74360dc6709f5` |
| 019 | `226fbcb027213039d921c403394ee5b61a7ef468a4058d4c6f1c8c32e689c3d0` | `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` | `038b9348f86c290f6a03176360f15a79dca409e387f9b3d65f3a3d4f88a9fdc4` | 250755 | 0 | checked hyp=0 frees=0 mask=1,2,3 | True | ObjectMismatch | 5/0 | residual sentinel immediately followed by CLOSED (empty residual) | 124.784 | `ba2547540c1ddd0278b9db2af7f07961cc9a14dc50feeda80fee1a061f4349fe` |

### Verbatim verdict lines

- `000`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5b045af7f9d0f5ffe3cf88085f88513d5ba319d9804c36eddc7e07e4f0c4d6f3`
- `001`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=d4dfe67dd72f78f13428b3036f85ca8544d0367450ad042886df87703fb37053`
- `002`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=812379d1763863b1e99b95c58de06e87f712e840cd4123aad85d48e8c218ca22`
- `003`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9ae542d2b859baab1a65afc6bb2b66c6055404e0bb13827f4613bf76b917d0fa`
- `004`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=6585f0acd06e5b7201988a29287ad8dd31999216479479690e33a8f3bcd87979`
- `005`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=a657c044bca0d87ca34075c9f8fc2d1d58232d448fa21e81be1c37fa078582b6`
- `006`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b565a506f33e08bdfb713800f4fdffc901c97862f5871faa0061df37db3c01ed`
- `007`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=88da9c2655b156abfde36cf35d240de8d13ad95351decf69ad4fafef3ba6e2a1`
- `008`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=36b2e7f207df4e742173b080c4afe6cd4e9e8fc53dce1e3585c3cab92df864a8`
- `009`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f810b918dd45bf4e636740ca1cd470ae46a49c6876c5433ccdf800454db0bdb5`
- `010`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9ff33ee04a741da1217def313ffb2a13c255565a01c87fb69763e675283c108f`
- `011`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=a8158853d882df0a1fca418b9d4a4c6ef659c582bd05232a0fbdc7892bea04c7`
- `012`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=1a85ed7a47c0a9db4d2122c79d6e81fd977faa469a920e9a76f84f19089a45e1`
- `013`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=6a8fcee0d6824f6caff11ba1665bf225fb17987b6e62714d07379910ae0ea2af`
- `014`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=68bbcdb82b6eb90eaf6fcd29c49abf66b40dcb8b55dbcb45da093df6b67e254d`
- `015`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9b21a80fd6f46d29a9db65bf589389e121c4f46cc58d2fd6029d4469ae9d29bb`
- `016`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=1b4d61113e3a6ed728117ccd670fce12d6dc4c2a4ab4e01fd7389e95839232f0`
- `017`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c9f223ef4ca40a49105d951f3ef74cfcd67e451a7e63a9ac7ef3c8882a7662f9`
- `018`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e8038e0c7fd145d296494bce230bf411c3148032896908cea830a6f6c7c9fbde`
- `019`: `===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=226fbcb027213039d921c403394ee5b61a7ef468a4058d4c6f1c8c32e689c3d0`

Every verdict binds `object_sha256` to the variant's object (`object_bound=True`
for all 20). The adjudicator rejection line for each is `ObjectMismatch` with
`expected: "88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1"`
(the original object) and `found: <variant object sha256>`. No variant produced
residual goal text; in each log `===VERDICT===` is followed by
`===RESIDUAL===` then `===CLOSED===` immediately, with `===END===` after.
No `===TACTIC EXCEPTION===`, no cap, and no timeout appears in any transcript.

Pass rates from `research/experiments/xcii666/variant-manifest.json`:

```json
{
  "instruction_substitution": {
    "emitted_over_total": "0/0",
    "emitted_percent": 0.0,
    "kernel_checked_over_emitted": "0/0",
    "kernel_checked_over_emitted_percent": 0.0,
    "kernel_checked_over_total": "0/0",
    "kernel_checked_over_total_percent": 0.0
  },
  "overall": {
    "emitted_over_total": "20/20",
    "emitted_percent": 100.0,
    "kernel_checked_over_emitted": "20/20",
    "kernel_checked_over_emitted_percent": 100.0,
    "kernel_checked_over_total": "20/20",
    "kernel_checked_over_total_percent": 100.0
  },
  "register_permutation": {
    "emitted_over_total": "0/0",
    "emitted_percent": 0.0,
    "kernel_checked_over_emitted": "0/0",
    "kernel_checked_over_emitted_percent": 0.0,
    "kernel_checked_over_total": "0/0",
    "kernel_checked_over_total_percent": 0.0
  },
  "schedule_reordering": {
    "emitted_over_total": "20/20",
    "emitted_percent": 100.0,
    "kernel_checked_over_emitted": "20/20",
    "kernel_checked_over_emitted_percent": 100.0,
    "kernel_checked_over_total": "20/20",
    "kernel_checked_over_total_percent": 100.0
  }
}
```

Duplicate answer groups (distinct objects, identical emitted answer bytes):

```json
{
  "038b9348f86c290f6a03176360f15a79dca409e387f9b3d65f3a3d4f88a9fdc4": [
    11,
    12,
    13,
    18,
    19
  ],
  "5e7c6660a87a72d92da50327d8050fb434a9b4e360ffeffb92109904dfde0ab3": [
    14,
    16,
    17
  ],
  "6db63e85a8cdb257756c4b298144aac2409bc20689cf09d85869f48747f78efc": [
    7,
    10
  ],
  "95a57494b5d9a64bdb7c928d299a471ac0c025f1741c30b55672d0f9b06507ff": [
    6,
    9
  ]
}
```

## Exact commands and verbatim key outputs

### Resource check and release build

```
free -g
df -h /mnt/1tb_kingston
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii666/sessions.jsonl \
  tools/cap.sh --timeout 3600 12G -- cargo build --release --offline
```

```
    Finished `release` profile [optimized] target(s) in 0.00s
cap.sh: group=1201608 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.023
```

### Freeze, determinism, store and verify

```
python3 tools/freeze_sealed_engine.py --out .bench/xcii666/frozen_run1.json
python3 tools/freeze_sealed_engine.py --out .bench/xcii666/frozen_run2.json
cmp .bench/xcii666/frozen_run1.json .bench/xcii666/frozen_run2.json && echo CMP_IDENTICAL
python3 tools/freeze_sealed_engine.py
python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
chmod 644 research/sealed/artifacts/sha256/*.xz
python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
```

Output:

```
freeze_sealed_engine: wrote .bench/xcii666/frozen_run1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
freeze_sealed_engine: wrote .bench/xcii666/frozen_run2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
CMP_IDENTICAL
freeze_sealed_engine: wrote /mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/frozen_artifact.py store --manifest research/sealed/frozen.json
store: emit digest=db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1 uncompressed=6039488 stored=1741680 path=research/sealed/artifacts/sha256/db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1.xz
store: emit_x86 digest=02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29 uncompressed=6133008 stored=1755536 path=research/sealed/artifacts/sha256/02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29.xz
store=ok stored=2 total_store_bytes=16973324 budget_bytes=20971520
$ python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
verify: emit ok digest=db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1 bytes=6039488 stored=1741680 path=research/sealed/artifacts/sha256/db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1.xz
verify: emit_x86 ok digest=02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29 bytes=6133008 stored=1755536 path=research/sealed/artifacts/sha256/02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

### Freeze regression test

```
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii666/sessions.jsonl \
  tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii228_sealed_freeze
```

```
   Compiling tekmerion v0.5.4 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.34s
     Running tests/xcii228_sealed_freeze.rs (target/debug/deps/xcii228_sealed_freeze-3d668cacf0b3f41c)

running 5 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test the_frozen_artifacts_are_preserved_by_content_id ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.53s

cap.sh: group=1201808 rc=0 sampled_group_peak_rss_kb=121140 max_process_vmhwm_kb=96244 elapsed_s=0.887
```

### Baseline original answer

```
target/release/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query .bench/xcii522/cmadd.statement.txt \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --mode answer --out .bench/xcii666/baseline_original.answer
sha256sum .bench/xcii666/baseline_original.answer
stat -c '%s' .bench/xcii666/baseline_original.answer
```

Output:

```
ROUTE_REASON reason=deferred-op task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
ROUTE_REASON reason=cmadd-principal-answer bytes=218680
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=218680 outer_composed=false summed=[]
wrote .bench/xcii666/baseline_original.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii666/baseline_original.answer
249701
```

### Generator unit tests

```
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii666/sessions.jsonl \
  tools/cap.sh --timeout 600 12G -- python3 research/experiments/xcii666/test_generator.py
```

```
test_baseline_answer_contract_unchanged (__main__.CmaddGeneratorTests.test_baseline_answer_contract_unchanged) ... ok
test_exhaustive_controls_are_five_and_one (__main__.CmaddGeneratorTests.test_exhaustive_controls_are_five_and_one) ... ok
test_fresh_seeds_and_experiment_tag (__main__.CmaddGeneratorTests.test_fresh_seeds_and_experiment_tag) ... ok
test_frozen_layout_tokens (__main__.CmaddGeneratorTests.test_frozen_layout_tokens) ... ok
test_generated_original_query_is_identical (__main__.CmaddGeneratorTests.test_generated_original_query_is_identical) ... ok
test_generated_query_changes_only_layout_numerals (__main__.CmaddGeneratorTests.test_generated_query_changes_only_layout_numerals) ... ok
test_identity_register_assignment_refused (__main__.CmaddGeneratorTests.test_identity_register_assignment_refused) ... ok
test_prior_manifests_are_both_loaded_for_dedupe (__main__.CmaddGeneratorTests.test_prior_manifests_are_both_loaded_for_dedupe) ... ok
test_register_permutations_are_five_sound_non_identity (__main__.CmaddGeneratorTests.test_register_permutations_are_five_sound_non_identity) ... ok
test_schedule_target_is_twenty (__main__.CmaddGeneratorTests.test_schedule_target_is_twenty) ... ok
test_substitution_helper_finds_xor_site (__main__.CmaddGeneratorTests.test_substitution_helper_finds_xor_site) ... ok

----------------------------------------------------------------------
Ran 11 tests in 0.035s

OK
cap.sh: group=1202235 rc=0 sampled_group_peak_rss_kb=23448 max_process_vmhwm_kb=24608 elapsed_s=0.073
```

Note: an earlier invocation of `test_generator.py` immediately after adapting
the copy failed with a `SyntaxError` from a stray `"description":` token in
`generate_cmadd_variants.py` (capped rc=1, one ledger record). The syntax error
was fixed; the re-run above passed 11/11 tests. This explains the single
generator/test nonzero ledger rc in addition to the 20 expected outer
adjudicator rc=5 records.

### Population generation

```
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii666/sessions.jsonl \
  tools/cap.sh --timeout 1200 12G -- python3 research/experiments/xcii666/generate_cmadd_variants.py
```

```
register_permutation: 5 non-identity permutations
schedule_reordering: 200 candidates (seed=6662, window=3, target=20)
instruction_substitution: 1 sound site(s), 1 candidate(s)
[schedule_reordering] variant 000 (cand 016): ret=0x7f span=0x80 exit=0x7e object=5b045af7f9d0 emitted
[schedule_reordering] variant 001 (cand 017): ret=0x7f span=0x80 exit=0x7e object=d4dfe67dd72f emitted
[schedule_reordering] variant 002 (cand 018): ret=0x7f span=0x80 exit=0x7e object=812379d17638 emitted
[schedule_reordering] variant 003 (cand 019): ret=0x7f span=0x80 exit=0x7e object=9ae542d2b859 emitted
[schedule_reordering] variant 004 (cand 020): ret=0x7f span=0x80 exit=0x7e object=6585f0acd06e emitted
[schedule_reordering] variant 005 (cand 021): ret=0x7f span=0x80 exit=0x7e object=a657c044bca0 emitted
[schedule_reordering] variant 006 (cand 022): ret=0x7f span=0x80 exit=0x7e object=b565a506f33e emitted
[schedule_reordering] variant 007 (cand 023): ret=0x7f span=0x80 exit=0x7e object=88da9c2655b1 emitted
[schedule_reordering] variant 008 (cand 024): ret=0x7f span=0x80 exit=0x7e object=36b2e7f207df emitted
[schedule_reordering] variant 009 (cand 025): ret=0x7f span=0x80 exit=0x7e object=f810b918dd45 emitted
[schedule_reordering] variant 010 (cand 026): ret=0x7f span=0x80 exit=0x7e object=9ff33ee04a74 emitted
[schedule_reordering] variant 011 (cand 027): ret=0x7f span=0x80 exit=0x7e object=a8158853d882 emitted
[schedule_reordering] variant 012 (cand 028): ret=0x7f span=0x80 exit=0x7e object=1a85ed7a47c0 emitted
[schedule_reordering] variant 013 (cand 029): ret=0x7f span=0x80 exit=0x7e object=6a8fcee0d682 emitted
[schedule_reordering] variant 014 (cand 030): ret=0x7f span=0x80 exit=0x7e object=68bbcdb82b6e emitted
[schedule_reordering] variant 015 (cand 031): ret=0x7f span=0x80 exit=0x7e object=9b21a80fd6f4 emitted
[schedule_reordering] variant 016 (cand 032): ret=0x7f span=0x80 exit=0x7e object=1b4d61113e3a emitted
[schedule_reordering] variant 017 (cand 033): ret=0x7f span=0x80 exit=0x7e object=c9f223ef4ca4 emitted
[schedule_reordering] variant 018 (cand 034): ret=0x7f span=0x80 exit=0x7e object=e8038e0c7fd1 emitted
[schedule_reordering] variant 019 (cand 035): ret=0x7f span=0x80 exit=0x7e object=226fbcb02721 emitted

register_permutation       attempts=5 generated=5 consumed=5 selected=0 emitted=0 refused=0 duplicates=5 skipped=5 classes={}
schedule_reordering        attempts=36 generated=200 consumed=36 selected=20 emitted=20 refused=0 duplicates=16 skipped=16 classes={}
instruction_substitution   attempts=1 generated=1 consumed=1 selected=0 emitted=0 refused=0 duplicates=1 skipped=1 classes={}
total_variants=20 distinct=20
manifest=research/experiments/xcii666/generator-manifest.json
cap.sh: group=1202319 rc=0 sampled_group_peak_rss_kb=211712 max_process_vmhwm_kb=185056 elapsed_s=4.627
```

### Sealed kernel sweep

```
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii666/sessions.jsonl \
  python3 research/experiments/xcii666/run_sweep.py
```

```
sweep: ledger=.bench/xcii666/sessions.jsonl records_before=5
sweep: freeze ok emit_x86=02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29 Cargo.lock=259430eca758326ad2b105c10596a3a0097d7b1b84cd382d2c5150475fa89a2d rev=31bb06f5f090
[  1/20] schedule_reordering      000 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 122.7s
[  2/20] schedule_reordering      001 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 122.5s
[  3/20] schedule_reordering      002 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.7s
[  4/20] schedule_reordering      003 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.1s
[  5/20] schedule_reordering      004 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.7s
[  6/20] schedule_reordering      005 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.7s
[  7/20] schedule_reordering      006 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 122.9s
[  8/20] schedule_reordering      007 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.4s
[  9/20] schedule_reordering      008 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.2s
[ 10/20] schedule_reordering      009 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.3s
[ 11/20] schedule_reordering      010 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.1s
[ 12/20] schedule_reordering      011 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.6s
[ 13/20] schedule_reordering      012 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.8s
[ 14/20] schedule_reordering      013 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.1s
[ 15/20] schedule_reordering      014 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.0s
[ 16/20] schedule_reordering      015 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.5s
[ 17/20] schedule_reordering      016 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.1s
[ 18/20] schedule_reordering      017 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.9s
[ 19/20] schedule_reordering      018 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 123.4s
[ 20/20] schedule_reordering      019 checked      hyp=0 frees=0 mask=1,2,3 bound=True adm=ObjectMismatch 124.8s
sweep: freeze unchanged after run
counts: {"instruction_substitution": {"capped": 0, "compile_or_link_failed": 0, "emitted": 0, "kernel_checked": 0, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 0}, "register_permutation": {"capped": 0, "compile_or_link_failed": 0, "emitted": 0, "kernel_checked": 0, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 0}, "schedule_reordering": {"capped": 0, "compile_or_link_failed": 0, "emitted": 20, "kernel_checked": 20, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 20}}
overall: {"capped": 0, "compile_or_link_failed": 0, "emitted": 20, "kernel_checked": 20, "kernel_not_checked": 0, "no_verdict": 0, "not_emitted": 0, "not_run": 0, "residual_goals": 0, "tactic_failed": 0, "total": 20}
pass_rates: {"instruction_substitution": {"emitted_over_total": "0/0", "emitted_percent": 0.0, "kernel_checked_over_emitted": "0/0", "kernel_checked_over_emitted_percent": 0.0, "kernel_checked_over_total": "0/0", "kernel_checked_over_total_percent": 0.0}, "overall": {"emitted_over_total": "20/20", "emitted_percent": 100.0, "kernel_checked_over_emitted": "20/20", "kernel_checked_over_emitted_percent": 100.0, "kernel_checked_over_total": "20/20", "kernel_checked_over_total_percent": 100.0}, "register_permutation": {"emitted_over_total": "0/0", "emitted_percent": 0.0, "kernel_checked_over_emitted": "0/0", "kernel_checked_over_emitted_percent": 0.0, "kernel_checked_over_total": "0/0", "kernel_checked_over_total_percent": 0.0}, "schedule_reordering": {"emitted_over_total": "20/20", "emitted_percent": 100.0, "kernel_checked_over_emitted": "20/20", "kernel_checked_over_emitted_percent": 100.0, "kernel_checked_over_total": "20/20", "kernel_checked_over_total_percent": 100.0}}
admission_class_counts: {"ObjectMismatch": 20}
stop: completed all 20 variants
manifest: research/experiments/xcii666/variant-manifest.json
```

### Final freeze artifact verify

```
python3 tools/frozen_artifact.py verify --manifest research/sealed/frozen.json
```

```
verify: emit ok digest=db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1 bytes=6039488 stored=1741680 path=research/sealed/artifacts/sha256/db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1.xz
verify: emit_x86 ok digest=02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29 bytes=6133008 stored=1755536 path=research/sealed/artifacts/sha256/02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

## Resources before/after

Gate: need available RAM >= 3 x 12 GiB = 36 GiB and disk >= 3 GB. Before:
available 85 GiB, disk available 150 GB. After: available 81 GiB, disk
available 149 GB. Both pass. Verbatim:

Before (`free -g`; `df -h /mnt/1tb_kingston`):

```
2026-12-16T02:14:34Z
               total        used        free      shared  buff/cache   available
Mem:             125          39          55           0          30          85
Swap:            125          88          36
---
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  150G  89% /mnt/1tb_kingston
```

After:

```
2026-12-16T02:57:02Z
               total        used        free      shared  buff/cache   available
Mem:             125          43          44           0          37          81
Swap:            125          86          38
---
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.1T  149G  89% /mnt/1tb_kingston
```

No cap or timeout fired; every cap line in the sweep logs reports the inner
kernel rc=0 except the expected outer `sealed_capture.sh` adjudicator refusal
rc=5. Max single capped session was 124.780 s (well under the 900 s per-variant
timeout).

## Ledger / session note

`research/experiments/xcii666/variant-manifest.json` records ledger
`.bench/xcii666/sessions.jsonl`: 5 records before the
sweep, 85 after (80 added by the 20
variants x 4 capped sessions). The automatic footer below is appended by
`python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii666/sessions.jsonl --receipt research/receipts/xcii666-cmadd-fresh-seed-after-fix.md`.

## Changed files

- `research/sealed/frozen.json` (modified: pins the refrozen release engine)
- `research/sealed/artifacts/sha256/02ea0280d89683db65010723871ea07e8c51076fa28913222dcec391d4d0fc29.xz` (new)
- `research/sealed/artifacts/sha256/db816b7057421c0ca8dfffc962f72cb6e3c8d57be4fe31235f1d227ea9280fa1.xz` (new)
- `research/experiments/xcii666/README.md` (new)
- `research/experiments/xcii666/generate_cmadd_variants.py` (new)
- `research/experiments/xcii666/generator-manifest.json` (new)
- `research/experiments/xcii666/run_sweep.py` (new)
- `research/experiments/xcii666/sweep-freeze.json` (new)
- `research/experiments/xcii666/test_generator.py` (new)
- `research/experiments/xcii666/variant-manifest.json` (new)
- `research/receipts/xcii666-cmadd-fresh-seed-after-fix.md` (new)

No file under `research/experiments/xcii655/**`, `research/experiments/xcii664/**`,
or `research/experiments/xcii464/**` was modified. Scratch and logs remain under
git-ignored `.bench/xcii666/**`.

## Honesty, limits and boundary

- These are same-algorithm schedule-reordering mutations of `bignum_cmadd` with
  the conservative independence checker. They are **not** coverage of all
  possible schedules, **not** blind synthesis, and **not** independent
  construction of the proof.
- The generated query changes only layout numerals; here every variant kept the
  original layout, so each query equals the frozen statement byte-for-byte.
- `status=checked` proves each variant object's own statement; the adjudicator
  expected bindings point at the original task, so the 20 `ObjectMismatch`
  results are identity refusals, not proof failures.
- Distinct variant objects can emit identical answer bytes (12 distinct answer
  hashes across 20 objects); the output is reported as produced, without
  deduplicating answers.
- Seeds 6661/6662/6663 become development-exposed after this run and are not
  held-out for any later evaluation.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=85 elapsed_s=4942.769 max_session_s=124.780 nonzero_rc=21
<!-- END TEKMERION_HARNESS_SESSIONS -->
