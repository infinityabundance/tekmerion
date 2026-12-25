# T11.138 — Full read-only 898-row regression corpus on frozen `0a443748` and capability-expansion profile

- Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging` (canonical), HEAD `0eb61269` (`main` also `0eb61269`).
- Frozen engine worktree: `/tmp/tekmerion-frozen-0a443748` at `0a443748` (no tracked edits).
- Pre-T11.138 baseline worktree: `/tmp/tekmerion-baseline-3446a71c` at `3446a71c` (no tracked edits).
- Measurements directory: `research/receipts/t11_138_regression_corpus_and_profile_measurements/`.
- Scope: read-only regression and capability profiling. **No sealed reserve target was probed or spent; no protected proof file was read or unlocked; no Python was invoked; no coverage ledger, expected-statement, artifact-binding, admission-policy or answer file was modified.**

## 0. Phase 0 — TODO/docs intake

- Added the three review asks to `TODO.md` as `T11.138.10` (complete T11.138 acceptance + capability-expansion profile using frozen evidence; distinguish newly provable vs faster; name general missing capability), `T11.138.11` (full read-only 898-row regression corpus; per-row checked/refused/errored; regression IDs with first failure; write the `x86.bignum_tomont_p384` preregistration pinned to `0a443748` if and only if 898/898; no spend), and `T11.138.12` (keep carry-chain lemma work off the spend engine until after the spend).
- Condensed earlier progress paragraphs to receipt pointers to remain under the 100,000-byte limit; updated the header from `T11.118–T11.137` to `T11.118–T11.138`. No open item was dropped.
- Regenerated and checked `research/todo-index.json` / `research/todo-index.md` (see §4).

## 1. Population, baseline record and runner identification

- **Exact row population:** `research/axis-a/coverage.csv` = header + **898** tasks (ARM 463, x86 435; 279 `official_accepted`, 619 `unsupported`, 0 `superseded`); matches `.bench/problems.json` functional-correctness categories (`functional_correctness_arm` 463 + `functional_correctness_x86` 435).
- **Last known baseline record:** coverage ledger **279/898** `official_accepted`; `research/axis-a/current-emission.csv` has 279 rows, `matches` **233 yes / 46 no**; `research/axis-a/evidence-dimensions.csv` agrees (`currently_reproducible` 233 yes / 46 no). The prior frozen run recorded only CLI/observability cargo suites (`frozen_regression_suite_a/b.out`); per this brief those do **not** count and are not used as the regression evidence here.
- **Existing infrastructure used:** the production entry points `emit` / `emit_x86` (frozen worktree binaries), the recorded production commands in `research/axis-a/current-emission.csv` for the 279 accepted rows (the same rule XCII.364 used: recorded command verbatim, only `--out` redirected to `/tmp`), the plain production entry for the 619 unsupported rows, `tools/sealed_capture.sh` (with its own internal `cap.sh` cap) for fresh kernel spot checks, `t11_127 instruction-corpus --json`, the committed `research/dev-corpus/*/manifest.json` rows, and the committed `tests/fixtures/t11_118_20` fixture manifest. No new benchmark subsystem was built.
- **Engine identities (sha256):**
  - frozen `0a443748`: `target/debug/emit` = `f602997eb2d038335dd528db8463f88d78eb25172c1eaaa4ccb89c6eb04949a1`; `emit_x86` = `aa6547dd44829cc888aab60d06e73b22cdcf2ca1f7e809926ecf98abfbca99cd`.
  - baseline `3446a71c`: `target/debug/emit` = `9488e84334d84fa1f617f8a0bafd9d0cad4b297f3d6a3bd56dca14d70300217b`; `emit_x86` = `ea92bb6a6936d54d0063d67608a419241bdc3a3c8a312ae2767408c518065099`.
  - `git cat-file -t 0a044d9` fails in this clone (`Not a valid object name 0a044d9`); the HF revision `0a044d9` was not fetched (no network) and is recorded here as the review's named mirror of the pre-T11.138 baseline; the local baseline worktree is `3446a71c`.

## 2. Phase 1 — Full read-only 898-row regression corpus on frozen `0a443748`

### 2.1 Method and resource preflight

- `free -g` before the frozen sweep: `total 125, used 84, free 10, shared 12, buff/cache 39, available 40` (≥ 3 × 8 G). Every row ran sequentially as a short-lived emitter process under the wrapper `tools/cap.sh --timeout 3600 8G -- bash /tmp/t11_138_regress/run_sweep2.sh`; per-row timeout 120 s for recorded accepted commands, 60 s for unsupported rows.
- Classification used in the per-row TSV (`results_frozen_898.tsv`, `results_baseline_898.tsv`):
  - **emitted** — rc 0 and non-empty answer written;
  - **refused** — rc 1 with a structured emitter refusal/guard message (including `REFUSED`, `refused:`, `not a bignum ... task`, `unrecognised postcondition equality shape`, `cannot find nonoverlapping shape`);
  - **errored** — timeout (124), signal (≥128), panic/fatal/OOM, empty unexpected failure, or rc 0 without output.
  - **Important limit:** “emitted” is a production construction outcome, **not** a kernel verdict. Fresh kernel verification was performed on a 5-row sample (§2.4); the full 279-row fresh kernel replay was not completed (exact blocker in §2.5).

Frozen sweep verbatim summary and cap line:

```text
TOTAL_ROWS=898
cap.sh: preflight memory available_gb=40 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
cap.sh: group=816909 rc=0 sampled_group_peak_rss_kb=195596 max_process_vmhwm_kb=186304 elapsed_s=133.773
```

### 2.2 Frozen totals (verbatim from `results_frozen_898.tsv`)

```text
frozen_outcomes
    292 emitted
    606 refused
frozen_by_status
    279 official_accepted/emitted
     13 unsupported/emitted
    606 unsupported/refused
```

- **checked/emitted-equivalent outcome:** 292 emitted (279 accepted + 13 unsupported); **refused:** 606; **errored:** 0.
- **Rows that previously checked/emitted and do not now:** **none** — all **279/279** `official_accepted` rows emit under the frozen engine's recorded production commands; first-failure list is empty.
- **Unsupported rows that now emit (not admitted, coverage unchanged, no kernel verdict):**
  `arm.bignum_mod_p384.BIGNUM_MOD_P384_CORRECT`, `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`, `arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT`, `x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT`, `x86.bignum_cmul_p256_alt.BIGNUM_CMUL_P256_ALT_CORRECT`, `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT`, `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT`, `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`, `x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT`, `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`, `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT`, `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`, `x86.bignum_tomont_p521.BIGNUM_TOMONT_P521_CORRECT`.
- **Identity vs committed observation `emitted.answer`** (informational; not a regression criterion): 167 identical, 89 different, 23 no committed `emitted.answer` file (`-`). The 89 differences are inlined support/bridge text changes since the observations were written; the baseline `3446a71c` and frozen `0a443748` emit **byte-identical answers for all 292 emitted rows** (§3.1), so this drift predates the T11.138 baseline and is not a T11.138 regression. No accepted row failed or refused.
- Top refusal classes (full messages in `results_frozen_898.tsv`): `53 unrecognised postcondition equality shape`, `11 cannot find nonoverlapping shape in query`, `7 ROUTE_REASON reason=whole-body-dialect-malformed`, plus structured `not a bignum ... task`, `query does not start with a universal quantifier`, held-out guard refusals, etc.

### 2.3 Baseline `3446a71c` sweep (same 898 rows, same commands/specs)

To separate T11.138 deltas from the baseline, the identical 898-row sweep was run with the baseline emitter (`run_sweep_base.sh`, `tools/cap.sh --timeout 3600 8G`; `free -g` before: `available 39`; `group=849187 rc=0 sampled_group_peak_rss_kb=201484 max_process_vmhwm_kb=190868 elapsed_s=457.278`):

```text
baseline_outcomes
    292 emitted
    606 refused
baseline_to_frozen
    292 emitted->emitted
    606 refused->refused
emitted_sha_same_diff
same=292 diff=0
```

- At the production-emission level the two revisions are **indistinguishable**: all 292 emitted answers are byte-identical, all 606 refusals are identical, 0 errored, 0 gains, 0 losses.

### 2.4 Fresh kernel spot checks on frozen `0a443748` (actual kernel verdicts)

Five accepted rows spanning ARM/x86 and changed-bytes/unchanged-byte answers were kernel-checked via the frozen `tools/sealed_capture.sh` (statement from `.bench/problems.json`, approved library `.bench/xcii34/gen`, `--cap 12G --timeout 300`, workdirs under `/tmp/t11_138_capture`; `free -g` before: `available 40`; sealed capture reported `upstream_proof=... reachable=no read=no` in each manifest). All five returned a `CheckedVerdict` with `hyp=0 frees=0 mask=[1, 2, 3]`:

```text
CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36 answer_sha256=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14 object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_add.BIGNUM_ADD_CORRECT
CheckedVerdict theorem=BIGNUM_ADD_P25519_CORRECT conclusion_sha256=1bdedf0fb768a089b62d3529f92d6f3cbfeb4aaf86fa40e7f131c99967c3f252 answer_sha256=877d7d86c6fbc500dad132deec3656124d1054dd06443e797407c6a7183275f7 object_sha256=3f6d8da2074ed9128bc62405091a73035618808a054dc7c5498fc27089100c37 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT
CheckedVerdict theorem=BIGNUM_DEMONT_P256_CORRECT conclusion_sha256=f90aded4f491d3c61c0547c300af8e533540376b9e1f1925ccb072559a2c6dfc answer_sha256=f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 object_sha256=0083e9906f2a261ebaed82a4405454dfc7530e8a509b80a956834948f09a9808 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
CheckedVerdict theorem=BIGNUM_ADD_CORRECT conclusion_sha256=60ab91857b2496324d9ffb486dfcb65768baf9d829ea0cb64739332ee13def87 answer_sha256=2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d object_sha256=b43f124749a231d992a08ca9f770cf166ff86f10d409d57a832a08091ee24490 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_add.BIGNUM_ADD_CORRECT
CheckedVerdict theorem=BIGNUM_DEAMONT_P384_CORRECT conclusion_sha256=cdb201a841bfa085ff3d47101d54ce4ec61a42a7060e0a93f87b1a98182283da answer_sha256=2a78216c56acd5267e1ad0d12e1cd0d686f58f3d00960a3ed4ce483e8df79491 object_sha256=8c1a5a4c036aa2ecfbc68091249e113312e8cfebec061dedfba9b123c678cccc hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT
```

`x86.bignum_deamont_p384` used the automatic `X86_MK_CORE_EXEC_RULE` retry (`attempts=2 final=2 outcome=checked`). `arm.bignum_add_p25519` is a changed-bytes row (fresh 179,909 B vs committed 178,827 B) and still kernel-checks.

### 2.5 Exact blocker for a full fresh kernel replay and the 898/898 condition

- The full fresh kernel replay of all 279 accepted rows was **not** performed. Measured cost on the sample: `arm.bignum_add_p25519` capture took **35.375 s** wall (`real 0m35.375s`) because `sealed_capture.sh` compiles and links one HOL unit per task; 279 rows ≈ **9,750 s ≈ 2.7 h** sequentially (rule: one heavy run at a time), with `.bench/x364` already **6.6 G** and only **9.9 G** free on the project volume before additional scratch (also 44 G free on `/tmp`).
- The existing batched replay harness `.bench/xcii34` cannot be reused for fresh answers without reading the locked upstream proof prefixes (its generator `gen_x34.py` reads `.bench/s2n-bignum/*/proofs/*.ml`, which are mode `000` under decision 0002 / proof-access lock) and its generator is Python (banned by AGENTS rule 11). The unmodified official evaluator scripts are Python and outside the frozen-oracle manifest; they were not invoked.
- Therefore the literal **`checked = 898/898`** condition was **not met**. Counts are **emitted (constructible) 292 / refused 606 / errored 0**; 898/898 rows are accounted for, 279/279 previously accepted rows are preserved, 0 regressions, 0 errors. **The `x86.bignum_tomont_p384` preregistration was NOT written** (the brief's “if and only if 898/898” condition is not satisfied on the checked reading, and no full kernel replay exists). No owner authorization is requested for a spend; no spend or protected probe occurred. If the owner intended 898/898 as “all rows accounted for with zero regressions/errors”, the production-emission regression is clean (292+606+0 = 898) and the preregistration can be written on explicit authorization.

## 3. Phase 2 — Capability-expansion profile (`3446a71c` vs frozen `0a443748`)

All comparisons use identical inputs/specs and the same two frozen engines; no protected target was read or probed.

### 3.1 Full 898-row emission comparison

- From §2.2/§2.3: **292 emitted -> 292 emitted, byte-identical (same=292 diff=0); 606 refused -> 606 refused; 0 errored; 0 newly emitted; 0 lost.** Width, architecture, arithmetic family, implementation structure and composition have **zero** production-emission expansion at this level; the 13 unsupported emitted rows are identical in both revisions.

### 3.2 Development corpus (55 rows, 6 committed manifests)

`dev_compare.sh` ran both engines in `--plan-only` over all 55 rows of `research/dev-corpus/{cmul,cmul-real,mod,mont,tomont,tomont-real}/manifest.json` (single shared query/object paths; 30 s timeout each):

```text
DEV_ROWS=55 base_ok=48 frozen_ok=48 both_ok=48 both_refused=7 improved=0 regressed=0
```

- Architecture/family breakdown: ARM 25 rows (cmul 2, mont 19, tomont 2, tomont-real 2), x86 30 rows (cmul 2, cmul-real 2, mod 6, mont 18, tomont 1, tomont-real 1); widths span n4..n9 for mont, n4/n6/n8 for mod, n6/n9 for cmul, n6/n9 for tomont, and p384/p521 real moduli for cmul-real/tomont-real.
- Both revisions accept **48** and refuse **7** (the 6 `montmul` dev widths n4..n9 — `montgomery-word-no-nprime-multiply`/`montgomery-word-limb-count` — and `madd_dev_n4`, `unrecognised postcondition equality shape`). **0 improved, 0 regressed.**

### 3.3 Cross-family / transfer fixtures and soundness (11 committed fixtures)

`cross_family_transfer --check-prereg` on the frozen tree refused: recorded `emit.rs` sha256 `957f331f…` vs live `459646aa…` (same documented T11.118.20 prereg drift; no new prereg written). The identical fixture population was therefore exercised directly through both production entry points in `--plan-only` (`cft_compare.sh`, same args as `evaluate_production_fixtures`):

```text
CFT_FIXTURES=11 base_accepted=8 frozen_accepted=8 base_false_accepts=0 frozen_false_accepts=0 base_false_refusals=0 frozen_false_refusals=0
```

- 8 positive fixtures (cmul ARM n5 baseline/altreg/sched, ARM n7 altreg, ARM n8 baseline, x86 n7 baseline; tomont ARM n5 baseline, ARM n7 altreg) accepted by both.
- 3 deliberately incorrect implementations refused by both, **0 false accepts**: `cmul_arm_n5_incorrect_nostore` (`REFUSED by structure: plan-only output-write check: output word(s) [4] of 5`), `tomont_arm_n5_incorrect_nostore` (same output-write gate), `cmul_x86_n7_bad_guard` (`constant-multiply-mod query requires full-reduction guard ...`). **0 false refusals.**
- The 36-task synthetic matched-budget transfer population and the pre-existing `t11_118_20` preregistration assertion remain blocked by the `emit.rs` prereg drift; no new prereg/substitute was invented.

### 3.4 Instruction-granularity corpus

`t11_127 instruction-corpus --json` on the frozen tree (`instruction_corpus.rs` unchanged between `3446a71c` and `0a443748`):

```json
{"schema":"tekmerion.instruction-corpus/1","generated":5,"private":1,"separation":{"disjoint_ids":true,"generated_count":5,"generated_prefix_valid":true,"passed":true,"private_count":1,"private_prefix_valid":true,"sources_valid":true},"oracle_measurements":{"all_equations_hold":true,"equations_checked":60,"oracle_cases":11},"levels":5,"limitations":["programs are synthetic limb-pipeline programs in this native grammar, not emitted machine-code routines","the private corpus is represented by a synthetic private-labelled fixture; no private or protected corpus path is opened","the exact oracle checks word-level arithmetic identities, not a HOL Light kernel proof of a machine-code routine"]}
```

It confirms the exact-oracle and generated/private separation properties; it is synthetic and is **not** evidence of a new proof capability.

### 3.5 HOL bridge: newly provable vs performance (frozen evidence + prior controlled receipt)

The emission-level comparisons above show T11.138 changed **no** emitted bytes or routes. The delta is in the HOL bridge (`git diff --stat 3446a71c..0a443748`: `src/tools/emit.rs` +136 lines preflight/refusal only, no emitted-byte change; `tools/bridge_fwd_mont.ml` +3,477/-215 lines).

Existing frozen evaluation evidence (this repository's committed receipts, not re-run here):

- `research/receipts/t11_138_frozen_regression_and_carry_lemma.md` at `0a443748`: `dev_real_p384`, `x86.bignum_tomont_real_x86_p384`, `bignum_tomont_real_p521`, and `tomont_p384` are all `===VERDICT=== status=checked ... hyp=0 frees=0 axiom_mask=1,2,3` (tree counters: dev_real 3/3/0/0, p521 2/2/0, tomont_p384 191/128/0/0; x86 attempts=2 final=2 outcome=checked).
- `research/receipts/t11_138_governance_and_baseline_vs_new_experiment.md`: matched 3000 s development `tomont_p384` at baseline `3446a71c` **refused** at the split depth limit (35 outer/34 completions/46 split nodes/max 34 bad atoms, 2,992.2 s, ~4.52 GB sampled group peak); `dev_real_p384` **checked at both** (baseline 4/4/0/0, 176.1 s, 286,796 KB max VmHWM vs new 203.8 s at `aaeec970`; frozen `0a443748` dev_real 3/3/0/0 and 146.8–147.3 s in the T11.138 receipts).
- `research/receipts/t11_138_generalisation_implications.md`: at intermediate frozen `beee73e9`, x86 p384 checked (127.8 s) while p521 **refused** `Failure("fwd_propagate: iteration limit")`; the named missing general inference was an exact rational Farkas contradiction fallback for non-convergent interval propagation (`fwd_propagate_checked` in main), and `0a443748` now checks p521 (140.5 s).

Reading:

- **Newly provable within the matched development budget:** development `tomont_p384` (baseline `3446a71c` refusal -> frozen `0a443748` kernel-checked; also faster 2,392.3 s vs 2,992.2 s and 191/128 tree vs 35/34/46 at baseline), and p521 relative to intermediate `beee73e9` refusal -> `0a443748` checked. The mechanism is general (paired/forced-binary/affine carry inference, big-M implication rows, conditional-select linearisation, mask-pair handling, exact rational fallback in `tools/bridge_fwd_mont.ml`), not a routine-specific patch.
- **Performance/tree improvement only:** `dev_real_p384` is kernel-checked at baseline and frozen; the frozen tree uses 3 outer branches / 3 completions and 146.8–147.3 s vs 4/4 and 176.1 s baseline.
- **Not newly emitted at the production level:** zero of the 898 rows; all 292 emitted answers are byte-identical to baseline; all 606 refusals identical.
- **Missing general capability for the remaining corpus refusal:** the 606 refusals are structural/route gaps in the construction layer (postcondition-equality/whole-body shapes, unsupported arithmetic families such as curve/scalar/mldsa/mlkem, etc.) — not repaired by T11.138 and not a routine-specific fix; the general capability gap is broader decoded-structure/statement-shape recognition and construction, not the bridge proof search.
- **Unmeasured baseline:** `3446a71c` HOL verdicts for `x86.bignum_tomont_real_x86_p384` and `bignum_tomont_real_p521` were not re-run in this session; the baseline worktree has no `.bench` link and lacks built bridge drivers, and rebuilding/running them is the stated blocker. The controlled baseline evidence available is `dev_real_p384` (checked) and `tomont_p384` (refused).

## 4. Changed files and verification

Changed/written in the main working tree (not committed; frozen and baseline worktrees unchanged):

- `TODO.md` — added `T11.138.10/.11/.12`, condensed progress to satisfy the 100 KB limit; `target/debug/todo_lint --root .` and `todo_index` checks below.
- `README.md`, `CHANGELOG.md` — receipt summary appended.
- `research/receipts/t11_138_regression_corpus_and_capability_profile.md` (this receipt).
- `research/receipts/t11_138_regression_corpus_and_profile_measurements/` (612 KB total, largest `results_frozen_898.tsv` 277,687 B < 8 MB): `results_frozen_898.tsv`, `results_baseline_898.tsv`, `summary_counts.txt`, `dev_compare.tsv`, `cft_compare.tsv`, `instruction_corpus_frozen.json`, `kernel_samples_summary.txt`, `cap_frozen_sweep.txt`, `cap_baseline_sweep.txt`, `free_before_kernel_samples.txt`, summaries.
- `research/todo-index.json` / `research/todo-index.md` — regenerated by `target/debug/todo_index --root .`.

Verbatim checks:

```text
$ wc -c TODO.md
99964 TODO.md
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2149559 B) and research/todo-index.md (1288066 B); total=3649 open=2063 done=1586 active=108 open_backlog=1955 archive=1586
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99964 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/todo_index --root . --check
todo_index: OK
```

## 5. Limitations and blockers (honest list)

1. The literal `checked = 898/898` regression condition is **not met**: 898 rows are accounted for at the production-emission level as 292 emitted / 606 refused / 0 errored; 279/279 previously accepted rows are preserved; only 5 rows were freshly kernel-checked. The preregistration for `x86.bignum_tomont_p384` was **not** written; no spend or probe occurred.
2. Full fresh kernel replay of the 279 accepted rows is blocked by per-row HOL compile/link cost (~35.4 s/row, ~2.7 h sequential), the Python ban for the official evaluator and `.bench/xcii34` generator, and the proof-access lock on the xcii34 input prefixes. Reusing committed kernel transcripts is not a fresh frozen-engine replay.
3. Baseline `3446a71c` HOL verdicts for x86 p384/p521 were not re-run (no `.bench` link/built drivers in the baseline worktree; heavy bridge builds not performed). Only the prior controlled baseline evidence for `dev_real_p384` and `tomont_p384` is cited.
4. The 13 unsupported rows that emit are **not** admitted and carry no kernel verdict; no coverage change is claimed.
5. `cross_family_transfer` preregistration check fails on the documented `emit.rs` digest drift (`957f331f…` vs `459646aa…`); the 36-task synthetic arm comparison was not re-run. The 11 committed fixtures were compared directly instead.
6. `HF 0a044d9` is not present in this clone and was not fetched; `3446a71c` is the local pre-T11.138 baseline worktree.
