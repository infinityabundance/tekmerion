# XCII.583 — the certified recurrence applied to the development-exposed benchmark folds (T11.99.10)

Task: apply the XCII.582 certified Montgomery recurrence close to the four already
development-exposed benchmark folds and kernel-check each **once** in `--mode answer`
(never `--mode partial`, the legacy path). Repository
`/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting HEAD `4f8e753`, tree clean
at start. **No commit, push, branch switch or tag was made. No subagent was spawned.
No `src/` file was changed.** All four targets are `development-exposed`/`unknown`;
no blind or sealed claim is made.

Writes: this receipt and `.bench/xcii583/**` (git-ignored scratch). `src/`,
`research/axis-a/**`, `research/sealed/**`, `coverage.csv`, `TODO.md` and
`research/dev-corpus/**` were not written.

## 0. Resource record

Before the runs:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          27          90           0           8          97
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T   42G  97% /mnt/1tb_kingston
```

97 GB available (≥ 3× the 3 G cap) and 42 GB disk (≥ 3 GB) before every capture.
The release binaries were current — `src/tools/emit.rs` mtime `11:28:48`,
`target/release/emit` and `target/release/emit_x86` mtime `11:32:51` — so **no
rebuild was needed** and none was run. Each capture is exactly one HOL process
(`sealed_capture.sh` runs a single kernel), wrapped as
`tools/cap.sh --timeout 900 3G -- tools/sealed_capture.sh … --cap 3G --timeout 900`,
one at a time. No cap fired; no 6 G run was needed. Inner-kernel peak RSS:

```
capture-arm-p256k1     cap.sh: group=3700378 rc=0 sampled_group_peak_rss_kb=176184 max_process_vmhwm_kb=176184
capture-arm-p384       cap.sh: group=3702339 rc=0 sampled_group_peak_rss_kb=217544 max_process_vmhwm_kb=217544
capture-x86-p384       cap.sh: group=3704442 rc=0 sampled_group_peak_rss_kb=328380 max_process_vmhwm_kb=328380
capture-x86-p384-alt   cap.sh: group=3708046 rc=0 sampled_group_peak_rss_kb=332912 max_process_vmhwm_kb=332912
```

(The outer wrapper reports the adjudicator's `rc` — `0` for p256k1, `5` for the
three refusals — and ~30–40 MB.)

## 1. The four emissions (deterministic, release binaries)

All emissions were from `target/release/emit` (ARM) / `target/release/emit_x86`
(x86), `--mode answer`, keyed on the decoded fold; none used `--mode partial`.
The `--spent` flag was supplied **only** for p256k1, whose task id and object path
carry the held-out markers `secp256k1`/`p256k1`; the ARM p384 and both x86 p384
ids/paths carry no held-out marker, so develop mode allowed them and no `--spent`
flag was used (recorded here as required). The p256k1 emission used
`--spent --spent-manifest .bench/xcii558/spent-arm-demont.json`.

| # | target | digest (sha256) | bytes | decoded close |
|---|--------|-----------------|-------|---------------|
| 1 | `arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT` | `9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68` | 8374 | certified recurrence (`carry_s23`, `2 EXP 512 * bitval`) |
| 2 | `arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | `df592219cab3d174f804c6bc09a59728e71e8cb52e8f74a4d3da76f47e193cdf` | 1844 | generic close (`EXPAND_TAC` / `DECARRY_RULE` / `BOUNDER_TAC`) |
| 3 | `x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` | `f244e12f89c2a2c297f7a33c2c94d90a09dd845196e6030ca7c3b0f39cb5a996` | 3983 | quotient-witness close (`mont_prodmod`, `PRODMODS`) |
| 4 | `x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT` | `56af16273ad64a6fbe35841db5e0dc37c75826f625d486fe48c8fbcefeff04c2` | 3988 | quotient-witness close (`mont_prodmod`, `PRODMODS`) |

Emission log lines (verbatim):

```
# 1
wrote .bench/xcii583/arm-p256k1.answer mode=answer task=BIGNUM_DEMONT_P256K1_CORRECT accumulate=[1, … 25] bytes=8374
# 2
wrote .bench/xcii583/arm-p384.answer mode=answer task=BIGNUM_DEMONT_P384_CORRECT accumulate=[1, … 96] bytes=1844
# 3
ROUTE_REASON reason=deferred-op task=x86.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT
wrote .bench/xcii583/x86-p384.answer mode=answer task=BIGNUM_DEMONT_P384_CORRECT entry=4 last=120 neg=false accumulate=[1, … 120] bytes=3983
# 4
ROUTE_REASON reason=deferred-op task=x86.bignum_demont_p384_alt.BIGNUM_DEMONT_P384_ALT_CORRECT
wrote .bench/xcii583/x86-p384-alt.answer mode=answer task=BIGNUM_DEMONT_P384_ALT_CORRECT entry=4 last=126 neg=false accumulate=[1, … 126] bytes=3988
```

Target 2's answer is byte-identical to the answer XCII.575 §A emitted (`df592219…`,
1844 B); targets 3/4 are byte-identical to the XCII.576b emissions (`f244e12f…` /
`56af1627…`). This is expected: the certified recurrence is selected only for a
decoded `mul`/`umulh` multiplier fold, and only target 1 is one.

## 2. Decoded folds and whether the certified recurrence applies

* **1 — ARM `demont_p256k1` (4 limbs).** The object `.bench/s2n-bignum/arm/secp256k1/bignum_demont_p256k1.o`
  is the 4-limb `mul`/`umulh` multiplier fold, the direct analogue of the private
  corpus n = 4 object (XCII.560 §1, XCII.582 §7): one `mul` and one `umulh` per
  limb, the four `mul` low words as the quotient and `sum_s20..sum_s23` as the
  stored result. `decode_mont_multiplier_fold` returns `Some`, so `--mode answer`
  selects `mont_multiplier_fold_close` with `use_recurrence = true` (terminal
  carry `carry_s23`). **The certified recurrence applies.**
* **2 — ARM `demont_p384` (6 limbs).** Decoded from
  `.bench/s2n-bignum/arm/p384/bignum_demont_p384.o`: a straight-line **special-prime
  shift/subtract `montreds`** fold — per round `w = d0 + (d0 << 32)` via `lsl/add`,
  then `lsr`/`extr`/`adds`/`adc` build the correction and `subs/sbcs/sbc` subtract
  it from a rotating 6-limb window; six rounds, six `stp` stores, `ret`. There is
  **no `mul`/`umulh`** (so `decode_mont_multiplier_fold` → `None`) and the fold
  contains `add`/`adds`/`subs`/`sbcs`/`sbc` (so `decode_mont_shift_fold` → `None`).
  It therefore takes the **generic ("bulk accumulator") close**, not the multiplier
  or the decode-shift close. **The certified recurrence does not apply**: there is
  no decoded product/borrow chain `B*h_i + d_i = u_i*C` to telescope; the correction
  is a shift/subtract special-form step.
* **3/4 — x86 `demont_p384` and `demont_p384_alt` (6 limbs).** Both are the x86
  bulk route (`mulx`/`mul` + `adc`/`sbb`, `neg=0`, `cmov=0`, no decoded multiplier
  or shift fold). The close is the quotient-witness close with the `mov d,w ;
  shl w,32 ; add w,d` quotient-word decode and the product-`MOD` scanner. **The
  certified recurrence does not apply**; the obstruction is the x86 product
  `MOD`/`DIV` telescope (see §3).

## 3. The four kernel captures (one per target)

Bindings (object / statement digests are the population-2 or population-3 frozen
values, re-hashed and equal; expected conclusions derived in-capture from the
manifest; upstream proof `reachable=no read=no`):

| # | object_sha256 | statement_sha256 | expected conclusion | sealed manifest |
|---|---------------|------------------|---------------------|-----------------|
| 1 | `9c7c31bffef4cfbd526960b89e6e21630f5c84b0ccbf4b05b6d42ad6fd9916b7` | `d8e651356770a35eee5d0b969d4fbbb0f8963fa25b525170ee48f0a8a70e8fd6` | `2805ceee565d3c5ea207a55def30485b36c9995f7a6877e27249c2235bc65f77` | pop2 `6d345fab…` |
| 2 | `467d0e0533e065788a557759e003d6ec51a9249d6036388e63898686db8d87eb` | `283acaec2a0c5e577b269cb45192bac5fb2bd1be42d8f785576e51938a20986d` | `9727ae7ccd1ca308694e8550c8f0efdb2d5b22b9f3035bc8c4b2590f6d173362` | pop3 `6809c9bb…` |
| 3 | `e497548c3dab969f41a97e16261371eaeae1b230ad654c8e64eadd8b4e71b91f` | `5f79eed815e5a33414dcd50269054737cdd7d8773b965efe895e41c55d4eafe4` | `3076861984cccd58a196c3f6d071519af623affd8b8b00f668494dc598b5172b` | pop2 `6d345fab…` |
| 4 | `6f38d0dad7a5f427999f98f10f88677241e8bfde770bc18311e6d613fb879014` | `7b2f4cd0dc1d80c99cec2e2fee3c70cdad82799807c57f7c211fb1bc4ae0a6f8` | `5b80e58423c62a7b24e8637857a089de0f1c6cb450fefadb55bbc0efad368508` | pop2 `6d345fab…` |

All four used `--library-dir .bench/xcii34/gen`, `--exec-ctor ARM_MK_EXEC_RULE`
(targets 1–2) / `X86_MK_CORE_EXEC_RULE` (targets 3–4), absolute `--workdir`, and
`--cap 3G --timeout 900`. Target 2 additionally used `--sealed-manifest
research/sealed/population3/harness-manifest-jail.json` because its query is the
population-3 query (XCII.575); targets 1/3/4 used the default population-2
manifest.

### 3.1 Target 1 — ARM p256k1: **checked, closed**

```
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P256K1_CORRECT conclusion_sha256=2805ceee565d3c5ea207a55def30485b36c9995f7a6877e27249c2235bc65f77 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=9c7c31bffef4cfbd526960b89e6e21630f5c84b0ccbf4b05b6d42ad6fd9916b7
===RESIDUAL===
===CLOSED===
```

Adjudicator:

```
CheckedVerdict theorem=BIGNUM_DEMONT_P256K1_CORRECT conclusion_sha256=2805ceee565d3c5ea207a55def30485b36c9995f7a6877e27249c2235bc65f77 answer_sha256=9f9847e879f218e77ce03e8e6413a3953a3efd8bc2683e4007491bfd0fbc0f68 object_sha256=9c7c31bffef4cfbd526960b89e6e21630f5c84b0ccbf4b05b6d42ad6fd9916b7 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_p256k1.BIGNUM_DEMONT_P256K1_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

This is a **development-exposed** cross-modulus transfer of the certified
recurrence, not a blind or sealed evaluation (see §6). It is the first
kernel-checked closed `demont_p256k1` and confirms that the XCII.582 recurrence is
not specific to the private corpus constants.

### 3.2 Target 2 — ARM p384: refused at the generic 384-bit close

```
ANSWER_EXCEPTION: Failure("NO_TAC")
===TACTIC EXCEPTION===
Failure("NO_TAC")
===RESIDUAL===
1 subgoal (1 total)

`forall z x a pc.
     nonoverlapping (word pc,388) (z,8 * 6)
     ==> ensures arm
         (\s.
              aligned_bytes_loaded s (word pc) bignum_demont_p384_mc /\
              read PC s = word pc /\
              C_ARGUMENTS [z; x] s /\
              bignum_from_memory (x,6) s = a)
         (\s.
              read PC s = word (pc + 384) /\
              (a < p_384
               ==> bignum_from_memory (z,6) s =
                   (inverse_mod p_384 (2 EXP 384) * a) MOD p_384))
         (MAYCHANGE [PC; X2; X3; X4; X5; X6; X7; X8; X9; X10; X11; X12] ,,
          MAYCHANGE [memory :> bytes (z,8 * 6)] ,,
          MAYCHANGE SOME_FLAGS ,,
          MAYCHANGE [events])`
===END===
```

```
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The whole fold is simulated (`s96` last). The generic close is not wrapped in
`ORELSE ALL_TAC`, so the `Failure("NO_TAC")` propagates and `e` reverts the goal;
the printed residual is the whole postcondition. The named failing stage is the
6-limb / 384-bit `BOUNDER_TAC[]` bound (XCII.572 §6.3/§7 established that exact
branch with a goal-printing diagnostic on the identical generic close; not
re-instrumented here under the one-capture-per-target rule).

### 3.3 Target 3 — x86 p384: named identity with 12 product-MOD facts

```
PRODMODS=12
===RESIDUAL===
1 subgoal (1 total)
  … 130 hypotheses (0–129): the raw accumulator equations plus the 12 product-`MOD` facts 118–129 …
  129 [`val mullo_s104 = (val sum_s99 * 4294967295) MOD 2 EXP 64`]

`2 EXP 384 *
 (val sum_s108 +
  2 EXP 64 * val sum_s109 +
  2 EXP 128 * val sum_s110 +
  2 EXP 192 * val sum_s111 +
  2 EXP 256 * val sum_s112 +
  2 EXP 320 * val sum_s114) =
 a +
 p_384 *
 (val sum_s9 +
  2 EXP 64 *
  (val sum_s27 +
   2 EXP 64 *
   (val sum_s45 +
    2 EXP 64 *
    (val sum_s63 +
     2 EXP 64 * (val sum_s81 + 2 EXP 64 * (val sum_s99 + 2 EXP 64 * 0))))))`
===END===
```

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The 12 product-`MOD` facts (`val mullo_i = (val sum_i * C_i) MOD 2^64`) are
kernel-checked in the live goal; what remains is the per-round reassembly
`2^64 · P_{j+1} = P_j + u_j · p_384` (the same obstruction as XCII.576b §11 /
XCII.576c §15, unchanged).

### 3.4 Target 4 — x86 p384_alt: named identity, **zero** product-MOD facts

```
===RESIDUAL===
1 subgoal (1 total)
  … 142 hypotheses (0–141): the raw accumulator equations only, no product-`MOD` fact …
  141 [`a < p_384`]

`2 EXP 384 *
 (val sum_s114 +
  2 EXP 64 * val sum_s115 +
  2 EXP 128 * val sum_s116 +
  2 EXP 192 * val sum_s117 +
  2 EXP 256 * val sum_s118 +
  2 EXP 320 * val sum_s120) =
 a +
 p_384 *
 bignum_of_wordlist [sum_s9; sum_s28; sum_s47; sum_s66; sum_s85; sum_s104]`
===END===
```

```
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

**New, smaller-than-non-alt residual.** No `PRODMODS=` line is printed: the
`_alt` (`mul`) accumulator presents each product constant-first, `&C * &(val sum)`
(e.g. `&18446744069414584321 * &(val sum_s9)`), whereas the emitted extractor
recognises only `&(val s) * &C`. The extractor therefore does not yield usable
facts, the scanner's `fun` aborts before its counter print, and `ORELSE ALL_TAC`
leaves the named identity over the **raw** accumulator equations with no
product-`MOD` reduction. This is a distinct obstruction from the non-alt (which
does derive the 12 facts); no new mechanism was attempted, per the brief.

## 4. Non-regression (verbatim)

* **Four ARM `demont` partial answers** (`target/release/emit`,
  `TEKMERION_PARTIAL=1 … --mode partial --spent --spent-manifest
  .bench/xcii558/spent-arm-demont.json`): all four `cmp -s` **IDENTICAL** to the
  XCII.570 goldens `.bench/xcii570/nonreg/*.tactic`; sha256 / bytes:

  ```
  p256    f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638    1681 B  IDENTICAL
  p256k1  0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40    5686 B  IDENTICAL
  sm2     43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7    1680 B  IDENTICAL
  p521    eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7    6614 B  IDENTICAL
  ```

* **x86 `demont_p256_alt`** (`--mode answer`):
  `bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7`, **2054 B**.
* **x86 `madd`** (`--mode answer`):
  `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`, **169177 B**.
* **Tests.** `tools/cap.sh 8G -- cargo test --offline --lib constructive_shape_tests`
  → `test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 947 filtered out`.

No `src/` change was made, so these are emission/tests checks of the unchanged
constructor; the p256k1 answer is the only emission this task changed (from the
pre-recurrence golden) and it is the judged `--mode answer` path, not the protected
`--mode partial` candidate.

## 5. One sentence per target

1. **ARM `demont_p256k1`** — the certified recurrence applies (decoded 4-limb
   `mul`/`umulh` multiplier fold, terminal carry `carry_s23`) and the target now
   closes with `hyp=0`, `frees=0`, axiom mask `1,2,3`.
2. **ARM `demont_p384`** — the recurrence does **not** apply: it decodes as a
   6-limb special-prime shift/subtract "bulk accumulator" fold with no `mul`/`umulh`,
   and the remaining obstruction is the generic 384-bit `BOUNDER_TAC` bound, which
   returns `NO_TAC` (whole postcondition reverted).
3. **x86 `demont_p384`** — the recurrence does not apply (x86 bulk route); the 12
   product-`MOD` facts are derived but the per-round `2^64·P_{j+1}=P_j+u_j·p_384`
   reassembly is not closed, leaving the named quotient identity.
4. **x86 `demont_p384_alt`** — the recurrence does not apply (x86 bulk route); the
   `mul` accumulator presents products constant-first, so the scanner derives
   **zero** product-`MOD` facts and the residual is the named identity over the raw
   accumulator equations, strictly less reduced than the non-alt.

## 6. Boundary and non-claims

* The certified recurrence is keyed on the **decoded** `mul`/`umulh` fold (stride,
   limb count, decoded `m`, `C`, terminal-carry name); it reads no task id or
   modulus name. Only target 1 decodes to that fold and only target 1 changed.
* `--mode partial` was never used for a judged emission; the four protected partial
   candidates are byte-identical (§4).
* Target 1 is `development-exposed` and was re-answered under the scratch `--spent`
   allow-list `.bench/xcii558/spent-arm-demont.json`. The closed verdict is a
   cross-modulus transfer of disclosed development data; it is **not** a blind or
   sealed evaluation and makes no target sealed. p384 exposure stays `unknown`.
* No coverage row, sealed census, benchmark row or
  `kernel_checked_by_constructor` claim is made. No `src/`, `tools/`, `research/axis-a`,
   `research/sealed`, `coverage.csv`, `TODO.md` or `research/dev-corpus` write.

## 7. Working tree

```
$ git --no-optional-locks status --short
?? research/receipts/xcii583-benchmark-folds.md

$ git --no-pager diff --stat
(no tracked source/style changes)
```

`.bench/xcii583/**` is git-ignored scratch: the four `*.answer` files, the four
`capture-*/` transcripts, the emission logs, the four partial non-regression
tactics plus `p256_alt.answer` / `madd.answer`, and the test log. No commit or push.

---

## Repository-state correction (T11.64.10, appended)

<!-- receipt-state-lint: corrected -->
The earlier sentence "No commit or push." was true when written and is not the
current state; it is superseded by this appended record. Checked with `git log`
and `git ls-files`:

- The receipt itself is tracked: it entered the repository in commit `f44c8df`
  ("T11.99.10: apply the certified recurrence to the exposed benchmark folds").
- The work described above was committed; the historical negative claim keeps its
  place (append-only).
- Current repository state is generated, not typed: run `tools/receipt_state.sh`
  after the commit. The historical text above is unchanged.
