# XCII.343 — matched-engine cost of the x86 `bignum_muladd10` proof

- **Date:** 2026-12-08
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`, base HEAD `7033be85` (working tree clean at start).
- **Task:** `x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT` (accepted answer, 5,760 B
  `9c605873…`).
- **Instrument:** `.bench/xcii28/build_proof.py` (theorem-body scope, emitted
  answer hoisted before the body stamp) + `.bench/xcii28/measure.sh`
  (per-rule stamped kernel `.bench/hol-light-hist`, one process, `-j1`,
  internal `tools/cap.sh --timeout 3600 12G`).
- **Measured quantity:** `STAMP_INF_BODY` — the theorem's own primitive
  inferences (body-start mark immediately before `let BIGNUM_MULADD10_CORRECT =`,
  body-end mark immediately after the theorem, before the next top-level
  definition). Same scope and engine as the ARM `madd` figure in
  `research/receipts/xcii281-madd-cost.md`.
- **Result:** human body **1,451,047**; generated body **1,446,741**;
  **ratio = 0.997032×**, i.e. the generated answer takes **4,306 fewer** primitive
  inferences than the human proof on the same engine
  (**−0.2968%**). This is **under** the human baseline — a **marginal win**
  (essentially at parity). Both proofs closed with `THM_HYPS 0` and
  `MAKE_RC 0`; neither cap fired.

## 0. What this does and does not establish

This is the matched-engine, theorem-body cost of the **x86 `bignum_muladd10`**
route against its **human** upstream proof. Unlike the ARM `madd` loop proof
(2.169× / a loss), this constant-multiplier single-loop routine is **not more
expensive** than the human proof: it is very slightly cheaper.

The margin is small (0.30% of the human body), so the honest reading is "at
parity, marginally under," not "a strong cost win." It is nonetheless a
**win on the loop-cost axis for this task**, and it is explicitly **not** a
comparison against the ARM `madd` numbers: different task, different
architecture, different bottleneck. Do not mix the two.

Primitive-inference counts are deterministic for a fixed proof script; the two
runs share an identical `STAMP_INF_BODY_BEFORE` (81,604,780), so the baseline and
the measured slice are the same on both sides. This is **not** a claim that a
smaller proof artefact (5,760 B) implies lower inference cost in general
(T11.54.6.4); it is a direct measurement for this one task.

## 1. Preconditions

### 1a. `free -g` before build 1 (human)

```
               total        used        free      shared  buff/cache   available
Mem:             125          83          18           0          23          41
Swap:            125          85          39
```

Available 41 GB ≥ 3 × 12 GB (36 GB). Proceed.

### 1b. Live proof pristine before any run

```
$ grep -c 'stamp_mark_\|stamp_body_\|STAMP_INFERENCES\|emitted_tactic' \
    .bench/dropin/x86/proofs/bignum_muladd10.ml
0
```

No pristine copy existed under `.bench/xcii27/orig/` or `.bench/xcii28/orig/`, so
`measure.sh` snapshotted the pristine live file to
`.bench/xcii28/orig/x86__bignum_muladd10.ml.pristine` on first run (line 26–32 of
`measure.sh`); the live file was confirmed pristine (marks = 0) before the copy,
so the snapshot is trustworthy.

## 2. Emit the answer

```
$ target/debug/emit_x86 --task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT --mode answer --out /tmp/muladd10.answer
ROUTE_REASON reason=deferred-op task=x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT
ROUTE_REASON reason=variable-arith form=muladd_const phases=1 direction=up counter=R8 head=0x11 test=0x29 ret=0x31
ROUTE_REASON reason=principal-loop principal=0 head=0x11 tail=0x2c test=0x29 counter=R8 direction=up carry=RDX:adc(["RCX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x11 tail=0x2c test=0x29 counter=R8 dir=up loads=1 base=None
ROUTE_REASON reason=multitail-exits form=muladd_const stated=0x31 decoded=0x31
ROUTE_REASON reason=muladd_const-partial counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 carry=RCX addend=RDX result_reg=RAX exit=0x31 head=0x11 test=0x29 invariant=...
PARTIAL_CLOSED form=muladd_const markers=[forward-step: ghosted prefix/tail memory frames + per-limb digit/carry congruence] reason=... (the ghosted prefix and tail byte reads are carried through the store as orthogonal components, so the forward step closes and the emitted partial tactic has no residual; zero-trip, entry, backward, forward and exit are rendered
ANSWER_CLOSED form=muladd_const counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 carry=RCX addend=RDX result_reg=RAX writes=1
wrote /tmp/muladd10.answer mode=answer task=x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT entry=0 last=15 neg=false accumulate=[] bytes=5760
$ echo $?
0
```

- **sha256:** `9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8`
- **bytes:** `5760`
- `grep -c 'unknown operation' /tmp/muladd10.answer` → `0` (non-empty, no unknown
  operation).
- Matches the accepted answer identity in `README.md` / XCII.328 (`9c605873…`,
  5,760 B).

## 3. Build the two instrumented proof files

```
$ python3 .bench/xcii28/build_proof.py gen x86 bignum_muladd10 BIGNUM_MULADD10_CORRECT /tmp/muladd10.answer /tmp/muladd10_gen.ml
wrote /tmp/muladd10_gen.ml: 14973 bytes mode=gen theorem=BIGNUM_MULADD10_CORRECT
$ python3 .bench/xcii28/build_proof.py human x86 bignum_muladd10 BIGNUM_MULADD10_CORRECT /tmp/muladd10_human.ml
wrote /tmp/muladd10_human.ml: 13572 bytes mode=human theorem=BIGNUM_MULADD10_CORRECT
$ grep -c 'let bignum_muladd10_emitted_tactic' /tmp/muladd10_gen.ml
1
$ grep -c 'let bignum_muladd10_emitted_tactic' /tmp/muladd10_human.ml
0
```

Structure check (line numbers in the generated file): the hoisted
`let bignum_muladd10_emitted_tactic = (` is at line 47, the body-start mark
`let stamp_body_bignum_muladd10 = inference_count ();;` at line 75, the theorem
`let BIGNUM_MULADD10_CORRECT = time prove` at line 77 applying
`bignum_muladd10_emitted_tactic`, and the body-end mark at line 94. The answer's
eager preamble therefore runs before the body stamp; only the main tactic is inside
it. In the human file the body mark is at line 47, the theorem at line 49, the end
mark at line 157.

## 4. Build 1 — human baseline

```
$ bash .bench/xcii28/measure.sh x86 bignum_muladd10 generic /tmp/muladd10_human.ml muladd10-human
=== free -g ===
               total        used        free      shared  buff/cache   available
Mem:             125          83          18           0          23          41
MAKE_RC 0
```

Verbatim extracted lines from `.bench/xcii28/correct/muladd10-human.correct`:

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 90404230
STAMP_INFERENCES 75427388
STAMP_INF_BODY_BEFORE 81604780
STAMP_INF_BODY_AFTER 83055827
STAMP_INF_BODY 1451047
THM_CONCL_LEN 687
THM_HYPS 0
Running time: 49.000000 sec, Start unixtime: 1796687908.000000, End unixtime: 1796687957.000000
```

- **MAKE_RC:** `0`
- **restored marks (must be 0):** `0`
- **cap line:** `cap.sh: group=1818672 rc=0 sampled_group_peak_rss_kb=1822352 max_process_vmhwm_kb=1636592`
- Theorem closed (`THM_HYPS 0`); no cap fired.

Body rule histogram (verbatim `RULE_BODY` lines):

```
RULE_BODY REFL 286932
RULE_BODY TRANS 120838
RULE_BODY MK_COMB 90944
RULE_BODY ABS 18617
RULE_BODY BETA 88695
RULE_BODY ASSUME 57406
RULE_BODY EQ_MP 387524
RULE_BODY DEDUCT_ANTISYM_RULE 111848
RULE_BODY INST_TYPE 72513
RULE_BODY INST 215730
RULE_BODY NEW_AXIOM 0
RULE_BODY NEW_BASIC_DEFINITION 0
RULE_BODY NEW_BASIC_TYPE_DEFINITION 0
```

(Sums to 1,451,047 = `STAMP_INF_BODY`.)

## 5. Build 2 — generated proof

`free -g` before build 2:

```
               total        used        free      shared  buff/cache   available
Mem:             125          83          18           0          23          41
Swap:            125          85          40
```

```
$ bash .bench/xcii28/measure.sh x86 bignum_muladd10 generic /tmp/muladd10_gen.ml muladd10-gen
MAKE_RC 0
```

Verbatim extracted lines from `.bench/xcii28/correct/muladd10-gen.correct`:

```
STAMP_INF_BEFORE 14976842
STAMP_INF_AFTER 90399924
STAMP_INFERENCES 75423082
STAMP_INF_BODY_BEFORE 81604780
STAMP_INF_BODY_AFTER 83051521
STAMP_INF_BODY 1446741
THM_CONCL_LEN 687
THM_HYPS 0
Running time: 49.000000 sec, Start unixtime: 1796688015.000000, End unixtime: 1796688064.000000
```

- **MAKE_RC:** `0`
- **restored marks (must be 0):** `0`
- **cap line:** `cap.sh: group=1822316 rc=0 sampled_group_peak_rss_kb=1730280 max_process_vmhwm_kb=1648464`
- Theorem closed (`THM_HYPS 0`); conclusion length identical to human
  (`THM_CONCL_LEN 687`); no cap fired.

Body rule histogram (verbatim `RULE_BODY` lines):

```
RULE_BODY REFL 285318
RULE_BODY TRANS 120239
RULE_BODY MK_COMB 90729
RULE_BODY ABS 18629
RULE_BODY BETA 87553
RULE_BODY ASSUME 57282
RULE_BODY EQ_MP 386627
RULE_BODY DEDUCT_ANTISYM_RULE 111940
RULE_BODY INST_TYPE 72589
RULE_BODY INST 215835
RULE_BODY NEW_AXIOM 0
RULE_BODY NEW_BASIC_DEFINITION 0
RULE_BODY NEW_BASIC_TYPE_DEFINITION 0
```

(Sums to 1,446,741 = `STAMP_INF_BODY`.)

## 6. Ratio and rule breakdown

```
ratio = gen_body / human_body = 1446741 / 1451047 = 0.997032
diff  = 1446741 - 1451047 = -4306   (−0.2968%)
```

| rule | human | generated | gen/human | diff (gen − human) |
|---|---:|---:|---:|---:|
| REFL | 286,932 | 285,318 | 0.9944 | −1,614 |
| TRANS | 120,838 | 120,239 | 0.9950 | −599 |
| MK_COMB | 90,944 | 90,729 | 0.9976 | −215 |
| ABS | 18,617 | 18,629 | 1.0006 | +12 |
| BETA | 88,695 | 87,553 | 0.9871 | −1,142 |
| ASSUME | 57,406 | 57,282 | 0.9978 | −124 |
| EQ_MP | 387,524 | 386,627 | 0.9977 | −897 |
| DEDUCT_ANTISYM_RULE | 111,848 | 111,940 | 1.0008 | +92 |
| INST_TYPE | 72,513 | 72,589 | 1.0010 | +76 |
| INST | 215,730 | 215,835 | 1.0005 | +105 |
| **total** | **1,451,047** | **1,446,741** | **0.997032** | **−4,306** |

The excess the ARM `madd` route carries in the compositional rules
(`REFL`/`TRANS`/`MK_COMB`/`BETA`/`INST`/`EQ_MP`) is **absent** here: every one of
those buckets is *smaller* in the generated proof, and the shortfall is offset only
by tiny increases in `ABS`/`DEDUCT_ANTISYM_RULE`/`INST_TYPE`/`INST` (+285 total).
This pattern is consistent with the generated tactic re-deriving the per-limb
`muladd_const` fold directly rather than replaying a long hand-written loop script.
It is reported as measured, not explained further.

Whole-file `STAMP_INFERENCES` (includes library load, head defs, each theorem in the
file, and the `_SUBROUTINE_CORRECT` block) for context: human 75,427,388; generated
75,423,082; ratio **0.999943**. The whole-file difference (−4,306) equals the body
difference because the head and trailing blocks are identical; the fixed
library/head cost dwarfs the theorem body on both sides.

## 7. Restoration and working-tree checks (after each build)

```
$ grep -c 'stamp_mark_\|stamp_body_\|STAMP_INFERENCES\|emitted_tactic' \
    .bench/dropin/x86/proofs/bignum_muladd10.ml
0
$ git --no-optional-locks status --porcelain | grep -i '\.bench' || echo none
none
```

Both after build 1 and after build 2: live proof restored to pristine (marks 0), no
tracked `.bench` changes. `.bench/` is git-ignored; nothing under it was committed.

## 8. Scope

This is a **same-engine, in-sample, task-only** comparison on **one
development-exposed routine** (`x86.bignum_muladd10`). Both sides were measured with
the same per-rule stamped kernel, the same theorem-body scope, and the same 12 G /
one-process discipline, with an identical `STAMP_INF_BODY_BEFORE` baseline. It is
**not** a frontier-superiority result. It is **not** comparable to the ARM `madd`
figure (2.169×): different task, different architecture, different bottleneck. The
result is scoped to the **x86 `muladd10`** task and reports it as a **marginal win
(0.997032×, −4,306 inferences)** — essentially at parity with the human proof, and
**under** the human baseline.

## 9. Files

- `.bench/xcii28/correct/muladd10-human.correct` and `muladd10-gen.correct`
  (git-ignored measurement artefacts).
- `.bench/xcii28/logs/muladd10-{human,gen}.make.log` (git-ignored).
- `.bench/xcii28/orig/x86__bignum_muladd10.ml.pristine` (git-ignored snapshot).
- `research/receipts/xcii343-muladd10-cost.md` (this file).

Tracked changes: this receipt, a row in
`research/receipts/lxxxvi-readme-add-and-solver-claims.md` (the `STAMP_INF_BODY`
cost table where the `madd` row lives), and the `T11.54.6.2` checkbox in `TODO.md`.
No change to `README.md`, `research/CLAIMS.md`, the sealed manifest, or any tracked
`.bench` file.

## 10. Correction — not every compositional bucket is smaller (XCII.348)

§6's sentence "every one of those buckets is *smaller* in the generated proof" is **withdrawn**.
It contradicts the table directly above it, which is correct:

- **smaller** in the generated proof: `REFL` (−1,614), `TRANS` (−599), `MK_COMB` (−215), `BETA`
  (−1,142), `EQ_MP` (−897), `ASSUME` (−124);
- **larger** in the generated proof: `INST` (**+105**), `INST_TYPE` (+76), `ABS` (+12),
  `DEDUCT_ANTISYM_RULE` (+92).

The aggregate is still **1,446,741 vs 1,451,047 = 0.997032×**, so the marginal-win conclusion and
the row in the cost table are unchanged. The correct statement is: the net saving is dominated by
`REFL`/`BETA`/`EQ_MP`/`TRANS`/`MK_COMB`, and is partly offset by small increases in
`INST`/`INST_TYPE`/`ABS`/`DEDUCT_ANTISYM_RULE`.
