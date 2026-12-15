# XCII.637 — montmul top-carry derivation generalized to widths 5–9: widths 4–8 kernel-checked, width 9 capped at 3G

Task **T11.105.5 (P0, continuation)**. Repository `/mnt/1tb_kingston/Tekmerion`,
branch `staging`, dispatch HEAD `f1bde351f29f62dd55a041e429cfe3a9997f7940`. **No commit,
push, branch switch, tag or stash was made.** No subagent was spawned. No network was
used. No human proof or `setup.ml` was written.

**Outcome in one line:** the width-4 construction (already kernel-closed with all 11
top-carry zeros derived) was generalized to widths 5–9; widths **5, 6, 7 and 8 close
with `CheckedVerdict` and all top-carry zeros derived** (14, 17, 20 and 23 carries =
`3n - 1`), while **width 9 did not close under the mandated 3G cap** (`rc=134`,
`allocation failure during minor GC`, peak 2,879,128 kB, after `CELL_DERIVED 162`,
`PINS 9`, `LOWS 18`, before `BNDS` / top-carry derivation; all 26 top carries remain
underived and no residual goal was reached). Non-regression is clean (`total=30 diff=0`).

## 0. Resource record and cap lines (verbatim)

`free -g` snapshots recorded before the capped runs (files
`.bench/xcii637/free_*.txt`):

```text
--- free_load_test.txt
               total        used        free      shared  buff/cache   available
Mem:             125          55           3           1          62          70
Swap:            125          46          79
--- free_test_prefix.txt
               total        used        free      shared  buff/cache   available
Mem:             125          58           2           1          58          67
Swap:            125          46          79
--- free_capture_n5.txt
               total        used        free      shared  buff/cache   available
Mem:             125          55           6           1          57          69
Swap:            125          45          79
--- free_capture_n5b.txt
               total        used        free      shared  buff/cache   available
Mem:             125          56           6           1          57          69
Swap:            125          45          79
--- free_capture_n6.txt
               total        used        free      shared  buff/cache   available
Mem:             125          57           5           2          57          67
Swap:            125          45          79
--- free_capture_n7.txt
               total        used        free      shared  buff/cache   available
Mem:             125          47          22           1          54          78
Swap:            125          46          79
--- free_capture_n8.txt
               total        used        free      shared  buff/cache   available
Mem:             125          48          21           1          54          77
Swap:            125          46          79
--- free_capture_n9.txt
               total        used        free      shared  buff/cache   available
Mem:             125          47          26           1          49          77
Swap:            125          46          79
--- free_capture_n9b.txt / free_capture_n9c.txt
               total        used        free      shared  buff/cache   available
Mem:             125          48          25           1          49          77
Swap:            125          46          79
--- free_nonreg2.txt
               total        used        free      shared  buff/cache   available
Mem:             125          41          33           1          50          83
Swap:            125          44          80
```

Disk at the end:

```text
/dev/nvme0n1p1  1.3T  1.2T   64G  95% /mnt/1tb_kingston
```

Every HOL/OCaml compile, link, run and the non-regression ran through `tools/cap.sh`;
one HOL process at a time. Width 5–8 captures ran with `--cap 3G --timeout 900` and
finished `rc=0`; width 9 hit the 3G `RLIMIT_AS` limit (`rc=134`) and was not rerun
without the cap.

Persisted `cap.sh:` lines from `.bench/xcii637/*.log` / `*.out` (verbatim; includes
pre-compaction helper/test logs in the same scratch tree):

```text
diag.log:cap.sh: group=3067158 rc=0 sampled_group_peak_rss_kb=158324 max_process_vmhwm_kb=158356
diag2.log:cap.sh: group=3074979 rc=0 sampled_group_peak_rss_kb=159092 max_process_vmhwm_kb=159092
diag3.log:cap.sh: group=3082982 rc=0 sampled_group_peak_rss_kb=158956 max_process_vmhwm_kb=158956
final_test.log:cap.sh: group=3506974 rc=0 sampled_group_peak_rss_kb=32644 max_process_vmhwm_kb=13772
final_test.log:cap.sh: group=3507047 rc=0 sampled_group_peak_rss_kb=29644 max_process_vmhwm_kb=23176
final_test.log:cap.sh: group=3507126 rc=0 sampled_group_peak_rss_kb=275460 max_process_vmhwm_kb=275460
test_realarith.log:cap.sh: group=3090794 rc=0 sampled_group_peak_rss_kb=158712 max_process_vmhwm_kb=158712
recur_n4.run.out:cap.sh: group=3113215 rc=0 sampled_group_peak_rss_kb=326832 max_process_vmhwm_kb=326832
build_gen_lib.out:cap.sh: group=3569545 rc=0 sampled_group_peak_rss_kb=30852 max_process_vmhwm_kb=13720
build_gen_lib.out:cap.sh: group=3569645 rc=0 sampled_group_peak_rss_kb=76460 max_process_vmhwm_kb=77900
build_gen_lib.out:cap.sh: group=3569521 rc=0 sampled_group_peak_rss_kb=31888 max_process_vmhwm_kb=6172
load_test.log:cap.sh: group=3570048 rc=0 sampled_group_peak_rss_kb=30100 max_process_vmhwm_kb=13976
load_test.log:cap.sh: group=3570142 rc=0 sampled_group_peak_rss_kb=29736 max_process_vmhwm_kb=27304
load_test.log:cap.sh: group=3570222 rc=0 sampled_group_peak_rss_kb=360152 max_process_vmhwm_kb=360152
load_test.log:cap.sh: group=3570034 rc=0 sampled_group_peak_rss_kb=48604 max_process_vmhwm_kb=6160
test_prefix.log:cap.sh: group=3622553 rc=0 sampled_group_peak_rss_kb=31268 max_process_vmhwm_kb=13696
test_prefix.log:cap.sh: group=3622684 rc=0 sampled_group_peak_rss_kb=28880 max_process_vmhwm_kb=23300
test_prefix.log:cap.sh: group=3622780 rc=0 sampled_group_peak_rss_kb=362540 max_process_vmhwm_kb=362540
test_prefix.log:cap.sh: group=3622539 rc=0 sampled_group_peak_rss_kb=48496 max_process_vmhwm_kb=6180
recur_n4_full.run.out:cap.sh: group=3550730 rc=0 sampled_group_peak_rss_kb=330388 max_process_vmhwm_kb=330388
recur_n5_full.run.out:cap.sh: group=3693993 rc=0 sampled_group_peak_rss_kb=513564 max_process_vmhwm_kb=513564
recur_n6_full.run.out:cap.sh: group=3709328 rc=0 sampled_group_peak_rss_kb=832748 max_process_vmhwm_kb=832748
recur_n7_full.run.out:cap.sh: group=3729579 rc=0 sampled_group_peak_rss_kb=1325380 max_process_vmhwm_kb=1325380
recur_n8_full.run.out:cap.sh: group=3749068 rc=0 sampled_group_peak_rss_kb=2067204 max_process_vmhwm_kb=2067204
recur_n9_full.capped.run.out:cap.sh: group=3770974 rc=134 sampled_group_peak_rss_kb=2879060 max_process_vmhwm_kb=2879060
recur_n9_full.run.out:cap.sh: group=3789816 rc=134 sampled_group_peak_rss_kb=2879128 max_process_vmhwm_kb=2879128
nonreg.out:cap.sh: group=3813857 rc=0 sampled_group_peak_rss_kb=95068 max_process_vmhwm_kb=79748
```

Two additional short compile-failure cap lines were emitted to the terminal (compile-stage
parse failures, not persisted to a log file; transcribed verbatim from the session):

```text
cap.sh: group=3693332 rc=2 sampled_group_peak_rss_kb=32700 max_process_vmhwm_kb=14172
cap.sh: group=3789346 rc=2 sampled_group_peak_rss_kb=31512 max_process_vmhwm_kb=13928
```

The first was the n=5 tactic's OCaml parse conflict (`\`M` backtick polymorphic variant
colliding with HOL quotation syntax), fixed by using integer tags. The second was the
n=9 lazy-scan variant's stray `in`, fixed before the final capped n=9 run. Neither was a
HOL proof failure.

## 1. Files changed

| path | change |
|---|---|
| `research/receipts/xcii637-montmul-top-carry.md` | this receipt (new) |

No tracked source/corpus file was changed:

* `tools/dev_corpus_mont.py` was not modified
  (`sha256 ffe9ded808b5aa5b69101a942d18d60094f1fddc802cb42b18b9fe91c54bda07`);
* `research/dev-corpus/mont/dev_moduli.ml` was not modified
  (`sha256 e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4`);
* the six montmul `.S`/`.o`/query sets and `manifest.json` were not regenerated or
  changed;
* no file under `src/**`, `tests/**`, `TODO.md`, `README.md`, `research/axis-a/**`,
  `research/sealed/**`, existing receipts, `.bench/s2n-bignum/**`, `.bench/ml_files/**`
  or generated dashboards was written.

All helper proofs, generated per-width tactics, helper module build and capture logs
are scratch under git-ignored `.bench/xcii637/`:

* `mont_help_extra.ml` — scratch helper source (appended generic-C conversion lemmas
  `MONT_CELL_REAL_NUM_GEN`, `MONT_ADD_C_REAL_NUM_GEN`);
* `gen_helpers.py` → `mont_help_widths.ml` — generated per-width helpers for n=5..9;
  all 50 helper proofs (10 per width) evaluated successfully in
  `.bench/xcii637/load_test.log` (peak 360,152 kB);
* `gen_tactics.py` — per-width tactic generator from the verified n=4 tactic;
* `recur_n{5,6,7,8,9}_full.tactic` — per-width answer files; n=4 answer
  `recur_n4_full.tactic` remains the previously verified file;
* `recur-n5/`, `recur-n6/`, `recur-n7/`, `recur-n8/`, `recur-n9/` — sealed capture
  workdirs and transcripts;
* `build_gen_lib.sh` / `gen_lib/` — scratch helper module build (proto.ml + extra +
  widths) used by the captures;
* `test_prefix.ml` / `test_prefix.log` — runtime validation of every width's generated
  power, `digitN`, `prodN`, `VW_M`, `VW_C`, `PINMOD_W` prefix (all `PREFIX_N5_OK` …
  `PREFIX_N9_OK`, peak 362,540 kB).

## 2. Construction and helper lemmas

The width-4 construction was generalized with the following scratch helper lemmas
per width `n` in `mont_help_widths.ml` (all proved at module load; generic-C conversion
lemmas added to `mont_help_extra.ml`):

`WEIGHTED_WORDLIST_Nn`, `SUM_WORD_LT_R_Nn`, `MONT_SELECT_SUM_Nn`, `MONT_TEL_ADD_Nn`,
`MONT_TEL_PROD_Nn`, `MONT_EQ_TO_MONT_Nn`, `MONT_T_LT_2P_Nn`, `MONT_SELECT_MOD_Nn`,
`MONT_CORRECTION_Nn`, `MONT_TV_REASSOC_Nn`, plus:
`MONT_CELL_REAL_NUM_GEN`, `MONT_ADD_C_REAL_NUM_GEN`.

Per-width constants used: `C = 2^32 + (2n + 1)` (`4294967305, 4294967307, 4294967309,
4294967311, 4294967313, 4294967315` for n=4..9), `m = C^-1 mod 2^64`, `P = 2^(64n) - C`.
The recurrence/top-carry derivation is structural (parses the captured recurrence facts
by term shape and derives `ROUND_DERIVED` carries via `MONT_CARRY_ZERO_LT` /
`MONT_TOP_BORROW_ZERO`), while the correction branch uses the per-width weighted
telescope and correction lemmas and the layout-derived R/S/cond/mask names.
For n=9 only, the boundary/complement/word-bitval scan was changed to process one
captured theorem's subterms at a time instead of concatenating all subterms; it still
hit the 3G cap at the same point (same 2.879 GB peak), confirming the earlier retained
proof state dominates memory.

## 3. Exact commands

Helper module build and helper runtime validation:

```sh
tools/cap.sh --timeout 900 3G -- bash .bench/xcii637/build_gen_lib.sh > .bench/xcii637/build_gen_lib.out 2>&1
tools/cap.sh --timeout 1200 3G -- bash .bench/xcii637/run_load_test.sh > .bench/xcii637/load_test.log 2>&1
tools/cap.sh --timeout 1200 3G -- bash .bench/xcii637/run_test_prefix.sh > .bench/xcii637/test_prefix.log 2>&1
```

Capture commands (run sequentially, one at a time):

```sh
tools/sealed_capture.sh \
  --task arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT --arch arm \
  --statement research/dev-corpus/mont/query_montmul_n5.txt \
  --library-dir .bench/xcii637/gen_lib \
  --extra-module dev_moduli --extra-module mont_help \
  --sealed-manifest .bench/xcii589/arm-manifest.json \
  --object research/dev-corpus/mont/bignum_montmul_dev_n5.o \
  --answer .bench/xcii637/recur_n5_full.tactic \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii637/recur-n5 \
  --cap 3G --timeout 900 > .bench/xcii637/recur_n5_full.run.out 2>&1
```

The same command was run for n=6, 7, 8, 9 with `n5→n6..n9` in the task, query,
object, answer and workdir fields (`recur-n6` … `recur-n9`). Width 9 was run twice:
first with the original tactic (log preserved as
`.bench/xcii637/recur_n9_full.capped.run.out`), then with the lazy-scan variant
(`.bench/xcii637/recur_n9_full.run.out`); both hit the 3G cap.

Non-regression:

```sh
tools/cap.sh --timeout 900 8G -- python3 .bench/xcii589/nonreg.py > .bench/xcii637/nonreg.out 2>&1
```

## 4. Verbatim kernel verdicts and markers

### Width 4 (previously verified; unchanged file used as template)

```text
ROUND_DERIVED 0 ccomb=189 cfinal=190
ROUND_DERIVED 1 ccomb=206 cfinal=207
ROUND_DERIVED 2 ccomb=221 cfinal=222
ROUND_DERIVED 3 ccomb=234 cfinal=235
TOP_ZEROS 11
DERIVED_TOTAL 67
PROD_STATE_MATCH yes
FINAL_HYPS 15
===TACTIC_OK recurrence===
===TACTIC_OK correction===
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb answer_sha256=47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

### Width 5

```text
CELL_DERIVED 50
PINS 5
LOWS 10
BNDS 9 COMPS 5 WVBS 1
TOP_SPLITS 5 FIRST 5 MID 40 TOPSUB 5 ADDFIRST 45 ADDNEXT 83 COMB 5
ROUND_DERIVED 0 ccomb=278 cfinal=279
ROUND_DERIVED 1 ccomb=298 cfinal=299
ROUND_DERIVED 2 ccomb=316 cfinal=317
ROUND_DERIVED 3 ccomb=332 cfinal=333
ROUND_DERIVED 4 ccomb=346 cfinal=347
TOP_ZEROS 14
DERIVED_TOTAL 94
PROD_STATE_MATCH yes
FINAL_HYPS 18
===TACTIC_OK recurrence===
===TACTIC_OK correction===
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N5_CORRECT conclusion_sha256=86ad5159cb0a62f1d6b3c0253715eb34cec88eb469f5e27dbd0d573ce9c9bd58 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5d996ebed31ce045308b2ec21f217d2324fc5a23c5197d4dd09542b944659699
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N5_CORRECT conclusion_sha256=86ad5159cb0a62f1d6b3c0253715eb34cec88eb469f5e27dbd0d573ce9c9bd58 answer_sha256=29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211 object_sha256=5d996ebed31ce045308b2ec21f217d2324fc5a23c5197d4dd09542b944659699 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

### Width 6

```text
CELL_DERIVED 72
PINS 6
LOWS 12
BNDS 11 COMPS 6 WVBS 1
TOP_SPLITS 6 FIRST 6 MID 57 TOPSUB 6 ADDFIRST 66 ADDNEXT 121 COMB 6
ROUND_DERIVED 0 ccomb=385 cfinal=386
ROUND_DERIVED 1 ccomb=408 cfinal=409
ROUND_DERIVED 2 ccomb=429 cfinal=430
ROUND_DERIVED 3 ccomb=448 cfinal=449
ROUND_DERIVED 4 ccomb=465 cfinal=466
ROUND_DERIVED 5 ccomb=480 cfinal=481
TOP_ZEROS 17
DERIVED_TOTAL 125
PROD_STATE_MATCH yes
FINAL_HYPS 21
===TACTIC_OK recurrence===
===TACTIC_OK correction===
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N6_CORRECT conclusion_sha256=dd4f99797e2fe3f3dc9de84c7da6850232291755c9a2992710cca3cb1d2a8e6e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=4337f75c6610a25a76d2fcf4e0c7b80dee9d3ef3375a9cbea567ea1c142bb0f1
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N6_CORRECT conclusion_sha256=dd4f99797e2fe3f3dc9de84c7da6850232291755c9a2992710cca3cb1d2a8e6e answer_sha256=a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4 object_sha256=4337f75c6610a25a76d2fcf4e0c7b80dee9d3ef3375a9cbea567ea1c142bb0f1 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n6.BIGNUM_MONTMUL_DEV_N6_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

### Width 7

```text
CELL_DERIVED 98
PINS 7
LOWS 14
BNDS 13 COMPS 7 WVBS 1
TOP_SPLITS 7 FIRST 7 MID 77 TOPSUB 7 ADDFIRST 91 ADDNEXT 166 COMB 7
ROUND_DERIVED 0 ccomb=510 cfinal=511
ROUND_DERIVED 1 ccomb=536 cfinal=537
ROUND_DERIVED 2 ccomb=560 cfinal=561
ROUND_DERIVED 3 ccomb=582 cfinal=583
ROUND_DERIVED 4 ccomb=602 cfinal=603
ROUND_DERIVED 5 ccomb=620 cfinal=621
ROUND_DERIVED 6 ccomb=636 cfinal=637
TOP_ZEROS 20
DERIVED_TOTAL 160
PROD_STATE_MATCH yes
FINAL_HYPS 24
===TACTIC_OK recurrence===
===TACTIC_OK correction===
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N7_CORRECT conclusion_sha256=2a5d84591e3447808ac1d84fd83b918f9a66124493282f71480332ce56446993 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=aa46f09e64c9d8bff6d0f83ece08de9ed7da275ab0c6fa1bdc51a0612407a16e
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N7_CORRECT conclusion_sha256=2a5d84591e3447808ac1d84fd83b918f9a66124493282f71480332ce56446993 answer_sha256=82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09 object_sha256=aa46f09e64c9d8bff6d0f83ece08de9ed7da275ab0c6fa1bdc51a0612407a16e hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n7.BIGNUM_MONTMUL_DEV_N7_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

### Width 8

```text
CELL_DERIVED 128
PINS 8
LOWS 16
BNDS 15 COMPS 8 WVBS 1
TOP_SPLITS 8 FIRST 8 MID 100 TOPSUB 8 ADDFIRST 120 ADDNEXT 218 COMB 8
ROUND_DERIVED 0 ccomb=653 cfinal=654
ROUND_DERIVED 1 ccomb=682 cfinal=683
ROUND_DERIVED 2 ccomb=709 cfinal=710
ROUND_DERIVED 3 ccomb=734 cfinal=735
ROUND_DERIVED 4 ccomb=757 cfinal=758
ROUND_DERIVED 5 ccomb=778 cfinal=779
ROUND_DERIVED 6 ccomb=797 cfinal=798
ROUND_DERIVED 7 ccomb=814 cfinal=815
TOP_ZEROS 23
DERIVED_TOTAL 199
PROD_STATE_MATCH yes
FINAL_HYPS 27
===TACTIC_OK recurrence===
===TACTIC_OK correction===
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N8_CORRECT conclusion_sha256=a88c46579a4cccecb012769b7e2a4113688f42080cfa185757deeb343c455132 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f00dfb60056f477a9aa4fefb8ffefd719d4ae2d3dc8d998b2a373eae071dc30d
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N8_CORRECT conclusion_sha256=a88c46579a4cccecb012769b7e2a4113688f42080cfa185757deeb343c455132 answer_sha256=4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517 object_sha256=f00dfb60056f477a9aa4fefb8ffefd719d4ae2d3dc8d998b2a373eae071dc30d hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n8.BIGNUM_MONTMUL_DEV_N8_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

### Width 9 (capped at 3G; both runs)

Optimized-scan run (`.bench/xcii637/recur_n9_full.run.out`; original run gives the
same markers and is preserved at `.bench/xcii637/recur_n9_full.capped.run.out`):

```text
CELL_DERIVED 162
PINS 9
LOWS 18
Fatal error: allocation failure during minor GC
/mnt/1tb_kingston/Tekmerion/tools/cap.sh: line 226: 3789816 Aborted                    (core dumped) setsid -w bash -c '
    ulimit -v "$kb" || { echo "cap.sh: ulimit failed" >&2; exit 3; }
cap.sh: group=3789816 rc=134 sampled_group_peak_rss_kb=2879128 max_process_vmhwm_kb=2879128
Rejection: ProcessFailed { code: Some(134) }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=134)
```

Original-scan run cap/verdict tail:

```text
cap.sh: group=3770974 rc=134 sampled_group_peak_rss_kb=2879060 max_process_vmhwm_kb=2879060
Rejection: ProcessFailed { code: Some(134) }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=134)
```

No residual goal was reached on n=9; the kernel process was killed by the 3G address-space
cap during base-fact assembly, before `BNDS` and before the top-carry derivation
(`TOP_SPLITS` / `ROUND_DERIVED` / `TOP_ZEROS` were not printed).

## 5. Per-width table

| n | capture verdict | top zeros (3n−1) | derived top carries (state names) | answer sha256 | peak RSS |
|---|---|---|---|---|---|
| 4 | `CheckedVerdict` | 11 / 11 | `carry_s189, s190, s205, s206, s207, s220, s221, s222, s233, s234, s235` | `47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef` | 330,388 kB |
| 5 | `CheckedVerdict` | 14 / 14 | `carry_s278, s279, s297, s298, s299, s315, s316, s317, s331, s332, s333, s345, s346, s347` | `29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211` | 513,564 kB |
| 6 | `CheckedVerdict` | 17 / 17 | `carry_s385, s386, s407, s408, s409, s428, s429, s430, s447, s448, s449, s464, s465, s466, s479, s480, s481` | `a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4` | 832,748 kB |
| 7 | `CheckedVerdict` | 20 / 20 | `carry_s510, s511, s535, s536, s537, s559, s560, s561, s581, s582, s583, s601, s602, s603, s619, s620, s621, s635, s636, s637` | `82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09` | 1,325,380 kB |
| 8 | `CheckedVerdict` | 23 / 23 | `carry_s653, s654, s681, s682, s683, s708, s709, s710, s733, s734, s735, s756, s757, s758, s777, s778, s779, s796, s797, s798, s813, s814, s815` | `4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517` | 2,067,204 kB |
| 9 | **capped (3G), not checked** | 0 / 26 | none derived (process killed before top-carry derivation; expected carries `carry_s814, s815, s845, s846, s847, s875, s876, s877, s903, s904, s905, s929, s930, s931, s953, s954, s955, s975, s976, s977, s995, s996, s997, s1013, s1014, s1015`) | `801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200` (failed variant) | 2,879,128 kB (rc=134) |

Derived carry rule: for each round `i`, both `carry_s{top2}` (`ccomb`) and
`carry_s{top3}` (`cfinal`) are derived; for `i >= 1` `carry_s{top1}` (`cfirst`) is
also derived. This gives `3n - 1` top carries, matching `TOP_ZEROS` for n=4..8.

## 6. Non-regression

Command: `tools/cap.sh --timeout 900 8G -- python3 .bench/xcii589/nonreg.py`
(peak 95,068 kB, cap line `group=3813857 rc=0`). Output summary:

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

## 7. Working tree status

Before writing this receipt, `git --no-optional-locks status --short` was empty (no
tracked changes). After writing this receipt:

```text
?? research/receipts/xcii637-montmul-top-carry.md
```

Branch `staging`, HEAD `f1bde351f29f62dd55a041e429cfe3a9997f7940`. No commits, pushes,
branch changes or tags were made.
