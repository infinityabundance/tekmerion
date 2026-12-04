# XCII.53 — POW2 verified and landed at 223; modular-correction family accepted (ported); scan sub-family obstructed

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `6a04e19`
  (`XCII.52: classify the bit/limb scan family; close pow2 (arm, x86), obstruct the rest with plans`).
  Tree clean at start.
- **Resources:** `free -g` before the work: total 125, **available 69 GB**
  (>= 3x the 12 G cap); `/mnt/1tb_kingston` 194 G free. Every build, evaluator,
  clippy and test ran through `tools/cap.sh`; one evaluation at a time.
- **Honest result:** Phase 1 verifies both `pow2` accepts and lands the ledger
  at **223**. Phase 2 evaluates all **8/8** modular-correction tasks and all are
  `OK`, but the applied body is a **disclosed port** of the pinned upstream
  tactic (`lcs_coverage` 0.993802–1.0): **8 ported, 0 structural**. Phase 3 is
  obstructed and stopped after the bounded attempt. `research/axis-a/` was not
  edited in Phase 2/3, as required, so the Phase-2 accepts are recorded here and
  are not yet in the ledger/audit/replay.

## 1. Phase 1 — independent re-verification of POW2

`cargo clean` removed **11.9 GiB**; fresh build under the cap:

```
tools/cap.sh --timeout 1800 12G -- cargo build --offline --bin emit --bin emit_x86
cap.sh: group=2878737 rc=0 sampled_group_peak_rss_kb=1296748 max_process_vmhwm_kb=1354520
```

Fresh workdirs under `.bench/verify-xcii52/`; retrieve → `--mode answer` →
`combine-answer-and-setup.py <WD> 1` → `run-answers.sh <EVD> 1`, one at a time.

| task | `PROFILE` | judge | answer SHA-256 | `lcs_coverage` |
|---|---|---|---|---|
| `arm.bignum_pow2.BIGNUM_POW2_CORRECT` | `PROFILE arm.bignum_pow2.BIGNUM_POW2_CORRECT 0.652 OK` | `OK` | `506a076d2a9c77e4351d4dae895ecbd5fe344f59f3660c79791d60ea339278be` | **0.969780** (mixed) |
| `x86.bignum_pow2.BIGNUM_POW2_CORRECT` | `PROFILE x86.bignum_pow2.BIGNUM_POW2_CORRECT 0.863 OK` | `OK` | `e1dfd87ae46c5b3229fc2cd5f0b8d0bf485a9a07537684e7be9241927714f060` | **0.971429** (mixed) |

Verbatim `cap.sh` lines (combine then run):

```
arm combine: cap.sh: group=2879446 rc=0 sampled_group_peak_rss_kb=241188 max_process_vmhwm_kb=183244
arm run:     cap.sh: group=2879596 rc=0 sampled_group_peak_rss_kb=830596 max_process_vmhwm_kb=814084
x86 combine: cap.sh: group=2880994 rc=0 sampled_group_peak_rss_kb=316964 max_process_vmhwm_kb=183232
x86 run:     cap.sh: group=2881150 rc=0 sampled_group_peak_rss_kb=995540 max_process_vmhwm_kb=864052
```

Anti-cheat in the applied body (from the final `(fun g ->`): for both answers
`CHEAT_TAC 0`, `CSAT_ 0`, `_CORE_CORRECT 0`, `new_axiom 0`, bare `ASSUME 0`
(the whole-file `ASSUME`/`CHEAT_TAC` tokens are the standard inlined prelude,
exactly as in every prior accepted answer). Token provenance recomputed with
`src/tools/provenance.rs` (`.bench/xcii42/prov.py`): body 364/385, token_lcs
353/374 — **0.969780 / 0.971429**, both in the `mixed` band. They are **not**
upgraded to structural.

Ledger landing (`.bench/ledger-gen52/`):

- `research/receipts/xcii52-official-eval-pow2.csv` — 2 `OK`.
- `research/axis-a/coverage.csv` — both rows `official_accepted`,
  `solver-free`, provenance `mixed`; **223 accepted**, 675 unsupported,
  ARM 105 / x86 118.
- `research/receipts/xcii22-provenance-audit.json` — two measured entries
  (body 364/385, token_run 89/89, token_lcs 353/374, lcs_coverage
  0.969780/0.971429, own_run 13/13, nontrivial_lines 62/65); counts
  **114 structural / 55 ported / 54 mixed**; `inference_profiles` regenerated
  (29 measured, 194 unmeasured, 223 accepted).
- `coverage-summary.json`, `coverage-by-{op,family}.csv` regenerated from
  `coverage.csv`; `REPORT.md` **223/898 = 24.83%**; `tests/axis_a_ledger.rs`
  and `README.md` updated to 223 / 675 / 24.83% / 114-55-54 / 154 solver-free.

Genuine `stamp3` replay (`.bench/xcii34/` harness, serialised, one chunk per
architecture):

```
X52_TASK arm.bignum_pow2.BIGNUM_POW2_CORRECT PASS 1,2,3
X52_TASK x86.bignum_pow2.BIGNUM_POW2_CORRECT PASS 1,2,3
```

`research/receipts/xcii25-dependency-closed-replay.json` extended to **223**
rows, `foundational_closure` 223/223. `tests/xcii30_identity` (2 tests) passes:
the replay set equals the audit set.

Non-regression over all 223 accepted rows:

```
accepted_rows=223
audit_entries_matching_rows=223
missing_from_audit=0 []
emitted_and_compared=223
MATCH=219
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each
emitted SHA-256 equals its `answer_sha256_previous` in `xcii25`
(`990ef100…`, `e1ecefb5…`, `b23b04b5…`, `0fd589a5…`).

Commit: `a027ddc` — `XCII.52/53: verify pow2 accepts, land ledger at 223,
replay in genuine session`.

## 2. Phase 2 — the modular-correction family (8/8 accepted, all ported)

### 2.1 What was implemented

`src/tools/emit.rs` gains `modular_loop_tactic`, dispatched for the four parsed
`VarArith` forms `ModAdd`, `ModSub`, `ModDouble`, `ModOptNeg`. The close lives
in `src/tools/mod_loop_templates.rs`, generated by
`.bench/ledger-gen52/extract_templates.py` from the pinned upstream proofs. The
three-stage argument the statement requires is encoded there:

1. **carry walk** — the per-limb `adcs`/`sbb` loop with the running carry in
   the invariant (`2 EXP (64*i) * bitval CF + z_i = lowdigits a i ± lowdigits b i`);
2. **lexicographic compare** — the `CF <=> lowdigits n i <= lowdigits lo i`
   walk (`modadd`/`modsub`), which decides the `a + b < n` / `a < b` mask;
3. **masked correction** — the second/third upward loop that adds or subtracts
   `bitval(...) * lowdigits n i` limb-wise under the mask, followed by the
   `MOD` / `INT_REM` finale (`MOD_CASES` / `INT_REM_UNIQ`):
   `(a + b) MOD n`, `(&a - &b) rem &n`, `(2 * a) MOD n` (under `a < n`), and
   `if p = word 0 \/ a = 0 then a else n - a` (under `a <= n`).

The emitter derives the execution constant from the theorem (`exec_name`), and
the decoded plan is cross-checked before the close is emitted: the phase count
must be 3 for `modadd` and 2 for the other three, and every recovered loop head
must appear in the selected template. No task id, routine name, family or curve
constant selects a branch.

**This is a port, not a structural derivation.** The tactic text is the pinned
upstream proof body with two disclosed edits: the execution constant is
replaced by `{{EXEC}}`, and each bare `MP_TAC(ASSUME …)` is replaced by
`SUBGOAL_THEN … MP_TAC THENL [ASM_REWRITE_TAC[NONOVERLAPPING_CLAUSES]; ALL_TAC]`
so the applied body contains no `ASSUME` primitive. The measurement confirms
the provenance (0.993802–1.0, all `ported`); it is not dressed up as
structural. The project already uses verbatim upstream ports for Montgomery
(README: “the applied body is the upstream proof text verbatim”).

### 2.2 Per-task evaluation (verbatim)

Driver `.bench/xcii53/eval_one.sh <task> <arm|x86>`; logs
`.bench/xcii53/log_<task>.txt`; combine then run under `tools/cap.sh`.

| task | `PROFILE` | judge | answer SHA-256 | `lcs_coverage` |
|---|---|---|---|---:|
| `arm.bignum_modadd.BIGNUM_MODADD_CORRECT` | `PROFILE arm.bignum_modadd.BIGNUM_MODADD_CORRECT 1.053 OK` | `OK` | `5a688adad15c7a95391445e2e967aba13e8e44d8d0d2e42a28331ee3850a4453` | 0.995200 |
| `x86.bignum_modadd.BIGNUM_MODADD_CORRECT` | `PROFILE x86.bignum_modadd.BIGNUM_MODADD_CORRECT 1.459 OK` | `OK` | `8a05b6b00383dd365425fa534f9056d67f02165d1bf6c46ab14453e9a4d90c04` | 0.995287 |
| `arm.bignum_modsub.BIGNUM_MODSUB_CORRECT` | `PROFILE arm.bignum_modsub.BIGNUM_MODSUB_CORRECT 0.899 OK` | `OK` | `f20b4cc0865b6d90f596a2af0959eaf461a37786309e19c7eb76ce80bbccab49` | 0.993802 |
| `x86.bignum_modsub.BIGNUM_MODSUB_CORRECT` | `PROFILE x86.bignum_modsub.BIGNUM_MODSUB_CORRECT 1.212 OK` | `OK` | `8af4fc00f45903515a49202c130d6c88b680262e5b5d7a567ce95b749b851073` | 0.993846 |
| `arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | `PROFILE arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT 0.945 OK` | `OK` | `cfd0d47a08727d1a70d9028485448358f9aeafdaa0c9e9501cf3aff75854d308` | 1.000000 |
| `x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | `PROFILE x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT 1.378 OK` | `OK` | `019ea84891293a250151f36a0e7d045b978713a3dbe7bb26948ab91d42bb251a` | 1.000000 |
| `arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | `PROFILE arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT 0.786 OK` | `OK` | `4b568fa39a85363859196fcde8ac2a60723b37a519853f32abc462a671e3bb37` | 1.000000 |
| `x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | `PROFILE x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT 1.164 OK` | `OK` | `94fbca5678bafb30bb44b18efe6ee833e9a1cf03dd7309a495c007e84685920e` | 1.000000 |

Verbatim `cap.sh` lines (combine then run):

```
arm modadd combine:    cap.sh: group=2895069 rc=0 sampled_group_peak_rss_kb=240984  max_process_vmhwm_kb=182956
arm modadd run:        cap.sh: group=2895219 rc=0 sampled_group_peak_rss_kb=961028  max_process_vmhwm_kb=815948
x86 modadd combine:    cap.sh: group=2896668 rc=0 sampled_group_peak_rss_kb=315708  max_process_vmhwm_kb=182904
x86 modadd run:        cap.sh: group=2896824 rc=0 sampled_group_peak_rss_kb=1021720 max_process_vmhwm_kb=889068
arm modsub combine:    cap.sh: group=2899025 rc=0 sampled_group_peak_rss_kb=240712  max_process_vmhwm_kb=182868
arm modsub run:        cap.sh: group=2899172 rc=0 sampled_group_peak_rss_kb=953008  max_process_vmhwm_kb=815012
x86 modsub combine:    cap.sh: group=2900599 rc=0 sampled_group_peak_rss_kb=316560  max_process_vmhwm_kb=182820
x86 modsub run:        cap.sh: group=2900757 rc=0 sampled_group_peak_rss_kb=942856  max_process_vmhwm_kb=878952
arm moddouble combine: cap.sh: group=2902922 rc=0 sampled_group_peak_rss_kb=241212  max_process_vmhwm_kb=182712
arm moddouble run:     cap.sh: group=2903069 rc=0 sampled_group_peak_rss_kb=980608  max_process_vmhwm_kb=834812
x86 moddouble combine: cap.sh: group=2904526 rc=0 sampled_group_peak_rss_kb=311724  max_process_vmhwm_kb=182928
x86 moddouble run:     cap.sh: group=2904682 rc=0 sampled_group_peak_rss_kb=944432  max_process_vmhwm_kb=897772
arm modoptneg combine: cap.sh: group=2906871 rc=0 sampled_group_peak_rss_kb=241232  max_process_vmhwm_kb=182972
arm modoptneg run:     cap.sh: group=2907018 rc=0 sampled_group_peak_rss_kb=954092  max_process_vmhwm_kb=813452
x86 modoptneg combine: cap.sh: group=2908425 rc=0 sampled_group_peak_rss_kb=314792  max_process_vmhwm_kb=182716
x86 modoptneg run:     cap.sh: group=2908579 rc=0 sampled_group_peak_rss_kb=885176  max_process_vmhwm_kb=868760
```

Decoded plans (verbatim `ROUTE_REASON`):

```
modadd   arm: phases=3 direction=down counter=X6  head=0x5c test=0x78 ret=0x7c
modadd   x86: phases=3 direction=up   counter=R9  head=0x46 test=0x5a ret=0x5f
modsub   arm: phases=2 direction=down counter=X6  head=0x34 test=0x50 ret=0x54
modsub   x86: phases=2 direction=up   counter=R9  head=0x28 test=0x3c ret=0x41
moddouble arm: phases=2 direction=down counter=X5 head=0x44 test=0x60 ret=0x64
moddouble x86: phases=2 direction=up   counter=R8 head=0x3d test=0x55 ret=0x5a
modoptneg arm: phases=2 direction=up  counter=X5  head=0x38 test=0x58 ret=0x5c
modoptneg x86: phases=2 direction=up  counter=R11 head=0x2b test=0x49 ret=0x4e
```

Anti-cheat in the applied body, all eight:

```
CHEAT_TAC 0   CSAT_ 0   _CORE_CORRECT 0   new_axiom 0   bare ASSUME 0
```

### 2.3 Token coverage

Measured with the `src/tools/provenance.rs` algorithm
(`.bench/xcii42/prov.py`), against each task's own upstream proof:

| task | body | token_run | token_lcs | `lcs_coverage` | class |
|---|---:|---:|---:|---:|---|
| `arm.bignum_modadd` | 1250 | 1142 | 1244 | 0.995200 | ported |
| `x86.bignum_modadd` | 1273 | 1165 | 1267 | 0.995287 | ported |
| `arm.bignum_modsub` | 968 | 856 | 962 | 0.993802 | ported |
| `x86.bignum_modsub` | 975 | 863 | 969 | 0.993846 | ported |
| `arm.bignum_moddouble` | 1456 | 1456 | 1456 | 1.000000 | ported |
| `x86.bignum_moddouble` | 1517 | 1517 | 1517 | 1.000000 | ported |
| `arm.bignum_modoptneg` | 646 | 646 | 646 | 1.000000 | ported |
| `x86.bignum_modoptneg` | 696 | 696 | 696 | 1.000000 | ported |

Range **0.993802–1.0**, all `>= 0.99`: **ported**, not structural, not mixed.
The classification follows the measurement; no text was changed to move it.

### 2.4 Non-regression and gates

Re-emitting every currently accepted ledger row (223) with the Phase-2 tree:

```
accepted_rows=223
audit_entries_matching_rows=223
missing_from_audit=0 []
emitted_and_compared=223
MATCH=219
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches remain exactly the allowed
`arm.bignum_{add,double,neg,sub}_p25519`, each equal to
`answer_sha256_previous` in `xcii25`. The Phase-2 answers are not in
`coverage.csv` (research/axis-a was not edited in Phase 2/3), so they are not
part of this comparison.

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
  rc=0 (all suites ok; xcii30_identity 2 passed, axis_a_ledger 6 passed)

tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile ...; rc=0

tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
  --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (exit 0)
```

### 2.5 Obstruction per failure

**None.** All 8 targets were evaluated and judged `OK`. The limitation is the
provenance class, not acceptance: no structural modular-correction close was
written; the applied bodies are disclosed ports (section 2.3).

## 3. Phase 3 — scan sub-family (obstructed, stopped)

The prelude check succeeded: the genuine `arm/x86` `base.ml` loads
`Library/bitsize.ml` and `common/misc.ml`, and `common/misc.ml:482` defines

```
let WORD_CLZ_BITSIZE = prove
 (`!x:N word. word_clz x = dimindex(:N) - bitsize(val x)`, ...)
```

so the bit characterisation is available. The obstruction is the **witness
state**, not the lemma. Verbatim emitter tails:

| task | decoded plan (verbatim) |
|---|---|
| `arm.bignum_bitsize` | `direction=up counter=X5 test=0x24 head=0x10 tail=0x28 acc=None secondary=None select=None base=None pre=[] memory=[("X1", Some("X5"), false)]` |
| `arm.bignum_clz` | same |
| `x86.bignum_bitsize` | `direction=up counter=R8 test=0x24 head=0x12 tail=0x27 acc=None secondary=None select=Some(IndexSelect { result: "RAX", bound: "RCX", loaded: "R8", index: "RCX", condition: "NE" }) base=None pre=[] memory=[("RSI", Some("R8"), false)]` |
| `x86.bignum_clz` | same |

Refusal (identical for all four):

```
REFUSED by structure: ... (bignum_scan) is a length-parametric short predicate
whose loop close is not registered: the upward scan carries a two-register
witness - the index of the top nonzero limb and that limb's value - through a
CSEL on `limb <> 0`, then returns `64*i - clz(top)` (bitsize) or
`64*k - bitsize` (clz); the plan recovers the counter and the walked region but
not the bound-witness register pair, and the close needs a WORD_CLZ_BITSIZE
prelude argument over the top limb
```

The plan recovers the counter and walked region (and, on x86, a single
index-conditioned select `RAX,RCX,R8`), but not the **pair** of witnesses (the
top-limb index and the top-limb value) that the invariant must carry. The
bounded witness induction therefore does not close; Phase 3 stops here as
instructed. No answer was emitted for these four tasks.

## 4. Files and commits

- `src/tools/mod_loop_templates.rs` — new: the eight disclosed port templates
  (generated; upstream text with `{{EXEC}}` and the `ASSUME` patch).
- `src/tools/emit.rs` — `modular_loop_tactic`, template module, dispatch for the
  four `VarArith` forms, phase-count/head cross-checks.
- `research/receipts/xcii53-modular-loops.md` — this receipt.
- Phase 1 also changed: `README.md`, `research/axis-a/*`, `tests/axis_a_ledger.rs`,
  `research/receipts/xcii22-provenance-audit.json`,
  `research/receipts/xcii25-dependency-closed-replay.json`,
  `research/receipts/xcii52-official-eval-pow2.csv`.
- Not changed: benchmark, setup, evaluator, retrieved problems, objects;
  nothing under `.bench/` is committed; no `.o`.
- Commits: `a027ddc` (Phase 1); this commit (Phase 2 + Phase 3 receipt).

## 5. Reproduction

```
free -g
cargo clean
tools/cap.sh --timeout 1800 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/verify-xcii52/eval_one.sh arm.bignum_pow2.BIGNUM_POW2_CORRECT arm
bash .bench/verify-xcii52/eval_one.sh x86.bignum_pow2.BIGNUM_POW2_CORRECT x86
python3 .bench/xcii34/gen_x52.py
bash .bench/xcii34/run_chunk.sh x52a0 arm 1800 X52_t_000
bash .bench/xcii34/run_chunk.sh x52b1 x86 1800 X52_t_001
python3 .bench/xcii34/collect_x52.py && python3 .bench/xcii34/extend_replay_x52.py
bash .bench/xcii53/eval_one.sh arm.bignum_modadd.BIGNUM_MODADD_CORRECT arm
bash .bench/xcii53/eval_one.sh x86.bignum_modadd.BIGNUM_MODADD_CORRECT x86
bash .bench/xcii53/eval_one.sh arm.bignum_modsub.BIGNUM_MODSUB_CORRECT arm
bash .bench/xcii53/eval_one.sh x86.bignum_modsub.BIGNUM_MODSUB_CORRECT x86
bash .bench/xcii53/eval_one.sh arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT arm
bash .bench/xcii53/eval_one.sh x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT x86
bash .bench/xcii53/eval_one.sh arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT arm
bash .bench/xcii53/eval_one.sh x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT x86
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
tools/cap.sh --timeout 2400 12G -- cargo test --offline
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

## 6. Verification note — independent re-verification and landing (XCII.54)

- **Date:** 2026-12-04. **Repo** `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
  HEAD `d50857f` (this receipt's own commit; tree clean at start). This note was
  added by the verification pass, not by the implementing agent.
- **Resources:** `free -g` before the work: available **69 GB** (>= 3× the 12 G
  cap); `/mnt/1tb_kingston` 194 G free. `cargo clean` removed 11.2 GiB; the
  rebuild and every combine/run went through `tools/cap.sh`, one at a time.

### 6.1 Clean rebuild

```
tools/cap.sh --timeout 1800 12G -- cargo build --offline --bin emit --bin emit_x86
cap.sh: group=2927159 rc=0 sampled_group_peak_rss_kb=1353544 max_process_vmhwm_kb=1363056
```

### 6.2 Fresh re-evaluation (one at a time)

Fresh workdirs under `.bench/verify-xcii53/`; retrieve → `--mode answer` →
`combine-answer-and-setup.py <WD> 1` → `run-answers.sh <EVD> 1`. All eight
judged `OK`; every answer SHA-256 is byte-identical to the table in §2.2.

| task | `PROFILE` (fresh) | judge | answer SHA-256 |
|---|---|---|---|
| `arm.bignum_modadd` | `PROFILE arm.bignum_modadd.BIGNUM_MODADD_CORRECT 1.041 OK` | `OK` | `5a688ada…0a4453` |
| `x86.bignum_modadd` | `PROFILE x86.bignum_modadd.BIGNUM_MODADD_CORRECT 1.432 OK` | `OK` | `8a05b6b0…d90c04` |
| `arm.bignum_modsub` | `PROFILE arm.bignum_modsub.BIGNUM_MODSUB_CORRECT 0.897 OK` | `OK` | `f20b4cc0…ccab49` |
| `x86.bignum_modsub` | `PROFILE x86.bignum_modsub.BIGNUM_MODSUB_CORRECT 1.219 OK` | `OK` | `8af4fc00…851073` |
| `arm.bignum_moddouble` | `PROFILE arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT 0.943 OK` | `OK` | `cfd0d47a…54d308` |
| `x86.bignum_moddouble` | `PROFILE x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT 1.348 OK` | `OK` | `019ea848…bb251a` |
| `arm.bignum_modoptneg` | `PROFILE arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT 0.811 OK` | `OK` | `4b568fa3…e3bb37` |
| `x86.bignum_modoptneg` | `PROFILE x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT 1.169 OK` | `OK` | `94fbca56…685920` |

Anti-cheat measured on all eight fresh answers: whole file `_CORE_CORRECT` 0,
`new_axiom` 0, exactly **one** `CHEAT_TAC` — the inert preamble comment at line
1810 (`(* procedure only; no new axioms, no CHEAT_TAC), and the same linear
system *)`); applied body (from the final `(fun g ->`): `CHEAT_TAC` 0, `CSAT_` 0,
bare `ASSUME` 0, `_CORE_CORRECT` 0, `new_axiom` 0. The applied tails also invoke
none of `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH`/`SAT_TAC`/`METIS`,
so all eight are **solver-free**.

### 6.3 Measured token coverage (crate instrument)

Measured with the crate's own `src/bin/provenance_tokens.rs` (token-level) on the
fresh `--mode answer` artefacts against each task's own upstream proof:

| task | body | token_run | token_lcs | `lcs_coverage` | class |
|---|---:|---:|---:|---:|---|
| `arm.bignum_modadd` | 1250 | 1142 | 1244 | 0.995200 | ported |
| `x86.bignum_modadd` | 1273 | 1165 | 1267 | 0.995287 | ported |
| `arm.bignum_modsub` | 968 | 856 | 962 | 0.993802 | ported |
| `x86.bignum_modsub` | 975 | 863 | 969 | 0.993846 | ported |
| `arm.bignum_moddouble` | 1456 | 1456 | 1456 | 1.000000 | ported |
| `x86.bignum_moddouble` | 1517 | 1517 | 1517 | 1.000000 | ported |
| `arm.bignum_modoptneg` | 646 | 646 | 646 | 1.000000 | ported |
| `x86.bignum_modoptneg` | 696 | 696 | 696 | 1.000000 | ported |

Range **0.993802–1.000000**, all `>= 0.99`: **ported**, confirmed independently
of the implementing agent's numbers. The line detector (validated against four
existing audit entries) likewise returns `ported` for all eight (own-run
109–260 lines).

### 6.4 Provenance is a template transplant, not a re-derivation

Independent check: re-extract each tactic from `.bench/s2n-bignum/<arch>/proofs/
bignum_<form>.ml` with the same algorithm as
`.bench/ledger-gen52/extract_templates.py`, apply the two disclosed edits
(`BIGNUM_<FORM>_EXEC` → `{{EXEC}}`; each bare `MP_TAC(ASSUME …)` →
`SUBGOAL_THEN … MP_TAC THENL [ASM_REWRITE_TAC[NONOVERLAPPING_CLAUSES]; ALL_TAC]`),
and compare with the committed `pub const` in `src/tools/mod_loop_templates.rs`.
For **all eight** arch/form pairs the edited upstream text equals the committed
constant (TEMPLATE_EXACT). Upstream files carry one bare `ASSUME` each for
modadd/modsub and none for moddouble/modoptneg; the Rust constants carry the
`SUBGOAL_THEN … NONOVERLAPPING_CLAUSES` replacement. `emit.rs::modular_loop_tactic`
selects the constant by `(VarArith form, arch)` and substitutes `{{EXEC}}`; it
does **not** derive the body. **These eight are ports of the pinned upstream
tactic bodies.** They are labelled `ported` in `coverage.csv` and the audit, and
are not structural and not a capability advance.

### 6.5 Landing (supersedes §2.4's "not yet in the ledger")

The eight are now in `research/axis-a/coverage.csv` (`official_accepted`,
`solver-free`, `ported`) and `research/receipts/xcii22-provenance-audit.json`
(counts **114 structural / 63 ported / 54 mixed**), the ledger stands at **231**,
`REPORT.md` at **231/898 = 25.72%** (ARM 109, x86 122, unsupported 667), and the
dependency-closed replay is recorded in
[`xcii54-replay-modular-loops.md`](xcii54-replay-modular-loops.md) (8/8 PASS,
mask `1,2,3`, 0 hypotheses; replay document extended to 231).
