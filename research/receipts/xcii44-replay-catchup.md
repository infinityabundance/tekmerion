# XCII.44 — Replay catch-up: every accepted answer is dependency-closed

## 1. Revision and resources

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `f8cf2d3` (`XCII.43`), tree clean.
- `free -g` before the work: total 125, available **82–83 GB** (≥ 3× the 12 G cap). Records taken before Phase 1 and before the replay sweep.
- Every build, evaluator run and OCaml proof run went through `tools/cap.sh 12G --`; `-j1`; one evaluation/proof chunk at a time. No cap was raised and no timeout was extended.

## 2. Phase 1 — independent re-verification of the two copy acceptances

`arm.bignum_copy.BIGNUM_COPY_CORRECT` and `x86.bignum_copy.BIGNUM_COPY_CORRECT` had been
recorded `official_accepted` by the implementing agent without an independent re-run. They were
re-verified from scratch: `target/debug/{emit,emit_x86}` rebuilt after `cargo clean` (12.9 GiB
removed; `cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86`), a fresh outputdir per
task under `.bench/verify-xcii43/`, then the standard retrieve → `--mode answer` →
`combine-answer-and-setup.py <WD> 1` → `run-answers.sh <EVALDIR> 1` protocol.

| task | `PROFILE` | judge | answer SHA-256 | matches XCII.43 receipt |
|---|---|---|---|---|
| `arm.bignum_copy.BIGNUM_COPY_CORRECT` | `PROFILE arm.bignum_copy.BIGNUM_COPY_CORRECT 0.766 OK` | `OK` | `1f66f051d60feec754d8a247545fe31f56b5de7ae71ac6ed0789ff82493fbf4b` | yes |
| `x86.bignum_copy.BIGNUM_COPY_CORRECT` | `PROFILE x86.bignum_copy.BIGNUM_COPY_CORRECT 1.010 OK` | `OK` | `04afe192a588e0da30132cac7a40d24ed00d83b122171b26aff96813b753b5c7` | yes |

Anti-cheat (both answers): whole-file `_CORRECT` 0, `new_axiom` 0, `CHEAT_TAC` exactly 1 — the
inert preamble comment at line 1810. Applied body (from the final `(fun g ->`): `CSAT_` 0,
`CHEAT_TAC` 0, `new_axiom` 0.

Provenance recomputed with the actual `src/tools/provenance.rs` functions
(`body_tokens`, `token_span`, `token_overlap`, `classify_coverage`):

| task | body | token_run | token_coverage | token_lcs | lcs_coverage | class |
|---|---:|---:|---:|---:|---:|---|
| `arm.bignum_copy` | 578 | 160 | 0.276817 | 440 | **0.761246** | structural |
| `x86.bignum_copy` | 583 | 160 | 0.274443 | 433 | **0.742710** | structural |

**Verdict: both acceptances independently confirmed.** No ledger correction was needed; the
accepted set stays at 201. Phase 1 evidence is appended to `xcii43-copy-compare.md` §13.

## 3. Task derivation (computed, not assumed)

```
accepted (coverage.csv status=official_accepted) = 201
replayed (xcii25-dependency-closed-replay.json rows) = 157
replayed tasks not accepted = 0
outstanding = accepted − replayed = 44
```

The 44 are the successors of the byte-order batch: the copy/digit/even/iszero/mux/nonzero/
odd/of_word/optneg families (13 ARM + 13 x86) and the single-word `word_*` family (9 ARM + 9 x86).
The 4+4 fixed-width reductions are already in the replay set and are not repeated.

## 4. Method (XCII.25/XCII.30/XCII.34, serialised)

Harness `.bench/xcii44/` (adapted from `.bench/xcii34/`). The prelude is the same genuine
inlined `base.ml` + `consttime.ml` + `subroutine_signatures.ml` module used by XCII.25/XCII.34
(`X25_prelude_{arm,x86}`, 52 831 / 56 023 lines, 0 `CHEAT_TAC`); the per-theorem axiom mask is
read from `.bench/hol-light-stamp3` (`stamp_of`).

For each task: the audited answer is the current `--mode answer` artefact. Its SHA-256 equals the
`answer_sha256` in `research/receipts/xcii22-provenance-audit.json`, and `gen.py` **refuses to
build a module** otherwise (all 44 matched). The answer replaces the `_CORRECT` proof in the
task's defining upstream file; everything before the target runs unmodified. The benchmark's
cheated `ml_files` corpus is never loaded, and no computed `CHEAT_TAC` call may appear in the
answer (comment-stripped check). Two chunks, one per architecture, ran one at a time under
`cap.sh --timeout 814 12G`.

## 5. Session validation (before the sweep, both architectures)

The control opens the exact prelude the replay modules open, then checks the instrument.

| check | ARM | x86 | meaning |
|---|---|---|---|
| `axiom_registry()` size | `3` | `3` | only the three HOL axioms were introduced |
| `axioms()` size | `3` | `3` | same |
| `stamp_of (REFL x)` | `[]` | `[]` | zero taint |
| `stamp_of ETA_AX / SELECT_AX / INFINITY_AX` | `1` / `2` / `3` | `1` / `2` / `3` | basics are ids 1,2,3 |
| `stamp_of BITVAL_CLAUSES` | `1,2` | `1,2` | a real lemma carries only the axioms it used |
| `stamp_of (new_axiom F)` | `[4]` | `[4]` | injection detected |
| `stamp_of (REFL /\ new_axiom F)` | `[4]` | `[4]` | injection propagates through a rule |
| registry after injection | `4` | `4` | exactly one id allocated |

Both architectures produced byte-identical control output. Session-control `cap.sh` lines:

```
control arm: cap.sh: group=2258944 rc=0 sampled_group_peak_rss_kb=155968 max_process_vmhwm_kb=156096
control x86: cap.sh: group=2259624 rc=0 sampled_group_peak_rss_kb=303528 max_process_vmhwm_kb=303592
```

## 6. Results — 44/44, mask `[1,2,3]`

Tasks attempted 44; passed 44; failed 0; not run 0. Distinct masks observed: `[[1,2,3]]`.
Every theorem: 0 hypotheses, 0 free variables, session registry 3, session axiom count 3.
**No mask other than `[1,2,3]` was observed; there is no soundness finding.**

| # | task | arch | mask | wall s | chunk |
|---:|---|---|---|---:|---|
| 1 | `arm.bignum_copy.BIGNUM_COPY_CORRECT` | arm | `[1,2,3]` | 0.84 | arm00 |
| 2 | `arm.bignum_digit.BIGNUM_DIGIT_CORRECT` | arm | `[1,2,3]` | 0.62 | arm00 |
| 3 | `arm.bignum_even.BIGNUM_EVEN_CORRECT` | arm | `[1,2,3]` | 0.54 | arm00 |
| 4 | `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` | arm | `[1,2,3]` | 0.60 | arm00 |
| 5 | `arm.bignum_mux.BIGNUM_MUX_CORRECT` | arm | `[1,2,3]` | 0.62 | arm00 |
| 6 | `arm.bignum_mux_4.BIGNUM_MUX_4_CORRECT` | arm | `[1,2,3]` | 0.71 | arm00 |
| 7 | `arm.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | arm | `[1,2,3]` | 0.92 | arm00 |
| 8 | `arm.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | arm | `[1,2,3]` | 0.57 | arm00 |
| 9 | `arm.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT` | arm | `[1,2,3]` | 0.52 | arm00 |
| 10 | `arm.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT` | arm | `[1,2,3]` | 0.60 | arm00 |
| 11 | `arm.bignum_odd.BIGNUM_ODD_CORRECT` | arm | `[1,2,3]` | 0.49 | arm00 |
| 12 | `arm.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | arm | `[1,2,3]` | 0.64 | arm00 |
| 13 | `arm.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | arm | `[1,2,3]` | 0.80 | arm00 |
| 14 | `arm.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT` | arm | `[1,2,3]` | 1.02 | arm00 |
| 15 | `arm.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT` | arm | `[1,2,3]` | 1.26 | arm00 |
| 16 | `arm.word_bytereverse.WORD_BYTEREVERSE_CORRECT` | arm | `[1,2,3]` | 0.91 | arm00 |
| 17 | `arm.word_clz.WORD_CLZ_CORRECT` | arm | `[1,2,3]` | 0.46 | arm00 |
| 18 | `arm.word_ctz.WORD_CTZ_CORRECT` | arm | `[1,2,3]` | 0.50 | arm00 |
| 19 | `arm.word_max.WORD_MAX_CORRECT` | arm | `[1,2,3]` | 0.62 | arm00 |
| 20 | `arm.word_min.WORD_MIN_CORRECT` | arm | `[1,2,3]` | 1.07 | arm00 |
| 21 | `arm.word_negmodinv.WORD_NEGMODINV_CORRECT` | arm | `[1,2,3]` | 0.61 | arm00 |
| 22 | `arm.word_popcount.WORD_POPCOUNT_CORRECT` | arm | `[1,2,3]` | 5.89 | arm00 |
| 23 | `x86.bignum_copy.BIGNUM_COPY_CORRECT` | x86 | `[1,2,3]` | 1.04 | x8600 |
| 24 | `x86.bignum_digit.BIGNUM_DIGIT_CORRECT` | x86 | `[1,2,3]` | 0.72 | x8600 |
| 25 | `x86.bignum_even.BIGNUM_EVEN_CORRECT` | x86 | `[1,2,3]` | 0.64 | x8600 |
| 26 | `x86.bignum_iszero.BIGNUM_ISZERO_CORRECT` | x86 | `[1,2,3]` | 0.71 | x8600 |
| 27 | `x86.bignum_mux.BIGNUM_MUX_CORRECT` | x86 | `[1,2,3]` | 0.81 | x8600 |
| 28 | `x86.bignum_mux_4.BIGNUM_MUX_4_CORRECT` | x86 | `[1,2,3]` | 0.75 | x8600 |
| 29 | `x86.bignum_mux_6.BIGNUM_MUX_6_CORRECT` | x86 | `[1,2,3]` | 0.94 | x8600 |
| 30 | `x86.bignum_nonzero.BIGNUM_NONZERO_CORRECT` | x86 | `[1,2,3]` | 0.72 | x8600 |
| 31 | `x86.bignum_nonzero_4.BIGNUM_NONZERO_4_CORRECT` | x86 | `[1,2,3]` | 0.60 | x8600 |
| 32 | `x86.bignum_nonzero_6.BIGNUM_NONZERO_6_CORRECT` | x86 | `[1,2,3]` | 0.66 | x8600 |
| 33 | `x86.bignum_odd.BIGNUM_ODD_CORRECT` | x86 | `[1,2,3]` | 0.62 | x8600 |
| 34 | `x86.bignum_of_word.BIGNUM_OF_WORD_CORRECT` | x86 | `[1,2,3]` | 0.83 | x8600 |
| 35 | `x86.bignum_optneg_p256.BIGNUM_OPTNEG_P256_CORRECT` | x86 | `[1,2,3]` | 1.07 | x8600 |
| 36 | `x86.bignum_optneg_p384.BIGNUM_OPTNEG_P384_CORRECT` | x86 | `[1,2,3]` | 1.44 | x8600 |
| 37 | `x86.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT` | x86 | `[1,2,3]` | 1.56 | x8600 |
| 38 | `x86.word_bytereverse.WORD_BYTEREVERSE_CORRECT` | x86 | `[1,2,3]` | 0.56 | x8600 |
| 39 | `x86.word_clz.WORD_CLZ_CORRECT` | x86 | `[1,2,3]` | 0.60 | x8600 |
| 40 | `x86.word_ctz.WORD_CTZ_CORRECT` | x86 | `[1,2,3]` | 0.59 | x8600 |
| 41 | `x86.word_max.WORD_MAX_CORRECT` | x86 | `[1,2,3]` | 4.75 | x8600 |
| 42 | `x86.word_min.WORD_MIN_CORRECT` | x86 | `[1,2,3]` | 18.29 | x8600 |
| 43 | `x86.word_negmodinv.WORD_NEGMODINV_CORRECT` | x86 | `[1,2,3]` | 0.86 | x8600 |
| 44 | `x86.word_popcount.WORD_POPCOUNT_CORRECT` | x86 | `[1,2,3]` | 3.73 | x8600 |

## 7. Timings and `cap.sh` lines

Task-local wall (proof + mask, after the prelude initialised): sum **63.30 s**, mean **1.44 s**,
max **18.29 s** (`x86.word_min.WORD_MIN_CORRECT`). Chunk wall (RUN→DONE): `arm00` 188 s,
`x8600` 234 s; total **422 s (7.0 min)**, sequential. Each chunk compiled 22 task modules plus a
main module and linked once; all 24 compile/link invocations per chunk also ran under
`cap.sh 12G --`. Decisive run lines:

```
arm00: cap.sh: group=2263977 rc=0 sampled_group_peak_rss_kb=367016 max_process_vmhwm_kb=368456
x8600: cap.sh: group=2268261 rc=0 sampled_group_peak_rss_kb=556184 max_process_vmhwm_kb=556184
```

No cap fired.

## 8. Answer identity and anti-cheat

- All 44 inserted answers hashed to the audit value before build (`gen.py` hard-fails otherwise).
- Generated modules: 0 `ml_files` paths; 0 computed `CHEAT_TAC` calls after comment stripping.
- Answer SHA in every new row = `xcii22-provenance-audit.json` value.

## 9. Replay file and guard

`research/receipts/xcii25-dependency-closed-replay.json`: rows **157 → 201**
(101 `reused-byte-identical`, 20 `rerun-current`, 80 `re-run`); `foundational_closure` closed/total
**201/201**; `reproduction.xcii44_extension` = 44/44 mask `[[1,2,3]]`; new top-level
`xcii44_extension` and `session_validation.xcii44_control`. Every row still carries mask `[1,2,3]`.

`tests/xcii30_identity.rs` now asserts **exact equality** of the replay and audit task sets
(previously a pinned 157 and a subset relation), keeping the duplicate-task and per-task
`answer_sha256` drift checks. Both tests pass.

## 10. Gates

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
  ... xcii30_identity: 2 passed; 0 failed
  cap.sh: group=2270227 rc=0 sampled_group_peak_rss_kb=3471764 max_process_vmhwm_kb=2141684

tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.29s
  cap.sh: group=2280948 rc=0 sampled_group_peak_rss_kb=2316968 max_process_vmhwm_kb=692156
```

## 11. Reproduction

```
python3 - <<'PY'   # accepted − replayed = 44 (see §3)
...
PY
python3 .bench/xcii44/gen.py            # hash-checks each answer against xcii22
python3 .bench/xcii44/plan.py           # one chunk per architecture
bash .bench/xcii44/run_control.sh arm 1200
bash .bench/xcii44/run_control.sh x86 1200
python3 .bench/xcii44/sweep.py          # arm00 then x8600, one at a time
python3 .bench/xcii44/collect.py
```

## 12. Commits

- this receipt's commit — replay rows (201), `xcii44_extension`, tightened identity guard, this
  receipt, and the Phase-1 note in `xcii43-copy-compare.md`.

Nothing under `.bench/` is committed; no `.o` files; benchmark, setup and evaluator untouched.
