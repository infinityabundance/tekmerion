# XCII.643 — ARM special-form Montgomery-reduction family (`sfs15`, `sfs32`) kernel capture

Task T11.105.6. Scope: the six private ARM dev-corpus Montgomery-reduction
routines `bignum_demont_sfs15_n{5,6,7}.o` and `bignum_demont_sfs32_n{5,6,7}.o`
from `research/dev-corpus/mont/` (generated/emitted in earlier receipts and
never kernel-checked). Nothing in `src/`, `tests/`, `TODO.md`, `README.md`,
`research/axis-a/**`, `research/sealed/**`, the corpus, generated CSVs/JSONs,
or existing receipts was modified. Scratch files are under `.bench/xcii643/`
(git-ignored).

## 0. Resource record

Branch and HEAD:

```
$ git rev-parse HEAD
ff314d7b1ce6c07d7c1c7fa81e8ad0147b1a3bad
$ git branch --show-current
staging
```

`free -g` before the runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          42          70           1          14          83
Swap:            125          44          81
```

`free -g` after the six captures:

```
               total        used        free      shared  buff/cache   available
Mem:             125          41          71           1          14          83
Swap:            125          44          81
```

Disk free on the project volume:

```
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   63G  96% /mnt/1tb_kingston
```

Available memory 83 GB ≥ 3 × 3G cap (9 GB). No cap fired in any run.

## 1. Provenance verification

All six objects and query files were checked against
`research/dev-corpus/mont/manifest.json` `special_form` entries. Each object
sha256 equals `object_sha256` and each query sha256 equals `query_sha256`:

```
n=5 variant=s32 obj_ok=True q_ok=True q_has_dev_mc=True theorem_in_q=False
n=6 variant=s32 obj_ok=True q_ok=True q_has_dev_mc=True theorem_in_q=False
n=7 variant=s32 obj_ok=True q_ok=True q_has_dev_mc=True theorem_in_q=False
n=5 variant=s15 obj_ok=True q_ok=True q_has_dev_mc=True theorem_in_q=False
n=6 variant=s15 obj_ok=True q_ok=True q_has_dev_mc=True theorem_in_q=False
n=7 variant=s15 obj_ok=True q_ok=True q_has_dev_mc=True theorem_in_q=False
ALL_MATCH True
```

Query statement constants (verified in each query file):
`bignum_demont_dev_n<n>_mc` and `p_dev_sfs<tag>_n<n>`. The emitted answers use
`P_DEV_SFS<tag>_N<n>_EXEC`. The `mc_name`/`exec_name` values in
`research/dev-corpus/mont/manifest.json` are metadata; the query text itself
names `bignum_demont_dev_n<n>_mc`, so `--mc-name bignum_demont_dev_n<n>_mc` and
`--exec-name P_DEV_SFS<tag>_N<n>_EXEC` were passed exactly as the brief
specified.

Scratch sealed manifest `.bench/xcii643/manifest.json`, in the
XCII.587/XCII.642 shape, binding all six tasks to `object_path`,
`object_sha256`, and `statement_sha256`:

```
ab701c4ff9bc305e556d2a37b794f07e89de3b072b3ac98b748a0fd451e2afa0  .bench/xcii643/manifest.json
```

Tasks in the manifest:

```
arm.bignum_demont_sfs32_n5.P_DEV_SFS32_N5_CORRECT
arm.bignum_demont_sfs32_n6.P_DEV_SFS32_N6_CORRECT
arm.bignum_demont_sfs32_n7.P_DEV_SFS32_N7_CORRECT
arm.bignum_demont_sfs15_n5.P_DEV_SFS15_N5_CORRECT
arm.bignum_demont_sfs15_n6.P_DEV_SFS15_N6_CORRECT
arm.bignum_demont_sfs15_n7.P_DEV_SFS15_N7_CORRECT
```

Binding lookup for the first target:

```
$ tools/sealed_capture_binding.sh lookup --task arm.bignum_demont_sfs15_n5.P_DEV_SFS15_N5_CORRECT --manifest .bench/xcii643/manifest.json --query research/dev-corpus/mont/query_sfs15_n5.txt
expected_source=manifest
derive_expected=1
object_sha256=99fa79fa0f44290844eade6af56c4f067e47755230693357c55dc61b23da69e1
statement_sha256=a43c8a88a7b9e3b3a3c5aa752359748b7d144101181eb1b884e1e33a88118a18
object_path=research/dev-corpus/mont/bignum_demont_sfs15_n5.o
query_verified=yes
```

### Library directory note

`.bench/xcii587/gen` is an x86 library dir (it links only
`x25_prelude_x86.*` and `x25_defs.*`, plus the compiled ARM-independent
`dev_moduli.*`). The first capture attempt with `--library-dir .bench/xcii587/gen`
was refused before compile because the ARM prelude was absent:

```
sealed: approved library missing: /mnt/1tb_kingston/Tekmerion/.bench/xcii587/gen/x25_prelude_arm.cmx
cap.sh: group=3878512 rc=2 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

No existing dir was modified. An allowed scratch library dir
`.bench/xcii643/gen` was created with read-only symlinks to the approved
`.bench/xcii34/gen/x25_prelude_arm.*` and `x25_defs.*`, and to the existing
compiled `.bench/xcii587/gen/dev_moduli.*`:

```
2bbecd1b0975a1c1bc1ec85b30a2721b9694f7f05c1c0dc280e16d805405e9b6  .bench/xcii643/gen/dev_moduli.ml
cb7dfdac23bbc5e3a93f3eb9f9d1844653a9833b839c576240c0da04d31c44e2  .bench/xcii643/gen/dev_moduli.cmx
70a86c2022a5a3ba9bef2ed483f66ce61b497b6025e8a31b6ad5bd4b5f5fa79f  .bench/xcii643/gen/dev_moduli.cmi
77c42eedb91bc00e3173175ea7e05cfd7e309d888d6ffca48001477e84803a5f  .bench/xcii643/gen/x25_prelude_arm.cmx
e78b3c4b9717163192200a94b2e63f357f1dd85f1014ec672da761e6ee6f3405  .bench/xcii643/gen/x25_defs.cmx
```

The `dev_moduli.ml` used is the XCII.587 state (sha256
`2bbecd1b…`), which contains the required `p_dev_sfs15_n{5,6,7}` and
`p_dev_sfs32_n{5,6,7}` definitions.

## 2. Fresh emission (current release emitter)

Each answer was emitted fresh into `.bench/xcii643/` with the current
`target/release/emit`, under `tools/cap.sh 8G`:

```
$ tools/cap.sh 8G -- target/release/emit --object research/dev-corpus/mont/bignum_demont_sfs15_n5.o --query research/dev-corpus/mont/query_sfs15_n5.txt --theorem P_DEV_SFS15_N5_CORRECT --op demont --dev-object-root research/dev-corpus --mode answer --out .bench/xcii643/bignum_demont_sfs15_n5.answer
wrote .bench/xcii643/bignum_demont_sfs15_n5.answer mode=answer task=P_DEV_SFS15_N5_CORRECT accumulate=[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31] bytes=9074
cap.sh: group=3878355 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The same command form was run for the other five targets with the matching
`<tag>`, `<n>`, object, query, theorem and output names. Cap lines:

```
cap.sh: group=3878386 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3878412 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3878438 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3878464 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
cap.sh: group=3878490 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

Emitted answers (sha256 and bytes):

| target | answer sha256 | bytes |
|--------|---------------|-------|
| `bignum_demont_sfs15_n5.answer` | `9beedbb58fe09b615f989eef6697f354b28fd64193d33309625f7e638405e016` | 9074 |
| `bignum_demont_sfs15_n6.answer` | `30bc04dd4047cfad545a5333fec96524f03674b1841f00b323a9b426d6591c74` | 9632 |
| `bignum_demont_sfs15_n7.answer` | `b5fd131791cd704ae5c328f9b87bcac1d0b48d3183fe88ceb157934c5102134f` | 10190 |
| `bignum_demont_sfs32_n5.answer` | `1665dd85f983ab2e8f924f9f9d49c699b7787a1b496e7483e2abf2593442542d` | 9079 |
| `bignum_demont_sfs32_n6.answer` | `c5ec50ed56477fcda061c1d809a94073e59bd3e09e4577323888e31cc32c616c` | 9638 |
| `bignum_demont_sfs32_n7.answer` | `835b61114865c6d2ab9116ce34febba070889a9be2cd8ecccbbe16a8e478723e` | 10197 |

Answer sha256 per target:

```
9beedbb58fe09b615f989eef6697f354b28fd64193d33309625f7e638405e016  .bench/xcii643/bignum_demont_sfs15_n5.answer
30bc04dd4047cfad545a5333fec96524f03674b1841f00b323a9b426d6591c74  .bench/xcii643/bignum_demont_sfs15_n6.answer
b5fd131791cd704ae5c328f9b87bcac1d0b48d3183fe88ceb157934c5102134f  .bench/xcii643/bignum_demont_sfs15_n7.answer
1665dd85f983ab2e8f924f9f9d49c699b7787a1b496e7483e2abf2593442542d  .bench/xcii643/bignum_demont_sfs32_n5.answer
c5ec50ed56477fcda061c1d809a94073e59bd3e09e4577323888e31cc32c616c  .bench/xcii643/bignum_demont_sfs32_n6.answer
835b61114865c6d2ab9116ce34febba070889a9be2cd8ecccbbe16a8e478723e  .bench/xcii643/bignum_demont_sfs32_n7.answer
```

## 3. Kernel captures (one HOL process at a time)

An intermediate scratch-manifest typo (task names double-prefixed as
`sfss15`/`sfss32`) was detected and corrected before any compile; that refusal
is retained in `.bench/xcii643/sfs15_n5.attempt1-taskname-typo.log`:

```
sealed: refused: no independently prepared expected statement digest for arm.bignum_demont_sfs15_n5.P_DEV_SFS15_N5_CORRECT in /mnt/1tb_kingston/Tekmerion/research/axis-a/expected-statements.csv and no derivable sealed manifest entry in .bench/xcii643/manifest.json
sealed:   sealed-binding: no sealed manifest entry for arm.bignum_demont_sfs15_n5.P_DEV_SFS15_N5_CORRECT in .bench/xcii643/manifest.json
cap.sh: group=3878590 rc=4 sampled_group_peak_rss_kb=20956 max_process_vmhwm_kb=6196
```

### 3.1 `arm.bignum_demont_sfs15_n5.P_DEV_SFS15_N5_CORRECT`

Command:

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh --task arm.bignum_demont_sfs15_n5.P_DEV_SFS15_N5_CORRECT --arch arm --statement research/dev-corpus/mont/query_sfs15_n5.txt --library-dir .bench/xcii643/gen --extra-module dev_moduli --mc-name bignum_demont_dev_n5_mc --exec-name P_DEV_SFS15_N5_EXEC --sealed-manifest .bench/xcii643/manifest.json --object research/dev-corpus/mont/bignum_demont_sfs15_n5.o --answer .bench/xcii643/bignum_demont_sfs15_n5.answer --exec-ctor ARM_MK_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii643/capture-bignum_demont_sfs15_n5 --cap 3G --timeout 900
```

Verbatim decisive lines (full log `.bench/xcii643/sfs15_n5.log`):

```
===VERDICT=== status=checked theorem=P_DEV_SFS15_N5_CORRECT conclusion_sha256=9a2cc71ebb5f7db82153fa950ae1a1146eda5330515250cae2f56b0e3ccf842b hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=99fa79fa0f44290844eade6af56c4f067e47755230693357c55dc61b23da69e1
===RESIDUAL===
===CLOSED===
cap.sh: group=3878867 rc=0 sampled_group_peak_rss_kb=186364 max_process_vmhwm_kb=186620
===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=9a2cc71ebb5f7db82153fa950ae1a1146eda5330515250cae2f56b0e3ccf842b object_sha256=99fa79fa0f44290844eade6af56c4f067e47755230693357c55dc61b23da69e1
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0
CheckedVerdict theorem=P_DEV_SFS15_N5_CORRECT conclusion_sha256=9a2cc71ebb5f7db82153fa950ae1a1146eda5330515250cae2f56b0e3ccf842b answer_sha256=9beedbb58fe09b615f989eef6697f354b28fd64193d33309625f7e638405e016 object_sha256=99fa79fa0f44290844eade6af56c4f067e47755230693357c55dc61b23da69e1 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_sfs15_n5.P_DEV_SFS15_N5_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3878663 rc=0 sampled_group_peak_rss_kb=32132 max_process_vmhwm_kb=6232
```

Outcome: **CHECKED**.

### 3.2 `arm.bignum_demont_sfs15_n6.P_DEV_SFS15_N6_CORRECT`

Command (template as above with `sfs15`/`n6`):

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh --task arm.bignum_demont_sfs15_n6.P_DEV_SFS15_N6_CORRECT --arch arm --statement research/dev-corpus/mont/query_sfs15_n6.txt --library-dir .bench/xcii643/gen --extra-module dev_moduli --mc-name bignum_demont_dev_n6_mc --exec-name P_DEV_SFS15_N6_EXEC --sealed-manifest .bench/xcii643/manifest.json --object research/dev-corpus/mont/bignum_demont_sfs15_n6.o --answer .bench/xcii643/bignum_demont_sfs15_n6.answer --exec-ctor ARM_MK_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii643/capture-bignum_demont_sfs15_n6 --cap 3G --timeout 900
```

Verbatim decisive lines (full log `.bench/xcii643/sfs15_n6.log`):

```
===VERDICT=== status=checked theorem=P_DEV_SFS15_N6_CORRECT conclusion_sha256=a6c3f687c38c54177d0c0c39e5085c7ee544f1158add8c26483c33f0a725c127 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=3644d2d1e40c6a06312d2796f56b5035e5c86365732823ba0ef786ff0f2b3e92
===RESIDUAL===
===CLOSED===
cap.sh: group=3880864 rc=0 sampled_group_peak_rss_kb=190400 max_process_vmhwm_kb=190400
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0
CheckedVerdict theorem=P_DEV_SFS15_N6_CORRECT conclusion_sha256=a6c3f687c38c54177d0c0c39e5085c7ee544f1158add8c26483c33f0a725c127 answer_sha256=30bc04dd4047cfad545a5333fec96524f03674b1841f00b323a9b426d6591c74 object_sha256=3644d2d1e40c6a06312d2796f56b5035e5c86365732823ba0ef786ff0f2b3e92 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_sfs15_n6.P_DEV_SFS15_N6_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3880662 rc=0 sampled_group_peak_rss_kb=32160 max_process_vmhwm_kb=6232
```

Outcome: **CHECKED**.

### 3.3 `arm.bignum_demont_sfs15_n7.P_DEV_SFS15_N7_CORRECT`

Command:

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh --task arm.bignum_demont_sfs15_n7.P_DEV_SFS15_N7_CORRECT --arch arm --statement research/dev-corpus/mont/query_sfs15_n7.txt --library-dir .bench/xcii643/gen --extra-module dev_moduli --mc-name bignum_demont_dev_n7_mc --exec-name P_DEV_SFS15_N7_EXEC --sealed-manifest .bench/xcii643/manifest.json --object research/dev-corpus/mont/bignum_demont_sfs15_n7.o --answer .bench/xcii643/bignum_demont_sfs15_n7.answer --exec-ctor ARM_MK_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii643/capture-bignum_demont_sfs15_n7 --cap 3G --timeout 900
```

Verbatim decisive lines (full log `.bench/xcii643/sfs15_n7.log`):

```
===VERDICT=== status=checked theorem=P_DEV_SFS15_N7_CORRECT conclusion_sha256=db62735479c35274b7b92e0d5a7b3dfdc9931f3a33bbc62e36c699822d547b81 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=089f0c1a353495e0688a8c6f39ab4bcb1ebc24300d4c23d94e3f34813dab8496
===RESIDUAL===
===CLOSED===
cap.sh: group=3882882 rc=0 sampled_group_peak_rss_kb=193236 max_process_vmhwm_kb=193236
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0
CheckedVerdict theorem=P_DEV_SFS15_N7_CORRECT conclusion_sha256=db62735479c35274b7b92e0d5a7b3dfdc9931f3a33bbc62e36c699822d547b81 answer_sha256=b5fd131791cd704ae5c328f9b87bcac1d0b48d3183fe88ceb157934c5102134f object_sha256=089f0c1a353495e0688a8c6f39ab4bcb1ebc24300d4c23d94e3f34813dab8496 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_sfs15_n7.P_DEV_SFS15_N7_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3882682 rc=0 sampled_group_peak_rss_kb=32220 max_process_vmhwm_kb=6236
```

Outcome: **CHECKED**.

### 3.4 `arm.bignum_demont_sfs32_n5.P_DEV_SFS32_N5_CORRECT`

Command:

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh --task arm.bignum_demont_sfs32_n5.P_DEV_SFS32_N5_CORRECT --arch arm --statement research/dev-corpus/mont/query_sfs32_n5.txt --library-dir .bench/xcii643/gen --extra-module dev_moduli --mc-name bignum_demont_dev_n5_mc --exec-name P_DEV_SFS32_N5_EXEC --sealed-manifest .bench/xcii643/manifest.json --object research/dev-corpus/mont/bignum_demont_sfs32_n5.o --answer .bench/xcii643/bignum_demont_sfs32_n5.answer --exec-ctor ARM_MK_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii643/capture-bignum_demont_sfs32_n5 --cap 3G --timeout 900
```

Verbatim decisive lines (full log `.bench/xcii643/sfs32_n5.log`):

```
===VERDICT=== status=checked theorem=P_DEV_SFS32_N5_CORRECT conclusion_sha256=08f21ac0dccf8a99de4c827f5a3b422ce59e32052cf5ac482639fc5ba09e5f1a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=529df3b959239ce77a054946d649af808c39efd8917e56cdc100d311bf62c1cc
===RESIDUAL===
===CLOSED===
cap.sh: group=3884921 rc=0 sampled_group_peak_rss_kb=185972 max_process_vmhwm_kb=185972
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0
CheckedVerdict theorem=P_DEV_SFS32_N5_CORRECT conclusion_sha256=08f21ac0dccf8a99de4c827f5a3b422ce59e32052cf5ac482639fc5ba09e5f1a answer_sha256=1665dd85f983ab2e8f924f9f9d49c699b7787a1b496e7483e2abf2593442542d object_sha256=529df3b959239ce77a054946d649af808c39efd8917e56cdc100d311bf62c1cc hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_sfs32_n5.P_DEV_SFS32_N5_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3884717 rc=0 sampled_group_peak_rss_kb=32204 max_process_vmhwm_kb=6268
```

Outcome: **CHECKED**.

### 3.5 `arm.bignum_demont_sfs32_n6.P_DEV_SFS32_N6_CORRECT`

Command:

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh --task arm.bignum_demont_sfs32_n6.P_DEV_SFS32_N6_CORRECT --arch arm --statement research/dev-corpus/mont/query_sfs32_n6.txt --library-dir .bench/xcii643/gen --extra-module dev_moduli --mc-name bignum_demont_dev_n6_mc --exec-name P_DEV_SFS32_N6_EXEC --sealed-manifest .bench/xcii643/manifest.json --object research/dev-corpus/mont/bignum_demont_sfs32_n6.o --answer .bench/xcii643/bignum_demont_sfs32_n6.answer --exec-ctor ARM_MK_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii643/capture-bignum_demont_sfs32_n6 --cap 3G --timeout 900
```

Verbatim decisive lines (full log `.bench/xcii643/sfs32_n6.log`):

```
===VERDICT=== status=checked theorem=P_DEV_SFS32_N6_CORRECT conclusion_sha256=98c927b0d8499eee3f97bd05a60aeda8a3ca97cc2942166689f40246dc4d1739 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=3676fd4076c13d49d40b3db17cc154ffa16befd04d2753e2d5a7f35238b25fbd
===RESIDUAL===
===CLOSED===
cap.sh: group=3886909 rc=0 sampled_group_peak_rss_kb=189844 max_process_vmhwm_kb=189844
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0
CheckedVerdict theorem=P_DEV_SFS32_N6_CORRECT conclusion_sha256=98c927b0d8499eee3f97bd05a60aeda8a3ca97cc2942166689f40246dc4d1739 answer_sha256=c5ec50ed56477fcda061c1d809a94073e59bd3e09e4577323888e31cc32c616c object_sha256=3676fd4076c13d49d40b3db17cc154ffa16befd04d2753e2d5a7f35238b25fbd hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_sfs32_n6.P_DEV_SFS32_N6_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3886709 rc=0 sampled_group_peak_rss_kb=32152 max_process_vmhwm_kb=6280
```

Outcome: **CHECKED**.

### 3.6 `arm.bignum_demont_sfs32_n7.P_DEV_SFS32_N7_CORRECT`

Command:

```
tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh --task arm.bignum_demont_sfs32_n7.P_DEV_SFS32_N7_CORRECT --arch arm --statement research/dev-corpus/mont/query_sfs32_n7.txt --library-dir .bench/xcii643/gen --extra-module dev_moduli --mc-name bignum_demont_dev_n7_mc --exec-name P_DEV_SFS32_N7_EXEC --sealed-manifest .bench/xcii643/manifest.json --object research/dev-corpus/mont/bignum_demont_sfs32_n7.o --answer .bench/xcii643/bignum_demont_sfs32_n7.answer --exec-ctor ARM_MK_EXEC_RULE --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii643/capture-bignum_demont_sfs32_n7 --cap 3G --timeout 900
```

Verbatim decisive lines (full log `.bench/xcii643/sfs32_n7.log`):

```
===VERDICT=== status=checked theorem=P_DEV_SFS32_N7_CORRECT conclusion_sha256=3aed7b566d1199b124b062e7c811457ff4c662c67d7bf8288589881d1c7b522f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=949ddba90bab0fa8514ac7fbccac99fc1acbe2d52312a6d558f2d56587556493
===RESIDUAL===
===CLOSED===
cap.sh: group=3888925 rc=0 sampled_group_peak_rss_kb=193120 max_process_vmhwm_kb=193120
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0
CheckedVerdict theorem=P_DEV_SFS32_N7_CORRECT conclusion_sha256=3aed7b566d1199b124b062e7c811457ff4c662c67d7bf8288589881d1c7b522f answer_sha256=835b61114865c6d2ab9116ce34febba070889a9be2cd8ecccbbe16a8e478723e object_sha256=949ddba90bab0fa8514ac7fbccac99fc1acbe2d52312a6d558f2d56587556493 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_sfs32_n7.P_DEV_SFS32_N7_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3888725 rc=0 sampled_group_peak_rss_kb=32308 max_process_vmhwm_kb=6220
```

Outcome: **CHECKED**.

## 4. Capture matrix

| target | object sha256 | statement sha256 | emitted answer sha256 | kernel outcome |
|--------|---------------|------------------|-----------------------|----------------|
| `arm.bignum_demont_sfs15_n5.P_DEV_SFS15_N5_CORRECT` | `99fa79fa0f44290844eade6af56c4f067e47755230693357c55dc61b23da69e1` | `a43c8a88a7b9e3b3a3c5aa752359748b7d144101181eb1b884e1e33a88118a18` | `9beedbb58fe09b615f989eef6697f354b28fd64193d33309625f7e638405e016` | CHECKED (`hyp=0 frees=0 mask=[1, 2, 3]`) |
| `arm.bignum_demont_sfs15_n6.P_DEV_SFS15_N6_CORRECT` | `3644d2d1e40c6a06312d2796f56b5035e5c86365732823ba0ef786ff0f2b3e92` | `451d2aecfab1c557e3d62c276e4e1d56336ab20a48d51f83c7390bdc76705bd9` | `30bc04dd4047cfad545a5333fec96524f03674b1841f00b323a9b426d6591c74` | CHECKED (`hyp=0 frees=0 mask=[1, 2, 3]`) |
| `arm.bignum_demont_sfs15_n7.P_DEV_SFS15_N7_CORRECT` | `089f0c1a353495e0688a8c6f39ab4bcb1ebc24300d4c23d94e3f34813dab8496` | `f51522af7ab1316d523af022b29b02e148677f9eb012f2a0be3214e95621cbcd` | `b5fd131791cd704ae5c328f9b87bcac1d0b48d3183fe88ceb157934c5102134f` | CHECKED (`hyp=0 frees=0 mask=[1, 2, 3]`) |
| `arm.bignum_demont_sfs32_n5.P_DEV_SFS32_N5_CORRECT` | `529df3b959239ce77a054946d649af808c39efd8917e56cdc100d311bf62c1cc` | `93d78503be37437b0b2eff1ebe9f66edb4faa2b980f12cb16320dbf6ff209f1e` | `1665dd85f983ab2e8f924f9f9d49c699b7787a1b496e7483e2abf2593442542d` | CHECKED (`hyp=0 frees=0 mask=[1, 2, 3]`) |
| `arm.bignum_demont_sfs32_n6.P_DEV_SFS32_N6_CORRECT` | `3676fd4076c13d49d40b3db17cc154ffa16befd04d2753e2d5a7f35238b25fbd` | `653e776e48ee7e79f16b7a421405067e92340438ef0d9420da7a375055082b42` | `c5ec50ed56477fcda061c1d809a94073e59bd3e09e4577323888e31cc32c616c` | CHECKED (`hyp=0 frees=0 mask=[1, 2, 3]`) |
| `arm.bignum_demont_sfs32_n7.P_DEV_SFS32_N7_CORRECT` | `949ddba90bab0fa8514ac7fbccac99fc1acbe2d52312a6d558f2d56587556493` | `546f6a3d6508bc2369bb758b9844926c58ccce8525cf2b039ba6c8e15d6d7613` | `835b61114865c6d2ab9116ce34febba070889a9be2cd8ecccbbe16a8e478723e` | CHECKED (`hyp=0 frees=0 mask=[1, 2, 3]`) |

## 5. Verdict

All six private ARM special-form Montgomery-reduction routines
(`sfs15 n=5,6,7` and `sfs32 n=5,6,7`) kernel-check through the sealed capture
path. Each run returned a sealed `CheckedVerdict` with `hyp=0 frees=0
mask=[1, 2, 3]`, `===CLOSED===`, and `sealed: CHECKED: kernel rc=0, adjudicator
rc=0`. No residual, no refusal on the six real targets, no cap firing
(max sampled group RSS ~193 MB against the 3G cap).

Scratch artefacts (git-ignored):
`.bench/xcii643/manifest.json`, `.bench/xcii643/gen/`,
`.bench/xcii643/bignum_demont_sfs{15,32}_n{5,6,7}.answer`,
`.bench/xcii643/{sfs15_n5,sfs15_n6,sfs15_n7,sfs32_n5,sfs32_n6,sfs32_n7}.log`,
the two pre-run refusal logs, and the six
`.bench/xcii643/capture-bignum_demont_sfs{15,32}_n{5,6,7}/` workdirs.
