# XCII.695 — Montgomery proof-construction scaling curve and phase-local memory optimisation

Task **T11.109.8**, receipt **XCII.695**. Repository `/mnt/1tb_kingston/Tekmerion`,
branch `staging`, base canonical HEAD `ec6e1ea45de0f90641963c1dfd0489ec646205be`
(verified with `git rev-parse HEAD`; no branch switch, commit, push, tag, merge or
publish was made). No human proof or locked path was opened. No coverage,
synthesis or benchmark claim is made.

**Outcome in one line:** the width-general montmul tactic constructor is now a
tracked deterministic source under `research/dev-corpus/mont/` reproducing the
six kernel-checked answer sha256s for widths 4–9; a deterministic scaling report
measures the near-cubic curve (log-log slope 2.828396 over widths 4–9, local
exponent rising to 3.904718 at 8→9); and a concrete generic `--variant opt`
phase-local proof-state pruning closed with `CheckedVerdict` at widths 4, 5 and 6
with measured peak RSS 350,876 / 465,024 / 706,480 kB (historical baseline
330,388 / 513,564 / 832,748 kB; fresh committed-library width-5 baseline
509,376 kB vs opt 465,024 kB, −8.71%; width-6 −15.16%). Widths 7–9 were not run
for the opt variant.

## 0. Resource record

All cargo/python-heavy and HOL/OCaml commands ran through `tools/cap.sh` with
cap `6G` and `TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii695/sessions.jsonl`
(cargo debug flags were not needed; no cargo command was run). Every HOL/OCaml
run was a single process at a time, timeout 900 s, cap 6G; no cap fired and no
run was killed. Before each HOL run `free -g` was recorded and
`sh tools/mem_guard.sh --cap 6G` returned `verdict=allow` because available
memory was 28G (≥ 3 × 6G = 18G). Example before the width-6 opt run
(`.bench/xcii695/free_opt_n6.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          97          22           0           7          28
Swap:            125         125           0
```

The committed helper library was built/load-tested once with
`research/dev-corpus/mont/build_mont_help.sh` (compile/link/load-test each capped
6G); the load test evaluates all committed width helpers and dominates every
capture (~623 s of the ~650–695 s per capture):

```text
MONT_HELP_LOAD_TEST_OK
cap.sh: group=3996004 rc=0 sampled_group_peak_rss_kb=362000 max_process_vmhwm_kb=362000 elapsed_s=623.106
```

The footer's `nonzero_rc` entries are all short development-stage failures
(early generator-script errors and profile-variant OCaml compile errors, all
under 0.4 s); no HOL proof run or capped proof failed. Harness footer from
`tools/session_budget.py` is at the end of this receipt.

## 1. Files changed / new

| path | change / sha256 |
|---|---|
| `research/dev-corpus/mont/montmul_n4_base.tactic` | new; committed width-4 kernel-checked base template, 54,416 B, `sha256 47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef` |
| `research/dev-corpus/mont/gen_layout.py` | new; deterministic layout helper from committed `tools/dev_corpus_mont.py`, `sha256 2b20aea9ba57eb624e73d63e50e6f7d8cf3f1901f8414ffa6ed3c5aea6d89773` |
| `research/dev-corpus/mont/gen_tactics.py` | new; deterministic width-general constructor + `profile`/`opt`/`opt_profile` variants, `sha256 44aa704d9286386ace9893e4813891058825e632c8e49ff7effda672d9807c3d` |
| `research/dev-corpus/mont/test_constructor.py` | new; 7 deterministic tests for base/answers/variants/no-scratch guard, `sha256 4c98b46afac40efeeea36bf84bd675d3d8dd6e2e30eea55fd4aec355d766852d` |
| `research/dev-corpus/mont/README.md` | updated to document the constructor, variants and reproduce commands, `sha256 ee35c91826cf93244f4a29e720c3e2695799163d200fca216496e6c216952b6e` |
| `research/experiments/xcii695/scaling.py` | new deterministic scaling tool, `sha256 83096f5389bf6a54342a73572a55d4dcb42945a5a09baf7f1c936f6c82228a43` |
| `research/experiments/xcii695/scaling.json` | new deterministic scaling output, `sha256 842302690c547201d3912c0382677a18de91e23c226f5529d4d7d38cb638387a` |
| `research/experiments/xcii695/scaling.md` | new deterministic scaling report, `sha256 5e30059371dc854ee0b51a3bb970a6dfffbd4eca7462775c2e40edef3489f4c3` |
| `research/experiments/xcii695/constructor-timing.json` | new measured constructor timing, `sha256 a6f1ab34cb6b4cb829f0b0cadd56a910195eb2174d4671a362033894db0e223e` |
| `research/experiments/xcii695/optimisation.py` | new deterministic optimisation report tool, `sha256 4c0f57189277c60b30e98599adfd5602ff8ce3b1d2f89c0687a34c152e87e108` |
| `research/experiments/xcii695/optimisation.json` | new deterministic optimisation output, `sha256 b2cd82e7dd979c5caf563a785eac5cfe5a8e41759f9548420b11ff9466b8f650` |
| `research/experiments/xcii695/optimisation.md` | new deterministic optimisation report, `sha256 d995a1668ca374530a7dcfe27bb73aec6aea4a7e3ae1ce1eac9509ce91e69df4` |
| `research/experiments/xcii695/README.md` | new experiment guide, `sha256 3162666afb3d1f6052aba24d5b3b000851d92dd17d69a4227713ddc4830cd0c9` |
| `research/receipts/xcii695-montmul-scaling.md` | this receipt (new) |

Existing tracked files other than `research/dev-corpus/mont/README.md` were not
modified: no `TODO.md`, `research/decisions/**`, historical receipt, historical
experiment directory, `research/axis-a/coverage.csv`, canonical ledger cell,
`README.md`, `CHANGELOG.md`, `src/**`, or `tests/**` was written. Scratch under
`.bench/xcii695/` is git-ignored.

## 2. Tracked width-general constructor

`research/dev-corpus/mont/gen_tactics.py` reads only committed repository-relative
inputs: `research/dev-corpus/mont/montmul_n4_base.tactic` and
`research/dev-corpus/mont/gen_layout.py` → `tools/dev_corpus_mont.py`. It never
reads `.bench/**` or any human proof (guarded by the audit-hook test). Width 4
returns the committed base template unchanged; widths 5–9 reproduce the XCII.637
answers byte-for-byte.

Command:

```sh
python3 research/dev-corpus/mont/gen_tactics.py --out-dir .bench/xcii695/final_answers
sha256sum .bench/xcii695/final_answers/*.tactic
```

Verbatim output:

```text
wrote .bench/xcii695/final_answers/montmul_n4.tactic 54416 bytes sha256=47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef
wrote .bench/xcii695/final_answers/montmul_n5.tactic 56618 bytes sha256=29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211
wrote .bench/xcii695/final_answers/montmul_n6.tactic 58749 bytes sha256=a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4
wrote .bench/xcii695/final_answers/montmul_n7.tactic 61130 bytes sha256=82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09
wrote .bench/xcii695/final_answers/montmul_n8.tactic 63761 bytes sha256=4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517
wrote .bench/xcii695/final_answers/montmul_n9.tactic 66809 bytes sha256=801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200
47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef  .bench/xcii695/final_answers/montmul_n4.tactic
29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211  .bench/xcii695/final_answers/montmul_n5.tactic
a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4  .bench/xcii695/final_answers/montmul_n6.tactic
82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09  .bench/xcii695/final_answers/montmul_n7.tactic
4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517  .bench/xcii695/final_answers/montmul_n8.tactic
801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200  .bench/xcii695/final_answers/montmul_n9.tactic
```

The committed helper generator check also passes:

```text
gen_mont_help_widths: OK /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/mont_help_widths.ml lines=793 sha256=1b63589b051f94da9ecf21aa05d55a216a1d85f4f9e40fbb906ef3f1c2443259
```

Constructor tests:

```text
test_base_template_is_exact_committed_n4_answer ... ok
test_cli_writes_identical_bytes ... ok
test_generation_is_deterministic_across_runs ... ok
test_no_scratch_or_human_proof_dependency ... ok
test_opt_and_profile_variants_are_deterministic ... ok
test_widths_4_to_9_match_kernel_checked_sha256s ... ok
test_widths_outside_range_rejected ... ok
----------------------------------------------------------------------
Ran 7 tests in 0.088s
OK
cap.sh: group=4097461 rc=0 sampled_group_peak_rss_kb=23648 max_process_vmhwm_kb=25168 elapsed_s=0.127
```

## 3. Deterministic scaling analysis

`research/experiments/xcii695/scaling.py` derives every number from committed
receipts XCII.637/XCII.638, the stored `.bench/xcii637`/`.bench/xcii638` run logs
(digests recorded in `scaling.json`/`scaling.md`), and the tracked constructor;
no number is hand-typed. `scaling.py --check` verifies the outputs reproduce
byte-identically.

Per-width measurements and constructor sizes (from `scaling.md`):

| n | verdict | cap | peak RSS (kB) | answer sha256 (12) | answer bytes | tactic lines | p block B | digit B | prod B | pins | rounds | cells | derived terms |
|---:|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 4 | CheckedVerdict | 3G | 330,388 | `47158978e8d4` | 54416 | 1081 | 820 | 591 | 1299 | 4 | 4 | 16 | 67 |
| 5 | CheckedVerdict | 3G | 513,564 | `29f9cefe0ef3` | 56618 | 1093 | 1122 | 706 | 1869 | 5 | 5 | 25 | 94 |
| 6 | CheckedVerdict | 3G | 832,748 | `a3952b4b15f8` | 58749 | 1104 | 1462 | 840 | 2570 | 6 | 6 | 36 | 125 |
| 7 | CheckedVerdict | 3G | 1,325,380 | `82e00d007e64` | 61130 | 1115 | 1840 | 993 | 3402 | 7 | 7 | 49 | 160 |
| 8 | CheckedVerdict | 3G | 2,067,204 | `4fb57ed21f67` | 63761 | 1126 | 2258 | 1165 | 4365 | 8 | 8 | 64 | 199 |
| 9 | CheckedVerdict | 6G | 3,274,308 | `801fb26c31fe` | 66809 | 1140 | 2714 | 1357 | 5461 | 9 | 9 | 81 | 242 |

Empirical log-log least-squares fits (`scaling.md`):

```text
| `rss_vs_n_widths_4_9` | 4..9 | 6 | 2.828396 | 0.986621 |
| `rss_vs_n_widths_4_8` | 4..8 | 5 | 2.651428 | 0.989521 |
| `rss_vs_n_widths_5_9` | 5..9 | 5 | 3.133269 | 0.994526 |
| `answer_bytes_vs_n_widths_4_9` | 4..9 | 6 | 0.248604 | 0.976878 |
| `tactic_lines_vs_n_widths_4_9` | 4..9 | 6 | 0.063959 | 0.982565 |
| `derived_terms_vs_n_widths_4_9` | 4..9 | 6 | 1.584022 | 0.999714 |
| `product_cells_vs_n_widths_4_9` | 4..9 | 6 | 2.000000 | 1.000000 |
```

Consecutive-width RSS ratios and local exponents:

```text
| 4 -> 5 | 1.554427 | 1.976785 | 1.040466 |
| 5 -> 6 | 1.621508 | 2.651121 | 1.037638 |
| 6 -> 7 | 1.591574 | 3.014735 | 1.040528 |
| 7 -> 8 | 1.559707 | 3.328788 | 1.043039 |
| 8 -> 9 | 1.583931 | 3.904718 | 1.047804 |
```

The answer file itself grows only ~22.8% over widths 4–9 (slope 0.248604),
while derived-term count is quadratic (slope 1.584022 over the observed range,
cells exactly slope 2.0); peak RSS grows much faster, with the local exponent
increasing toward ~3.9. Missing-data limits (full list in `scaling.md`):
six widths only, one closed run each, 0.5 s sampled group peak equal to VmHWM,
width 9 measured under 6G while widths 4–8 used 3G (its 3G run capped at
2,879,128 kB, rc=134), stored logs are git-ignored scratch with digests
recorded, no historical per-phase or timing data, and the fit is empirical for
this synthetic constant family only.

Constructor generation timing (measured separately, host-dependent, from
`constructor-timing.json`; sizes are deterministic):

```text
n=4 bytes=54416 median_ns=130 min_ns=120 mean_ns=139.7
n=5 bytes=56618 median_ns=511535 min_ns=505083 mean_ns=528068.7
n=6 bytes=58749 median_ns=545138 min_ns=537614 mean_ns=559210.8
n=7 bytes=61130 median_ns=586835 min_ns=577057 mean_ns=610900.2
n=8 bytes=63761 median_ns=623164 min_ns=611461 mean_ns=649201.0
n=9 bytes=66809 median_ns=710626 min_ns=697702 mean_ns=739121.3
```

(Width 4 is a direct return of the committed template; widths 5–9 perform the
template substitution. Constructor generation is < 1 ms, negligible compared
with the ~650 s HOL capture, of which ~623 s is the helper-module load.)

## 4. Optimisation investigation and measured result

### 4.1 Measured diagnosis

A profiling variant inserted `/proc/self/status` RSS and `Gc.quick_stat ()`
probes at phase boundaries and around each `linear_prove` call, plus a one-shot
term-node count of the assumption list. Width-5 diagnostic output (verbatim):

```text
PROF tactic_entry vmhwm_kb=361616 kB heap=29847639 live=27099181 top=44535291 minor=438655111614 major=3471721614
PROF derive_start vmhwm_kb=464824 kB heap=54034387 live=51434107 top=57736699 minor=442367026467 major=3577886485
STATS_derive ths=397 concl_nodes=25695 total_nodes=26092 max_nodes=412 hyp_count=397
PROF after_bnds vmhwm_kb=464824 kB heap=54960083 live=53315830 top=57736699 minor=442527978924 major=3579802417
PROF before_rounds vmhwm_kb=464824 kB heap=54960083 live=53315830 top=57736699 minor=442527978924 major=3579802417
PROF after_rounds vmhwm_kb=507608 kB heap=61214675 live=59917738 top=63213051 minor=443496979367 major=3588646596
PROF after_pcells vmhwm_kb=509272 kB heap=61427667 live=60151065 top=63426043 minor=443548096533 major=3589018694
PROF after_rows vmhwm_kb=512152 kB heap=61796307 live=60529237 top=63794683 minor=443623068482 major=3589623894
PROF after_prod vmhwm_kb=514776 kB heap=62132179 live=59990625 top=64130555 minor=443775633828 major=3591210246
PROF after_final_prove vmhwm_kb=517336 kB heap=60968915 live=58081137 top=64458235 minor=443922432426 major=3592500932
PROF correction_done vmhwm_kb=517336 kB heap=61366227 live=58392556 top=64458235 minor=443971189880 major=3593014456
```

The dominant retained proof state is the **outer symbolic-execution proof state
and major-heap high-water**, not the hypothesis equation terms: the 397
hypothesis theorems total only 26,092 term nodes, while live words jump from
27.10M at tactic entry (composed with ~207 MB retained by the committed helper
module and `top_heap_words=44.5M` from module load) to 51.43M at `derive_start`.
Inside `derive_tac`, live words rise from 51.43M to ~60.5M and
`top_heap_words` from 57.74M to 64.46M, with the largest phase jump during the
top-carry round loop (`before_rounds` 54.8M → `after_rounds` 58.7M) and the
largest single `linear_prove` allocations in `prod`, `final`, `cum` and
`sbound`. The helper module's load high-water (~362 MB) is a floor for widths
4–5; width-4 proof memory is below that floor.

### 4.2 Concrete generic optimisation (`--variant opt`)

Implemented in the tracked generator behind `--variant opt` (default `base`
answers unchanged), with no modulus/routine literal keys:

1. use the lazy boundary/complement/word-bitval scan for every width (previously
   only n=9);
2. compute `split_ths` immediately after round construction so the heavy round
   records can die after the top-carry loop instead of being retained across
   `pcells`;
3. keep only integer counts of the checklist facts (`cell_derived`, `pins`,
   `bnds`, `comps`, `wvbs`, `top_zeros`) instead of retaining the theorem lists
   concatenated into the unused `base_derived` for `DERIVED_TOTAL`;
4. replace `ASSUM_LIST derive_tac` with `POP_ASSUM_LIST derive_tac`, emptying
   the goal assumption list before derivation (the selected facts retain their
   own hypotheses; outer justifications discharge them as before);
5. force `Gc.full_major ()` after the dead-list phase and after the top-carry
   loop so pruned terms are reclaimed before the next phase.

Width-5 phase-pruning effect (fresh committed-library profile runs): live heap
drops from 53.6M words (`after_bnds`) to 24.7M words after the phase GC, and
`top_heap_words` stays at 57.64M instead of growing to 63.39M.

### 4.3 Before/after kernel evidence (widths 4–6)

All `opt` runs closed with `CheckedVerdict`, `hyp=0`, `frees=0`,
`mask=[1, 2, 3]`, residual 0, and the same conclusion sha256 as the base proof;
markers (`CELL_DERIVED`, `PINS`, `LOWS`, `BNDS/COMPS/WVBS`, `TOP_ZEROS`,
`DERIVED_TOTAL`, `FINAL_HYPS`) are unchanged. Verbatim cap lines and verdicts
(from `.bench/xcii695/opt_n{4,5,6}.run.out`):

```text
opt_n4:  cap.sh: group=4072132 rc=0 sampled_group_peak_rss_kb=350876 max_process_vmhwm_kb=350876 elapsed_s=649.701
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb answer_sha256=d4cebb083ed461ad92a4ac3a6f8db3e0299ce4a33e57f1811dbaf184739927ce object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n4.BIGNUM_MONTMUL_DEV_N4_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0

opt_n5:  cap.sh: group=4084442 rc=0 sampled_group_peak_rss_kb=465024 max_process_vmhwm_kb=465024 elapsed_s=660.293
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N5_CORRECT conclusion_sha256=86ad5159cb0a62f1d6b3c0253715eb34cec88eb469f5e27dbd0d573ce9c9bd58 answer_sha256=c74f2027d73743989513207c8dfc1d28617637416b387d44fbbe49030aa3021f object_sha256=5d996ebed31ce045308b2ec21f217d2324fc5a23c5197d4dd09542b944659699 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n5.BIGNUM_MONTMUL_DEV_N5_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0

opt_n6:  cap.sh: group=4059036 rc=0 sampled_group_peak_rss_kb=706480 max_process_vmhwm_kb=706480 elapsed_s=694.705
CheckedVerdict theorem=BIGNUM_MONTMUL_DEV_N6_CORRECT conclusion_sha256=dd4f99797e2fe3f3dc9de84c7da6850232291755c9a2992710cca3cb1d2a8e6e answer_sha256=ebb98a6d67543286abc875f810d2e8e2442bb4bd9fd6c95c595667ab70d0d2af object_sha256=4337f75c6610a25a76d2fcf4e0c7b80dee9d3ef3375a9cbea567ea1c142bb0f1 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_montmul_dev_n6.BIGNUM_MONTMUL_DEV_N6_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

Width-5 instrumented opt profile also closed
(`cap.sh: group=4046629 rc=0 sampled_group_peak_rss_kb=464172 max_process_vmhwm_kb=464172 elapsed_s=655.727`,
`CheckedVerdict ... conclusion_sha256=86ad5159...`, `sealed: CHECKED`).

Before/after summary (from `optimisation.md`):

| n | historical baseline kB | opt kB | Δ vs historical | fresh committed-lib baseline kB | Δ vs fresh | opt verdict |
|---:|---:|---:|---:|---:|---:|---|
| 4 | 330,388 | 350,876 | +20,488 kB (+6.20%) | 361,844 (base profile) | −10,968 kB (−3.03%) | CheckedVerdict (hyp=0, frees=0) |
| 5 | 513,564 | 465,024 | −48,540 kB (−9.45%) | 509,376 (base profile) | −44,352 kB (−8.71%) | CheckedVerdict (hyp=0, frees=0) |
| 6 | 832,748 | 706,480 | −126,268 kB (−15.16%) | — (not rerun) | — | CheckedVerdict (hyp=0, frees=0) |

Width-5 profile-to-profile comparison (both instrumented, committed helper
library): 509,376 kB → 464,172 kB (−45,204 kB, −8.87%), `top_heap_words`
63,385,083 → 57,638,395 words. Width 4 is at the helper-module floor and the
historical 330,388 kB used an earlier scratch helper build; the comparable
fresh committed-library base profile is 361,844 kB. Width 7–9 opt runs were not
attempted (no memory/time budget), so no reduction claim is made there.

## 5. Verification (verbatim)

Full Python suite:

```text
$ tools/cap.sh --timeout 900 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
----------------------------------------------------------------------
Ran 117 tests in 18.307s
OK
cap.sh: group=4097509 rc=0 sampled_group_peak_rss_kb=231212 max_process_vmhwm_kb=234420 elapsed_s=18.359
```

Receipt lint:

```text
$ tools/cap.sh --timeout 120 6G -- python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
cap.sh: group=4103337 rc=0 sampled_group_peak_rss_kb=21208 max_process_vmhwm_kb=21220 elapsed_s=0.624
```

Deterministic report checks:

```text
$ python3 research/experiments/xcii695/scaling.py --check
scaling: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii695/scaling.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii695/scaling.md
$ python3 research/experiments/xcii695/optimisation.py --check
optimisation: OK /mnt/1tb_kingston/Tekmerion/research/experiments/xcii695/optimisation.json /mnt/1tb_kingston/Tekmerion/research/experiments/xcii695/optimisation.md
$ python3 research/dev-corpus/mont/gen_mont_help_widths.py --check
gen_mont_help_widths: OK /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/mont_help_widths.ml lines=793 sha256=1b63589b051f94da9ecf21aa05d55a216a1d85f4f9e40fbb906ef3f1c2443259
```

Proof tree locked and exposure log unchanged (checked with `stat`/`wc -l`
without opening any locked path):

```text
0 .bench/s2n-bignum/arm/proofs
0 .bench/s2n-bignum/x86/proofs
0 .bench/ml_files
0 research/axis-a/proof-consultations.jsonl
```

Repository state line (`tools/receipt_state.sh`, before committing this
receipt):

```text
base=ec6e1ea45de0f90641963c1dfd0489ec646205be branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 6. Honest limits

- Opt kernel checks cover widths 4–6 only; widths 7–9 (including the 3.27 GB
  width-9 point) were not run for the opt variant. The base constructor's six
  answer sha256s remain the committed kernel-checked artifacts.
- Historical baseline peaks for widths 4–6 come from receipts XCII.637/638 with
  a slightly different scratch helper build; fresh committed-library profile
  baselines exist only for widths 4 and 5. Width 4's peak is dominated by the
  ~350–362 MB helper-module load floor.
- Every capture spends ~623 s loading/evaluating the committed `mont_help`
  module (load-test peak 362,000 kB); the proof phase is ~25–70 s. Peak RSS
  includes the helper-load major-heap high-water, and run-to-run GC variation is
  a few MB (e.g. width-5 base profile 509,376 kB vs diagnostic run 517,336 kB
  with extra term-count work).
- `Gc.full_major ()` is a GC hint, not a proof rule; it reclaims dead derived
  terms but cannot remove the outer goal/continuation state that dominates
  pre-derive live memory. Further reduction at widths 7–9 would need splitting
  or restructuring the outer symbolic-execution proof state, not just the
  generated recurrence tactic.
- No coverage, synthesis, benchmark or official-evaluator claim is made; no
  canonical coverage/evidence ledger cell was changed.

## 7. Harness footer

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=68 elapsed_s=5277.497 max_session_s=694.705 nonzero_rc=7
<!-- END TEKMERION_HARNESS_SESSIONS -->
