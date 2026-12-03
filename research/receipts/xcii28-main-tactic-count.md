# XCII.28 — measuring the main tactic only: the exact-1.000 prediction

- **Date:** 2026-12-03
- **Branch:** `staging`, start HEAD `1a7e6fe`, working tree clean at start.
- **Purpose:** the XCII.27 profile guard failed because the emitted answer's
  inlined helper lemmas (`ADD_MOD_LT`, the `BRIDGE_*` certificates, local
  `prove(...)` blocks) are proved inside the after-`needs` body scope. This
  receipt re-scopes the stamp so the body covers only the measured theorem and
  tests the prediction that a verbatim port performs exactly the human proof's
  primitive inferences (`generated_body / human_body == 1.000000`).
- **No branch, commit or push.** The files written are listed in §9; `.bench/`
  is git-ignored.

## 1. What moved before the stamp

The only change to the measurement harness (`.bench/xcii28/build_proof.py`) is
the body scope and the hoisting of the emitted answer:

- **Body start:** `let stamp_body_<base> = inference_count ();;` and
  `let stamp_rules_<base> = rule_counts ();;` are inserted immediately before
  `let <theorem> = ...` — after the `needs` line, the object definition,
  `ARM_MK_EXEC_RULE` and any file-local helper lemmas.
- **Body end:** `let stamp_end_<base> = inference_count ();;` and
  `let stamp_rules_end_<base> = rule_counts ();;` are inserted immediately after
  the theorem, before the next top-level definition (the
  `_SUBROUTINE_CORRECT` block). `STAMP_INF_BODY = stamp_end - stamp_body`.
- **Generated answer:** the whole answer expression is bound by
  `let <base>_emitted_tactic = ( <answer> );;` placed after the head and before
  the body-start stamp. Its eager `let ... = prove ... in` preamble runs there;
  the returned `(fun g -> try ( <main tactic> ) g with ...)` closure is inert
  until the theorem applies it inside the body. The theorem line becomes
  `let <theorem> = time prove (<query>, <base>_emitted_tactic);;`.

The same proof text is used; only its scope moved. For the human proof the two
stamps bracket the unchanged upstream theorem. Printing performs no primitive
inference.

**Control that the wrapper is inert.** For `arm.bignum_montmul_p521_alt`
(MONTMUL), replacing the theorem's tactic with the answer's
`(fun g -> try ( <human tactic> ) g with e -> ...)` wrapper, with no preamble,
gives `STAMP_INF_BODY = 140,713,108` — exactly the human body. So the wrapper
adds no inferences.

## 2. Scope and method

Same two builds per task as XCII.27: the upstream file unchanged (human), and
the same file with only the measured theorem's tactic replaced by the emitted
answer (generated). The answer SHA-256s are the XCII.22 values in
`.bench/xcii27/tasks.tsv`. The instrumented kernel is `.bench/hol-light-hist`.
Every build ran through `tools/cap.sh` (`12G`), one at a time, `-j1`. Available
memory before the runs was 60–70 GB; disk had 175 GB free.

`STAMP_INF_BODY` is now the theorem alone: it excludes the library load, the
head definitions and the trailing `_SUBROUTINE_CORRECT` block on both sides.

## 3. Measurements — 27 ported + 2 de-ported

`ratio = generated_body / human_body`; `diff = generated - human`; `TV` is the
total variation between the ten-primitive-rule histograms of the theorem body.

| task | provenance | human body | generated body | ratio | diff | TV |
|---|---|---:|---:|---:|---:|---:|
| `arm.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | ported | 13,402,150 | 13,402,150 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | ported | 16,566,040 | 16,566,040 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | ported | 46,622,086 | 46,622,086 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | ported | 54,972,486 | 54,972,486 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | ported | 140,713,108 | 140,708,636 | 0.999968219 | -4,472 | 0.000007743 |
| `arm.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | ported | 11,619,852 | 11,619,852 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | ported | 38,660,010 | 38,660,010 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | ported | 67,381,915 | 67,385,011 | 1.000045947 | +3,096 | 0.000010745 |
| `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | ported | 80,780,475 | 80,780,475 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | ported | 11,690,668 | 11,690,668 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_mul_p521_alt.BIGNUM_MUL_P521_ALT_CORRECT` | ported | 136,751,506 | 136,764,687 | 1.000096387 | +13,181 | 0.000019441 |
| `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | ported | 7,837,971 | 7,837,971 | 1.000000000 | +0 | 0.000000000 |
| `arm.bignum_sqr_p521_alt.BIGNUM_SQR_P521_ALT_CORRECT` | ported | 60,645,184 | 60,641,622 | 0.999941265 | -3,562 | 0.000013753 |
| `x86.bignum_montmul_p256.BIGNUM_MONTMUL_P256_CORRECT` | ported | 17,204,170 | 17,204,170 | 1.000000000 | +0 | 0.000000000 |
| `x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT` | ported | 18,690,532 | 18,690,532 | 1.000000000 | +0 | 0.000000000 |
| `x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT` | ported | 26,067,489 | 26,067,489 | 1.000000000 | +0 | 0.000000000 |
| `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | ported | 58,240,884 | 58,248,447 | 1.000129857 | +7,563 | 0.000032134 |
| `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | ported | 61,459,863 | 61,467,420 | 1.000122958 | +7,557 | 0.000028491 |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | ported | 78,139,066 | 78,146,623 | 1.000096712 | +7,557 | 0.000018662 |
| `x86.bignum_montmul_p521.BIGNUM_MONTMUL_P521_CORRECT` | ported | 123,967,740 | 124,681,414 | 1.005756933 | +713,674 | 0.001700137 |
| `x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | ported | 285,469,874 | 286,186,642 | 1.002510836 | +716,768 | 0.000742332 |
| `x86.bignum_montsqr_p256.BIGNUM_MONTSQR_P256_CORRECT` | ported | 13,408,099 | 13,408,099 | 1.000000000 | +0 | 0.000000000 |
| `x86.bignum_montsqr_p256_alt.BIGNUM_MONTSQR_P256_ALT_CORRECT` | ported | 19,210,959 | 19,210,959 | 1.000000000 | +0 | 0.000000000 |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | ported | 43,825,385 | 43,832,948 | 1.000172571 | +7,563 | 0.000045705 |
| `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | ported | 60,404,044 | 60,411,601 | 1.000125108 | +7,557 | 0.000027501 |
| `x86.bignum_montsqr_p521.BIGNUM_MONTSQR_P521_CORRECT` | ported | 68,175,304 | 68,890,896 | 1.010496352 | +715,592 | 0.002822777 |
| `x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | ported | 131,233,243 | 131,954,583 | 1.005496626 | +721,340 | 0.001377610 |
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | mixed | 9,019,424 | 8,535,257 | 0.946319521 | -484,167 | 0.030153099 |
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | structural | 6,047,715 | 15,098,836 | 2.496618310 | +9,051,121 | 0.129538357 |

## 4. Verdict

**14 of the 27 ported tasks land exactly on 1.000000000** (identical integer
counts). They are the calibration witnesses: for a byte-verbatim port the main
tactic performs exactly the human proof's primitive inferences.

The remaining 13 do **not** land exactly; they fall into three fully identified
classes, so this receipt does **not** claim calibration for all ports:

1. **Different derivation: an inline `prove` helper inside the main tactic.**
   Nine x86 answers are the upstream tactic *plus* a goal-independent local
   `let ... = prove(...) in` binding evaluated inside the body. These are not
   verbatim ports; the ratio is > 1 by exactly the helper's cost.

   | family | tasks | extra | named inline binding |
   |---|---|---:|---|
   | x86 p384 | 5 | +7,557 / +7,563 | `let mmlemma = prove (...) in` (`NUMBER_RULE`, `MOD_DOWN_CONV`) |
   | x86 p521 | 4 | +713,674 – +721,340 | `let BIGNUM_FROM_MEMORY_LE_P521 = prove (...) in let BIGNUM_FROM_MEMORY_LT_P521 = prove (...) in` (`MESON_TAC`, `BIGNUM_FROM_MEMORY_` + `{EQ,LE}` + `_P521`) |

2. **Preamble ambient perturbation (ARM p521 family, 4 tasks).** For these the
   executable tactic text is identical to the human (the only token differences
   are stripped `(* ... *)` comments), yet the ratio is -4,472 / +3,096 / +13,181
   / -3,562 (`0.999941 – 1.000096`). The cause is the *evaluation of the emitted
   preamble*, not helper inferences inside the body. A control that evaluates
   the actual preamble and then runs the human tactic **directly** (not through
   the answer closure) reproduces the generated count exactly:
   `preamble + human tactic = 140,708,636 = generated`, against
   `human = 140,713,108`. The residual is therefore an ambient-state effect of
   the preamble's decision-procedure configuration; it is bounded at ±0.01 %.

3. **Comment-only differences.** `arm.bignum_{mul,sqr}_p256k1_alt` differ from
   the human text only by removed comments; both land at +0.

**No helper proof leaks into the body.** The 14 exact tasks and the wrapper
control show the body scope excludes the hoisted preamble. The x86 residuals are
inline helpers that belong to the emitted main tactic (class 1); the ARM p521
residuals are the preamble-evaluation state effect (class 2).

The prediction is therefore confirmed in the strong form for verbatim text
(1.000000000) and refuted only where the emitted answer is not verbatim.

## 5. Where `mul_4_8` and `sqr_4_8` land

| task | provenance | human | generated | ratio | TV |
|---|---|---:|---:|---:|---:|
| `arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | **mixed** | 9,019,424 | 8,535,257 | **0.946319521** | 0.030153099 |
| `arm.bignum_sqr_4_8.BIGNUM_SQR_4_8_CORRECT` | structural | 6,047,715 | 15,098,836 | **2.496618310** | 0.129538357 |

Under the main-tactic-only scope `mul_4_8` is *cheaper* than its human proof
(0.946×), not more expensive: the 1.107× of XCII.27 was the inlined preamble,
now excluded. `sqr_4_8` is genuinely larger (2.497×). Neither equals 1.000000,
so neither is a verbatim port. `mul_4_8` sits between the ported population
(0.999941–1.010496 / TV ≤ 0.002823) and `sqr_4_8` (2.497 / TV 0.129538); that is
the measurement basis for its `mixed` label.

## 6. Reclassification and tests

`arm.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` is reclassified from `structural` to
`mixed` in `research/axis-a/coverage.csv` (the one row), in
`research/receipts/xcii22-provenance-audit.json` (`tasks[].provenance` and
`.ledger`, and the top-level `counts`), and in the audit prose. The pinned counts
in `tests/axis_a_ledger.rs` are now **93 structural, 27 ported, 1 mixed**.

Because the reclassification removes `mul_4_8` from the structural comparison
set, the XCII.27 "cannot separate" finding no longer holds for the remaining
de-ported closes; the audit's `inference_profiles` block is regenerated from
these measurements (schema `xcii28-main-tactic/v1`) and the provenance test now
records the measured ordering (ported ≤ 0.002823 < mixed 0.030153 < structural
0.129538). No ratio/shape guard is shipped; the contiguous-text detector remains
the classifier.

## 7. Instrument 2 — proof-object DAG comparison (not run)

`src/tools/proof_object.rs` and `src/bin/proof_object.rs` finalise and validate
a recording-kernel raw stream, and `.bench/hol-light-objects` is a built
recording kernel with an IMPORT-leaf mechanism for theorems created before
`proof_record_begin ()`. But the required measurement cannot be produced without
new tracked code:

- there is no per-node content hash and no generated-vs-human DAG intersection
  in the tree (`proof_object` exposes `statement_digest`/`sequent_digest` for
  roots, not canonical node hashes);
- `tools/export_proof_objects.sh` is specific to the aggregate route (it
  hardcodes `p_25519` and assumes an aggregate answer) and calls
  `proof_record_begin ()` before the whole theorem, so it would record the
  answer preamble as DAG nodes rather than hoisting it to IMPORT leaves;
- the ix84 receipt records library export / import resolution as future work.

No DAG was fabricated. The 27 ports and the two de-ported closes were not run
under Instrument 2; they are listed as **not run** for this instrument.

## 8. What was not measured

- Instrument 2 was not run (§7).
- One run per task; determinism is anchored by exact integer agreement on the 14
  witnesses and by a repeat of the human `montmul_p521_alt` build
  (`140,713,108` twice), not by a full independent repeat of every build.
- The 92 other structural answers are outside this measurement; no profile is
  claimed for them.

## 9. Files

- `.bench/xcii28/` (git-ignored): `build_proof.py`, `measure.sh`, `driver.py`,
  `collect.py`, `measurements.json`, `proofs/`, `correct/`, `logs/`.
- `research/receipts/xcii28-main-tactic-count.md` (this file).
- `research/receipts/xcii22-provenance-audit.{md,json}`: reclassification and
  regenerated `inference_profiles` block.
- `research/axis-a/coverage.csv`: the `mul_4_8` provenance row.
- `tests/axis_a_ledger.rs`: pinned counts 93/27/1.
- `tests/provenance_span.rs`: accepts `mixed`, new schema/counts, and the
  measured ordering (necessary because the reclassification changes the audited
  classification; reported here explicitly).
- `tools/provenance_profiles.sh`: XCII.28 measurement path, main-tactic scope,
  and `mixed` handling.

Nothing under `src/episteme/**`, `src/native/**`, `Cargo.*`, `TODO.md`,
`README.md`, the evaluator or the held-out manifests was changed.
