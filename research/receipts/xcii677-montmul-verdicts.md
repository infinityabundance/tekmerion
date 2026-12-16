# XCII.677 — montmul widths 4–9 verbatim verdict lines and peak-memory scaling (T11.109.3)

- **Task:** T11.109.3 — record the montmul width 4–8 verdict lines and memory scaling.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `97f3699`.
- **Scope:** read-only extraction from stored transcripts/logs and existing receipts. No proof run was performed; no canonical ledger, historical receipt, `TODO.md`, `research/sealed/**` or historical experiment directory was edited. Nothing was committed, pushed, tagged, or switched.

## 0. Where the transcripts live

The verdict lines are present in the stored capture run logs under the git-ignored
scratch tree:

- widths 4–8: `.bench/xcii637/recur_n4_full.run.out` …
  `.bench/xcii637/recur_n8_full.run.out` (and the corresponding
  `.bench/xcii637/recur-n*/verdict.transcript`);
- width 9: `.bench/xcii638/recur_n9_full.run.out` and
  `.bench/xcii638/recur-n9/verdict.transcript`.

XCII.637's width-9 logs contain **no** `===VERDICT=== status=...` line: the
process was killed by the 3G cap (`rc=134`, allocation failure during minor GC)
before a verdict. XCII.657 restates the closure summary and memory values but
does not contain per-width verdict lines; its table points back to
XCII.637/XCII.638.

## 1. Verbatim extraction commands and output

```text
$ for n in 4 5 6 7 8; do echo "--- width $n"; grep -h '^===VERDICT=== status=' .bench/xcii637/recur_n${n}_full.run.out; done
--- width 4
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N4_CORRECT conclusion_sha256=30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=81a432bf8f380a89511770687f92b493b12c678805c081a8b7ef854d89ff862b
--- width 5
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N5_CORRECT conclusion_sha256=86ad5159cb0a62f1d6b3c0253715eb34cec88eb469f5e27dbd0d573ce9c9bd58 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5d996ebed31ce045308b2ec21f217d2324fc5a23c5197d4dd09542b944659699
--- width 6
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N6_CORRECT conclusion_sha256=dd4f99797e2fe3f3dc9de84c7da6850232291755c9a2992710cca3cb1d2a8e6e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=4337f75c6610a25a76d2fcf4e0c7b80dee9d3ef3375a9cbea567ea1c142bb0f1
--- width 7
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N7_CORRECT conclusion_sha256=2a5d84591e3447808ac1d84fd83b918f9a66124493282f71480332ce56446993 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=aa46f09e64c9d8bff6d0f83ece08de9ed7da275ab0c6fa1bdc51a0612407a16e
--- width 8
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N8_CORRECT conclusion_sha256=a88c46579a4cccecb012769b7e2a4113688f42080cfa185757deeb343c455132 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f00dfb60056f477a9aa4fefb8ffefd719d4ae2d3dc8d998b2a373eae071dc30d

$ grep -h '^===VERDICT=== status=' .bench/xcii638/recur_n9_full.run.out
===VERDICT=== status=checked theorem=BIGNUM_MONTMUL_DEV_N9_CORRECT conclusion_sha256=6400dc21b1124e4b5585ca67eb14771d52a806c076da9e0775317162e2785586 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=393d46756262c058a4628130affc0f7fb9b09e33f86345a78788273838ac20da

$ grep -c '^===VERDICT=== status=' .bench/xcii637/recur_n9_full.run.out
0
```

All six checked verdict lines carry `hyp=0`, `frees=0`,
`axiom_mask=1,2,3`, and an object-bound `object_sha256`.

## 2. Per-width table

Peak memory is `sampled_group_peak_rss_kb` from the stored `cap.sh:` line
(XCII.637/XCII.638 receipts; XCII.657 §3 repeats the same values). Caps are the
caps recorded in those receipts: 3G for widths 4–8, 6G for the XCII.638 width-9
close.

| width n | carried zeros (`3n−1`) | peak RSS kB | peak GB (decimal, 1e9 B) | cap used | verdict | conclusion_sha256 | answer_sha256 |
|---:|---:|---:|---:|---|---|---|---|
| 4 | 11 / 11 | 330,388 | 0.33 | 3G | `status=checked` | `30d770e6c7dc0e1646738e2c182ff1633286a0a28963a94c53ac0b5fc1cf06bb` | `47158978e8d43c4b64b499605a3fc8b2ae6193f9885d3b41279d655b1c2c81ef` |
| 5 | 14 / 14 | 513,564 | 0.51 | 3G | `status=checked` | `86ad5159cb0a62f1d6b3c0253715eb34cec88eb469f5e27dbd0d573ce9c9bd58` | `29f9cefe0ef3f7494a3b62765334c8e6eeeaa2250eb3b4af81cbcabdd2704211` |
| 6 | 17 / 17 | 832,748 | 0.83 | 3G | `status=checked` | `dd4f99797e2fe3f3dc9de84c7da6850232291755c9a2992710cca3cb1d2a8e6e` | `a3952b4b15f83e20dd285a156b984e62a452cb5da48c0c215f7f30f249bac9d4` |
| 7 | 20 / 20 | 1,325,380 | 1.33 | 3G | `status=checked` | `2a5d84591e3447808ac1d84fd83b918f9a66124493282f71480332ce56446993` | `82e00d007e6472ba0daf106ff83573e041cd59f7e7917a28a177a36d0739cb09` |
| 8 | 23 / 23 | 2,067,204 | 2.07 | 3G | `status=checked` | `a88c46579a4cccecb012769b7e2a4113688f42080cfa185757deeb343c455132` | `4fb57ed21f673312517a5cdb4d332baa50202e7d2e6d412bd8152a3000e79517` |
| 9 (XCII.637, capped) | 0 / 26 (underived) | 2,879,128 | 2.88 | 3G | **no verdict line** (`rc=134`) | — | failed variant `801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200` |
| 9 (XCII.638, closed) | 26 / 26 | 3,274,308 | 3.27 | 6G | `status=checked` | `6400dc21b1124e4b5585ca67eb14771d52a806c076da9e0775317162e2785586` | `801fb26c31feb5942ddd5baa562379cb5e83e60a619c21feaa4c46bf19cf9200` |

Stored cap lines (verbatim):

```text
cap.sh: group=3550730 rc=0 sampled_group_peak_rss_kb=330388 max_process_vmhwm_kb=330388
cap.sh: group=3693993 rc=0 sampled_group_peak_rss_kb=513564 max_process_vmhwm_kb=513564
cap.sh: group=3709328 rc=0 sampled_group_peak_rss_kb=832748 max_process_vmhwm_kb=832748
cap.sh: group=3729579 rc=0 sampled_group_peak_rss_kb=1325380 max_process_vmhwm_kb=1325380
cap.sh: group=3749068 rc=0 sampled_group_peak_rss_kb=2067204 max_process_vmhwm_kb=2067204
cap.sh: group=3789816 rc=134 sampled_group_peak_rss_kb=2879128 max_process_vmhwm_kb=2879128
cap.sh: group=3816184 rc=0 sampled_group_peak_rss_kb=3274308 max_process_vmhwm_kb=3274308
```

The width-4–8 caps are recorded as `--cap 3G` in XCII.637; the width-9 close is
the explicit 6G decision recorded in XCII.638 §0.

## 3. Memory scaling note and open follow-up

The stored measurements rise from **0.33 GB at width 4** to **3.27 GB at width
9** (9.91× for a 2.25× width increase; width 9 failed at 2.88 GB under a 3G cap
before closing at 3.27 GB under a 6G cap). This is a **near-cubic** empirical
growth curve over the six measured widths. No RSA-sized measurement exists in
these logs, and none is invented here: scaling the constructor to RSA-sized
limb counts (for example 2048-bit, 32 limbs) is an **open follow-up**, not a
demonstrated result. The concrete open problem is to bound or reduce the
per-width proof-state/OCaml memory before attempting any large-width target;
a 3G cap is already insufficient at width 9.

## 4. Honesty and limits

- No proof was run in this task; every number above is quoted from the stored
  logs or the XCII.637/XCII.638/XCII.657 receipts.
- XCII.637's width-9 run genuinely has **no** verdict line (`grep -c` returns
  0); recording that absence is the honest result, not a gap in extraction.
- XCII.657 repeats the per-width table but adds no verdict lines; it is not
  treated as a verdict source beyond confirming the closure record.
- The GB values in the table are decimal conversions of the recorded kB peak
  RSS (`kB / 1e6`), shown for the scaling note; the kB values are the stored
  measurements.
- No coverage, sealed-synthesis or benchmark claim is made; montmul widths 4–9
  remain a development-corpus result.

## 5. Changed files

- `research/receipts/xcii677-montmul-verdicts.md` (new).
