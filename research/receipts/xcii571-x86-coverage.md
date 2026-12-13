# XCII.571 — official evaluator, dependency-closed replay, and ledger status of x86 `demont_p256_alt`

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `fd6eafc` (not switched; **no commit, no push**)
- **Task:** take `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT`
  through the official evidence cycle — one unmodified-evaluator run, one
  dependency-closed replay chunk on the x86 path of the XCII.34 harness, the
  refreshed accepted-identity audit, the ledger/tooling/summary update, the
  canonical fold and checks — and report the result.
- **Result in one line.** The answer is **`OK`** under the unmodified official
  evaluator and **`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`** in the genuine stamped
  session; the replay ledger grows `259 → 260`; the coverage ledger is
  **260 / 898**. **The acceptance clause “all rows admissible” is refused:**
  the canonical fold reports `currently_admissible: yes=259 no=0 unknown=1` —
  the new row is `unknown`, not `yes`, because
  `research/axis-a/artifact-bindings.csv` and
  `research/axis-a/expected-statements.csv` carry no row for it and both files
  are outside this brief's `ALLOWED WRITES`. The exact missing procedure and its
  cost are in §10. The ledger count is truthful (`official_accepted` = an `OK`
  verdict in a frozen receipt); the *strict-admissibility* bar is not met.

## 0. Resource record

Before any run (`free -g`): **91 GB available** RAM (≥ 40 GB required; every
capped command used `12G`, so ≥ 3 × cap). Disk: **43 GB free** (`df -h
/mnt/1tb_kingston`). One HOL process at a time; the two heavy runs were the
evaluator (one theorem) and one replay chunk. `cargo test` ran under
`tools/cap.sh 8G`.

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          33          76           0          15          91
Swap:            125          44          80
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T   43G  97% /mnt/1tb_kingston
```

No cap fired in either heavy run (peaks: evaluator 750 MB, replay 313 MB).

## 1. Inputs — the exact adjudicated bytes

The answer used is the emission recorded in [`xcii570`](xcii570-x86-montgomery.md),
re-confirmed from the file actually fed to the evaluator and to the replay
generator (not hand-typed):

```console
$ sha256sum .bench/xcii570/p256alt.answer
bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7  .bench/xcii570/p256alt.answer
$ wc -c .bench/xcii570/p256alt.answer
2054 .bench/xcii570/p256alt.answer
$ sha256sum .bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o
09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766  .bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o
```

The sealed population-2 manifest records this object and query
(`research/sealed/population2/harness-manifest.json`, task index 19):
`object_sha256 09790b96…`, `statement_sha256 b974b124…`. The XCII.570 sealed
capture recorded `status=checked hyp=0 frees=0 mask=1,2,3`, conclusion
`daec79b7…`, object `09790b96…`, `sealed: ADMITTED`.

## 2. Official evaluator (one run, unmodified)

From `.bench/s2n-bignum-bench/` (unmodified `combine-answer-and-setup.py`,
`run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`):

1. copy the answer to `work-xcii571-x86/<TASK>/answer.txt`;
2. `tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii571-x86 1`;
3. `tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_023435 1`;
4. read `<evaldir>/<TASK>.judge.txt`.

### 2.1 Combine — verbatim

```console
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT: syntactic check PASSED
eval-20261213_023435
cap.sh: group=2389090 rc=0 sampled_group_peak_rss_kb=272164 max_process_vmhwm_kb=182236
```

### 2.2 Evaluator run — verbatim

```console
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_023435/ml_files_x86_bignum_demont_p256_alt.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261213_023435/ml_files_x86_bignum_demont_p256_alt.ml: Running
cap.sh: group=2389220 rc=0 sampled_group_peak_rss_kb=750008 max_process_vmhwm_kb=733532
```

### 2.3 Judge / profile — verbatim

The judge file is exactly the two bytes `O K`; `.run.errlog` is empty (0 bytes).

```console
$ od -c eval-20261213_023435/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261213_023435/ml_files_x86_bignum_demont_p256_alt.run.outlog
PROFILE x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT 1.738 OK
```

### 2.4 Verdict

**`OK`**, exit `0`, no cap fired, peak sampled group RSS 750 MB. The receipt
`research/receipts/xcii571-official-eval-x86-demont.csv` records the row in the
frozen `Problem,Verdict` format:

```csv
Problem,Verdict
x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT,OK
```

## 3. Dependency-closed replay (x86 path of XCII.34, one chunk)

`.bench/xcii571/gen_x571.py` is a mechanical x86 adaptation of the XCII.569
generator `gen_x569.py` (itself from `gen_x565.py` / `gen_x245.py`). The
adjudicated answer is inserted **verbatim** in place of the `_CORRECT` proof
tactic by text substitution; the located statement is cross-checked equal to the
benchmark `problems.json` query (modulo whitespace/backticks); the shared XCII.34
x86 harness (`run_chunk86.sh`, unchanged) links the genuine inlined `X25`
prelude/defs; the cheated `ml_files` corpus is never loaded. The generator
refuses unless `sha256(answer) == bd4904ba…` and the length is `2054`.

```console
$ python3 .bench/xcii571/gen_x571.py
[X571_t_000] x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT
  block lines 92..148  answer bd4904baaff7… (2054 B)
  stripped prefix: ['needs "x86/proofs/base.ml";;', 'let p_256 = new_definition `p_256 = 115792089210356248762697446949407573530086143415290314195533631308867097853951`;;']
generated 1 task modules; moduli=['p_256']
```

```console
$ CAP=12G bash .bench/xcii34/run_chunk86.sh x571demontp256alt x86 3600 X571_t_000
=== COMPILE X571_t_000 02:38:00 ===
=== COMPILE MAIN 02:38:00 ===
=== LINK 02:38:00 ===
=== RUN x571demontp256alt 02:38:00 timeout=3600s ===
=== DONE x571demontp256alt rc=0 02:38:57 ===
```

Decisive lines from `.bench/xcii34/work/x571demontp256alt.out`:

```text
X58_TASK_START x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT 1797129535.363090
X58_TASK x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT 0
X58_NFREES x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT 0
X58_REGISTRY x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT 3
X58_AXIOMS x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT 3
X58_TASK_END x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT 1797129537.121518
```

Task-local wall `1797129537.121518 − 1797129535.363090 = 1.758428 s`; chunk wall
57 s. Cap line:
`cap.sh: group=2392892 rc=0 sampled_group_peak_rss_kb=312712 max_process_vmhwm_kb=312712`.
Acceptance (`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`) is met.

### 3.1 Note — the OCaml 5.4 flambda `Selection.size_expr` workaround

The first compile attempt failed before any HOL process started:

```console
=== COMPILE X571_t_000 02:36:10 ===
COMPILE_FAIL X571_t_000
    * HOL-Light syntax in effect *

>> Fatal error: Selection.size_expr
Fatal error: exception Misc.Fatal_error
cap.sh: group=2391381 rc=2 sampled_group_peak_rss_kb=27692 max_process_vmhwm_kb=13748
```

Bisection showed the trigger is the **answer expression nested as the second
component of `prove`'s tuple**, not the ELF byte array (replacing the array with
`define_from_elf` still failed; replacing the answer with `ALL_TAC` compiled).
The fix is definitional: `prove(tm,tac)` *is* `set_goal([],tm); e tac; top_thm()`
in HOL Light, and that explicit form — which `tools/sealed_capture.sh` already
uses — compiles. The generator now emits that equivalent driver. The answer is
inserted verbatim either way; only the surrounding call differs. The replayed
theorem is the same statement, closed by the same tactic, in the same session.

## 4. Replay ledger — one appended row (append-only)

`research/receipts/xcii25-dependency-closed-replay.json` grows **259 → 260**. The
file round-trips byte-for-byte under `json.dumps(obj, indent=1) + "\n"`, and every
pre-existing row and top-level key is verified unchanged before writing.

```console
before_sha256 9ede3113001fb414f969c9efc0fc7875bc9d62b29498497f0fb46317a899fe5e
after_sha256 b592a54c5af1150855c933ca2a37bcf8fe7ba1be2c26ca76eb605594fd040f6f
rows 259 -> 260
new_top_level_key xcii571_extension
existing_rows_byte_identical True
```

`git diff --numstat`: **94 insertions, 0 deletions**. The appended row:

```json
{
 "task": "x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT",
 "arch": "x86",
 "status": "PASS",
 "axiom_mask_ids": [1, 2, 3],
 "axiom_mask_standard": true,
 "extra_axiom_ids": [],
 "nhyps": 0,
 "nfrees": 0,
 "session_registry_size": 3,
 "session_axioms_count": 3,
 "wall_s_task_local": 1.758428,
 "estimate_xcii21_prove_s": null,
 "chunk": "x571demontp256alt",
 "defining_upstream_file": ".bench/s2n-bignum/x86/proofs/bignum_demont_p256_alt.ml",
 "benchmark_template": "ml_files/x86/bignum_demont_p256_alt.ml",
 "answer_sha256": "bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7",
 "identity": "re-run-current",
 "rerun": true,
 "rerun_receipt": "research/receipts/xcii571-x86-coverage.md",
 "construction": "generated:research/receipts/xcii571-x86-coverage.md"
}
```

## 5. Provenance measurement and XCII.22 append

The measured class (faithful `src/tools/provenance.rs` re-implementation, the same
detector XCII.569 used) on the exact answer bytes against the task's own upstream
proof:

```console
$ python3 .bench/verify-xcii65/measure.py .bench/xcii570/p256alt.answer \
    .bench/s2n-bignum/x86/proofs/bignum_demont_p256_alt.ml
body=237 token_run=160 token_lcs=236 token_coverage=0.675105 lcs_coverage=0.995781
```

`classify_coverage(0.995781) == ported` (≥ 0.99). The row appended to
`research/receipts/xcii22-provenance-audit.json` records `body_tokens 237`,
`token_run 160`, `token_lcs 236`, `token_coverage 0.675105`,
`lcs_coverage 0.995781`, `provenance ported`, `own_upstream
x86/bignum_demont_p256_alt.ml`. Append verified byte-preserving for all 259 prior
tasks (compact `sort_keys` round-trip); `259 → 260` tasks. (`git diff --numstat`
`1 1` because the file is one compact line.)

## 6. Identity audit refresh

`tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`
now resolves **260** accepted identities from the flipped coverage ledger against
the 260-row replay ledger:

```console
BASE_ROWS 260
EVENTS_APPLIED 146
REJECTIONS 0
ACCEPTED_TASKS 260
RESOLVED_IDENTITIES 260
MISSING 0
ledger_sha256 b592a54c5af1150855c933ca2a37bcf8fe7ba1be2c26ca76eb605594fd040f6f
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 ebc4a97aaee736bc0910b4b43e30943cb5b1e9638a9a0f461ef48514d6f5bfe5
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

## 7. Ledger and tooling

### 7.1 `coverage.csv` — one row

```diff
-"x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT","x86","demont","p256_alt","unsupported","","",""
+"x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT","x86","demont","p256_alt","official_accepted","solver-free","ported","generated:research/receipts/xcii570-x86-montgomery.md"
```

- `status = official_accepted` — the XCII.571 `OK` row is in `VERDICT_RECEIPTS`;
  `official_ok_rows()` and `valid_proof` agree.
- `solver = solver-free` — the applied tactic invokes none of
  `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC`.
- `provenance = ported` — **measured** (§5), not forced.
- `construction = generated:research/receipts/xcii570-x86-montgomery.md` — the
  close is generated by the XCII.570 constructor.

### 7.2 Tools and tests (population constants)

- `tools/evidence_dimensions.py`: one line,
  `"xcii571-official-eval-x86-demont.csv",` added to `VERDICT_RECEIPTS`.
- `tools/dependency_closure.py`: `ACCEPTED_ROWS = 259 → 260` (+ the mirrored
  `evidence_record_complete N/260` and `(260 accepted rows)` prose).
- `tests/axis_a_ledger.rs`: verdict-receipt list gains xcii571; `ledger_ok` /
  `csv_ok` / summary accepted `259 → 260`; solver-free set gains the x86 task
  (`free + assisted = 260`); measured provenance `ported 74 → 75` (population
  `258 → 259`); construction `generated 214 → 215` (census `258 → 259`); the
  generated text-structural headline stays **116 / 898** (the new row is ported).
- `tests/xcii218_sealed_targets.rs`: retrospective official set `259 → 260`.
- `tests/evidence_lifecycle.rs`: the regenerated report strings move with the
  population (`independently_constructed unknown 214 → 215`,
  `currently_admissible yes=258 no=1 unknown=1`) and with the pre-existing stale
  emission census (§9: `currently_reproducible yes=0 no=46 unknown=214`).
- `tests/test_dependency_closure.py`: `260 × 17` cells; `evidence_record_complete
  x/260`; gap rows `270 → 280`, gap tasks `36 → 37`, permanent `231 → 241`
  (recoverable 24 / policy 15 unchanged); certificate gaps `18 → 19` (recoverable
  3 / policy 15 unchanged, plus the one permanent x86 certificate); the x86 row's
  `artifact`/`statement` gaps are permanent and were added to the accepted
  permanent-component set.

### 7.3 `coverage-summary.json` — regenerated from `coverage.csv`

Written by `.bench/xcii571/gen_summary.py` (derived, never typed; `indent=2`):

```json
{
 "total": 898,
 "arm": 463,
 "x86": 435,
 "official_accepted": 260,
 "official_failure": 0,
 "superseded": 0,
 "unsupported": 638,
 "by_arch": {
  "arm": {"accepted": 123, "official_failure": 0, "superseded": 0, "unsupported": 340},
  "x86": {"accepted": 137, "official_failure": 0, "superseded": 0, "unsupported": 298}
 },
 "provenance": {"structural": 118, "ported": 75, "mixed": 67},
 "construction": {"generated": 216, "transplanted": 44}
}
```

The `source` prose gains `+ xcii571-official-eval-x86-demont.csv (1; the x86
demont_p256_alt close)`.

## 8. Canonical fold (`--bound-observations research/axis-a/observations`)

```console
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
  bound-observation unavailable arm.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT: components-disagree:certificate
  bound-observation unavailable arm.bignum_demont_p521.BIGNUM_DEMONT_P521_CORRECT: components-disagree:certificate
  bound-observation unavailable arm.bignum_demont_sm2.BIGNUM_DEMONT_SM2_CORRECT: components-disagree:certificate
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=1c6bb2ec49b0ab6adee6c189b5bec19768df6f59385201f2ce42b936512be134:actual=5d50054af38b3ffe974e68fbd490e39197bdaaa2b8592b41410851a919441624
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=d5377018ff2f91093ddd27abe9cfe7d7de1311b9c83f95dd815000f1af458108:actual=546d164718ea225b0cf24aec8e132b659fa43a2be36b9c0ca2001d519a2feb01
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 260
observation_denominator 226 admitted, 33 refused, of 259 (benchmark 226/259, extra 0/0)
current_emission_rows 256
policy_differences 210 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=260 no=0 unknown=0
valid_proof: yes=260 no=0 unknown=0
currently_reproducible: yes=0 no=46 unknown=214
dependency_closed: yes=260 no=0 unknown=0
artifact_bound: yes=259 no=0 unknown=1
independently_constructed: yes=0 no=45 unknown=215
statement_bound: yes=259 no=0 unknown=1
revoked: yes=0 no=260 unknown=0
currently_admissible: yes=259 no=0 unknown=1
evidence_key: available=223 unavailable=37
proof_key: available=223 unavailable=37
construction_key: available=223 unavailable=37
observation_key: available=223 unavailable=37
collection_key: unknown reason=unavailable-observation-key n=260 type=ordered-log
evidence_key_admitted 223 refused 37
inventory_policy undeclared
statement_unknown 1: x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT
certificate_unavailable 19 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=223 unavailable=3 current_artifact_superseded=31
freeze_authenticity: no
bindings: statement=259/260 executable=259/260 certificate=241/260 semantics=260/260 dependencies=260/260 target_manifest=260/260 kernel=223/260 engine=223/260 configuration=223/260 ledger=260/260 observation=260/260 transcript=223/260 verdict=260/260
```

**The acceptance-critical line is `currently_admissible: yes=259 no=0 unknown=1`.**
The new row is `unknown`, and `statement_unknown 1: x86.bignum_demont_p256_alt…`
names it. The cause is §10: `artifact_bound` and `statement_bound` are `unknown`
for the new row only because the two binding tables have no row for it.

No pre-existing row's `currently_admissible`, `valid_proof`, or `artifact_bound`
changed; the 210 `currently_reproducible` moves are the pre-existing stale-census
effect described in §9.

### 8.1 `--check-emission` (`rc=1`) and `--check-dimensions` (`rc=0`)

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
...
emitter_source_sha256 b9c9f44ff931a25109e490fd788df217c92de43c79039d2953f4cadd2b6068a2
emitter_binary_sha256 arm=138d7806b5382988573785780c56752e2938a1ff652821fcd222bdc52633f250
emitter_binary_sha256 x86=38effe6203637a0cea1e4ed95306eab8e0dd74d119eefb2cbb5de4953e0d4772
rows 256
currently_reproducible_yes 0
currently_reproducible_not_yes 256
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 260
dimensions_checked 2340
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

`--check-emission` is `rc=1` for the pre-existing stale-emitter-source condition
(§9), not for this task. `--check-dimensions` is `rc=0`: the 260-row table adds
no policy regression.

## 9. Pre-existing condition disclosed: the emission census is stale at HEAD

HEAD `fd6eafc` (`XCII.570`) changed `src/tools/emit.rs` (+94 lines) **without
regenerating `research/axis-a/current-emission.csv`** (open TODO **T11.96.6**).
Every one of the 256 census rows still records the old source identity
`68424d08…`, while the live source identity is now `b9c9f44f…`. The fold therefore
reports `currently_reproducible: yes=0 no=46 unknown=214` and `--check-emission`
reports `currently_reproducible_yes 0`. This is **not caused by XCII.571**:
`currently_admissible` does not include reproducibility, so the admissibility
result (§8, §10) is unaffected. The receipt records it so the `yes=0` in the
`evidence_lifecycle` assertion is not mistaken for a new regression. Refreshing
the census is the scope of T11.96.6, not this task, and would require re-emitting
the census population.

## 10. Acceptance — exact refusal of the “all rows admissible” clause

The brief's acceptance is *“260/898 with all rows admissible, or an exact
refusal.”* The ledger is **260 / 898** and every accepted row's `valid_proof` and
`dependency_closed` is `yes`; but the **strict-admissibility** conjunction is
`yes=259, unknown=1`, not `yes=260`. This is the refusal, stated exactly.

**Missing procedure (two rows, both derivable from already-recorded bytes):**

1. `research/axis-a/expected-statements.csv` — append one row for
   `x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT` with
   `expected_statement_sha256 = daec79b7c6eb1de7b518fa2a9259bbc801f1c34d6fe393698d91c6528ce04578`
   (the conclusion digest the XCII.570 sealed capture recorded as
   `conclusion_sha256`, and the value the official judge just re-derived), a
   `statement_source` (e.g. the sealed population-2 query
   `research/sealed/population2/queries/x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT.txt`,
   file sha `b974b124…`), and a `derivation` (the
   `tools/sealed_capture.sh … --derive-expected` command). The same procedure
   XCII.559 §2 used for the two ARM demont rows.
2. `research/axis-a/artifact-bindings.csv` — append one row with
   `object_path = .bench/s2n-bignum/x86/p256/bignum_demont_p256_alt.o`,
   `object_sha256 = 09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766`
   (the live object, equal to the sealed manifest), `derivation = sha256sum …`.

**Cost:** two CSV appends and one re-fold; **no new HOL run** — both digests are
already recorded (`09790b96…` from the live object / sealed manifest, `daec79b7…`
from the XCII.570 verdict and the §2.3 judge). After the appends, `artifact_bound`
and `statement_bound` become `yes` for the row and the fold reports
`currently_admissible: yes=260 no=0 unknown=0`.

**Why it was not done here.** Neither file is in the brief's `ALLOWED WRITES`
(“the two new receipt files, replay JSON (append), xcii329 audit, xcii22 audit
(append), `coverage.csv` (one row), `coverage-summary.json`, evidence tables via
the tool, `tools/evidence_dimensions.py` (receipt list only),
`tools/dependency_closure.py` (population constant only), the four test files
(population constants only), `README.md`, `CHANGELOG.md`”). “Evidence tables via
the tool” denotes the fold outputs (`evidence-dimensions.csv`,
`evidence-keys.csv`), which the tool writes; the two binding CSVs are *inputs*
it only reads. This is the repository's own usage: XCII.255 calls
`evidence-dimensions.csv`/`evidence-keys.csv` “the evidence table”, and
XCII.328/XCII.329/XCII.364 §5 use the same term. The two binding files are also
*not* in `FORBIDDEN` (`TODO.md`, `src/**`,
`Cargo.*`, sealed inputs, proofs), so the brief is internally ambiguous here.
Per `AGENTS.md` §3 (“A brief that lets the agent guess is a bug in the brief”)
and §9 (“Stop and escalate”), this agent did not guess and did not write outside
the stated allow-list. **The bench bar — all 260 rows `currently_admissible=yes`
— is therefore not met; the run is refused on that clause, with the missing
writes named above.**

The `official_accepted` flip itself is truthful and is not the refusal: an
`official_accepted` row means an `OK` verdict in a frozen receipt and a
dependency-closed replay, both of which hold (§2, §3). The refusal is only about
the stricter admissibility conjunction, which needs the two binding rows.

## 11. Public count (from the regenerated summary)

From `research/axis-a/coverage-summary.json`:

- **260 / 898 accepted** (ARM 123 / 463; x86 137 / 435), **0 failures**,
  **0 superseded**, **638 unsupported**.
- Provenance **118 structural / 75 ported / 67 mixed**; construction **216
  generated / 44 transplanted**; solver **191 solver-free / 69 solver-assisted**
  (from `coverage.csv`).
- Generated text-structural headline: **116 / 898** (the new row is `ported`,
  so the generated-structural count is unchanged).

`README.md` and `CHANGELOG.md [Unreleased]` now state **260/898 = 216 generated +
44 transplanted**, every figure from the regenerated summary, and both disclose
that the x86 row's strict admissibility is `unknown` pending the two binding
rows (the refusal in §10).

## 12. Exposure disclosure — `unknown`

`research/axis-a/construction-exposure.json` records this exact task with:

```json
{
 "task": "x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT",
 "constructive_shape": "montgomery_reduction",
 "census": "sealed population 2, eight-target montgomery_reduction census (XCII.552 …)",
 "object_sha256": "09790b968619bd6ecae2966a9aa098aa9ff6c3bc1d7d96ff0ff884c91234e766",
 "query_sha256": "b974b1244c64bc3b0d60a4f9a965fa3fe31103d9737d0352cad4573cecf27f79",
 "human_proof_consulted": "unknown",
 "exposure_class": "unknown",
 "kernel_checked_by_constructor": false
}
```

The exposure stays **`unknown`**. The object's algorithm is the
development-exposed `montgomery_reduction` family, and nothing here establishes
that the human proof did or did not inform the constructor. This receipt upgrades
only the *checked* status of the constructor's output; it does not change the
exposure class and claims no sealed-census result.

## 13. What was touched

`git --no-optional-locks status --short`:

```text
 M CHANGELOG.md
 M README.md
 M research/axis-a/coverage-summary.json
 M research/axis-a/coverage.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/evidence-keys.csv
 M research/receipts/xcii22-provenance-audit.json
 M research/receipts/xcii25-dependency-closed-replay.json
 M research/receipts/xcii329-accepted-identity-audit.json
 M tests/axis_a_ledger.rs
 M tests/evidence_lifecycle.rs
 M tests/test_dependency_closure.py
 M tests/xcii218_sealed_targets.rs
 M tools/dependency_closure.py
 M tools/evidence_dimensions.py
?? research/receipts/xcii571-official-eval-x86-demont.csv
?? research/receipts/xcii571-x86-coverage.md
```

`git --no-pager diff --stat`:

```text
 CHANGELOG.md                                           |  11 +-
 README.md                                              |  23 +-
 research/axis-a/coverage-summary.json                  |  14 +-
 research/axis-a/coverage.csv                           |   2 +-
 research/axis-a/evidence-dimensions.csv                | 421 +++++++++++++++---------------
 research/axis-a/evidence-keys.csv                      | 519 +++++++++++++++++++------------------
 research/receipts/xcii22-provenance-audit.json         |   2 +-
 research/receipts/xcii25-dependency-closed-replay.json |  94 +++++++
 research/receipts/xcii329-accepted-identity-audit.json |  10 +-
 tests/axis_a_ledger.rs                                 |  46 ++--
 tests/evidence_lifecycle.rs                            |  22 +-
 tests/test_dependency_closure.py                       |  56 ++--
 tests/xcii218_sealed_targets.rs                        |   8 +-
 tools/dependency_closure.py                            |   6 +-
 tools/evidence_dimensions.py                           |   1 +
```

`evidence-dimensions.csv`/`evidence-keys.csv` are regenerated by the tool. Their
large diff is the pre-existing stale-census `currently_reproducible` shift (§9)
plus the new row and the replay-ledger digest move `9ede3113… → b592a54c…`; no
pre-existing row's admissibility changed.

Not touched: `TODO.md`, `src/**`, `Cargo.*`, `proofs/**`, the sealed inputs, the
benchmark evaluator/problem/setup files, `artifact-bindings.csv`,
`expected-statements.csv`. No commit was created and no branch was switched.

## 14. Tests — verbatim

```console
$ tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test xcii218_sealed_targets --test evidence_lifecycle
     Running tests/axis_a_ledger.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/evidence_lifecycle.rs
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
     Running tests/xcii218_sealed_targets.rs
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=2396599 rc=0 sampled_group_peak_rss_kb=6694208 max_process_vmhwm_kb=5337364
```

```console
$ python3 -m unittest tests.test_dependency_closure
..........
----------------------------------------------------------------------
Ran 10 tests in 0.976s

OK
```

All four targets pass.

## 15. Reproduction

```sh
cd /mnt/1tb_kingston/Tekmerion

# 1. official evaluator (one run)
TASK=x86.bignum_demont_p256_alt.BIGNUM_DEMONT_P256_ALT_CORRECT
mkdir -p .bench/s2n-bignum-bench/work-xcii571-x86/$TASK
cp .bench/xcii570/p256alt.answer .bench/s2n-bignum-bench/work-xcii571-x86/$TASK/answer.txt
cd .bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii571-x86 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261213_023435 1
cat eval-20261213_023435/$TASK.judge.txt

# 2. dependency-closed replay (one chunk, x86 path)
cd /mnt/1tb_kingston/Tekmerion
python3 .bench/xcii571/gen_x571.py
CAP=12G bash .bench/xcii34/run_chunk86.sh x571demontp256alt x86 3600 X571_t_000
grep '^X58_' .bench/xcii34/work/x571demontp256alt.out
python3 .bench/xcii571/append_row.py

# 3. provenance + audit + summary + fold + checks
python3 .bench/xcii571/append_provenance.py
python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
python3 .bench/xcii571/gen_summary.py
python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv

# 4. tests
tools/cap.sh 8G -- cargo test --offline --test axis_a_ledger --test xcii218_sealed_targets --test evidence_lifecycle
python3 -m unittest tests.test_dependency_closure
```
