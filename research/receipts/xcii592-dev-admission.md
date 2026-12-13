# XCII.592 — official evaluator, dependency-closed replay, and ledger admission of four development-exposed closes (+4 coverage)

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `d4e7e34` (not switched; no commit, no push)
- **Deliverable:** take the four XCII.591 checked, **development-exposed** answers
  — `x86.bignum_demont_sm2`, `x86.bignum_mod_sm2_4`, `arm.bignum_optneg_sm2`,
  `x86.bignum_optneg_p25519` — through the full official evidence cycle (binding
  rows → unmodified evaluator → dependency-closed replay → identity audit →
  emission census → bound observations → ledger admission → canonical fold →
  checks → tests), following the XCII.584 p256k1 cycle.
- **Result in one line:** all four are **`OK`** under the unmodified official
  evaluator and **`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`** in the genuine stamped
  session; the ledger is **265 / 898** accepted (**633** unsupported) with every
  accepted row `currently_admissible=yes`.
- **Scope:** +4 coverage, no synthesis claim. All four targets are
  **development-exposed** (disclosed allow-list
  `research/axis-a/disclosed-development-allowlist.json`); no sealed claim is made.

## 0. Resource record

Before any run (`free -g`): **97 GB available** RAM (≥ 3 × 12 G) and 40 GB free
disk. One HOL process at a time. The official evaluator ran the four units with
`num_cores=1` (strictly sequential); each replay was its own chunk, one at a time.
No cap fired. The fold/audit ran under `tools/cap.sh 8G`
(`sampled_group_peak_rss_kb=551640` for the four cargo targets).

## 1. Inputs — the exact adjudicated bytes

Digests re-confirmed from the files fed to the evaluator and to the replay
generator (not hand-typed); `===EXPECTED===` is `sha256(canon(string_of_term goal))`
and equals the VERDICT `conclusion_sha256` in every capture.

| task | object (`sha256`) | query (`sha256`, byte-equal to `.bench/problems.json`) | expected (`===EXPECTED===`) | verdict |
|---|---|---|---|---|
| `x86.bignum_demont_sm2` | `bignum_demont_sm2.o` `0c60e1e6…` | `ae21d099…` | `b15a7907…` | checked, hyp 0, frees 0, mask 1,2,3 |
| `x86.bignum_mod_sm2_4` | `bignum_mod_sm2_4.o` `635ead79…` | `de8570fc…` | `1b88277a…` | checked, hyp 0, frees 0, mask 1,2,3 |
| `arm.bignum_optneg_sm2` | `bignum_optneg_sm2.o` `56aa9931…` | `e08ea7d9…` | `94545c33…` | checked, hyp 0, frees 0, mask 1,2,3 |
| `x86.bignum_optneg_p25519` | `bignum_optneg_p25519.o` `c0cb4f39…` | `536f2d2c…` | `a9e1b64f…` | checked, hyp 0, frees 0, mask 1,2,3 |

Answer bytes (fed to the evaluator and re-asserted by the replay generator):
`cd7e26b0…` / `dfc1956a…` / `be8a6944…` / `57caaac9…` (1969 / 2446 / 2386 / 2690 B).

## 2. Binding rows (append-only)

`research/axis-a/expected-statements.csv` gains four rows (CRLF preserved), each
`.bench/problems.json#<task>.query` with the in-capture `===EXPECTED===` digest;
`research/axis-a/artifact-bindings.csv` gains four rows from `sha256sum` of the
object. Both derived by `.bench/xcii592/append_bindings.py` from the capture log
and workdir manifests — nothing typed.

## 3. Official evaluator (one unmodified run)

From `.bench/s2n-bignum-bench/` (unmodified `combine-answer-and-setup.py`,
`run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`): the four answers
were placed under `work-xcii592/<task>/answer.txt` and evaluated in one
`combine`/`run-answers` invocation with `num_cores=1` (sequential).

```console
$ python3 combine-answer-and-setup.py work-xcii592 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT: syntactic check PASSED
x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT: syntactic check PASSED
x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT: syntactic check PASSED
x86.bignum_optneg_p25519.BIGNUM_OPTNEG_P25519_CORRECT: syntactic check PASSED
eval-20261213_165643
cap.sh: group=305152 rc=0 sampled_group_peak_rss_kb=319356 max_process_vmhwm_kb=196044

$ bash run-answers.sh eval-20261213_165643 1
# four ml_files_<arch>_<base>.ml units, compiled and run one at a time
cap.sh: group=305519 rc=0 sampled_group_peak_rss_kb=782908 max_process_vmhwm_kb=742944
```

| task | judge (`OD -c`) | `run.errlog` | `PROFILE` |
|---|---|---:|---|
| `x86.bignum_demont_sm2` | `O K` | 0 B | `1.729 OK` |
| `x86.bignum_mod_sm2_4` | `O K` | 0 B | `0.475 OK` |
| `arm.bignum_optneg_sm2` | `O K` | 0 B | `0.218 OK` |
| `x86.bignum_optneg_p25519` | `O K` | 0 B | `0.566 OK` |

**Verdict `OK` ×4**, exit `0`, no cap fired. Recorded per target in
`research/receipts/xcii592-official-eval-{demont-sm2,mod-sm2-4,optneg-sm2,optneg-p25519}.{csv,md}`
(frozen `Problem,Verdict` format).

## 4. Dependency-closed replay (one chunk per target, 12G / 3600 s)

See `research/receipts/xcii592-four-dev-replay.md` and the four per-target
`xcii592-*-replay.md`. Summary: `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`,
`REGISTRY 3`, `AXIOMS 3` for all four. The replay ledger grows **261 → 265**
(`xcii592_extension`); every pre-existing row is byte-identical.

## 5. Identity audit refresh

`tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`
(application order: the coverage flip below was applied **before** this refresh,
because the resolver reads `official_accepted` rows from `coverage.csv`):

```console
BASE_ROWS 265
EVENTS_APPLIED 151
REJECTIONS 0
ACCEPTED_TASKS 265
RESOLVED_IDENTITIES 265
MISSING 0
ledger_sha256 353b0c59eb02eb6ba8694492ab5ac2b8335b3fbcfef5276ac5ab5cced3f871ef
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

`engine_sha256` and `kernel_environment_sha256` are unchanged from XCII.584;
`ledger_sha256` moves `fd28ace4… → 353b0c59…` (the four new rows).

## 6. Emission census and bound observations

The debug emitters (`target/debug/emit`, `target/debug/emit_x86`) reproduce the
audited bytes for all four under `--spent --spent-manifest
research/axis-a/disclosed-development-allowlist.json`, so
`tools/emission_census.py` writes four `matches=yes` rows:

```console
wrote research/axis-a/current-emission.csv rows=265
emitter_source_sha256 73faf5b4c9f853c419bdec822c458479347ae8cea038c796e028bea6a05f5118
  x86.bignum_demont_sm2        emitted=cd7e26b0… audit=cd7e26b0… matches=yes
  x86.bignum_mod_sm2_4         emitted=dfc1956a… audit=dfc1956a… matches=yes
  arm.bignum_optneg_sm2        emitted=be8a6944… audit=be8a6944… matches=yes
  x86.bignum_optneg_p25519     emitted=57caaac9… audit=57caaac9… matches=yes
```

The four `bound-observation/v1` records were rebuilt forensically from the
XCII.591 captures with
`tools/bound_observation_from_capture.py … --exposure development-exposed
--exposure-record research/axis-a/disclosed-development-allowlist.json
--record-name bound-observation.json --also-observation-json`; each reports
`audit_identity_same True`.

## 7. Provenance — measured

`python3 .bench/verify-xcii65/measure.py <answer.fed> <upstream proof>`:

| task | body | token_lcs | lcs_coverage | class |
|---|---:|---:|---:|---|
| `x86.bignum_demont_sm2` | 231 | 212 | 0.917749 | `mixed` |
| `x86.bignum_mod_sm2_4` | 256 | 190 | 0.742188 | `structural` |
| `arm.bignum_optneg_sm2` | 255 | 254 | 0.996078 | `ported` |
| `x86.bignum_optneg_p25519` | 297 | 296 | 0.996633 | `ported` |

`classify_coverage` maps these to `mixed`/`structural`/`ported`/`ported`. The
XCII.22 provenance audit gains four rows (261 → 265, byte-preserving for the
261 prior tasks) by `.bench/xcii592/append_provenance.py`.

## 8. Ledger and tooling

### 8.1 `coverage.csv`

```diff
-"x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT","x86","demont","sm2","unsupported","","",""
+"x86.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT","x86","demont","sm2","official_accepted","solver-free","mixed","generated:research/receipts/xcii591-disclosed-dev.md"
-"x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT","x86","mod","sm2_4","unsupported","","",""
+"x86.bignum_mod_sm2_4.BIGNUM_MOD_SM2_4_CORRECT","x86","mod","sm2_4","official_accepted","solver-free","structural","generated:research/receipts/xcii591-disclosed-dev.md"
-"arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT","arm","optneg","sm2","unsupported","","",""
+"arm.bignum_optneg_sm2.BIGNUM_OPTNEG_SM2_CORRECT","arm","optneg","sm2","official_accepted","solver-free","ported","generated:research/receipts/xcii591-disclosed-dev.md"
-"x86.bignum_optneg_p25519.BIGNUM_OPTNEG_P25519_CORRECT","x86","optneg","p25519","unsupported","","",""
+"x86.bignum_optneg_p25519.BIGNUM_OPTNEG_P25519_CORRECT","x86","optneg","p25519","official_accepted","solver-free","ported","generated:research/receipts/xcii591-disclosed-dev.md"
```

`solver = solver-free` — measured: 0 occurrences of
`CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` in each answer.
`construction = generated:research/receipts/xcii591-disclosed-dev.md` — the
XCII.591 disclosed-development emission (generated, not transplanted).

### 8.2 Tools and tests (population constants)

- `tools/evidence_dimensions.py`: four lines added to `VERDICT_RECEIPTS`
  (`xcii592-official-eval-{demont-sm2,mod-sm2-4,optneg-sm2,optneg-p25519}.csv`).
- `tools/dependency_closure.py`: `ACCEPTED_ROWS = 261 → 265` (+ the mirrored `/261`
  and `261 accepted rows` prose).
- `tests/axis_a_ledger.rs`: verdict-receipt list gains the four xcii592 CSVs;
  `ledger_ok`/`csv_ok`/summary accepted `261 → 265`; solver-free set gains the four
  (`free + assisted = 265`); measured provenance `structural 118 → 119`,
  `ported 75 → 77`, `mixed 67 → 68` (population `260 → 264`); construction
  `generated 216 → 220` (census `260 → 264`); generated text-structural headline
  `117 → 118`.
- `tests/xcii218_sealed_targets.rs`: retrospective official set `261 → 265`.
- `tests/evidence_lifecycle.rs`: `independently_constructed unknown 216 → 220`,
  `currently_reproducible yes=215 → yes=219`, `currently_admissible yes=260 → yes=264`,
  observation denominator `228/261 → 232/265`.
- `tests/test_dependency_closure.py`: `261 × 17 → 265 × 17`, `evidence_record_complete
  x/261 → x/265`, `fully_complete + gap_tasks = 265`; gap records `246`, gap rows
  `33`, permanent `231`, policy `15`, certificate gaps `15` all unchanged (the four
  new rows are complete — no positive gap).

### 8.3 `coverage-summary.json` — regenerated from `coverage.csv`

Written by `.bench/xcii592/gen_summary.py` (derived, never typed; `indent=2`):

```json
{
 "total": 898, "arm": 463, "x86": 435,
 "official_accepted": 265, "official_failure": 0, "superseded": 0, "unsupported": 633,
 "by_arch": {"arm": {"accepted": 125, "unsupported": 338},
             "x86": {"accepted": 140, "unsupported": 295}},
 "provenance": {"structural": 120, "ported": 77, "mixed": 68},
 "construction": {"generated": 221, "transplanted": 44}
}
```

The `source` prose gains the four XCII.592 CSV clauses.

## 9. Canonical fold and checks

### 9.1 Canonical fold (`--bound-observations`)

```console
$ tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
wrote research/axis-a/evidence-dimensions.csv
wrote research/axis-a/evidence-keys.csv
rows 265
observation_denominator 232 admitted, 33 refused, of 265 (benchmark 232/265, extra 0/0)
current_emission_rows 265
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=265 no=0 unknown=0
valid_proof: yes=265 no=0 unknown=0
currently_reproducible: yes=219 no=46 unknown=0
dependency_closed: yes=265 no=0 unknown=0
artifact_bound: yes=265 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=220
statement_bound: yes=265 no=0 unknown=0
revoked: yes=0 no=265 unknown=0
currently_admissible: yes=265 no=0 unknown=0
evidence_key: available=232 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=265 type=ordered-log
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=232 unavailable=0 current_artifact_superseded=31
bindings: statement=265/265 executable=265/265 certificate=250/265 semantics=265/265 dependencies=265/265 target_manifest=265/265 kernel=232/265 engine=232/265 configuration=232/265 ledger=265/265 observation=265/265 transcript=232/265 verdict=265/265
```

`rows 265` and every accepted row `currently_admissible=yes` (yes=265 no=0
unknown=0) satisfy the acceptance bar. The four new observations are used
(`bound_observations: used=232 unavailable=0`), so all four new rows are fully
complete (no gap).

### 9.2 `--check-dimensions`

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 265
dimensions_checked 2385
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

`rc=0`: the 265-row table adds no dimension regression. (The `--historical-audit`
regeneration, which the `evidence_lifecycle` test checks, reports the single
documented `x86.bignum_madd` negative and `policy_regressions 0`.)

## 10. Completeness (`tools/dependency_closure.py --audit`)

```console
rows 265
components 17
evidence_record_complete 232/265
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

The gap profile is unchanged from the XCII.584 reconciliation except the
denominator (the four new rows are complete; the 33 refused captures are
unchanged).

## 11. Tests — verbatim

```console
$ tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets
running 2 tests   -> ok. 2 passed; 0 failed      (admissibility_guard)
running 7 tests   -> ok. 7 passed; 0 failed      (axis_a_ledger)
running 25 tests  -> ok. 25 passed; 0 failed     (evidence_lifecycle)
running 5 tests   -> ok. 5 passed; 0 failed      (xcii218_sealed_targets)
cap.sh: group=319711 rc=0 sampled_group_peak_rss_kb=551640 max_process_vmhwm_kb=245260
```

```console
$ python3 -m unittest tests.test_dependency_closure
..........
Ran 10 tests in 0.914s
OK
```

Additionally `cargo test --test xcii30_identity` (reads the audit and replay
ledger) passes: 2 passed.

## 12. Public count (derived from the regenerated summary)

- **265 / 898 accepted** (ARM 125 / 463; x86 140 / 435), **0 failures**,
  **0 superseded**, **633 unsupported**.
- Provenance **120 structural / 77 ported / 68 mixed**; construction **221
  generated / 44 transplanted**; solver **196 solver-free / 69 solver-assisted**
  (last from `coverage.csv`).
- Generated text-structural headline: **118 / 898** (120 measured structural minus
  the one disclosed staged-proof port `arm.bignum_mul_4_8` and the sealed x86
  `bignum_madd`, outside the generated census).

## 13. Exposure disclosure

All four targets are **development-exposed** (`exposure =
development-exposed` in each bound observation; identity
`sealed-capture-adjudication/dev-exposed`). XCII.591 disclosed these benchmark rows
for a development-only re-emission and capture; this cycle evaluates that
emission against the frozen benchmark and replays it in the genuine session. It
is **not** a sealed evaluation and makes no sealed claim. The four answers are
**generated** closes (`construction = generated:…`), solver-free, with the
measured textual provenance above.

## 14. What was touched

See `git status --short` in the final report. `src/`, `TODO.md`,
`research/sealed/**`, `.bench/s2n-bignum/**`, `.bench/ml_files/**` were not
touched; no human proof was opened; no commit, branch switch, or tag was created.

## Appendix — exact command lines

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g
python3 .bench/xcii592/append_bindings.py

# official evaluator (one run, num_cores=1)
cd .bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii592 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_165643 1
cd /mnt/1tb_kingston/Tekmerion
python3 .bench/xcii592/write_eval_receipts.py

# dependency-closed replay (one chunk per target, one at a time)
python3 .bench/xcii592/gen_x592.py
bash .bench/xcii34/run_chunk.sh x592demontsm2   x86 3600 X592_t_000
bash .bench/xcii34/run_chunk.sh x592modsm24    x86 3600 X592_t_001
bash .bench/xcii34/run_chunk.sh x592optnegsm2  arm 3600 X592_t_002
bash .bench/xcii34/run_chunk.sh x592optnegp25519 x86 3600 X592_t_003
python3 .bench/xcii592/append_replay.py
python3 .bench/xcii592/write_replay_receipts.py

# ledger, audit, census, observations, fold
python3 .bench/xcii592/flip_coverage.py
python3 .bench/xcii592/gen_summary.py
python3 .bench/xcii592/append_provenance.py
python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
python3 tools/emission_census.py --task <4 tasks> --spent-manifest research/axis-a/disclosed-development-allowlist.json
python3 tools/bound_observation_from_capture.py <args per target>
tools/cap.sh 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
python3 tools/dependency_closure.py --audit

# tests
tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets
python3 -m unittest tests.test_dependency_closure
```
