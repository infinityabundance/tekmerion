# XCII.657 — shared committed Montgomery telescope library, montmul widths 4–9 closure record, dashboard reserve spend status

Task **P1** (shared Montgomery telescope promotion, montmul closure verification, dashboard reserve spend status). Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
dispatch HEAD `4709c6d529d21211c2e5ef6396a57a413ff9a48c`. **No commit, push, tag,
branch switch or stash was made.** No network was used. One HOL process at a time;
every compile/link/load/test command ran through `tools/cap.sh` (3G cap, no cap fired).
No corpus modulus constant, `.S`, `.o`, query or manifest file was modified.

**Outcome in one line:** the width-parametric Montgomery telescope/carry helper
sources that existed only in git-ignored `.bench` scratch are now committed under
`research/dev-corpus/shared/` and `research/dev-corpus/mont/`, rebuilt from committed
sources only; the rebuilt `Mont_help` library compiles and kernel-evaluates all of its
proofs (`PROTO_LEMMAS_OK`, `L_GEN_CONV_OK`, `MONT_HELP_LOAD_TEST_OK`) under a 3G cap;
the widths 4–9 montmul closure facts from XCII.637/XCII.638 are verified and recorded
here; and the generated dashboard now reports the recorded reserve spend from
`research/axis-a/sealed-reserve-spent.json`.

## 0. Resource record

Before the compile/load run (`.bench/xcii657/free_pre.txt`, `.bench/xcii657/disk_pre.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          33          41           0          51          91
Swap:            125          71          53
/dev/nvme0n1p1  1.3T  1.3T   26G  98% /mnt/1tb_kingston
```

After all checks (`.bench/xcii657/free_post.txt`, `.bench/xcii657/disk_post.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          33          43           0          48          91
Swap:            125          71          53
/dev/nvme0n1p1  1.3T  1.3T   26G  98% /mnt/1tb_kingston
```

Available RAM was 91 GiB (well above `3 × 3G = 9G`), disk free 26 GB (above 3 GB).
All scratch outputs are under git-ignored `.bench/xcii657/`.

## 1. Part A — what moved and where (old scratch → committed source)

The source promotion is verbatim for every proof body; the only edit is a 23-line /
1,754-byte header comment added at the top of the generic source.  The generic source
was prepended to `Mont_help` exactly as the scratch `proto.ml` was, so the existing
capture interface (`--extra-module dev_moduli --extra-module mont_help`) is preserved.

| old scratch (git-ignored) | new committed source | size / sha256 | provenance |
|---|---|---|---|
| `.bench/xcii632/probe/proto.ml` (`710fbe9f…`, 425 lines) | `research/dev-corpus/shared/mont_telescopes.ml` (448 lines, 22,386 bytes) | `bd4dc20186602c88f2494a91d74c015c771ef6f1938416c2df1c5aaf24242e54` | entire `proto.ml` body preserved verbatim after the header (`p.endswith(proto.ml) == True`); header 1,754 bytes / 23 lines |
| `.bench/xcii637/mont_help_extra.ml` (`267f63a6…`, 440 lines) | `research/dev-corpus/mont/mont_help_extra.ml` (440 lines, 21,922 bytes) | `267f63a6e2b184b0e58a2f7dbb6538def78a1df3f64f2775e785a285db100e49` | byte-identical copy |
| `.bench/xcii637/mont_help_widths.ml` (`1b63589b…`, 793 lines) | `research/dev-corpus/mont/mont_help_widths.ml` (793 lines, 99,860 bytes) | `1b63589b051f94da9ecf21aa05d55a216a1d85f4f9e40fbb906ef3f1c2443259` | byte-identical; generated deterministically by committed `gen_mont_help_widths.py` |
| `.bench/xcii637/gen_helpers.py` (`f3ab1607…`, 185 lines) | `research/dev-corpus/mont/gen_mont_help_widths.py` (11,982 bytes) | `44435e2e04e2583c988fe0951e568d5911b82434ca6fe2a21b01be0d8381f362` | derived; input changed from scratch `final_test.ml` to committed `mont_help_extra.ml` |
| `.bench/xcii637/build_gen_lib.sh` (25 lines) | `research/dev-corpus/mont/build_mont_help.sh` (4,186 bytes) | `e3061ffe830c49da3a2119ba2ce561c74184a6fe798327c33be8c1a667d3b692` | committed build script; source inputs all committed, output under `.bench/xcii657/gen_lib` |
| — | `research/dev-corpus/mont/mont_help_load_test.ml` (1,753 bytes) | `fcfe8c151e4a02551d530f43d378b56f02c8330e18df5e11ee71f155352205eb` | new focused load/typecheck test |
| — | `research/dev-corpus/mont/README.md` (2,499 bytes) | `931ef6e3f39657f25c6d9b95fe11637668c54580839fe318de3d23b9ee8136c5` | new committed documentation |

`research/dev-corpus/mont/dev_moduli.ml` was **not** changed
(`e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4`), and
`tools/dev_corpus_mont.py` was **not** changed
(`ffe9ded808b5aa5b69101a942d18d60094f1fddc802cb42b18b9fe91c54bda07`).  No `.S`, `.o`,
query or `manifest.json` file under `research/dev-corpus/mont/` was modified.

### Exact named lemmas now in `research/dev-corpus/shared/mont_telescopes.ml`

All are copied verbatim from the XCII.632/XCII.637 kernel-checked scratch helper block
(`proto.ml`), with their proof bodies unchanged (line numbers in the committed file):

```text
DEV_LT_SUC                 L199      DEV_LT_SUC_IMP             L202
DEV_NUMSEG_LT_POS          L206      DEV_RPOW_SUC_R             L210
DEV_R_ADD_STEP             L213      DEV_R_ADD_STEP2            L218
DEV_WC_TEL_LT_R            L223      DEV_WC_TEL_N_R             L261
DEV_WC_TEL_LT_R_ALT        L275      DEV_WC_TEL_N_R_ALT         L313
BOR_STEP                   L327      DEV_BOR_TEL_LT_R_ALT       L333
DEV_BOR_TEL_N_R_ALT        L347      MONT_CARRY_ZERO_LT         L391
MONT_TOP_BORROW_ZERO       L404      MONT_CELL_CARRY_ZERO       L363
MONT_PIN_MOD               L139      MONT_PIN                   L156
MONT_SUB_ZERO              L184      MONT_SUB_ZERO2             L417
MONT_FOLD_EQ               L433      MONT_ZERO_BOUND            L439
PINMOD                     L444
```

Generic supporting basic lemmas also promoted in the same file (not left in scratch):
`DEV_B64_EQ` (L74), `VAL_POS_REAL` (L79), `VAL_LE_REAL` (L82), `VAL_LT_B_REAL` (L88),
`PROD_LE_REAL` (L94), `VAL_PROD_LE_REAL` (L101), `BITVAL_POS_REAL` (L110),
`BITVAL_LE1_REAL` (L113), `BITVAL_ZERO_LT1` (L117), `BITVAL_NOT_REAL` (L121),
`BOUNDARY_ZERO` (L125), `WORD_VAL_BITVAL` (L132), `WORD_VAL_BITVAL0` (L135), plus the
term constants and `mk_*`/`mont_*` OCaml helpers used by the capture tactics.

The n = 4 source blocks used by the width generator are committed in
`research/dev-corpus/mont/mont_help_extra.ml`: `MONT_SELECT_MOD` (L189) and
`MONT_CORRECTION_N4` (L233), with the generic-C conversion lemmas
`MONT_CELL_REAL_NUM_GEN` (L420) and `MONT_ADD_C_REAL_NUM_GEN` (L430).  Widths 5–9 are
generated from those committed blocks; `MONT_*_N9` lemmas end at L790 in
`mont_help_widths.ml`.

### Committed `Mont_help` build and source-truth check

`build_mont_help.sh` generates the single `Mont_help` module source as the
concatenation of the three committed files:

```sh
cat research/dev-corpus/shared/mont_telescopes.ml \
    research/dev-corpus/mont/mont_help_extra.ml \
    research/dev-corpus/mont/mont_help_widths.ml \
    > .bench/xcii657/gen_lib/mont_help.ml
```

The resulting `mont_help.ml` is 1,681 lines, 144,168 bytes, sha256
`de2d8fb8ca92a2f0bd7b275ef9b9d97a9b4ef0d2c90fe63973a24d8c57ddfbda`.  It ends with the
entire old scratch `mont_help.ml` (`32ac9edf…`) byte-for-byte; the only difference is
the 1,754-byte header comment (`new.endswith(old) == True`).  Thus no proof text changed
relative to the kernel-checked XCII.637 library.

The stamped HOL Light kernel (`HOL_LIGHT_DIR`, default
`.bench/hol-light-stamp3`) and approved prelude/defs (`APPROVED_LIB_DIR`, default
`.bench/xcii34/gen`) are environment paths, as in the other committed capture scripts;
no `.bench` path is used as a source input.  `Mont_help` remains one module so existing
captures keep `--extra-module dev_moduli --extra-module mont_help`.

## 2. Exact commands and verbatim outputs

### Width generator determinism

```sh
tools/cap.sh --timeout 300 3G -- python3 research/dev-corpus/mont/gen_mont_help_widths.py --check
```

Verbatim output:

```text
gen_mont_help_widths: OK /mnt/1tb_kingston/Tekmerion/research/dev-corpus/mont/mont_help_widths.ml lines=793 sha256=1b63589b051f94da9ecf21aa05d55a216a1d85f4f9e40fbb906ef3f1c2443259
cap.sh: group=235118 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.030
```

### Committed library compile + full kernel load test

```sh
research/dev-corpus/mont/build_mont_help.sh .bench/xcii657/gen_lib --load-test \
  > .bench/xcii657/build_load_test.out 2>&1
```

(Inside the script each compile/link/run is individually wrapped in
`tools/cap.sh --timeout 900 3G -- ...` except the proof run, which uses the script's
documented default `--timeout 1200 3G`.)  Verbatim cap lines from
`.bench/xcii657/build_load_test.out`:

```text
cap.sh: group=235788 rc=0 sampled_group_peak_rss_kb=30300 max_process_vmhwm_kb=13676 elapsed_s=0.137
cap.sh: group=235829 rc=0 sampled_group_peak_rss_kb=78396 max_process_vmhwm_kb=79420 elapsed_s=1.401
-rw-r--r-- 1 one one 1392 Dec 15 19:54 dev_moduli.cmx
-rw-r--r-- 1 one one 4737 Dec 15 19:54 mont_help.cmx
e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4  dev_moduli.ml
de2d8fb8ca92a2f0bd7b275ef9b9d97a9b4ef0d2c90fe63973a24d8c57ddfbda  mont_help.ml
cap.sh: group=235891 rc=0 sampled_group_peak_rss_kb=31072 max_process_vmhwm_kb=13744 elapsed_s=0.126
cap.sh: group=235932 rc=0 sampled_group_peak_rss_kb=36692 max_process_vmhwm_kb=23072 elapsed_s=0.218
...
L_DEV_BOR_TEL_N_R_ALT
...
L_MONT_CARRY_ZERO_LT
L_MONT_TOP_BORROW_ZERO
...
PROTO_LEMMAS_OK
0..0..2..6..solved at 12
L_GEN_CONV_OK
MONT_HELP_LOAD_TEST_OK
cap.sh: group=235975 rc=0 sampled_group_peak_rss_kb=343988 max_process_vmhwm_kb=343988 elapsed_s=626.484
```

The load test (`mont_help_load_test.ml`) binds every required lemma as a `thm`
(`DEV_WC_TEL_N_R`, `DEV_WC_TEL_N_R_ALT`, `DEV_BOR_TEL_N_R_ALT`, `MONT_CARRY_ZERO_LT`,
`MONT_TOP_BORROW_ZERO`, and all other generic/width lemmas) and links `Mont_help`; all
top-level `prove` calls were executed and kernel-checked at module load.  Peak RSS
343,988 kB (under the 3G cap, rc=0).  Honest disclosure: an earlier invocation of the
new build script failed at the `cp` step because the output directory was still
relative after `cd` (compiles already rc=0, cap groups `235629`, `235670`); the script
was fixed to make `GEN` absolute and the run above is the final successful run.  A
standalone compile of `research/dev-corpus/shared/mont_telescopes.ml` as the module
`Mont_telescopes` also succeeded (`.bench/xcii657/telescopes/mont_telescopes.cmx`,
`cap.sh: group=248160 rc=0 sampled_group_peak_rss_kb=29824 max_process_vmhwm_kb=13888 elapsed_s=0.436`);
it was compile-checked standalone, and its proofs were kernel-evaluated in the full
`Mont_help` load above (the source is bundled into `Mont_help` rather than shipped as a
second extra module).

### `dev_moduli.ml` regeneration determinism

```sh
tools/cap.sh --timeout 300 3G -- python3 tools/dev_corpus_mont.py --out .bench/xcii657/regen_mont
```

Verbatim tail / checks:

```text
cap.sh: group=248015 rc=0 sampled_group_peak_rss_kb=57552 max_process_vmhwm_kb=27864 elapsed_s=0.742
DEV_MODULI_IDENTICAL
e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4  research/dev-corpus/mont/dev_moduli.ml
e93b534ea78a7df29739e06866f2fc41ef277654c6bec562cbdcd71d0ce135d4  .bench/xcii657/regen_mont/dev_moduli.ml
```

All 37 generated `.S` files and all 37 generated `query_*.txt` files matched the
committed files byte-for-byte (no `DIFF` lines).  `manifest.json` differed only because
the check run did not pass `--assemble` (so object/disassembly metadata was absent);
the committed manifest was not regenerated or changed.

## 3. Part B — montmul widths 4–9 closure verification (from XCII.637 / XCII.638)

Receipts checked in the current tree and unchanged:

* `research/receipts/xcii637-montmul-top-carry.md` (sha256 `11499047…`);
* `research/receipts/xcii638-montmul-width9.md` (sha256 `8d4a8d43…`);
* `research/receipts/xcii632-montmul-terminal-carry.md` (sha256 `75bb8710…`).

XCII.637 recorded widths 4–8 closing with `CheckedVerdict` (hyp=0, frees=0,
mask=[1,2,3]) and all top-carry zeros derived; width 9 hit the 3G cap (`rc=134`, peak
2,879,128 kB).  XCII.638 records the explicit 6G-cap decision for width 9 and closes it
with the unchanged XCII.637 lazy-scan tactic (`CheckedVerdict`, hyp=0, frees=0,
mask=[1,2,3], peak 3,274,308 kB, rc=0).  Width 4 was already kernel-closed in the
XCII.632/637 lineage (XCII.632 stopped at the 11 top-carry residual; XCII.637 §4 records
the width-4 `CheckedVerdict` with 11/11 top carries and the unchanged template file).

| n | capture verdict (hyp/frees/mask) | top zeros (`3n−1`) | answer sha256 | peak RSS (cap) |
|---|---|---|---|---|
| 4 | `CheckedVerdict` (0 / 0 / [1,2,3]) | 11 / 11 | `47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef` | 330,388 kB (3G) |
| 5 | `CheckedVerdict` (0 / 0 / [1,2,3]) | 14 / 14 | `29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211` | 513,564 kB (3G) |
| 6 | `CheckedVerdict` (0 / 0 / [1,2,3]) | 17 / 17 | `a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4` | 832,748 kB (3G) |
| 7 | `CheckedVerdict` (0 / 0 / [1,2,3]) | 20 / 20 | `82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09` | 1,325,380 kB (3G) |
| 8 | `CheckedVerdict` (0 / 0 / [1,2,3]) | 23 / 23 | `4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517` | 2,067,204 kB (3G) |
| 9 | `CheckedVerdict` (0 / 0 / [1,2,3]) | 26 / 26 | `801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200` | 3,274,308 kB (6G) |

All counts equal `3n − 1` for `n = 4..9` (11, 14, 17, 20, 23, 26).  The six montmul
widths are kernel-checked in the **development corpus only**; this is not benchmark
coverage, not a held-out/sealed result, and no synthesis/generality claim is made here.
After Part A, rebuilding the helper library uses only committed sources; no
scratch-only source dependency remains.  The sealed captures themselves were not
re-run (not required; their receipts and corpus artifacts are unchanged).

## 4. Part C — dashboard reserve spend status (before/after)

`tools/research_dashboard.py` now reads `research/axis-a/sealed-reserve-spent.json`
when present, validates its schema and consistency with the active reserve (size,
task-list digest, `active_file_sha256` against the actual active file, disjoint spent
ids, `original_size == active_size + spent_count`), and fails closed on malformed
input.  New derived `reserve` fields in `research/dashboard.json`:

```text
spent_status: "recorded"
spent_count: 4
spent_tasks: 4 sorted ids
active_size: 36
active_task_list_sha256: 56312e98684d76c2304e0c94dbb0d9dbb2399938412c4d6d46aaad5f99ab59ac
archived_v1: research/axis-a/sealed-reserve-v1.json
archived_v1_sha256: 21a43ca7e431bc27a5ab4499d23bec6754bff626b21369b52e3bb0376f4ede61
archived_v1_ots: research/axis-a/sealed-reserve-v1.json.ots
archived_v1_ots_sha256: 80b6c9d2e2b87a431d08e639799e3e8423238ca0d460141a8a3af1adc6245304
original_size: 40
original_file_sha256: 21a43ca7…
original_task_list_sha256: d3b7af68…
run_label: "reserve1 (xcii641 / T11.105.14)"
preregistration: research/sealed/reserve1/preregistration.json
preregistration_present: true
spent_source: research/axis-a/sealed-reserve-spent.json
source: "research/axis-a/sealed-reserve.json; research/axis-a/sealed-reserve-spent.json"
sources: [active, spent]
```

Metric row `Sealed evaluation reserve`:

* before: `36 tasks; manifest sha256 …; digest_matches_tasks=true; spent status not recorded` / source `` `research/axis-a/sealed-reserve.json` ``;
* after: `36 active tasks; manifest sha256 …; digest_matches_tasks=true; spent 4 (v1 40 tasks archived, file sha256 21a43ca7…); run_label reserve1 (xcii641 / T11.105.14); spent status recorded` / source both `sealed-reserve.json` and `sealed-reserve-spent.json`.

`research/DASHBOARD.md`'s **Reserve status** prose was likewise updated by the generator
to report the 4 spent tasks, active 36-task digest, archived v1 file/OTS digests, and
preregistration path.  The canonical reserve/spend JSON files were not modified.

Baseline before this change: `--check` reported drift only in `research/DASHBOARD.md`
and `research/dashboard.json` because the committed TODO open summary was 1911 while
current `TODO.md` has 1907 open items (unrelated recent TODO edits); the test suite had
2 failures from that same stale generated state.  Regenerating with the tool (as
instructed, not hand-editing) updated the TODO count to 1907 and the reserve metric,
and also updated the generated current-metrics block in `research/CLAIMS.md` (one
reserve row) because that block is defined from the same `_metric_rows` output.
Regeneration output:

```text
research_dashboard: wrote research/DASHBOARD.md (16261 bytes), research/dashboard.json (30694 bytes), updated research/CLAIMS.md metrics block; accepted=274/898 unsupported=624
cap.sh: group=247731 rc=0 sampled_group_peak_rss_kb=24576 max_process_vmhwm_kb=26868 elapsed_s=0.246
```

Final checks (verbatim):

```text
$ tools/cap.sh --timeout 300 3G -- python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=274/898, unsupported=624; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
cap.sh: group=247860 rc=0 sampled_group_peak_rss_kb=24680 max_process_vmhwm_kb=26952 elapsed_s=0.243

$ tools/cap.sh --timeout 300 3G -- python3 tools/test_research_dashboard.py
...........
----------------------------------------------------------------------
Ran 11 tests in 3.590s

OK
cap.sh: group=247894 rc=0 sampled_group_peak_rss_kb=89548 max_process_vmhwm_kb=47972 elapsed_s=3.630
```

The three new tests cover the derived spent fields/source pointers, the missing-file
fallback, and malformed-spent-manifest rejection (11 tests total, 0 failures).

## 5. Files changed

Tracked source/generated files:

| path | change |
|---|---|
| `research/dev-corpus/shared/mont_telescopes.ml` | new committed generic telescope/carry source (proto body verbatim + header) |
| `research/dev-corpus/mont/mont_help_extra.ml` | new committed byte-identical n=4 helper source |
| `research/dev-corpus/mont/mont_help_widths.ml` | new committed byte-identical generated width 5–9 helpers |
| `research/dev-corpus/mont/gen_mont_help_widths.py` | new committed deterministic generator |
| `research/dev-corpus/mont/build_mont_help.sh` | new committed capped build/load-test script |
| `research/dev-corpus/mont/mont_help_load_test.ml` | new focused load/typecheck test |
| `research/dev-corpus/mont/README.md` | new build/source documentation |
| `tools/research_dashboard.py` | reserve loader reads/validates `sealed-reserve-spent.json`, derived fields, metric/prose |
| `tools/test_research_dashboard.py` | fixtures + 3 new reserve tests (11 total) |
| `research/DASHBOARD.md` | regenerated by tool (reserve status + TODO count drift 1911→1907) |
| `research/dashboard.json` | regenerated by tool (reserve derived fields + TODO count) |
| `research/CLAIMS.md` | generated current-metrics block updated by tool (one reserve row) |
| `research/receipts/xcii657-shared-telescopes-reserve.md` | this receipt |

No file under `src/**`, `tests/**`, `TODO.md`, `README.md`, `CHANGELOG.md`,
`research/axis-a/**`, `research/sealed/**`, existing receipts or corpus `.S`/`.o`/
query/manifest files was modified.  All tracked blobs are far below 8 MiB (largest new
file 99,860 bytes).  No commit/push/tag/branch change was made; the new receipt is
untracked, and the remaining changes are unstaged working-tree edits.

## 6. Honesty and limits

* The promoted library is for the **development corpus**; nothing here claims
  benchmark coverage, sealed/held-out performance, or synthesis generality.  The
  widths 4–9 closure is recorded from XCII.637/XCII.638 and was not re-proved as a new
  sealed capture.
* Full kernel recheck performed here: the committed `Mont_help` load test executed all
  top-level `prove` bindings (generic telescopes/carry lemmas, n=4 helpers, and all
  n=5..9 width helpers), ending `PROTO_LEMMAS_OK`, `L_GEN_CONV_OK`,
  `MONT_HELP_LOAD_TEST_OK` under a 3G cap (peak 343,988 kB).  The standalone
  `mont_telescopes.ml` compile checked only compilation/typing; its proofs ran in the
  `Mont_help` load test because the source is bundled there.
* `manifest.json` regeneration was not asserted byte-identical because the check run
  omitted `--assemble`; the committed manifest and all `.S`/`.o`/query files were left
  untouched, and `dev_moduli.ml` plus all `.S`/query outputs reproduced byte-identically.
* `research/CLAIMS.md` was touched only through `tools/research_dashboard.py`'s generated
  metrics block (the tool always rewrites that block); no hand edit was made.
