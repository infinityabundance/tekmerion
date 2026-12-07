# XCII.314 — replay the reduced-default artifacts and rebind dependency closure

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (replay performed at `175b77a`, the XCII.314 intake commit).
- **Item:** T11.53.1.2–T11.53.1.4 (P0 integrity).
- **Result in one line:** the 141 generated answers that the XCII.301/XCII.304 reduced
  default changed were replayed in the genuine stamped s2n-bignum session; **141/141 PASS**
  with mask `[1,2,3]`, `nhyps=0`, `nfrees=0`, registry 3 / axioms 3, and the dependency
  ledger is rebound to the current identities. This is **identity rebinding, not new
  coverage** — coverage stays **254/898**.

---

## 1. The census

The replay ledger `research/receipts/xcii25-dependency-closed-replay.json` bound historical
`answer_sha256` values. Recomputing the current flagless default for every task in
`research/axis-a/coverage.csv` with `status = official_accepted` and
`construction = generated:…` (210 tasks) gives:

| class | n | current default == ledger hash? |
| --- | ---: | --- |
| generated, `Empty` → reduced | 141 | **no** — changed by XCII.301/XCII.304 |
| generated, `NonEmpty` → full bridge | 25 | yes (byte-identical) |
| generated, SAT fallback → full bridge | 44 | yes (byte-identical) |
| **generated total** | **210** | 141 changed + 69 unchanged |

The ledger has 255 rows. 45 are not emitter-generated; one of those,
`x86.bignum_madd.BIGNUM_MADD_CORRECT`, is `superseded` in `coverage.csv` and is outside the
current-artefact set. The **44 transplanted** rows are the remaining non-generated rows.
Therefore the current-artefact set is `210 generated + 44 transplanted = 254`, and 141 of
its 210 generated rows were stale. This exactly reproduces the intake census
**141 / 69 / 44**.

The current default is read from `research/axis-a/dependency-sweep.json`
(`reduced_sha256` for `Empty` and SAT, `default_sha256` for `NonEmpty`), which XCII.304 §2.2
verified equals the flagless emission in both directions.

## 2. Commands

From `/mnt/1tb_kingston/Tekmerion`:

```console
# 2.1 Compute the census, emit the 141 current defaults, assert each hash equals the census value.
$ tools/cap.sh 12G -- python3 .bench/xcii34/emit_x314.py
...
141 mismatch / 69 match / 44 transplanted

# 2.2 Generate one genuine-replay module per task (following gen_x58.py).
$ tools/cap.sh 12G -- python3 .bench/xcii34/gen_x314.py
generated 141 task modules; moduli=['p_25519', 'p_256', 'p_384']

# 2.3 Plan single-architecture chunks of at most 20 tasks.
$ python3 .bench/xcii34/plan_x314.py

# 2.4 Run one chunk at a time (run_chunk.sh caps internally; never wrapped in tools/cap.sh).
$ bash .bench/xcii34/run_chunk.sh x314_arm00 arm 1800 X314_t_000 X314_t_001 X314_t_002 X314_t_003 X314_t_004 X314_t_005 X314_t_006 X314_t_007 X314_t_008 X314_t_009 X314_t_010 X314_t_011 X314_t_012 X314_t_013 X314_t_014 X314_t_015 X314_t_016 X314_t_017 X314_t_018 X314_t_019
$ bash .bench/xcii34/run_chunk.sh x314_arm01 arm 1800 X314_t_020 … X314_t_039
$ bash .bench/xcii34/run_chunk.sh x314_arm02 arm 1800 X314_t_040 … X314_t_059
$ bash .bench/xcii34/run_chunk.sh x314_arm03 arm 1800 X314_t_060 … X314_t_067
$ bash .bench/xcii34/run_chunk.sh x314_x8600 x86 1800 X314_t_068 … X314_t_087
$ bash .bench/xcii34/run_chunk.sh x314_x8601 x86 1800 X314_t_088 … X314_t_107
$ bash .bench/xcii34/run_chunk.sh x314_x8602 x86 1800 X314_t_108 … X314_t_127
$ bash .bench/xcii34/run_chunk.sh x314_x8603 x86 1800 X314_t_128 … X314_t_140

# 2.5 Collect every task marker.
$ python3 .bench/xcii34/collect_x314.py
n_seen=141 manifest=141 pass=141 fail=0 strict=141 accepted=141 missing=0
distinct masks [(1, 2, 3)]

# 2.6 Append the extension to the ledger (append-only; historical rows untouched).
$ python3 .bench/xcii34/extend_replay_x314.py
rows (historical ledger) 255
xcii314 rows 141 closed 141
current_artefact_closure 254 / 254 reused 82 re_run 172
```

Each module opens the genuine inlined prelude `X25_prelude_<arch>` and `X25_defs`, replays the
upstream prefix unmodified, and runs `prove (<query>, <answer>)` where `<answer>` is the current
default `.tactic` body. The benchmark's cheated `ml_files` corpus is never loaded; the generator
refuses any answer containing `ml_files` or a computed `CHEAT_TAC`, and each inserted answer's
SHA-256 is checked against the census before the module is written.

## 3. Per-chunk results

`free -g` was checked before every chunk (the `free` column of `free -g`; the cap is 12 G and
only one chunk ran at a time). `cap.sh` lines are copied from the chunk `.err` file.

| chunk | arch | tasks | free G before | rc | task-local wall s | cap.sh line |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| `x314_arm00` | arm | 20 | 41 | 0 | 20.91 | `cap.sh: group=134030 rc=0 sampled_group_peak_rss_kb=260456 max_process_vmhwm_kb=260456` |
| `x314_arm01` | arm | 20 | 40 | 0 | 61.86 | `cap.sh: group=136358 rc=0 sampled_group_peak_rss_kb=481012 max_process_vmhwm_kb=481012` |
| `x314_arm02` | arm | 20 | 40 | 0 | 95.72 | `cap.sh: group=139384 rc=0 sampled_group_peak_rss_kb=342620 max_process_vmhwm_kb=342620` |
| `x314_arm03` | arm | 8 | 40 | 0 | 12.98 | `cap.sh: group=142206 rc=0 sampled_group_peak_rss_kb=351016 max_process_vmhwm_kb=352136` |
| `x314_x8600` | x86 | 20 | 39 | 0 | 24.27 | `cap.sh: group=144411 rc=0 sampled_group_peak_rss_kb=390652 max_process_vmhwm_kb=390652` |
| `x314_x8601` | x86 | 20 | 39 | 0 | 27.67 | `cap.sh: group=147196 rc=0 sampled_group_peak_rss_kb=381964 max_process_vmhwm_kb=381964` |
| `x314_x8602` | x86 | 20 | 39 | 0 | 121.11 | `cap.sh: group=149877 rc=0 sampled_group_peak_rss_kb=686352 max_process_vmhwm_kb=686352` |
| `x314_x8603` | x86 | 13 | 39 | 0 | 82.97 | `cap.sh: group=153906 rc=0 sampled_group_peak_rss_kb=550112 max_process_vmhwm_kb=551604` |

Observed task-local wall: sum **447.49 s**, mean **3.17 s**, max **62.12 s**
(`arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT`). No chunk approached its 1800 s run timeout and
no cap fired.

## 4. Acceptance and failure list

**141/141 PASS, 0 FAIL.**

- Every task printed `X58_TASK <task> PASS 1,2,3`.
- Every task printed `X58_NHYPS <task> 0` and `X58_NFREES <task> 0`.
- Every task printed `X58_REGISTRY <task> 3` and `X58_AXIOMS <task> 3`.
- Distinct masks: `{(1,2,3)}`; 141/141 strict (no extra axiom ids); 0 tasks missing.

**Failure list: none.** The reduced current default closes under the genuine stamp3 session
for all 141 changed artifacts.

## 5. Old → new hashes (sample)

Full mapping of all 141 is in
`research/receipts/xcii25-dependency-closed-replay.json` →
`xcii314_extension.identity_rebinding.tasks`.

| task | ledger `answer_sha256` (old) | current default (new) |
| --- | --- | --- |
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | `fec6d538…ef51e5` | `8daa5155…dea7d14` |
| `arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT` | `6a111aec…b3372f93f6` | `990ef100…03f51a9e1` |
| `arm.bignum_sqr_6_12.BIGNUM_SQR_6_12_CORRECT` | `8439a51a…e0f745fd2077c6` | `b3b92667…cb28199c37678` |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | `674d3ed9…f78fbb95773355` | `9233c5e3…126636894f6a` |
| `x86.bignum_mux_4.BIGNUM_MUX_4_CORRECT` | `1e133fcc…18528e8fb2871` | `5debd1b7…a88a7629ac` |
| `arm.word_max.WORD_MAX_CORRECT` | `a487691f…2764058261d769` | `1fb7fe65…a734a48c82` |
| `x86.bignum_mul_8_16_alt.BIGNUM_MUL_8_16_ALT_CORRECT` | `faed78d1…8095e121a9a6c0` | `3ce45e04…b29c0d3fddd7d` |

## 6. The ledger change (append-only)

`xcii314_extension` is added to
`research/receipts/xcii25-dependency-closed-replay.json`; the 255 historical `rows` are
byte-for-byte unchanged (verified against `HEAD`). The extension carries one row per task with
`task`, `arch`, `status`, `axiom_mask_ids`, `axiom_mask_standard`, `extra_axiom_ids`, `nhyps`,
`nfrees`, `session_registry_size`, `session_axioms_count`, `wall_s_task_local`, `chunk`,
`defining_upstream_file`, `benchmark_template`, `answer_sha256`, `previous_answer_sha256`,
`identity = "re-run-current"`, `rerun = true`, `rerun_receipt`. Its
`identity_rebinding` entry lists all **141** old→new hash changes. The historical row for each
task is retained; the extension row supersedes it for the current-artefact identity.

## 7. The new dependency-closure headline and its basis

`foundational_closure.current_artefact_closure` is **254/254**, on this basis:

- **141** generated rows re-run at their current reduced-default identity (this receipt;
  genuine stamp3 session, mask `[1,2,3]`, zero hypotheses, registry 3 / axioms 3);
- **69** generated rows whose current default identity equals the historical replay hash
  (**25 NonEmpty + 44 SAT**) — reused;
- **44** transplanted rows whose replay identity is unchanged — reused;
- **141 + 69 + 44 = 254**.

Of the 101 rows the old basis counted as reused byte-identically, 19 changed identity and are
now re-run, so the split becomes **82 reused + 172 re-run = 254** (172 = 141 XCII.314 replays
+ 31 previous re-runs whose identity already matched).

## 8. Scope — identity rebinding, not coverage

- **No new task was proved and no sealed target was touched.** The 141 tasks are the already
  accepted `official_accepted` generated rows; only their answer identity was rebound and
  replayed.
- **Coverage is unchanged at 254/898.** `research/axis-a/coverage.csv`, the sealed manifest
  (`ix55-sealed-manifest.json`), and all historical receipts are untouched.
- The `254/254` now describes the **current** artifact identities. Before this replay it
  described the historical artifacts for 141 of those rows.

## 9. Findings and notes

1. **OCaml 5.4 backend defect, worked around.** The first `x314_arm00` compile failed with
   `>> Fatal error: Selection.size_expr` / `Fatal error: exception Misc.Fatal_error` when the
   large reduced tactic (`let … in (fun g -> try … with …)`) was nested directly inside
   `prove (query, <answer>)`. Binding the same tactic to a top-level
   `let x314_answer = <answer>;;` compiles; the binding is semantically inert (the tactic is
   still applied to the same goal inside `prove`). The failed attempt reached no proof, so it
   is not a replay failure. `gen_x314.py` now emits the binding, and all modules compile.
2. **45 vs 44.** The ledger has 45 rows that are not `generated:`; one is the `superseded`
   `x86.bignum_madd` row outside the current set. The current-artefact count of transplanted
   rows is 44, as recorded.
3. **Reused→re-run shift.** The old `reused = 101` included 19 generated rows whose identity
   has now changed. Those 19 are genuinely re-run here, so `reused = 82`.
4. **The 69 unchanged rows were not re-run.** Their current default hash equals the ledger
   hash, so the historical replay already binds the current identity. Re-running them would
   measure the same bytes.

## 10. Reproduction

```console
$ tools/cap.sh 12G -- python3 .bench/xcii34/emit_x314.py
$ tools/cap.sh 12G -- python3 .bench/xcii34/gen_x314.py
$ python3 .bench/xcii34/plan_x314.py
$ bash .bench/xcii34/run_chunk.sh <chunk> <arch> 1800 <modules…>   # one chunk at a time
$ python3 .bench/xcii34/collect_x314.py
$ python3 .bench/xcii34/extend_replay_x314.py
```

## 11. Artefacts

- `research/receipts/xcii314-dependency-closure-reconcile.md` — this receipt.
- `research/receipts/xcii25-dependency-closed-replay.json` — `xcii314_extension` appended.
- `.bench/xcii34/emit_x314.py`, `gen_x314.py`, `plan_x314.py`, `collect_x314.py`,
  `extend_replay_x314.py` — the pipeline (`.bench/` is git-ignored).
- `.bench/xcii34/answers_x314/` — the 141 emitted current defaults; `census_x314.json`,
  `tasks_x314.txt`, `chunks_x314.json`, `gen/manifest_x314.json`, `collected_x314.json` —
  scratch records.
