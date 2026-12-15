# XCII.638 — montmul top-carry derivation width 9 closes under a recorded 6G cap

Task **T11.105.11 (P0)**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
dispatch HEAD `20b315c55f5f0899ca8f2b52c4dabd3c3a994a49` (verified). **No commit, push,
branch switch, tag or stash was made.** No network was used. No human proof or
`setup.ml` was written.

**Outcome in one line:** width 9 closes with `CheckedVerdict` (`hyp=0`, `frees=0`,
`mask=[1, 2, 3]`, residual 0) under the explicitly recorded 6G single-proof cap, with
all 26 top-carry zeros (`3n - 1`) derived; all six montmul dev-corpus widths 4–9 are
now kernel-checked, so the development corpus has a width-general Montgomery
multiplication constructor (development corpus, not benchmark coverage).

## 0. Resource record and cap lines (verbatim)

### Explicit 6G cap decision (AGENTS §7a)

This brief records the decision to raise the single-proof cap for **width 9 only** to
**6G**, because XCII.637 measured a 2,879,128 kB peak at the 3G cap before top-carry
derivation (`rc=134`, `allocation failure during minor GC`). Width 9 was run alone
with `tools/cap.sh --timeout 1800 6G -- ...` (via the capture wrapper
`--cap 6G --timeout 1800`) and one HOL process at a time. The cap was not raised
beyond 6G. It did not fire: the observed peak was 3,274,308 kB (`rc=0`).

Pre-run memory check (mandatory stop threshold: available memory under 3 × 6G = 18G;
observed 83G available):

```text
$ free -g   # .bench/xcii638/free_capture_n9.txt
               total        used        free      shared  buff/cache   available
Mem:             125          42          32           1          50          83
Swap:            125          44          80
```

Post-run memory snapshot (`.bench/xcii638/free_nonreg.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          39          38           1          50          86
Swap:            125          44          81
```

Disk at the end: 64G available on `/mnt/1tb_kingston` (1.3T size, 1.2T used, 95%).

Every HOL/OCaml compile, link, run and the non-regression ran through `tools/cap.sh`;
one HOL process at a time. `cap.sh:` lines from this task (verbatim):

```text
.bench/xcii638/recur-n9/sealed.compile.log: cap.sh: group=3816034 rc=0 sampled_group_peak_rss_kb=64764 max_process_vmhwm_kb=64956
.bench/xcii638/recur_n9_full.run.out:        cap.sh: group=3816184 rc=0 sampled_group_peak_rss_kb=3274308 max_process_vmhwm_kb=3274308
.bench/xcii638/nonreg.out:                   cap.sh: group=3845029 rc=0 sampled_group_peak_rss_kb=97452 max_process_vmhwm_kb=81968
```

## 1. Files changed

| path | change |
|---|---|
| `research/receipts/xcii638-montmul-width9.md` | this receipt (new) |

No tracked source/corpus file was changed:

* `tools/dev_corpus_mont.py` was not modified
  (`sha256 ffe9ded808b5aa5b69101a942d18d60094f1fddc802cb42b18b9fe91c54bda07`);
* `research/dev-corpus/mont/dev_moduli.ml` was not modified
  (`sha256 e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4`);
* the six montmul `.S`/`.o`/query sets and `manifest.json` were not regenerated or
  changed (the working tree reports no tracked modifications; `git status --short`
  was empty before this receipt was written);
* no file under `src/**`, `tests/**`, `TODO.md`, `README.md`, `research/axis-a/**`,
  `research/sealed/**`, existing receipts, `.bench/s2n-bignum/**`, `.bench/ml_files/**`
  or generated dashboards was written.

Scratch under git-ignored `.bench/xcii638/` (read-only copies from `.bench/xcii637/`,
byte-identical):

* `gen_lib/` — copies of `dev_moduli.{ml,cmi,cmx,o}`, `mont_help.{ml,cmi,cmx,o}`
  (sha256 `e93b534e…`, `50bc5c65…`, `12ea25fa…`, `32ac9edf…`, `fce02e9a…`,
  `b74505e3…`, matching XCII.637) and the `x25_prelude_arm` / `x25_defs` symlinks;
* `recur_n9_full.tactic` — copy of the XCII.637 lazy-scan n=9 tactic
  (`sha256 801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200`);
* `recur-n9/` — sealed capture workdir (`answer.fed`, `manifest.txt`,
  `verdict.transcript`, `sealed.ml`, `sealed.exe`, etc.);
* `recur_n9_full.run.out`, `nonreg.out`, `free_capture_n9.txt`, `free_nonreg.txt`.

No tactic fix was needed: the XCII.637 lazy-scan n=9 tactic closed unchanged once
the 6G cap was available.

## 2. Exact commands

Sealed capture (width 9 alone, explicit 6G decision):

```sh
tools/sealed_capture.sh \
  --task arm.bignum_montmul_dev_n9.BIGNUM_MONTMUL_DEV_N9_CORRECT --arch arm \
  --statement research/dev-corpus/mont/query_montmul_n9.txt \
  --library-dir .bench/xcii638/gen_lib \
  --extra-module dev_moduli --extra-module mont_help \
  --sealed-manifest .bench/xcii589/arm-manifest.json \
  --object research/dev-corpus/mont/bignum_montmul_dev_n9.o \
  --answer .bench/xcii638/recur_n9_full.tactic \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii638/recur-n9 \
  --cap 6G --timeout 1800 > .bench/xcii638/recur_n9_full.run.out 2>&1
```

Non-regression:

```sh
tools/cap.sh --timeout 900 8G -- python3 .bench/xcii589/nonreg.py > .bench/xcii638/nonreg.out 2>&1
```

## 3. Verbatim kernel verdict and markers (width 9)

From `.bench/xcii638/recur_n9_full.run.out` (and reproduced in
`.bench/xcii638/recur-n9/verdict.transcript`):

```text
SPLITS 81 POS 467
CELL_DERIVED 162
PINS 9
LOWS 18
BNDS 17 COMPS 9 WVBS 1
TOP_SPLITS 9 FIRST 9 MID 126 TOPSUB 9 ADDFIRST 153 ADDNEXT 277 COMB 9
ROUND_DERIVED 0 ccomb=814 cfinal=815
ROUND_DERIVED 1 ccomb=846 cfinal=847
ROUND_DERIVED 2 ccomb=876 cfinal=877
ROUND_DERIVED 3 ccomb=904 cfinal=905
ROUND_DERIVED 4 ccomb=930 cfinal=931
ROUND_DERIVED 5 ccomb=954 cfinal=955
ROUND_DERIVED 6 ccomb=976 cfinal=977
ROUND_DERIVED 7 ccomb=996 cfinal=997
ROUND_DERIVED 8 ccomb=1014 cfinal=1015
TOP_ZEROS 26
DERIVED_TOTAL 242
PROD_STATE_MATCH yes
FINAL_HYPS 30
===TACTIC_OK recurrence===
===TACTIC_OK correction===
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N9_CORRECT conclusion_sha256=6400dc21b1124e4b5585ca67eb14771d52a806c076da9e0775317162e2785586 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=393d46756262c058a4628130affc0f7fb9b09e33f86345a78788273838ac20da
cap.sh: group=3816184 rc=0 sampled_group_peak_rss_kb=3274308 max_process_vmhwm_kb=3274308
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N9_CORRECT conclusion_sha256=6400dc21b1124e4b5585ca67eb14771d52a806c076da9e0775317162e2785586 answer_sha256=801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200 object_sha256=393d46756262c058a4628130affc0f7fb9b09e33f86345a78788273838ac20da hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n9.BIGNUM_MONTMUL_DEV_N9_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

Top-carry accounting: 9 `ROUND_DERIVED` lines supply 9 `ccomb` + 9 `cfinal`
carries; rounds `i >= 1` additionally derive the 8 `cfirst` carries (see the
tactic's `first_top` branch at `ROUND_DERIVED` loop). `TOP_ZEROS 26` = 8 + 18 = `3n - 1`
for `n = 9`, matching the expected state names listed in XCII.637 §5
(`carry_s814, s815, s845, s846, s847, s875, s876, s877, s903, s904, s905, s929,
s930, s931, s953, s954, s955, s975, s976, s977, s995, s996, s997, s1013, s1014,
s1015`).

## 4. Per-width status (all six widths 4–9)

Widths 4–8 are unchanged from XCII.637; width 9 is new in this task.

| n | capture verdict | top zeros (3n−1) | answer sha256 | peak RSS (cap) |
|---|---|---|---|---|
| 4 | `CheckedVerdict` | 11 / 11 | `47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef` | 330,388 kB (3G) |
| 5 | `CheckedVerdict` | 14 / 14 | `29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211` | 513,564 kB (3G) |
| 6 | `CheckedVerdict` | 17 / 17 | `a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4` | 832,748 kB (3G) |
| 7 | `CheckedVerdict` | 20 / 20 | `82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09` | 1,325,380 kB (3G) |
| 8 | `CheckedVerdict` | 23 / 23 | `4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517` | 2,067,204 kB (3G) |
| 9 | `CheckedVerdict` | 26 / 26 | `801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200` | 3,274,308 kB (6G) |

With width 9 closed, the development corpus has a width-general Montgomery
multiplication constructor for widths 4–9 (development corpus, not benchmark
coverage). The next step is the freeze + preregistered reserve run, which was
**not** run here.

## 5. Non-regression

Command: `tools/cap.sh --timeout 900 8G -- python3 .bench/xcii589/nonreg.py`
(peak 97,452 kB, cap line `group=3845029 rc=0`). Output summary:

```text
name rc sha bytes MATCH
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 want=ac6c4c0ed89f6988 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 want=f9e95c242bebbfd6 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 want=0dd3a8169b99fd28 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 want=43e574f701658515 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 want=eb8d0c4e6abca7f4 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 want=bd4904baaff7ae9d MATCH
arm_corpus_demont_n4         rc=0 0f873a8de4078e6a   8391 want=0f873a8de4078e6a MATCH
arm_corpus_demont_n5         rc=0 e958d3065c03a230   8959 want=e958d3065c03a230 MATCH
arm_corpus_demont_n6         rc=0 8a7820afc58b5680   9512 want=8a7820afc58b5680 MATCH
arm_corpus_demont_n7         rc=0 0cdda523537122f1  10070 want=0cdda523537122f1 MATCH
arm_corpus_demont_n8         rc=0 afab3a12a03112fc  10633 want=afab3a12a03112fc MATCH
arm_corpus_demont_n9         rc=0 5246160e9df83073  11191 want=5246160e9df83073 MATCH
x86_corpus_lg_n4             rc=0 1ed90f192fd86d71   2091 want=1ed90f192fd86d71 MATCH
x86_corpus_adx_n4            rc=0 c4f22d0660bce57e   2012 want=c4f22d0660bce57e MATCH
x86_corpus_sf_n4             rc=0 450fe53203317522   4077 want=450fe53203317522 MATCH
x86_corpus_lg_n5             rc=0 d270ca8c878e178c   2091 want=d270ca8c878e178c MATCH
x86_corpus_adx_n5            rc=0 c6c3322330baeb40   2012 want=c6c3322330baeb40 MATCH
x86_corpus_sf_n5             rc=0 fc4ab5ae4aad3ebf   4091 want=fc4ab5ae4aad3ebf MATCH
x86_corpus_lg_n6             rc=0 49c3f7e9f5f99df9   2091 want=49c3f7e9f5f99df9 MATCH
x86_corpus_adx_n6            rc=0 68c536dbc0f110e4   2012 want=68c536dbc0f110e4 MATCH
x86_corpus_sf_n6             rc=0 8426154ce5113281   4107 want=8426154ce5113281 MATCH
x86_corpus_lg_n7             rc=0 5aa5ecddf0391008   2091 want=5aa5ecddf0391008 MATCH
x86_corpus_adx_n7            rc=0 b86f3257fe8daf40   2012 want=b86f3257fe8daf40 MATCH
x86_corpus_sf_n7             rc=0 6fb07c202ff415b6   4124 want=6fb07c202ff415b6 MATCH
x86_corpus_lg_n8             rc=0 b2efd8e298b8b5dd   2091 want=b2efd8e298b8b5dd MATCH
x86_corpus_adx_n8            rc=0 583534da5ab248ee   2014 want=583534da5ab248ee MATCH
x86_corpus_sf_n8             rc=0 616961f3a1556c38   4139 want=616961f3a1556c38 MATCH
x86_corpus_lg_n9             rc=0 7310beca1acba622   2091 want=7310beca1acba622 MATCH
x86_corpus_adx_n9            rc=0 c960cedb3992e5df   2014 want=c960cedb3992e5df MATCH
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
```

## 6. Working tree status

Before writing this receipt, `git --no-optional-locks status --short` was empty (no
tracked changes). After writing this receipt:

```text
?? research/receipts/xcii638-montmul-width9.md
```

Branch `staging`, HEAD `20b315c55f5f0899ca8f2b52c4dabd3c3a994a49`. No commits, pushes,
branch changes or tags were made.
