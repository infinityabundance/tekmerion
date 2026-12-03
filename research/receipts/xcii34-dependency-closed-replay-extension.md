# XCII.34 — genuine dependency-closed replay of the remaining 36 accepted answers

- **Date:** 2026-12-03
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD `b8ada5a` (`git --no-pager log --oneline -1`: `b8ada5a (HEAD -> staging, origin/staging) XCII.33: land the 28 verified byte-order acceptances (ledger 129 -> 157)`).
- **Base:** XCII.25 (`xcii25-dependency-closed-replay.md`) replayed 121 accepted answers; XCII.30 rebound 20 of them to the current audit identity.
- **Question:** can the same genuine-session replay evidence be extended to **all 157** `official_accepted` rows of `research/axis-a/coverage.csv`?
- **Answer:** **157/157.** The 36 rows not previously evidenced are replayed here (18 ARM, 18 x86; 8 fixed-width reductions, 28 byte-order conversions). Every one closes with axiom mask exactly `[1,2,3]` = `[ETA_AX; SELECT_AX; INFINITY_AX]`, 0 hypotheses, session registry/axioms 3. No task failed; none was excluded.

---

## 1. The 36 tasks (derived, not transcribed)

Derivation: `official_accepted` task ids in `research/axis-a/coverage.csv` minus the 121 task ids in the pre-extension `research/receipts/xcii25-dependency-closed-replay.json`. The set has 36 members and is exactly the brief's list: four ARM reductions (XCII.31), four x86 reductions (XCII.32), and 28 byte-order conversions (XCII.33). Nothing in `coverage.csv` was edited.

| # | task | group |
|---:|---|---|
| 1 | `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | byte-order |
| 2 | `arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | byte-order |
| 3 | `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | byte-order |
| 4 | `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | byte-order |
| 5 | `arm.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT` | byte-order |
| 6 | `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | byte-order |
| 7 | `arm.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | byte-order |
| 8 | `arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | byte-order |
| 9 | `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | byte-order |
| 10 | `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | byte-order |
| 11 | `arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | byte-order |
| 12 | `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | byte-order |
| 13 | `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | byte-order |
| 14 | `arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | arm mod |
| 15 | `arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | arm mod |
| 16 | `arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | arm mod |
| 17 | `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | arm mod |
| 18 | `arm.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT` | byte-order |
| 19 | `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | byte-order |
| 20 | `x86.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | byte-order |
| 21 | `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | byte-order |
| 22 | `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | byte-order |
| 23 | `x86.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT` | byte-order |
| 24 | `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | byte-order |
| 25 | `x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | byte-order |
| 26 | `x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | byte-order |
| 27 | `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | byte-order |
| 28 | `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | byte-order |
| 29 | `x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | byte-order |
| 30 | `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | byte-order |
| 31 | `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | byte-order |
| 32 | `x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | x86 mod |
| 33 | `x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | x86 mod |
| 34 | `x86.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | x86 mod |
| 35 | `x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | x86 mod |
| 36 | `x86.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT` | byte-order |

Group sizes: ARM mod 4, x86 mod 4, byte-order 28. Total 36.

## 2. Method (XCII.25/XCII.30, unchanged)

- **Kernel:** `.bench/hol-light-stamp3` (HOL Light `d30e823` + set-based per-theorem axiom stamp; kernel patch sha256 `7cbac31ad7630a38…`). `new_axiom` is the only id-allocating rule; `stamp_of` yields the theorem's own axiom-id set.
- **Library:** pinned `.bench/s2n-bignum` at `5e0fc782`. The prelude is the inlined genuine `base.ml` + `consttime.ml` + `subroutine_signatures.ml` (the XCII.25 compiled modules `X25_prelude_arm/x86`, copied unchanged into `.bench/xcii34/gen`); 0 `CHEAT_TAC` occurrences.
- **Answer bytes:** the *current audited artefact* — `inlined_answer` emitted by the current tree on `staging` at `b8ada5a`, dumped by `xcii30_identity`'s live path (`TEKMERION_XCII30_LIVE=1 … TEKMERION_XCII30_DUMP`). Before any module is written, `gen_x34.py` recomputes each answer's SHA-256 and **refuses to build on a mismatch** with `xcii22-provenance-audit.json`; a second independent re-hash of the 36 dumped files also matched 36/36.
- **Insertion:** the answer replaces the `_CORRECT` proof in the task's **defining** upstream proof file; every line before the target (ELF decoding, `_EXEC`, helper lemmas, and the genuine proof of any earlier theorem in the file) runs unmodified. The tail (`_SUBROUTINE_CORRECT`, `check_axioms`) is not run.
- **Not used:** the benchmark's cheated `ml_files` corpus (0 generated modules mention it) and no computed `CHEAT_TAC` call (the only textual mentions are inside copied comments; the generator strips comments before checking). The benchmark query in each module is taken from `problems.json`.
- **Serial execution:** one task module per task, two single-architecture chunks (`arm00`, `x8600`) run **one at a time** (`sweep_x34.py` is sequential; the old parallel `xargs -P 4` was not used). Each chunk ran under `tools/cap.sh --timeout 718 12G`. One pass; a second pass was not needed because every mask was `[1,2,3]` (brief requirement 4).

## 3. Session validation (run before the sweep)

A separate control session per architecture loads the genuine prelude under `stamp3` and prints the XCII.25 §2 controls. Actual output, verbatim:

**arm**

```
X34_BASE_REGISTRY 3
X34_BASE_AXIOMS 3
X34_C1_REFL 
X34_NAME ETA_AX 1
X34_NAME SELECT_AX 2
X34_NAME INFINITY_AX 3
X34_LIB_BITVAL_CLAUSES 1,2
X34_C2_INJECTED 4
X34_C3_CONJ 4
X34_C4_REGISTRY 4
```

**x86**

```
X34_BASE_REGISTRY 3
X34_BASE_AXIOMS 3
X34_C1_REFL 
X34_NAME ETA_AX 1
X34_NAME SELECT_AX 2
X34_NAME INFINITY_AX 3
X34_LIB_BITVAL_CLAUSES 1,2
X34_C2_INJECTED 4
X34_C3_CONJ 4
X34_C4_REGISTRY 4
```

`X34_BASE_REGISTRY 3` / `X34_BASE_AXIOMS 3`: only the three HOL axioms were introduced. `X34_C1_REFL` (empty mask) is zero taint; the three basics are ids 1,2,3; the genuine library lemma `BITVAL_CLAUSES` carries `[1,2]`, so the instrument discriminates; the injected `new_axiom` is detected as id 4 and propagates through `CONJ`; the registry then reads 4. Both architectures match XCII.25 §2 exactly.

## 4. Per-task results

`axioms_before` is the session axiom count immediately before the task. The prelude leaves it at 3 (control above), and every task's `axioms_after` is 3, so by induction within each serial chunk `axioms_before = 3` for every task. `closed` is the theorem's successful proof; `mask` is its `stamp_of` set; `wall` is task-local wall inside the genuine session. The `cap.sh:` line is emitted per process group, i.e. per chunk; it is repeated under each task's chunk in §5.

| # | task | closed | mask | extra | hyps | axioms_before | axioms_after | wall s | chunk |
|---:|---|:---:|---|---:|---:|---:|---:|---:|---|
| 1 | `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.15 | arm00 |
| 2 | `arm.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.58 | arm00 |
| 3 | `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.82 | arm00 |
| 4 | `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.95 | arm00 |
| 5 | `arm.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.53 | arm00 |
| 6 | `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.76 | arm00 |
| 7 | `arm.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 3.92 | arm00 |
| 8 | `arm.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.57 | arm00 |
| 9 | `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.01 | arm00 |
| 10 | `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.82 | arm00 |
| 11 | `arm.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.50 | arm00 |
| 12 | `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.89 | arm00 |
| 13 | `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.68 | arm00 |
| 14 | `arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 0.97 | arm00 |
| 15 | `arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.21 | arm00 |
| 16 | `arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 0.81 | arm00 |
| 17 | `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.06 | arm00 |
| 18 | `arm.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 6.09 | arm00 |
| 19 | `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.76 | x8600 |
| 20 | `x86.bignum_bigendian_4.BIGNUM_FROMBEBYTES_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 0.86 | x8600 |
| 21 | `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.27 | x8600 |
| 22 | `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 2.03 | x8600 |
| 23 | `x86.bignum_bigendian_6.BIGNUM_FROMBEBYTES_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.26 | x8600 |
| 24 | `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.65 | x8600 |
| 25 | `x86.bignum_fromlebytes_p521.BIGNUM_FROMLEBYTES_P521_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.79 | x8600 |
| 26 | `x86.bignum_littleendian_4.BIGNUM_FROMLEBYTES_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 0.84 | x8600 |
| 27 | `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.58 | x8600 |
| 28 | `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.17 | x8600 |
| 29 | `x86.bignum_littleendian_6.BIGNUM_FROMLEBYTES_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.16 | x8600 |
| 30 | `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.88 | x8600 |
| 31 | `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.50 | x8600 |
| 32 | `x86.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.11 | x8600 |
| 33 | `x86.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.40 | x8600 |
| 34 | `x86.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.00 | x8600 |
| 35 | `x86.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 1.35 | x8600 |
| 36 | `x86.bignum_tolebytes_p521.BIGNUM_TOLEBYTES_P521_CORRECT` | yes | `[1,2,3]` | — | 0 | 3 | 3 | 0.80 | x8600 |

- **Attempted:** 36/36. **Closed:** 36. **Failed:** 0. **Not run:** 0.
- **Distinct masks observed:** `[[1,2,3]]`; **extra axioms:** none on any task; **hypotheses:** 0 on every theorem.
- **Task-local wall sum:** 65.73 s (mean 1.83 s, max 6.09 s).
- **Group results:** ARM mod 4/4, x86 mod 4/4, byte-order 28/28 — all `[1,2,3]`, 0 hyps.

## 5. Command log

All heavy steps ran through `tools/cap.sh`. Memory was checked first: `free -g` reported **84 GB available**, above 3 × 12 G, and disk had 209 G free.

```
# 1. session controls
bash .bench/xcii34/session_run.sh x34_control_arm .bench/xcii34/base_control_arm.ml 900
bash .bench/xcii34/session_run.sh x34_control_x86 .bench/xcii34/base_control_x86.ml 900
# 2. emit the current audited answers (hash-checked against xcii22)
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii34/tasks.txt \
  TEKMERION_XCII30_DUMP=.bench/xcii34/answers tools/cap.sh 12G -- \
  cargo test --offline --test xcii30_identity \
  live_answers_match_the_audit_identities -- --nocapture
python3 .bench/xcii34/gen_x34.py
python3 .bench/xcii34/plan_x34.py
# 3. serial sweep: one chunk at a time, each under cap.sh --timeout
python3 .bench/xcii34/sweep_x34.py
python3 .bench/xcii34/collect_x34.py
```

`plan_x34.py` printed `arm00 arm est 93.6 timeout 718 18` and `x8600 x86 est 93.6 timeout 718 18`; `collect_x34.py` printed `n_seen=36 manifest=36 pass=36 fail=0 strict=36 missing=0` and `distinct masks [(1, 2, 3)]`. The live emission test printed `test result: ok. 1 passed`.

Exact `cap.sh:` summary lines:

```
control arm: cap.sh: group=1317297 rc=0 sampled_group_peak_rss_kb=150604 max_process_vmhwm_kb=150604
control x86: cap.sh: group=1318764 rc=0 sampled_group_peak_rss_kb=295108 max_process_vmhwm_kb=295108
chunk arm00: cap.sh: group=1323293 rc=0 sampled_group_peak_rss_kb=280160 max_process_vmhwm_kb=280160
chunk x8600: cap.sh: group=1327366 rc=0 sampled_group_peak_rss_kb=386992 max_process_vmhwm_kb=386992
```

**Whole-sweep wall:** 184 s (arm00) + 189 s (x8600) = **373 s**, including module compilation and linking. Peak sampled process-group RSS 386 992 KiB; every chunk `rc=0`, none capped, no timeout fired.

## 6. What changed in the evidence

- `research/receipts/xcii25-dependency-closed-replay.json` now carries **157 rows**: the original 121 (`identity` = `reused` / `rerun-current`) plus these 36 (`identity` = `re-run`, `rerun` = true, `answer_sha256` = current `xcii22` value, mask, wall, chunk, defining upstream file, benchmark template). Top-level counts were updated: `foundational_closure` 157/157, `current_artefact_closure` 157/157 (101 reused + 56 re-run), task registry invariant `[3]`, and the task-local wall sum now includes the extension.
- `estimate_xcii21_prove_s` is `null` for the 36 new rows because these tasks were never in the XCII.21 corpus; the packing estimate (1.0–1.2 s per task) is a conservative planning input, not a measurement and not a replay claim.
- `tests/xcii30_identity.rs` now pins the replay set at **157** and asserts **exact set equality** with the audit (it previously asserted a 121-row subset). The per-row `answer_sha256` drift loop is unchanged; duplicate-task rejection is unchanged. The live emitter's op table was extended to the `mod` and byte-order operations so the live guard covers the new rows rather than silently skipping them.

## 7. Gates

```
tools/cap.sh 12G -- cargo test --offline
# rc=0; 933 tests passed, 0 failed (all test binaries)
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
# rc=0; 0 warning lines; Finished `dev` profile
```

## 8. Limits, stated plainly

- The mask is an **axiom** mask (definitional dependencies are not recorded), and the session is the genuine prelude plus the task's defining file, exactly as in XCII.25/XCII.30. It is not a replay in the whole-library session.
- A single pass was run. The brief permitted one pass when every mask is `[1,2,3]`; that is the condition observed. XCII.25 itself ran two passes with identical masks for the 121.
- Nothing from `.bench/` is committed. No `src/` file, evaluator, benchmark, answer byte, or `coverage.csv` row was modified.

