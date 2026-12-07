# XCII.281 — matched-engine cost of the `madd` loop proof

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, base HEAD `68dbf22` (working tree clean at start).
- **Task:** `arm.bignum_madd.BIGNUM_MADD_CORRECT`
- **Instrument:** `.bench/xcii28/build_proof.py` (theorem-body scope, emitted
  answer hoisted before the body stamp) + `.bench/xcii28/measure.sh`
  (per-rule stamped kernel `.bench/hol-light-hist`, one process, `-j1`,
  internal `tools/cap.sh --timeout 3600 12G`).
- **Measured quantity:** `STAMP_INF_BODY` — the theorem's own primitive
  inferences (body-start mark immediately before `let BIGNUM_MADD_CORRECT =`,
  body-end mark immediately after the theorem, before
  `BIGNUM_MADD_SUBROUTINE_CORRECT`). This is the same scope as the existing
  Curve25519 `xcii28` figures.
- **Result:** human body **3,373,698**; generated body **7,318,388**;
  **ratio = 2.169248×**. This is a **loss** on `madd`: the emitted answer takes
  ~2.17× the primitive inferences of the human proof on the same engine. Both
  proofs closed with `THM_HYPS 0` and `MAKE_RC 0`; neither cap fired.

## 0. Why this is a loss, stated plainly

The existing straight-line wins (`add` 0.46984×, `sub` 0.68944×, `neg`
1.22419×) are not reproduced here. `madd` is a **loop** routine: the answer
carries an outer principal loop plus a nested inner `adc` loop
(`ROUTE_REASON reason=principal-loop ... nested=[1:X8:adc]`), and the emitted
tactic re-derives the loop invariant / conservation structure symbolically
instead of replaying it. That extra inference is concentrated in the
compositional rules (`EQ_MP`, `MK_COMB`, `TRANS`, `BETA`, `INST`, `REFL`), all
of which roughly double or triple (see §5). This is recorded as a result, not
reframed.

## 1. Preconditions

### 1a. `free -g` before build 1 (human)

```
               total        used        free      shared  buff/cache   available
Mem:             125          46          49           0          29          78
Swap:            125          56          68
```

Available 78 GB ≥ 3 × 12 GB (36 GB). Proceed.

### 1b. Live proof pristine before any run

```
$ grep -c 'stamp_mark_\|stamp_body_\|STAMP_INFERENCES\|emitted_tactic' \
    .bench/dropin/arm/proofs/bignum_madd.ml
0
```

No pristine copy existed under `.bench/xcii27/orig/`, so `measure.sh` snapshotted
the pristine live file to `.bench/xcii28/orig/arm__bignum_madd.ml.pristine` on
first run (line 27–32 of `measure.sh`); the live file was confirmed pristine
(marks = 0) before the copy, so the snapshot is trustworthy.

## 2. Emit the answer

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd.answer
ROUTE_REASON reason=variable-arith form=madd phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90
ROUTE_REASON reason=principal-loop principal=1 head=0x10 tail=0x88 test=0x84 counter=X9 direction=up carry=X7:adcs(["X6", "X7"]) nested=[1:X8:adc]
ROUTE_REASON reason=phase-detail idx=0 head=0x50 tail=0x70 test=0x70 counter=X10 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x10 tail=0x88 test=0x84 counter=X9 dir=up loads=3 base=None
ROUTE_REASON reason=multitail-exits form=madd stated=0x90 decoded=0x90
ROUTE_REASON reason=madd-answer bytes=88490 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=88490 outer_composed=true summed=["X10"]
wrote /tmp/madd.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=470309
$ echo $?
0
```

- **sha256:** `1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb`
- **bytes:** `470309`
- `grep -c 'unknown operation' /tmp/madd.answer` → `0` (non-empty, no unknown
  operation).

## 3. Build the two instrumented proof files

```
$ python3 .bench/xcii28/build_proof.py human arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_human.ml
wrote /tmp/madd_human.ml: 25127 bytes mode=human theorem=BIGNUM_MADD_CORRECT
$ python3 .bench/xcii28/build_proof.py gen   arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd.answer /tmp/madd_gen.ml
wrote /tmp/madd_gen.ml: 476155 bytes mode=gen theorem=BIGNUM_MADD_CORRECT
$ grep -c 'let bignum_madd_emitted_tactic' /tmp/madd_gen.ml
1
$ grep -c 'let bignum_madd_emitted_tactic' /tmp/madd_human.ml
0
```

Structure check (line numbers in the generated file): the hoisted
`let bignum_madd_emitted_tactic = (` is at line 64, the body-start mark
`let stamp_body_bignum_madd = inference_count ();;` at line 8536, the theorem
`let BIGNUM_MADD_CORRECT = prove` at line 8538 applying
`bignum_madd_emitted_tactic`, and the body-end mark at line 8559. The
answer's eager helper proofs therefore run before the body stamp; only the main
tactic is inside it. In the human file the body mark is at line 64, the theorem
at line 66, the end mark at line 508.

## 4. Build 1 — human baseline

```
$ bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_human.ml \
    arm__bignum_madd__BIGNUM_MADD_CORRECT__human
```

Verbatim extracted lines from `.bench/xcii28/correct/arm__bignum_madd__BIGNUM_MADD_CORRECT__human.correct`:

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 73112120
STAMP_INFERENCES 58135278
STAMP_INF_BODY_BEFORE 67680755
STAMP_INF_BODY_AFTER 71054453
STAMP_INF_BODY 3373698
THM_CONCL_LEN 946
THM_HYPS 0
Running time: 25.000000 sec, Start unixtime: 1796629154.000000, End unixtime: 1796629179.000000
```

- **MAKE_RC:** `0`
- **restored marks (must be 0):** `0`
- **cap line:** `cap.sh: group=2729115 rc=0 sampled_group_peak_rss_kb=1743576 max_process_vmhwm_kb=1633964`
- Theorem closed (`THM_HYPS 0`); no cap fired.

Body rule histogram (verbatim `RULE_BODY` lines):

```
RULE_BODY REFL 685290
RULE_BODY TRANS 288822
RULE_BODY MK_COMB 251514
RULE_BODY ABS 37325
RULE_BODY BETA 248739
RULE_BODY ASSUME 139971
RULE_BODY EQ_MP 849406
RULE_BODY DEDUCT_ANTISYM_RULE 236648
RULE_BODY INST_TYPE 146957
RULE_BODY INST 489026
RULE_BODY NEW_AXIOM 0
RULE_BODY NEW_BASIC_DEFINITION 0
RULE_BODY NEW_BASIC_TYPE_DEFINITION 0
```

(Sums to 3,373,698 = `STAMP_INF_BODY`.)

## 5. Build 2 — generated proof

`free -g` before build 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          47          49           0          29          78
Swap:            125          56          68
```

```
$ bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_gen.ml \
    arm__bignum_madd__BIGNUM_MADD_CORRECT__gen
```

Verbatim extracted lines from `.bench/xcii28/correct/arm__bignum_madd__BIGNUM_MADD_CORRECT__gen.correct`:

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 79191751
STAMP_INFERENCES 64214909
STAMP_INF_BODY_BEFORE 69821346
STAMP_INF_BODY_AFTER 77139734
STAMP_INF_BODY 7318388
THM_CONCL_LEN 946
THM_HYPS 0
Running time: 29.000000 sec, Start unixtime: 1796629255.000000, End unixtime: 1796629284.000000
```

- **MAKE_RC:** `0`
- **restored marks (must be 0):** `0`
- **cap line:** `cap.sh: group=2731207 rc=0 sampled_group_peak_rss_kb=2302560 max_process_vmhwm_kb=2161008`
- Theorem closed (`THM_HYPS 0`); conclusion length identical to human
  (`THM_CONCL_LEN 946`); no cap fired.

Body rule histogram (verbatim `RULE_BODY` lines):

```
RULE_BODY REFL 1647390
RULE_BODY TRANS 790173
RULE_BODY MK_COMB 728890
RULE_BODY ABS 38455
RULE_BODY BETA 677522
RULE_BODY ASSUME 141137
RULE_BODY EQ_MP 1577022
RULE_BODY DEDUCT_ANTISYM_RULE 428870
RULE_BODY INST_TYPE 165804
RULE_BODY INST 1123125
RULE_BODY NEW_AXIOM 0
RULE_BODY NEW_BASIC_DEFINITION 0
RULE_BODY NEW_BASIC_TYPE_DEFINITION 0
```

(Sums to 7,318,388 = `STAMP_INF_BODY`.)

## 6. Ratio and rule breakdown

```
ratio = gen_body / human_body = 7318388 / 3373698 = 2.169248
diff  = 7318388 - 3373698 = 3944690
```

| rule | human | generated | gen/human |
|---|---:|---:|---:|
| REFL | 685,290 | 1,647,390 | 2.4039 |
| TRANS | 288,822 | 790,173 | 2.7358 |
| MK_COMB | 251,514 | 728,890 | 2.8980 |
| ABS | 37,325 | 38,455 | 1.0303 |
| BETA | 248,739 | 677,522 | 2.7238 |
| ASSUME | 139,971 | 141,137 | 1.0083 |
| EQ_MP | 849,406 | 1,577,022 | 1.8566 |
| DEDUCT_ANTISYM_RULE | 236,648 | 428,870 | 1.8123 |
| INST_TYPE | 146,957 | 165,804 | 1.1282 |
| INST | 489,026 | 1,123,125 | 2.2967 |
| **total** | **3,373,698** | **7,318,388** | **2.169248** |

Whole-file `STAMP_INFERENCES` (includes library load, head defs, each theorem
in the file, and the `_SUBROUTINE_CORRECT` block) for context: human
58,135,278; generated 64,214,909; ratio **1.104577**. The gap is far larger in
the theorem body (2.169×) than over the whole file, because the fixed
library/head cost is amortised across both.

## 7. Restoration and working-tree checks (after each build)

```
$ grep -c 'stamp_mark_\|stamp_body_\|STAMP_INFERENCES\|emitted_tactic' \
    .bench/dropin/arm/proofs/bignum_madd.ml
0
$ git --no-optional-locks status --porcelain | grep -i '\.bench' || echo none
none
```

Both after build 1 and after build 2: live proof restored to pristine (marks
0), no tracked `.bench` changes staged. `.bench/` is git-ignored; nothing under
it was committed.

## 8. Scope

This is a **same-engine, in-sample, task-only** comparison on **one
development-exposed routine** (`madd`). Both sides were measured with the same
per-rule stamped kernel, the same theorem-body scope, and the same 12 G/one-
process discipline. It is **not** a frontier-superiority result, and the answer
route for `madd` is **contaminated by the `W*C` term**: the emitted construction
carries the `W*C`-shaped composition (`outer_composed=true`,
`summed=["X10"]`) rather than a verbatim replay, so a share of the extra
inferences is attributable to that term, not to the loop alone. The number is
reported honestly as a loss (2.17×) for this one routine; it does not speak to
the straight-line add/sub/neg wins, which are a different shape.

## 9. Files

- `.bench/xcii28/correct/arm__bignum_madd__BIGNUM_MADD_CORRECT__human.correct`
  and `...__gen.correct` (git-ignored measurement artefacts).
- `.bench/xcii28/logs/arm__bignum_madd__BIGNUM_MADD_CORRECT__{human,gen}.make.log`.
- `.bench/xcii28/orig/arm__bignum_madd.ml.pristine` (git-ignored snapshot).
- `research/receipts/xcii281-madd-cost.md` (this file).

No change to `README.md`, `research/CLAIMS.md`, `research/axis-a/*`, the sealed
manifest, or any tracked `.bench` file.

## 10. Correction (XCII.314)

The §8 sentence that "a share of the extra inferences is attributable to that term [`W*C`]" is
withdrawn. `W*C` is a provenance/contamination label for the answer route, not an
inference-producing construct, so it cannot account for any of the **3,944,690** excess theorem-body
inferences (7,318,388 − 3,373,698).

The excess is a measurable property of the emitted tactic. The two candidate causes are:

1. **Failed guarded branches.** HOL Light counts the primitive inferences performed inside a tactic
   that later fails; the default answer's `TRY`-guarded attempts may revert after doing work.
2. **Hypothesis bloat.** `ASM_*` tactics run over contexts of 766 and 591 hypotheses.

The decisive experiment is to run the **strict variant** (no `TRY`) through the same counter and
profile per phase. If the excess sits there, the state-free `MATCH_MP` pattern (small contexts, no
speculative branches) addresses both. Recorded as T11.53.5.1. The 2.169× number itself is unchanged.

## 11. Strict-variant result (XCII.315, T11.53.5.1)

The strict experiment above has been run; full detail in
`research/receipts/xcii315-madd-strict-profile.md`. **One-line result:** the strict answer
(`TEKMERION_STRICT_P3=ACC=ZT=1`, 7 fewer `TRY`) is **inference-identical** to the default — body
**7,386,915** on both, whole-file `STAMP_INFERENCES` **62,707,737** on both, every `RULE_BODY` bucket
identical — and it **closes** (`MAKE_RC 0`, `THM_HYPS 0`). **Suspect 1 (failed guarded branches) is
refuted**: the removed guards performed zero reverting work. Suspect 2 (hypothesis bloat /
compositional re-derivation) is not positively confirmed by this experiment but is left standing;
the excess is genuine work concentrated in `REFL`/`EQ_MP`/`INST`/`TRANS`/`MK_COMB`/`BETA`.

**The baseline moved, stated plainly:** the flagless default is now the reduced XCII.301/304
artifact (`123,653` B `f6397ed4…`), not this receipt's `470,309` B `1500113b…`. Its body is
**7,386,915**, i.e. **+68,527** over the §5 figure, so against the unchanged human body
(3,373,698) the current default is **4,013,217** excess / **2.189560×**. The §6 numbers remain the
historical XCII.281 measurement of the full artifact and are not retracted.
