# XCII.593 — kernel check of the remaining XCII.591 emitters, and admission of the one that closes (+1 coverage)

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `9923a75` (not switched; no commit, no push, no tag)
- **Deliverable:** re-emit the remaining 11 XCII.591 `outcome=emitted` rows at
  HEAD from the current **release** emitter, pass `--spent --spent-manifest
  research/axis-a/disclosed-development-allow-list.json`, kernel-check each
  **once** through `tools/sealed_capture.sh`, and integrate any target that
  returns `status=checked` with `hyp=0`/`frees=0`/mask `1,2,3`.
- **Result in one line:** **1 of 11 closes** — `x86.bignum_optneg_sm2`
  (`status=checked`, `hyp=0`, `frees=0`, mask `1,2,3`) — and is admitted through
  the full cycle; the other ten refuse structurally (seven compile failures, two
  `ACCEPT_TAC` exceptions, one `NO_TAC`). Coverage is **266 / 898 (29.62%)**.
- **Scope:** +1 coverage, no synthesis claim. Every target is
  **development-exposed** (disclosed allow-list `research/axis-a/disclosed-development-allowlist.json`);
  no sealed claim is made.

## 0. Resource record

Before the captures (`free -g`): **95 GB available** RAM (well above 3 × the 3 G
capture cap), 75 GB free, and 40 GB free disk. Each capture ran in its own
`tools/cap.sh --timeout 900 3G` process group, one process at a time, `-j1`. The
official evaluator and the replay each ran as its own chunk under `12G`. No cap
fired. The largest observed capture group peak was `307152` KB
(`x86.bignum_optneg_sm2`).

## 1. Population and re-emission (release emitter, HEAD)

The population is the 15 `outcome=emitted` rows of
`research/experiments/xcii591/emission-census.csv`, minus the four integrated by
XCII.592 (`x86.bignum_demont_sm2`, `x86.bignum_mod_sm2_4`,
`arm.bignum_optneg_sm2`, `x86.bignum_optneg_p25519`): **11 targets**.

Each answer was regenerated with the current release binaries
`target/release/emit` / `target/release/emit_x86` at HEAD (not copied from the
XCII.591 debug run), with `--spent --spent-manifest
research/axis-a/disclosed-development-allowlist.json`, from a freshly
materialised `.bench/problems.json` query (asserted byte-equal to the XCII.591
query) and the XCII.591 object path. Emitter digests:

```
a2b43fa5e2b04a56cff46f2974ffa1230bebce5ae6de61806279592c812aaedf  target/release/emit
7fbbeb007b950bf4828a1d49473201c4ca3c3b15bc0acea566128139a7147679  target/release/emit_x86
```

**All 11 emitted** (`rc=0`) and **every answer is byte-identical to XCII.591**
(`same_as_xcii591 = true`), so the census digests are unchanged. The measured
batch peak was `sampled_group_peak_rss_kb=324432`. Census:
`research/experiments/xcii593/emission-census.csv`
(sha256 `f473200051bb43c2e9a7bae23b8dccceb28875301c81510b0d2448dc8e7a9468`);
scratch `.bench/xcii593/emission.json` (sha256 `9821b26c…`).

## 2. Kernel check (one capture per target, no retry)

Each capture: `tools/sealed_capture.sh` under `tools/cap.sh --timeout 900 3G`,
absolute `--workdir` `.bench/xcii593/workdirs/<task>`, matching `--exec-ctor`
(`ARM_MK_EXEC_RULE` for ARM, `X86_MK_CORE_EXEC_RULE` for x86), `--cap 3G
--timeout 900`, one process. The scratch sealed manifest
`.bench/xcii593/capture-manifest.json` (sha256 `2d34ee5b…`) supplies the object
and query digests and lets the capture derive the conclusion digest in-process.
No target was retried.

| # | task | emitted | kernel result | exact residual | cap peak (KB) |
|---:|---|---|---|---|---:|
| 1 | `arm.bignum_mod_m25519` | yes | refused (compile) | `File "sealed.ml", line 1020, characters 2-6: Parse error: [expr] expected after 'THEN' (in [expr])` | 19196 |
| 2 | `arm.bignum_mod_m25519_4` | yes | refused (compile) | `line 1024: Error: Unbound value m_25519` (`Hint: Did you mean p_25519?`) | 19184 |
| 3 | `arm.bignum_mod_n256k1_4` | yes | refused (compile) | `line 1024: Error: Unbound value n_256k1` (`Hint: Did you mean p_256k1?`) | 13356 |
| 4 | `arm.bignum_mod_nsm2_4` | yes | refused (compile) | `line 1024: Error: Unbound value n_sm2` (`Hint: Did you mean p_sm2?`) | 19264 |
| 5 | `arm.bignum_sqr_p25519` | yes | refused (tactic) | `===TACTIC EXCEPTION=== Failure("ACCEPT_TAC")`, `1 subgoal (1 total)` | 226592 |
| 6 | `arm.bignum_sqr_p256k1` | yes | refused (tactic) | `===TACTIC EXCEPTION=== Failure("ACCEPT_TAC")`, `1 subgoal (1 total)` | 226428 |
| 7 | `x86.bignum_demont_p256k1` | yes | refused (tactic) | `===TACTIC EXCEPTION=== Failure("NO_TAC")`, `1 subgoal (1 total)` | 305584 |
| 8 | `x86.bignum_mod_m25519_4` | yes | refused (compile) | `line 295: Error: Unbound value m_25519` (`Hint: Did you mean p_25519?`) | 13288 |
| 9 | `x86.bignum_mod_n256k1_4` | yes | refused (compile) | `line 295: Error: Unbound value n_256k1` (`Hint: Did you mean p_256k1?`) | 19196 |
| 10 | `x86.bignum_mod_nsm2_4` | yes | refused (compile) | `line 295: Error: Unbound value n_sm2` (`Hint: Did you mean p_sm2?`) | 19160 |
| 11 | `x86.bignum_optneg_sm2` | yes | **checked** | `===VERDICT=== status=checked theorem=BIGNUM_OPTNEG_SM2_CORRECT conclusion_sha256=2da71a3ab3486efc8030ffa14a3044408ab926e6465a218fa812fb0f247006e6 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=c4f9f68ce449e2e0f73f7d00e2c62cbce225f7a54a52479ee4e9780e2f622256` | 307152 |

**Checked: 1 / 11.** The ten refusals fall into three structural classes:

- **Seven compile failures.** The `mod` answers reference the modulus symbol the
  task actually reduces by (`m_25519`, `n_256k1`, `n_sm2`), which the sealed
  prelude (`x25_defs.ml`) does not define — it supplies only the field primes
  `p_*`. This is a genuine dependency-closure gap for those emitted answers, not
  a policy block. `arm.mod_m25519` fails earlier, on a dangling `THEN` in the
  emitted answer (the same emitter defect XCII.591 recorded).
- **Two `ACCEPT_TAC` exceptions** (`arm.sqr_p25519`, `arm.sqr_p256k1`): the
  emitted square route leaves the top-level goal open.
- **One `NO_TAC` exception** (`x86.demont_p256k1`): the emitted tactic does not
  apply.

None was retried. Nine of these ten were not sampled by XCII.591; three of the
four XCII.591 refusals reproduce identically.

## 3. Admission of the one close — `x86.bignum_optneg_sm2`

Exposure: **development-exposed**; this is not a sealed evaluation.

### 3.1 Binding rows (append-only)

`research/axis-a/expected-statements.csv` and
`research/axis-a/artifact-bindings.csv` each gained one CRLF row, derived from
the capture and workdir (nothing typed):

| field | value |
|---|---|
| query | `.bench/xcii593/queries/x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT.txt` sha256 `5f950729e209458abc7a86e843b3a2f5ad9e4f2b884ed1b148228773a8cec171` |
| object | `.bench/s2n-bignum/x86/sm2/bignum_optneg_sm2.o` sha256 `c4f9f68ce449e2e0f73f7d00e2c62cbce225f7a54a52479ee4e9780e2f622256` |
| expected (`===EXPECTED===` = verdict `conclusion_sha256`) | `2da71a3ab3486efc8030ffa14a3044408ab926e6465a218fa812fb0f247006e6` |
| answer | `.bench/xcii593/answers/…` sha256 `7263155c835c6bf638d1c4b3847b6a7be1ae0b6c3e24859025abe95cddc2f491` (2668 B) |

### 3.2 Official evaluator (one unmodified run)

From the unmodified `.bench/s2n-bignum-bench/`, the answer was placed at
`work-xcii593/<task>/answer.txt` and evaluated with `num_cores=1`:

```console
$ tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii593 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT: syntactic check PASSED
eval-20261213_171546
cap.sh: group=347256 rc=0 sampled_group_peak_rss_kb=273560 max_process_vmhwm_kb=182744

$ tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_171546 1
…/ml_files_x86_bignum_optneg_sm2.ml: Compiling
    * HOL-Light syntax in effect *
…/ml_files_x86_bignum_optneg_sm2.ml: Running
cap.sh: group=347384 rc=0 sampled_group_peak_rss_kb=758892 max_process_vmhwm_kb=742352
```

Verdict `OK` (`OD -c` = `O K`), `run.errlog` 0 bytes,
`PROFILE x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0.558 OK`, exit `0`.
Recorded in `research/receipts/xcii593-official-eval-optneg-sm2.{csv,md}`.

### 3.3 Dependency-closed replay (one chunk, 12G / 3600 s)

`bash .bench/xcii34/run_chunk.sh x593optnegsm2 x86 3600 X593_t_000` (the
adjudicated answer inserted verbatim as `x593_tac`, digest-gated; the cheated
`ml_files` corpus never loaded):

```text
X58_TASK x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0
X58_NFREES x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 0
X58_REGISTRY x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 3
X58_AXIOMS x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT 3
```

Task-local wall `0.572376 s`;
`cap.sh: group=349927 rc=0 sampled_group_peak_rss_kb=307112 max_process_vmhwm_kb=307112`.
The replay ledger grows **265 → 266** (`xcii593_extension`); every pre-existing
row is byte-identical. Per-target receipt:
`research/receipts/xcii593-optneg-sm2-replay.md`.

### 3.4 Identity audit refresh

`python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`
(applied after the coverage flip, because the resolver reads `official_accepted`
rows from `coverage.csv`):

```console
BASE_ROWS 266
EVENTS_APPLIED 152
REJECTIONS 0
ACCEPTED_TASKS 266
RESOLVED_IDENTITIES 266
MISSING 0
ledger_sha256 5a0250728f6445b4d624de532bff0045f3275cec468086456ef43209c42bb22d
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

### 3.5 Emission census and bound observation

`tools/emission_census.py --task x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT
--spent-manifest research/axis-a/disclosed-development-allowlist.json`:

```console
wrote research/axis-a/current-emission.csv rows=266
compiler_revision 9923a756646ff94cf9533d0d49a425f908cd76d4
emitter_source_sha256 73faf5b4c9f853c419bdec822c458479347ae8cea038c796e028bea6a05f5118
  x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT emitted=7263155c… audit=7263155c… matches=yes emitter=ac7065b5…
```

The `bound-observation/v1` record was rebuilt by
`tools/bound_observation_from_capture.py` from the XCII.593 capture with
`--exposure development-exposed --exposure-record
research/axis-a/disclosed-development-allowlist.json --record-name
bound-observation.json --also-observation-json`; it reports
`audit_identity_same True` (`K_observation e41149a1…`). Directory:
`research/axis-a/observations/x86__bignum_optneg_sm2__BIGNUM_OPTNEG_SM2_CORRECT/`.

### 3.6 Provenance — measured

`python3 .bench/verify-xcii65/measure.py <answer.fed> <upstream proof>`:
body 297, `token_lcs` 296, `lcs_coverage 0.996633` → class **`ported`**.
`research/receipts/xcii22-provenance-audit.json` grows 265 → 266 tasks
(byte-preserving for the prior 265; after sha256 `1352f846…`).

### 3.7 Ledger and summary

```diff
-"x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT","x86","optneg","sm2","unsupported","","",""
+"x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT","x86","optneg","sm2","official_accepted","solver-free","ported","generated:research/receipts/xcii591-disclosed-dev.md"
```

`solver = solver-free` — 0 occurrences of
`CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` in the answer.
`construction = generated:…` (the XCII.591 disclosed emission; the answer is
byte-identical at HEAD).

`coverage-summary.json` regenerated from the ledger
(sha256 `f0e8789d…`):

```json
{
 "total": 898, "arm": 463, "x86": 435,
 "official_accepted": 266, "official_failure": 0, "superseded": 0, "unsupported": 632,
 "by_arch": {"arm": {"accepted": 125, "unsupported": 338},
             "x86": {"accepted": 141, "unsupported": 294}},
 "provenance": {"structural": 120, "ported": 78, "mixed": 68},
 "construction": {"generated": 222, "transplanted": 44}
}
```

### 3.8 Canonical fold, dimension check, completeness

```console
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
rows 266
observation_denominator 233 admitted, 33 refused, of 266 (benchmark 233/266, extra 0/0)
current_emission_rows 266
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=266 no=0 unknown=0
valid_proof: yes=266 no=0 unknown=0
currently_reproducible: yes=220 no=46 unknown=0
dependency_closed: yes=266 no=0 unknown=0
artifact_bound: yes=266 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=221
statement_bound: yes=266 no=0 unknown=0
revoked: yes=0 no=266 unknown=0
currently_admissible: yes=266 no=0 unknown=0
evidence_key: available=233 unavailable=33
bound_observations: used=233 unavailable=0 current_artifact_superseded=31
bindings: statement=266/266 executable=266/266 certificate=251/266 semantics=266/266 dependencies=266/266 target_manifest=266/266 kernel=233/266 engine=233/266 configuration=233/266 ledger=266/266 observation=266/266 transcript=233/266 verdict=266/266
freeze_authenticity: no
```

`freeze_authenticity: no` is **pre-existing and unchanged**: the frozen release
digests (`9416aa43…` / `75bd01f2…`) differ from the tracked release binaries
(`a2b43fa5…` / `7fbbeb00…`), as recorded in XCII.523/XCII.566/XCII.567. The
no-op release build (`cargo build --release` finished in 0.00 s) left the
binaries unchanged, so this cycle introduces no new freeze drift. No cap fired.

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 266
dimensions_checked 2394
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0

$ python3 tools/dependency_closure.py --audit
rows 266
components 17
evidence_record_complete 233/266
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

The gap profile is unchanged (the new row is complete: 0 gap rows).

## 4. Tests — verbatim

```console
$ tools/cap.sh --timeout 2400 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets
admissibility_guard     2 passed; 0 failed
axis_a_ledger           7 passed; 0 failed
evidence_lifecycle     25 passed; 0 failed
xcii218_sealed_targets  5 passed; 0 failed
cap.sh: group=353042 rc=0 sampled_group_peak_rss_kb=463968 max_process_vmhwm_kb=244084

$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test xcii30_identity
2 passed; 0 failed

$ python3 -m unittest tests.test_dependency_closure
..........
Ran 10 tests in 0.918s
OK
```

All **41** Rust tests and **10** Python tests pass.

## 5. Coverage count

- **266 / 898 accepted** (ARM 125 / 463; x86 141 / 435), **0 failures**,
  **0 superseded**, **632 unsupported**; **29.62%**.
- Provenance **120 structural / 78 ported / 68 mixed**; construction **222
  generated / 44 transplanted**; solver **197 solver-free / 69 solver-assisted**.
- Generated text-structural headline unchanged at **118 / 898**.

## 6. Exposure disclosure

All 11 targets are **development-exposed** (`exposure = development-exposed`;
identity `sealed-capture-adjudication/dev-exposed`). XCII.591 disclosed these
benchmark rows for a development-only re-emission and capture; this cycle
re-emits them at HEAD and evaluates the one that closes against the frozen
benchmark and in the genuine stamped session. It is **not** a sealed evaluation
and makes no sealed claim. The admitted answer is a **generated**,
solver-free close (`construction = generated:…`), `ported` by the measured
textual overlap.

## 7. What was touched and reproduction

Touched: `README.md`; `research/axis-a/{artifact-bindings,coverage-summary,
coverage,current-emission,evidence-dimensions,evidence-keys,
evidence-record-completeness.{csv,json,md},expected-statements}`;
`research/axis-a/observations/x86__bignum_optneg_sm2__…/`;
`research/receipts/{xcii22-provenance-audit,xcii25-dependency-closed-replay,
xcii329-accepted-identity-audit}`, `xcii593-*`;
`research/experiments/xcii593/`; `tests/{axis_a_ledger,evidence_lifecycle,
xcii218_sealed_targets}.rs`, `tests/test_dependency_closure.py`;
`tools/{evidence_dimensions,dependency_closure}.py`. `.bench/xcii593/**` is
git-ignored scratch. `src/`, `TODO.md`, `research/sealed/**`,
`.bench/s2n-bignum/**` and `.bench/ml_files/**` were **not touched**; no human
proof was opened; no commit, branch switch, or tag was created.

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g
tools/cap.sh --timeout 1800 8G -- python3 .bench/xcii593/run_emission.py
tools/cap.sh --timeout 9000 8G -- python3 .bench/xcii593/run_capture.py
python3 .bench/xcii593/append_bindings.py
# official evaluator (one run, num_cores=1)
cd .bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii593 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_171546 1
cd /mnt/1tb_kingston/Tekmerion
python3 .bench/xcii593/write_eval_receipts.py
bash .bench/xcii34/run_chunk.sh x593optnegsm2 x86 3600 X593_t_000
python3 .bench/xcii593/append_replay.py
python3 .bench/xcii593/write_replay_receipts.py
python3 .bench/xcii593/flip_coverage.py
python3 .bench/xcii593/gen_summary.py
python3 .bench/xcii593/append_provenance.py
python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
python3 tools/emission_census.py --task x86.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT --spent-manifest research/axis-a/disclosed-development-allowlist.json
python3 tools/bound_observation_from_capture.py …   # see §3.5
tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
python3 tools/dependency_closure.py --audit
tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets
python3 -m unittest tests.test_dependency_closure
```
