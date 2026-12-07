# XCII.315 — strict-variant profile of the `madd` inference excess (T11.53.5.1)

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, HEAD `1880282` (≥ the brief's `15fea59`; working tree clean at
  start).
- **Task:** `arm.bignum_madd.BIGNUM_MADD_CORRECT`
- **Instrument:** the XCII.281 harness, unchanged — `.bench/xcii28/build_proof.py`
  (theorem-body scope, emitted answer hoisted before the body stamp) and
  `.bench/xcii28/measure.sh` (per-rule stamped kernel `.bench/hol-light-hist`, one
  process, `-j1`, internal `tools/cap.sh --timeout 3600 12G`). Both runs went through
  `measure.sh`; neither was wrapped again in `tools/cap.sh`.
- **Question (reviewer):** does the **strict** (no-`TRY`) answer spend the excess
  inference on **failed guarded branches** (suspect 1) or on **hypothesis bloat /
  compositional re-derivation** (suspect 2)?
- **Result in one line:** the strict answer is **inference-identical to the current
  default** — body **7,386,915** on both, whole-file `STAMP_INFERENCES` **62,707,737**
  on both, every `RULE_BODY` bucket identical — and it **closes** (`MAKE_RC 0`,
  `THM_HYPS 0`). The seven `TRY` guards the strict flags remove perform **zero**
  reverting work. **Suspect 1 (failed guarded branches) is refuted**; suspect 2 is
  left standing but is not positively confirmed by this experiment.

## 0. The default artifact changed since XCII.281 — stated plainly

The brief expected the default to reproduce the XCII.281 body **7,318,388**. It does
**not**: the flagless default is now the **reduced** dependency-assembly artifact
(XCII.301/XCII.304 switched the default), `123,653` B `f6397ed4…`, not the XCII.281
full artifact `470,309` B `1500113b…`. Its theorem body is **7,386,915**, i.e.
**+68,527** inferences over the XCII.281 full artifact. This is a property of the
current default, not a measurement error, and it is reported as measured.

The XCII.281 **human** baseline **3,373,698** is unaffected: `.bench/hol-light-hist`
is dated 2026-12-02 (before XCII.281) and the pristine human proof is the XCII.281
snapshot, so the human body is the same same-engine figure. Against it the current
default body is **7,386,915 − 3,373,698 = 4,013,217** (ratio **2.189560×**), versus the
XCII.281 full-artifact figure of **3,944,690** (2.169248×). The strict-vs-default
comparison below is independent of which baseline is used.

## 1. Preconditions

`free -g` at the start of each `measure.sh` run (the harness prints it; `head -2`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          61          38           0          26          64
```

Available **64 GB** ≥ 3 × 12 GB (36 GB) before both builds. Proceed.

Live proof pristine before the first run (`grep -c` of the instrumentation markers):

```
$ grep -c 'stamp_mark_\|stamp_body_\|STAMP_INFERENCES\|emitted_tactic' \
    .bench/dropin/arm/proofs/bignum_madd.ml
0
```

## 2. The two answers

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd_default.answer
… ROUTE_REASON reason=madd-answer bytes=88490 count=p …
… ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=88490 …
wrote /tmp/madd_default.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123653

$ TEKMERION_STRICT_P3=1 TEKMERION_STRICT_ACC=1 TEKMERION_STRICT_ZT=1 \
    target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd_strict.answer
… ROUTE_REASON reason=madd-answer bytes=88489 count=p …
… ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=88489 …
wrote /tmp/madd_strict.answer mode=answer task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=123652
```

| answer | bytes | sha256 | `TRY` tokens |
|---|---:|---|---:|
| default | 123,653 | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` | **29** |
| strict (`P3=ACC=ZT=1`) | 123,652 | `5ce4b5acc5f5e5579155e3e834119e45641d4225c739b2c4c5747797cc6174fd` | **22** |

`TRY` is the uppercase HOL tactic token (case-sensitive `\bTRY\b`); the seven removed
tokens are exactly the P3/ACC/ZT chain guards. A `difflib` opcode diff of the two
answers shows **7 `TRY` deletions and 3 `THEN NO_TAC` insertions** (plus the matching
closing-paren moves), net **−1 byte**:

```
[delete] 'TRY '     [delete] ' TRY'    [insert] ' THEN NO_TAC'
[delete] 'TRY ('    [delete] 'TRY('    [replace] ')' -> ' THEN NO_TAC'
[delete] ')'        [delete] 'TRY ('   [delete] 'TRY ('
[delete] 'TRY ('    [replace] ')' -> ' THEN NO_TAC'   [delete] ')'  [delete] ')'
```

The strict flags therefore do exactly what they are documented to do — drop the
enclosing `TRY` at the close chains and end in `THEN NO_TAC` — and nothing else.

## 3. Build the two instrumented proof files

```
$ python3 .bench/xcii28/build_proof.py gen arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_default.answer /tmp/madd_default.ml
wrote /tmp/madd_default.ml: 129506 bytes mode=gen theorem=BIGNUM_MADD_CORRECT
$ python3 .bench/xcii28/build_proof.py gen arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_strict.answer /tmp/madd_strict.ml
wrote /tmp/madd_strict.ml: 129505 bytes mode=gen theorem=BIGNUM_MADD_CORRECT
```

Structure (same in both): `let bignum_madd_emitted_tactic = (` at line 64, body-start
mark `let stamp_body_bignum_madd = inference_count ();;` at line 1266; the theorem
applies the pre-built tactic value inside the stamped body. Only the main tactic is
inside the body scope; the answer's eager helper proofs are hoisted before it.

## 4. Build 1 — current default

```
$ bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_default.ml \
    arm__bignum_madd__BIGNUM_MADD_CORRECT__default314
```

Verbatim from `.bench/xcii28/correct/arm__bignum_madd__BIGNUM_MADD_CORRECT__default314.correct`:

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 77684579
STAMP_INFERENCES 62707737
STAMP_INF_BODY_BEFORE 68245647
STAMP_INF_BODY_AFTER 75632562
STAMP_INF_BODY 7386915
THM_CONCL_LEN 946
THM_HYPS 0
Running time: 28.000000 sec, Start unixtime: 1796659863.000000, End unixtime: 1796659891.000000
```

- **MAKE_RC:** `0`
- **restored marks (must be 0):** `0`
- **cap line:** `cap.sh: group=157414 rc=0 sampled_group_peak_rss_kb=1892568 max_process_vmhwm_kb=1799076`
- Closes (`THM_HYPS 0`); no cap fired.

Body rule histogram (`RULE_BODY`, verbatim):

```
RULE_BODY REFL 1665500
RULE_BODY TRANS 801422
RULE_BODY MK_COMB 738231
RULE_BODY ABS 38455
RULE_BODY BETA 677722
RULE_BODY ASSUME 141137
RULE_BODY EQ_MP 1590887
RULE_BODY DEDUCT_ANTISYM_RULE 431666
RULE_BODY INST_TYPE 165904
RULE_BODY INST 1135991
RULE_BODY NEW_AXIOM 0
RULE_BODY NEW_BASIC_DEFINITION 0
RULE_BODY NEW_BASIC_TYPE_DEFINITION 0
```

(Sums to 7,386,915 = `STAMP_INF_BODY`.)

## 5. Build 2 — strict variant (no `TRY`)

```
$ bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_strict.ml \
    arm__bignum_madd__BIGNUM_MADD_CORRECT__strict314
```

Verbatim from `.bench/xcii28/correct/arm__bignum_madd__BIGNUM_MADD_CORRECT__strict314.correct`:

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 77684579
STAMP_INFERENCES 62707737
STAMP_INF_BODY_BEFORE 68245647
STAMP_INF_BODY_AFTER 75632562
STAMP_INF_BODY 7386915
THM_CONCL_LEN 946
THM_HYPS 0
Running time: 29.000000 sec, Start unixtime: 1796659950.000000, End unixtime: 1796659979.000000
```

- **MAKE_RC:** `0`
- **restored marks (must be 0):** `0`
- **cap line:** `cap.sh: group=159594 rc=0 sampled_group_peak_rss_kb=1881384 max_process_vmhwm_kb=1800192`
- **Closes** (`THM_HYPS 0`) — the strict flags do **not** expose a swallowed failure
  here. No cap fired.

Body rule histogram (`RULE_BODY`, verbatim) is **byte-for-byte identical** to §4:

```
RULE_BODY REFL 1665500
RULE_BODY TRANS 801422
RULE_BODY MK_COMB 738231
RULE_BODY ABS 38455
RULE_BODY BETA 677722
RULE_BODY ASSUME 141137
RULE_BODY EQ_MP 1590887
RULE_BODY DEDUCT_ANTISYM_RULE 431666
RULE_BODY INST_TYPE 165904
RULE_BODY INST 1135991
RULE_BODY NEW_AXIOM 0
RULE_BODY NEW_BASIC_DEFINITION 0
RULE_BODY NEW_BASIC_TYPE_DEFINITION 0
```

`diff <(grep '^RULE_BODY ' default.correct) <(grep '^RULE_BODY ' strict.correct)` is
empty (`RULE_BODY IDENTICAL`).

## 6. Per-rule delta

The strict-vs-default delta is **exactly zero** in every bucket and in the whole-file
`STAMP_INFERENCES` (62,707,737 → 62,707,737). For interpretation the table also
carries the default-vs-human delta (human from XCII.281, same engine and pristine
proof).

| rule | human (XCII.281) | default | strict | **strict − default** | default − human |
|---|---:|---:|---:|---:|---:|
| REFL | 685,290 | 1,665,500 | 1,665,500 | **+0** | +980,210 |
| TRANS | 288,822 | 801,422 | 801,422 | **+0** | +512,600 |
| MK_COMB | 251,514 | 738,231 | 738,231 | **+0** | +486,717 |
| ABS | 37,325 | 38,455 | 38,455 | **+0** | +1,130 |
| BETA | 248,739 | 677,722 | 677,722 | **+0** | +428,983 |
| ASSUME | 139,971 | 141,137 | 141,137 | **+0** | +1,166 |
| EQ_MP | 849,406 | 1,590,887 | 1,590,887 | **+0** | +741,481 |
| DEDUCT_ANTISYM_RULE | 236,648 | 431,666 | 431,666 | **+0** | +195,018 |
| INST_TYPE | 146,957 | 165,904 | 165,904 | **+0** | +18,947 |
| INST | 489,026 | 1,135,991 | 1,135,991 | **+0** | +646,965 |
| **total** | **3,373,698** | **7,386,915** | **7,386,915** | **+0** | **+4,013,217** |

## 7. Interpretation

### 7.1 The strict-vs-default delta is zero, and its sign is "none"

Removing the seven `TRY` guards changes **no primitive inference** — not in the body
and not over the whole file (which also covers the hoisted preamble). The strict
variant **closes**. This is the decisive negative result.

### 7.2 Suspect 1 (failed guarded branches) — **refuted**

HOL Light's inference counter is monotonic: inferences performed inside a tactic that
later fails are still counted, and only the resulting state is rolled back. If any of
the seven `TRY`-guarded branches had failed and reverted, its primitive inferences
would be present in the default and **absent** in the strict run (where the same
branch runs unguarded and either succeeds or raises). The two counts are identical to
the unit, so **every guarded branch succeeded**: no guard ever fired, and no inference
is being spent on reverted speculative work. `TRY tac` itself performs no primitive
inference, so `TRY tac` and `tac` on a succeeding branch are inference-identical by
construction. There is **no failed-`TRY` cost** in this artifact to remove.

### 7.3 Suspect 2 (hypothesis bloat / compositional re-derivation) — **not refuted, not confirmed here**

This experiment removes only suspect 1. It does **not** positively measure the
766/591-hypothesis contexts; it establishes that the ~4.01 M excess is **genuine work**
(no part of it is reverted inference). The per-rule shape is consistent with
re-derivation over large contexts rather than with reversion: the excess is
concentrated in the composition rules — `REFL` (+980k), `EQ_MP` (+741k), `INST`
(+647k), `TRANS` (+513k), `MK_COMB` (+487k), `BETA` (+429k), `DEDUCT_ANTISYM_RULE`
(+195k) — while `ASSUME` is essentially flat (+1,166) and `ABS`/`INST_TYPE` barely move.
`ASSUME` being flat is a direct consequence, not a measurement of the hypothesis count:
an `ASM_*`/`ASM_REWRITE_TAC` at a large antecedent works by matching and rewriting, and
its primitive charge lands in `REFL`/`TRANS`/`MK_COMB`/`EQ_MP`, not in `ASSUME`. So the
profile is **consistent with** the state-free `MATCH_MP` direction the reviewer
proposed, but confirming suspect 2 needs a separate hypothesis-context measurement.

### 7.4 Per-phase attribution — not applicable (delta is identically zero)

The delta to attribute is zero in every phase, so a per-phase split of the *delta* is
vacuous. The emitter diagnostic markers (`TEKMERION_MADD_PROLOGUE_UNGUARDED`,
`===XCII242 MARK===`) were **not** used for two reasons: (a) there is no non-zero delta
to localise; and (b) that mode rewrites the prologue proof (unguarded, step-tagged,
`FAIL_TAC`) and would therefore **change the inference count**, so it cannot be used on
a counted run. Per the brief, the strict/default tactic-block sizes are given as the
proxy — `123,652` vs `123,653` bytes and `22` vs `29` `TRY` tokens — with the
limitation stated: **the proxy shows the strict transform touched only the guard
wrappers and moved no inference.**

### 7.5 Consequence for the fix direction

Since the excess is real work and not reverted inference, the state-free `MATCH_MP`
pattern remains a plausible lever (it changes *how* the composition is done and the
context size), and nothing in this measurement argues against it. What this
measurement does settle is that simply de-guarding the existing tactic (`TRY` →
unguarded) buys **exactly nothing** on `madd`.

## 8. Restoration and working-tree checks

```
$ grep -c 'stamp_mark_\|STAMP_INFERENCES\|stamp_rules_\|emitted_tactic' \
    .bench/dropin/arm/proofs/bignum_madd.ml
0
$ git --no-optional-locks status --porcelain | grep -i '\.bench' || echo none
none
```

The live proof is restored to pristine after each build; no tracked `.bench` change.
`.bench/` is git-ignored and no artefact under it is committed.

## 9. Scope

Same-engine, in-sample, theorem-body-only comparison on **one development-exposed
routine** (`madd`). The strict experiment bounds a *cost hypothesis* on that routine;
it is **not** a frontier claim and does not speak to the straight-line add/sub/neg
wins. Two HOL proof builds only (brief limit); the human baseline is cited from
XCII.281 rather than re-measured. The current default is the reduced XCII.301/304
artifact, so its body (7,386,915) differs from the XCII.281 full-artifact body
(7,318,388); both are reported.

## 10. Commands, verbatim

```console
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd_default.answer
$ TEKMERION_STRICT_P3=1 TEKMERION_STRICT_ACC=1 TEKMERION_STRICT_ZT=1 \
  target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out /tmp/madd_strict.answer
$ python3 .bench/xcii28/build_proof.py gen arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_default.answer /tmp/madd_default.ml
$ bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_default.ml arm__bignum_madd__BIGNUM_MADD_CORRECT__default314
$ python3 .bench/xcii28/build_proof.py gen arm bignum_madd BIGNUM_MADD_CORRECT /tmp/madd_strict.answer /tmp/madd_strict.ml
$ bash .bench/xcii28/measure.sh arm bignum_madd generic /tmp/madd_strict.ml arm__bignum_madd__BIGNUM_MADD_CORRECT__strict314
```

## 11. Files

- `.bench/xcii28/correct/arm__bignum_madd__BIGNUM_MADD_CORRECT__default314.correct`
  and `...__strict314.correct` (git-ignored).
- `.bench/xcii28/logs/arm__bignum_madd__BIGNUM_MADD_CORRECT__{default314,strict314}.make.log`
  (git-ignored).
- `research/receipts/xcii315-madd-strict-profile.md` (this file).
- `research/receipts/xcii281-madd-cost.md` — §11 appended (pointer + key result);
  existing lines untouched (append-only).

No change to the emitter, the answer defaults, the sealed manifest, `README.md`,
`research/CLAIMS.md`, or `research/axis-a/*`.
