# XCII.46 — The comparison-body hypothesis defect and all 14 comparison closes

## 1. Revision, rules and resource check

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `fb37a1a`.
- `git --no-pager log --oneline -1` at start: `fb37a1a (HEAD -> staging, origin/staging)
  README: four-axis block and coverage table to 201/201; structural 95`; tree clean.
- `free -g` before the work: total 125, **available 81 GB** (≥ 3× the 12 G cap).
- Every build and evaluator run went through `tools/cap.sh 12G --`; `-j1`; one evaluation at a
  time, one task per directory under `.bench/xcii46/wd_<TASK>/`.
- `research/axis-a/` was not edited. No statement, benchmark, setup, evaluator or object file was
  changed. Nothing under `.bench/` was committed; no `.o`.

## 2. Diagnosis — the exact missing hypothesis

XCII.45 reported `ANSWER_EXCEPTION: Failure("remove")` in the first body obligation and guessed the
operand-value expansion. The guess was wrong. With the ARM `bignum_eq` answer kept and a
growable OCaml build of the generated evaluator file (`Printexc.record_backtrace true`), the
exception propagates from `Hol_lib.UNDISCH_THEN` (`hol-light/tactics.ml:686`), not `EXPAND_TAC`.
Shadowing `UNDISCH_THEN` to print its term reports the failing hypothesis verbatim:

```
DBG UNDISCH_THEN term=[(m:?329687) = (n:?329687)]
ANSWER_EXCEPTION: Failure("remove")
```

The emitted term is the bare quotation `` `m = n` ``. `=` is polymorphic, so the parsed term has a
fresh type variable. `ASM_CASES_TAC` had introduced `m:num = n:num`; `UNDISCH_THEN` matches with
`aconv`, which includes types, so `remove` finds no assumption and raises `Failure("remove")`.
**The exact missing hypothesis is `m:num = n:num`; the emitter asked for `m:?a = n:?a`.** The
operand `EXPAND_TAC ["x"; "y"]` had already succeeded.

Typing the count equality exposed three further defects downstream:

1. **Double initialisation** in the `m > n` reduction-tail init. `rm_init_tac` called
   `ENSURES_INIT_TAC "s0"` and then `sim_n`, which initialises again. The second
   `ENSURES_INIT_TAC` is applied to an already-unfolded `eventually` goal and
   `GEN_REWRITE_TAC I [ensures]` raises `Failure("REWRITES_CONV")`. Fixed by stepping with the
   step-only `sim_body` (init already done), matching the library shape.
2. **`GT`/`GE` not unfolded.** For `gt`/`ge` the postcondition keeps the relation constant, so the
   drop-through goal was
   `(if x <= y then word 0 else word 1) = (if x > y then word 1 else word 0)` and
   `REWRITE_TAC[GSYM NOT_LT; COND_SWAP]` could not equate `y < x` with `x > y`. The ordered close
   now normalises `GT; GE` unconditionally in its initial rewrite (no relation branching), as the
   library proofs do.
3. **x86 loop variant and tail conjuncts.** x86 needs the `P` loop variant: the zero-flag test is
   a separate conjunct `q` that `ENSURES_WHILE_UP_TAC` does not split, so `CONV_TAC WORD_RULE` was
   applied to the conjunction
   `word_sub (word (m-n+1)) (word 1) = word (m-n) /\ (val … = 0 <=> 0 = m-n)` (the
   `MATCH_MP_TAC: No match` report). With `ENSURES_WHILE_PUP_TAC` selected on x86 the invariant is
   split into `p /\ q`; the x86 padding tails then also need the extra zero-flag forward conjunct
   (otherwise `seqapply: Length mismatch`). ARM keeps `ENSURES_WHILE_UP_TAC`.

The drop-through prefix was additionally aligned to the raw init/steps/final simulation
(`sim_steps`) while isolating the `gt`/`ge` drop goal; this was not the decisive `gt`/`ge` fix but
removes the extra `simulation_precanon_thms` and trailing rewrite and matches the library.

All changes are in `src/tools/emit.rs`. No identifier, routine, family or field constant enters the
classifier; the only new selection is by architecture. The structure guard
(`structure_dispatch::the_classifier_source_names_no_routine_and_no_field_constant`) is green in the
test run below.

## 3. Verdicts (final binary, one task at a time)

Protocol per task: retrieve → `emit --mode answer` → `combine-answer-and-setup.py <WD> 1` →
`run-answers.sh <EVALDIR> 1`, each under `tools/cap.sh`; all in `.bench/xcii46/wd_<TASK>/`.
`cap` columns are `group/peak_rss_kb`; the `group` is the pgid from the `cap.sh` summary line.

| target | `PROFILE` | judge | answer SHA-256 | combine cap | run cap | body | lcs | coverage |
|---|---|---|---|---|---:|---:|---:|---:|---:|
| `arm.bignum_eq.BIGNUM_EQ_CORRECT` | `PROFILE arm.bignum_eq.BIGNUM_EQ_CORRECT 0.809 OK` | OK | `98734388dfacce53c4f2878d4c149edf10cb007a9cf0c1a899aa30b35803fb29` | 2543023/240908 | 2543170/858884 | 1075 | 905 | 0.841860 |
| `arm.bignum_lt.BIGNUM_LT_CORRECT` | `PROFILE arm.bignum_lt.BIGNUM_LT_CORRECT 1.041 OK` | OK | `5a22fab4759c62ebd3f620412ce5d481bd24fa6c0a9e841546ca3bf7edfbcd66` | 2544554/240784 | 2544691/938324 | 1464 | 1266 | 0.864754 |
| `arm.bignum_le.BIGNUM_LE_CORRECT` | `PROFILE arm.bignum_le.BIGNUM_LE_CORRECT 1.018 OK` | OK | `ae4e5f16d428a9d14ed6f64672c7aa8e38bc7f3eef5122d9b6ed0d759fc74b19` | 2546087/241476 | 2546225/958508 | 1464 | 1260 | 0.860656 |
| `arm.bignum_gt.BIGNUM_GT_CORRECT` | `PROFILE arm.bignum_gt.BIGNUM_GT_CORRECT 1.039 OK` | OK | `a8418d7ec002f401cfb2912f825b6cbe5237dc65f55d608832563cadcf2e4b67` | 2547639/240696 | 2547786/958068 | 1464 | 1261 | 0.861339 |
| `arm.bignum_ge.BIGNUM_GE_CORRECT` | `PROFILE arm.bignum_ge.BIGNUM_GE_CORRECT 1.022 OK` | OK | `3da59511ea871c40319bba05c47b534e2df786992096135459f483efa64044cf` | 2549187/245932 | 2549325/829816 | 1464 | 1267 | 0.865437 |
| `x86.bignum_eq.BIGNUM_EQ_CORRECT` | `PROFILE x86.bignum_eq.BIGNUM_EQ_CORRECT 1.184 OK` | OK | `00dace66db07368b3015b8936bb534a6961f090577b3f372b8d0a29750df781a` | 2550727/314124 | 2550872/939716 | 1061 | 933 | 0.879359 |
| `x86.bignum_lt.BIGNUM_LT_CORRECT` | `PROFILE x86.bignum_lt.BIGNUM_LT_CORRECT 1.597 OK` | OK | `950debaec518669dd42efc4a8b2799c256c317575c1220b524b2a5b4efd6d1ba` | 2552988/311680 | 2553132/952520 | 1656 | 1380 | 0.833333 |
| `x86.bignum_le.BIGNUM_LE_CORRECT` | `PROFILE x86.bignum_le.BIGNUM_LE_CORRECT 1.600 OK` | OK | `9edc498b0e0b5868978f0a1bf76aa393fa855d543a93edc8ed27be010d5e87bc` | 2555297/311648 | 2555444/995244 | 1652 | 1354 | 0.819613 |
| `x86.bignum_gt.BIGNUM_GT_CORRECT` | `PROFILE x86.bignum_gt.BIGNUM_GT_CORRECT 1.628 OK` | OK | `c4e2569b670d47ec168166cbaf862d1981b42dd4347b64cc08464f7476f7bdda` | 2557572/313408 | 2557718/948500 | 1656 | 1373 | 0.829106 |
| `x86.bignum_ge.BIGNUM_GE_CORRECT` | `PROFILE x86.bignum_ge.BIGNUM_GE_CORRECT 1.617 OK` | OK | `8cd394860e65189ea7dee27a50ef8b259b5d68012df32a4967e09e81f712dd00` | 2559869/308008 | 2560015/949904 | 1652 | 1360 | 0.823245 |
| `x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT` | `PROFILE x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT 1.611 OK` | OK | `3ae1166c4f4c29dc8888d7da170533a1119101ade7e9660359f9084b6055508a` | 2562149/301284 | 2562297/1053860 | 1661 | 1392 | 0.838049 |
| `x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT` | `PROFILE x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT 1.619 OK` | OK | `f1af526692e7d24979284c50af8aeb7eb2cb6de15856d31498efdd2f1e17cf41` | 2564462/308904 | 2564608/986964 | 1657 | 1366 | 0.824381 |
| `x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT` | `PROFILE x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT 1.621 OK` | OK | `973e72a92b8ec3ff9864bb049a3f03e7b6a793dd4b70813e99cce294f88e14ab` | 2566753/306020 | 2566897/960592 | 1661 | 1385 | 0.833835 |
| `x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT` | `PROFILE x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT 1.657 OK` | OK | `ce1eca61a583b23345ff0e49228e2d93521fb0ac4115cecb996e6b23c6142dcb` | 2569051/311744 | 2569198/974384 | 1657 | 1372 | 0.828002 |

The Windows entry/exit were read from the statement as before: `entry=0xe`, `exits=[70,123]` for
all four; `ROUTE_REASON` for example
`reason=compare-close relation=Lt arch=x86 phases=4 pad=[false, true, false, true] exits=[70, 123] windows=true entry=0xe`.

**All 14 targets are `OK`.** No target fails and no obstruction remains.

## 4. Token provenance

`lcs_coverage` per the `src/tools/provenance.rs` algorithm (`token_lcs / body_tokens`), measured
with the faithful re-implementation `.bench/xcii42/prov.py` — the same tool and upstream-file
comparison used in XCII.43/44 (upstream files carry no `(fun g ->`, so the whole file is the
comparison text). Every value is **< 0.88**; range **0.819613 – 0.879359**. The largest is
`x86.bignum_eq` at 0.879359, still structural (`< 0.88`); no answer is `≥ 0.88`, so there is no
provenance defect to report. The invariant terms (`read …`, `lowdigits`/`highdigits`, `MIN`, two
arch-specific records) are a genuine derivation, not a quotation of the upstream text.

## 5. Non-regression

Re-emitting every existing accepted row with the current trees (`.bench/xcii39/nonregress.py`,
`tools/cap.sh --timeout 1800 12G --`) and comparing with
`research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=201
missing_from_audit=0 []
emitted_and_compared=201
MATCH=197
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each emitted SHA-256 is
its `answer_sha256_previous` in `research/receipts/xcii25-dependency-closed-replay.json`
(`990ef100…`, `e1ecefb5…`, `b23b04b5…`, `0fd589a5…`). No other answer moved.

## 6. Gates and guards

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
  rc=0  (317 unit tests, plus doc-tests; all ok)
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  rc=0  Finished `dev` profile … in 2.76s
```

Anti-cheat, applied body (from the final `(fun g ->`) of all 14 answers:

- `CHEAT_TAC` 0, `new_axiom` 0, `*_CORE_CORRECT` 0, bare `ASSUME` 0.
- No solver invocation (`CSAT`, `METIS`, `SAT_TAC`) and no `ASSUME` primitive.
- Statements unchanged; no benchmark/setup/evaluator/object edits; guard-safe ids only
  (no `25519`, `p256k1`, `secp256k1`, `sm2` in any target id).

## 7. Reproduction

```
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/xcii46/eval_one.sh arm.bignum_eq.BIGNUM_EQ_CORRECT arm
bash .bench/xcii46/eval_one.sh x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT x86
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
```

## 8. Commits

- `39659a1` — typed count equality, step-only reduction-tail init, `GT`/`GE` normalisation and the
  raw drop prefix: ARM `eq` and all four ARM orderings close.
- `18eeb89` — x86 `PUP` loop variant and the x86 padding-tail zero-flag conjunct: all four x86
  orderings and all four `WINDOWS` variants close.
- this receipt's commit — this file only.

Nothing under `.bench/` is committed; no `.o`; `research/axis-a/` untouched (the ledger stays at
201 for the orchestrator to advance).

## 9. Independent verification and ledger landing (XCII.47, 2026-12-04)

- **Revision.** Base HEAD `3c91d59`; `free -g` available 79 GB; every run through
  `tools/cap.sh 12G --`; one target at a time in `.bench/verify-xcii46/`.
- **Phase-1 re-run of all 14 targets** (fresh workdirs, clean emitter rebuild): every task
  returned `PROFILE … OK`, judge `OK`, and an answer SHA-256 equal to the table in §3. The
  applied body contains `_CORE_CORRECT` 0, `new_axiom` 0, `CSAT_*` 0, `CHEAT_TAC` 0; the whole
  file contains one `CHEAT_TAC` occurrence, in an inert preamble comment before the applied body.
  Independent `lcs_coverage` recomputation (`.bench/xcii42/prov.py`) reproduced every value in
  §3 exactly; the maximum is `x86.bignum_eq` at **0.879359**, below the 0.88 structural bound and
  stated here without rounding.
- **Phase-2 ledger.** `xcii46-official-eval-comparisons.csv` (14 `OK`); the 14 `coverage.csv`
  rows moved from `unsupported` to `official_accepted` / `solver-free` / `structural`; the audit
  carries 14 new measured entries and now counts **structural 109 / ported 55 / mixed 51** (215
  total). Aggregates regenerated from `coverage.csv`: **accepted 215, unsupported 683**
  (ARM 101, x86 114); operation totals `eq 2,2,0`, `lt 3,3,0`, `le 3,3,0`, `gt 3,3,0`,
  `ge 3,3,0` (total, accepted, unsupported). `REPORT.md` reads 215/898 = **23.94%**.
- **Phase-3 replay.** Both session controls (registry 3, axioms 3, `stamp_of (REFL x)` empty,
  three basic axioms at 1,2,3, injection detected at 4) reproduced. All 14 answers, inserted in
  place of the `_CORRECT` proof in their defining upstream files, replayed in the genuine
  `stamp3` session with mask `[1,2,3]` and zero hypotheses: **14/14 PASS**. See
  `research/receipts/xcii47-replay-comparisons.md`.
- **Gates.** `tests/xcii30_identity.rs` (replay set equals audit set, 215 rows), `cargo test
  --offline` and `clippy --all-targets -D warnings` are green at the landing commit.
