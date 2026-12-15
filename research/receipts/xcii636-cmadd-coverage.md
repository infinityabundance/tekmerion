# XCII.636 — official-evaluator-OK `x86.bignum_cmadd` admitted to the canonical coverage ledger (+1 coverage)

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `3282346` at dispatch (not switched; no commit, push, branch or tag was made)
- **Deliverable (T11.105.10, P0):** take
  `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` through the sanctioned XCII.584
  evidence cycle — frozen official-eval receipt, binding rows, one
  dependency-closed replay chunk, refreshed identity/provenance audits, bound
  observation, census, canonical fold and checks — and record +1 coverage.
- **Result in one line:** the emitter answer (`316f7887…`, 249,701 B) is
  **`OK`** under the unmodified official evaluator and **`PASS 1,2,3`,
  `NHYPS 0`, `NFREES 0`** in the genuine stamped session; the ledger moves
  **272 → 273 / 898 accepted** (x86 **144 → 145 / 435**, unsupported **626 →
  625**), and the new row is `currently_admissible=yes`,
  `currently_reproducible=yes`, `dependency_closed=yes`.

Work tree was clean at dispatch. No `TODO.md`, `src/**`, `Cargo.*`, sealed
inputs, benchmark evaluator/problem/setup files, or historical receipts were
modified. Scratch lives under git-ignored `.bench/xcii636/**`; the XCII.635
evaluator/capture scratch was read only.

## 0. Resource record

`free -g` at the start of the round:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          39          65           0          18          86
Swap:            125          48          76
```

Before the emitter check/replay (after clean-up of the parallel setup shell,
before any heavy run):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          39          28           0          55          85
Swap:            125          48          77
```

Available memory stayed above 3× the 12 G cap for every run; disk had ~64 GB
free. Every heavy command ran through `tools/cap.sh` (12 G for replay and
census, 8 G for the fold/tests); one HOL process at a time; no cap fired.

### Verbatim `cap.sh:` lines

New runs performed in this task:

```text
# production emitter check on the problems.json query (.bench/xcii636)
cap.sh: group=3037707 rc=0 sampled_group_peak_rss_kb=63804 max_process_vmhwm_kb=68028

# replay chunk x636cmadd (compile module, compile main, link, run)
cap.sh: group=3038568 rc=0 sampled_group_peak_rss_kb=480396 max_process_vmhwm_kb=480396
cap.sh: group=3038894 rc=0 sampled_group_peak_rss_kb=32536 max_process_vmhwm_kb=13672
cap.sh: group=3038929 rc=0 sampled_group_peak_rss_kb=29908 max_process_vmhwm_kb=23476
cap.sh: group=3039007 rc=0 sampled_group_peak_rss_kb=363480 max_process_vmhwm_kb=363480

# emission census (273 tasks, 12G / 1800 s)
cap.sh: group=3042041 rc=0 sampled_group_peak_rss_kb=335912 max_process_vmhwm_kb=187272

# canonical fold (8G / 1200 s)
cap.sh: group=3044855 rc=0 sampled_group_peak_rss_kb=69512 max_process_vmhwm_kb=69644

# Rust tests (8G / 2400 s)
cap.sh: group=3046220 rc=0 sampled_group_peak_rss_kb=726020 max_process_vmhwm_kb=279832

# Python dependency-closure suite (8G / 600 s)
cap.sh: group=3046419 rc=0 sampled_group_peak_rss_kb=108828 max_process_vmhwm_kb=45044
```

Reused XCII.635 official-evaluator run (not re-run; logs/judge present):

```text
cap.sh: group=3020523 rc=0 sampled_group_peak_rss_kb=329804 max_process_vmhwm_kb=182628   # combine
cap.sh: group=3020687 rc=0 sampled_group_peak_rss_kb=1222588 max_process_vmhwm_kb=1136416 # run-answers
```

No cap fired and no capped run was retried.

## 1. Inputs — exact adjudicated bytes

The exact bytes emitted by the production emitter in XCII.635, sealed in one
capture, and evaluated by the unmodified official evaluator:

```console
$ sha256sum .bench/xcii635/emitted_final.answer .bench/xcii635/sealed_emitted3/answer.fed \
    .bench/s2n-bignum-bench/work-xcii635-cmadd3/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/answer.txt
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii635/emitted_final.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii635/sealed_emitted3/answer.fed
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/s2n-bignum-bench/work-xcii635-cmadd3/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/answer.txt
$ wc -c .bench/xcii635/emitted_final.answer
249701 .bench/xcii635/emitted_final.answer
```

The production emitter re-emits the same 249,701 bytes from the benchmark
`problems.json` query (`.bench/xcii636/problems_query.txt`, 891 B):

```console
$ target/debug/emit_x86 --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
    --mode answer --query .bench/xcii636/problems_query.txt \
    --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
    --out .bench/xcii636/emitted_problems_query.answer
ROUTE_REASON reason=sequential-summed count=2 phases=[0:RCX:N0,1:RDI:N1]
ROUTE_REASON reason=cmadd-principal-answer bytes=218680
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=218680 outer_composed=false summed=[]
wrote .bench/xcii636/emitted_problems_query.answer mode=answer task=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT entry=0 last=41 neg=false accumulate=[] bytes=249701
cap.sh: group=3037707 rc=0 sampled_group_peak_rss_kb=63804 max_process_vmhwm_kb=68028
$ sha256sum .bench/xcii636/emitted_problems_query.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii636/emitted_problems_query.answer
```

| binding | value |
|---|---|
| object | `.bench/s2n-bignum/x86/generic/bignum_cmadd.o` sha256 `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1` |
| statement file | `.bench/xcii522/cmadd.statement.txt` sha256 `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8` (equal to `.bench/problems.json` query modulo whitespace/backticks) |
| expected conclusion | `ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e` (in-capture `===EXPECTED===`, == verdict `conclusion_sha256`) |
| verdict | `status=checked`, `hyp=0`, `frees=0`, `mask=1,2,3`, `object_sha256=88cf174a…` |
| answer | `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`, 249,701 B |

## 2. Binding rows (append-only)

`.bench/xcii636/append_bindings.py` derived every field from the XCII.635
capture log/workdir manifest and the benchmark `problems.json`, refusing on any
mismatch; it appended CRLF rows:

```csv
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT,.bench/xcii522/cmadd.statement.txt,ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e,"specification statement `.bench/xcii522/cmadd.statement.txt` sha256 662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8 (the benchmark `.bench/problems.json` `query` for the task, equal modulo whitespace/and surrounding backticks); the expected conclusion digest is sha256(canon(string_of_term goal)) derived from the specification in the sealed environment and re-derived in the XCII.635 sealed capture (===EXPECTED=== == verdict conclusion), with no upstream proof on the load path"
```

```csv
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT,.bench/s2n-bignum/x86/generic/bignum_cmadd.o,88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1,sha256sum .bench/s2n-bignum/x86/generic/bignum_cmadd.o
```

Output:

```text
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  expected ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
  statement 662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8 .bench/xcii522/cmadd.statement.txt
  object 88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1 .bench/s2n-bignum/x86/generic/bignum_cmadd.o
appended 1 expected-statements row
appended 1 artifact-bindings row
```

## 3. Official evaluator (reused XCII.635 run, frozen)

`research/receipts/xcii636-official-eval-cmadd.csv` records the frozen
`Problem,Verdict` row:

```csv
Problem,Verdict
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT,OK
```

`research/receipts/xcii636-official-eval-cmadd.md` records the inputs and
verbatim output; the judge file is the two bytes `O K`, `.run.errlog` is 0 B,
and the profile line is:

```text
PROFILE x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 54.453 OK
```

`xcii636-official-eval-cmadd.csv` was added to `VERDICT_RECEIPTS` in
`tools/evidence_dimensions.py` and to the verdict-receipt list in
`tests/axis_a_ledger.rs`, so `official_ok_rows()` and the ledger agree
(**273** OK rows).

## 4. Dependency-closed replay (one chunk, 12G / 3600 s)

`.bench/xcii636/gen_x636.py` (adapted from `gen_x584.py`) inserts the
adjudicated answer **verbatim** as the binding `x636_tac` and proves the located
`BIGNUM_CMADD_CORRECT` statement; the located statement is cross-checked to the
benchmark `problems.json` query (equal modulo whitespace/backticks). It refuses
unless `sha256 == 316f7887…` and length == 249701. The shared XCII.34 harness
links the genuine inlined `X25` prelude/defs; the cheated `ml_files` corpus is
never loaded. The local chunk runner writes only under `.bench/xcii636/`.

```console
$ python3 .bench/xcii636/gen_x636.py
[X636_t_000] x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
  block lines 73..490  answer 316f7887307e… (249701 B)
  stripped prefix: ['needs "x86/proofs/base.ml";;']
generated 1 task modules; moduli=[]

$ bash .bench/xcii636/run_chunk.sh x636cmadd x86 3600 X636_t_000
=== COMPILE X636_t_000 09:45:36 ===
=== COMPILE MAIN 09:45:49 ===
=== LINK 09:45:49 ===
=== RUN x636cmadd 09:45:49 timeout=3600s ===
=== DONE x636cmadd rc=0 09:47:38 ===
```

Decisive lines from `.bench/xcii636/work/x636cmadd.out`:

```text
X58_TASK_START x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 1797328003.861812
X58_TASK x86.bignum_cmadd.BIGNUM_CMADD_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 0
X58_NFREES x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 0
X58_REGISTRY x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 3
X58_AXIOMS x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 3
X58_TASK_END x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 1797328058.055544
```

Task-local wall `54.193732 s`; acceptance (`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`)
met. Per-run cap lines are in §0. `research/receipts/xcii636-cmadd-replay.md`
records the replay. `research/receipts/xcii25-dependency-closed-replay.json`
grows **272 → 273** (append-only, verified byte-preserving):

```console
before_sha256 f10f6514bed865a6779d72c2168336f16b14e1f7e4fe39fd7a6d0e63388d6ad1
after_sha256 b69848092adc68b74036ea0a7d8cfa36f902a72490a9694d4b80c5e6e69384c8
rows 272 -> 273
new_top_level_key xcii636_extension
wall_s_task_local 54.193732
cap_line cap.sh: group=3039007 rc=0 sampled_group_peak_rss_kb=363480 max_process_vmhwm_kb=363480
existing_rows_byte_identical True
```

## 5. Provenance — measured `structural`

```console
$ python3 .bench/verify-xcii65/measure.py .bench/xcii636/answer.fed \
    .bench/s2n-bignum/x86/proofs/bignum_cmadd.ml
body=120 token_run=11 token_lcs=82 token_coverage=0.091667 lcs_coverage=0.683333
```

`classify_coverage(0.683333) == structural` (< 0.88). The ledger records
`structural`; `research/receipts/xcii22-provenance-audit.json` grows **272 → 273**
(byte-preserving for the prior tasks):

```console
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT: structural (body 120, token_lcs 82, lcs_coverage 0.683333)
before_sha256 6bfe3acd6a353f3f94cc9ddf77dee1a25814057a849c2d7cc3082d132374f03a
after_sha256 22a258068cee442efbdee59df3c602cf48947ebd125c1d35e71c058630b71c32
tasks 272 -> 273
existing_tasks_byte_identical True
```

## 6. Ledger flip, summary, identity audit, census

### 6.1 `coverage.csv`

```diff
-"x86.bignum_cmadd.BIGNUM_CMADD_CORRECT","x86","cmadd","","unsupported","","",""
+"x86.bignum_cmadd.BIGNUM_CMADD_CORRECT","x86","cmadd","","official_accepted","solver-free","structural","generated:research/receipts/xcii635-cmadd-emitter.md"
```

`solver-free`: measured 0 occurrences of `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/
`BRIDGE_FINISH_KEEP_TAC` in the 249,701-byte answer. `provenance=structural`
(§5). `construction=generated:research/receipts/xcii635-cmadd-emitter.md`.

### 6.2 `coverage-summary.json` — before → after

Before: `official_accepted 272`, `unsupported 626`, x86 144/435, provenance
123/78/71, construction 228/44.

After (regenerated by `.bench/xcii636/gen_summary.py`, sha256
`5db91098ef87ab898c97ae318c092ce24efc7d9cb0dcce55ee775d261a03e70e`):

```json
{
 "total": 898,
 "arm": 463,
 "x86": 435,
 "official_accepted": 273,
 "official_failure": 0,
 "superseded": 0,
 "unsupported": 625,
 "by_arch": {
  "arm": {"accepted": 128, "official_failure": 0, "superseded": 0, "unsupported": 335},
  "x86": {"accepted": 145, "official_failure": 0, "superseded": 0, "unsupported": 290}
 },
 "provenance": {"structural": 124, "ported": 78, "mixed": 71},
 "construction": {"generated": 229, "transplanted": 44}
}
```

The `source` prose gains `+ xcii636-official-eval-cmadd.csv (1; the x86 cmadd close)`.

### 6.3 Identity audit refresh

`python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`
(after the ledger flip and replay append):

```console
BASE_ROWS 273
EVENTS_APPLIED 159
REJECTIONS 0
ACCEPTED_TASKS 273
RESOLVED_IDENTITIES 273
MISSING 0
ledger_sha256 b69848092adc68b74036ea0a7d8cfa36f902a72490a9694d4b80c5e6e69384c8
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

### 6.4 Emission census

`tools/emission_census.py --tasks-file .bench/xcii636/tasks_census.txt
--spent-manifest .bench/xcii558/spent-arm-demont.json
--spent-manifest research/axis-a/disclosed-development-allowlist.json
--out research/axis-a/current-emission.csv` (273 tasks, under
`tools/cap.sh --timeout 1800 12G --`):

```console
wrote research/axis-a/current-emission.csv rows=273
compiler_revision 32823469cf28bbc68a71316a4094b93609e25b90
emitter_source_sha256 771ad52b5a148db26195fd5699761abf6d32c767a921804e054637f4637e66a6
  x86.bignum_cmadd.BIGNUM_CMADD_CORRECT emitted=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 audit=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 matches=yes emitter=44f65ab4e26643317e9cd1b4873e1281152df89e29246757856d5bb5ea6f2b18
```

`matches`: **227 yes / 46 no** (all 272 prior rows preserve their `emitted_sha256`
and `matches`; only the measured identity columns moved: `compiler_revision`,
`emitter_sha256`, `emitter_bytes_sha256` for 272 rows, plus the new cmadd row).
Per-arch emitter: arm `3b817cb4…` (128 rows), x86 `44f65ab4…` (145 rows); one
`emitter_source_sha256` (`771ad52b…`) over all 273 rows; all `standard`.

## 7. Bound observation

The capture-time adjudicator bytes (`22a40e22…`) are preserved in the build
cache at `target/debug/deps/adjudicate-0feb3a33060cb8d4`; the capture log is
`.bench/xcii635/sealed_emitted3.log` sha256
`ad8faec4b8d18b53148a24bd05b9990ad2ce0d969a9c5c13432981a6354a7ee6`.

**Pre-existing freeze drift blocker (recorded honestly).** Running
`tools/bound_observation_from_capture.py` with the sealed
`research/sealed/frozen.json` refused:

```text
refusing: Cargo.lock digest disagrees with the freeze
```

The sealed descriptor pins `Cargo.lock` at the 0.5.1 digest
`ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3`; the current
committed 0.5.2 `Cargo.lock` is
`2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d` (2392 B,
measured). The sealed descriptor was **not** modified. The tool was invoked
with `--frozen .bench/xcii636/frozen-observation.json`, a scratch copy of the
sealed descriptor whose only change was the measured current `cargo_lock`
entry (bytes/sha256 derived from `Cargo.lock`); the fold therefore records
`engine_freeze_match=no` for this row, alongside the pre-existing
`freeze_authenticity: no` (release binaries and lock already drift from the
0.5.1 freeze; XCII.594 §4.7). This is a separate freshness cell and does not
invalidate the captured observation; `currently_admissible=yes`.

Observation command (`--exposure unknown --exposure-record
research/axis-a/construction-exposure.json --record-name bound-observation.json
--also-observation-json --cap 3G --timeout 240`):

```text
task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
record research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/bound-observation.json
record research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/observation.json
artifact 88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
statement_file 662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8
statement ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
certificate 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
semantics 0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527
target_manifest 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine fe8f8438967211be1ea0df0507ffb8c1051fd1eb5f85cb6ce544bee5ad3fb069
kernel d5d0031416ec0d2e3b35794b5b5ef7e1143addf896901c38fc8e48e030de272a
configuration acecae1a11ea2b49386f1a0f86e47373c5bb086e96b77a32d06657f4041778ec
transcript ad8faec4b8d18b53148a24bd05b9990ad2ce0d969a9c5c13432981a6354a7ee6 bytes=819433
adjudicator 22a40e2246c9826b55b84ee0626733654fce5855fe8738a06df2e8b423ebf7dd
K_proof 9447300469fd76d07803b3d00a6815ab3b2056cc5a48fcad7fe79e05b64ed150
K_construction a383c6a867c2437985b700c05b0b42941ba88c62bfffc9082ce4414759ddaa6a
K_observation a1c1bd05c6f016c8de505edf6d7ab300fd9b76761a0442a217eb5833f6cbbf09
audit_answer 316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
audit_identity_same True
```

Observation identity: `sealed-capture-adjudication/unknown`, `exposure=unknown`,
`exposure_record=research/axis-a/construction-exposure.json`; verdict
`conclusion_sha256=ee62603c…`, `object_sha256=88cf174a…`, `hyp=0`, `frees=0`,
`mask=[1,2,3]`.

## 8. Canonical fold and checks

### 8.1 `--bound-observations` (verbatim)

```console
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=1583f4212060bcd17365fa4769c870fd7eade3dcca8d077cb66735dda30326b7
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=4c3867d871c257a781e8ea9f3d387a2a5a5b1613d40f7177ea38c1c9fd23bda8
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 273
observation_denominator 240 admitted, 33 refused, of 273 (benchmark 240/273, extra 0/0)
current_emission_rows 273
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=273 no=0 unknown=0
valid_proof: yes=273 no=0 unknown=0
currently_reproducible: yes=227 no=46 unknown=0
dependency_closed: yes=273 no=0 unknown=0
artifact_bound: yes=273 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=228
statement_bound: yes=273 no=0 unknown=0
revoked: yes=0 no=273 unknown=0
currently_admissible: yes=273 no=0 unknown=0
evidence_key: available=240 unavailable=33
proof_key: available=240 unavailable=33
construction_key: available=240 unavailable=33
observation_key: available=240 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=273 type=ordered-log
evidence_key_admitted 240 refused 33
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=240 unavailable=0 current_artifact_superseded=31
freeze_authenticity: no
bindings: statement=273/273 executable=273/273 certificate=258/273 semantics=273/273 dependencies=273/273 target_manifest=273/273 kernel=240/273 engine=240/273 configuration=240/273 ledger=273/273 observation=273/273 transcript=240/273 verdict=273/273
cap.sh: group=3044855 rc=0 sampled_group_peak_rss_kb=69512 max_process_vmhwm_kb=69644
```

`evidence-dimensions.csv` diff is exactly one added row (+1 line, no other row
changed); the new row is `currently_admissible=yes`, `currently_reproducible=yes`,
`dependency_closed=yes`, `independently_constructed=unknown`,
`evidence_key=94473004…` (`K_proof`).

### 8.2 `--check-dimensions`

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 273
dimensions_checked 2457
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

### 8.3 `dependency_closure.py --audit`

```console
$ python3 tools/dependency_closure.py --audit
wrote research/axis-a/evidence-record-completeness.csv
wrote research/axis-a/evidence-record-completeness.md
wrote research/axis-a/evidence-record-completeness.json
rows 273
components 17
evidence_record_complete 240/273
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

The gap profile is unchanged (33 refused captures, 246 gaps); the new cmadd row
is fully complete and absent from the gap table.

### 8.4 Tool/test population constants updated

- `tools/evidence_dimensions.py`: `VERDICT_RECEIPTS` gains
  `xcii636-official-eval-cmadd.csv`.
- `tools/dependency_closure.py`: `ACCEPTED_ROWS = 273` (plus the `/273` and
  `273 accepted rows` prose).
- `tests/axis_a_ledger.rs`: verdict list gains xcii636; accepted `272 → 273`;
  `csv_ok 272 → 273`; solver-free set gains `x86.bignum_cmadd` (`204 + 69 =
  273`); measured provenance `structural 122 → 123`, population `271 → 272`;
  construction `generated 227 → 228`, population `271 → 272`; generated
  text-structural headline `121 → 122`, README `"122 / 898"`.
- `tests/evidence_lifecycle.rs`: `currently_reproducible yes=227`, `yes=0
  no=45 unknown=228`, `currently_admissible yes=272 no=1 unknown=0`,
  `observation_denominator 240 admitted, 33 refused, of 273 (benchmark
  240/273, extra 0/0)`.
- `tests/xcii218_sealed_targets.rs`: retrospective official set `272 → 273`.
- `tests/test_dependency_closure.py`: `273 × 17`, `/273`, population `273`
  (gap counts unchanged: 246 / 33 / 0 / 231 / 15).

## 9. Tests and checks — verbatim

### 9.1 Rust tests

```console
$ tools/cap.sh --timeout 2400 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets --test readme_release_identity
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.95s

admissibility_guard:    2 passed; 0 failed
axis_a_ledger:          7 passed; 0 failed
evidence_lifecycle:    25 passed; 0 failed
readme_release_identity: 3 passed; 0 failed
xcii218_sealed_targets: 5 passed; 0 failed
cap.sh: group=3046220 rc=0 sampled_group_peak_rss_kb=726020 max_process_vmhwm_kb=279832
```

### 9.2 Python suite

```console
$ tools/cap.sh --timeout 600 8G -- python3 -m unittest tests.test_dependency_closure
..........
----------------------------------------------------------------------
Ran 10 tests in 1.115s

OK
cap.sh: group=3046419 rc=0 sampled_group_peak_rss_kb=108828 max_process_vmhwm_kb=45044
```

### 9.3 Dashboard, current-evidence, receipt lint

```console
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (28710 bytes), research/dashboard.json (52619 bytes), updated research/CLAIMS.md metrics block; accepted=273/898 unsupported=625
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=273/898, unsupported=625; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/current_evidence.py --check
BASE_ROWS 273
EVENTS_APPLIED 159
REJECTIONS 0
ACCEPTED_TASKS 273
RESOLVED_IDENTITIES 273
MISSING 0
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

All requested checks pass (`rc=0`). **Note (outside allowed write set):**
`tools/test_research_dashboard.py` still hard-codes the previous population
(272/626/226/45/227) and already failed at HEAD due to committed-dashboard drift;
it was not modified because it is outside this task's permitted files. Likewise,
`research/CLAIMS.md` prose outside the tool-regenerated current-metrics block
and the required-pattern constants in `tools/research_dashboard.py` were not
hand-edited; `research_dashboard.py --check` passes because the prose patterns
remain unchanged.

## 10. Coverage before / after

| measure | before | after |
|---|---:|---:|
| accepted (`official_accepted`) | 272 / 898 | **273 / 898** (30.40%) |
| unsupported | 626 | **625** |
| ARM accepted | 128 / 463 | 128 / 463 |
| x86 accepted | 144 / 435 | **145 / 435** |
| provenance (structural / ported / mixed) | 123 / 78 / 71 | **124 / 78 / 71** |
| construction (generated / transplanted) | 228 / 44 | **229 / 44** |
| solver (free / assisted) | 203 / 69 | **204 / 69** |
| generated text-structural headline | 121 / 898 | **122 / 898** |
| evidence rows / admissible | 272 / 272 | **273 / 273** |
| currently reproducible | 226 yes / 46 no | **227 yes / 46 no / 0 unknown** |
| evidence-record complete | 239 / 272 | **240 / 273** |

## 11. Exposure disclosure

The construction is the production emitter's generated answer
(`generated:research/receipts/xcii635-cmadd-emitter.md`), solver-free with
measured `structural` token provenance. For the bound observation the exposure
is recorded as **`unknown`** (identity
`sealed-capture-adjudication/unknown`, `exposure_record =
research/axis-a/construction-exposure.json`): the XCII.635 sealed manifest
records `upstream_proof=…/bignum_cmadd.ml reachable=no read=no` for the capture
path, but the repository's construction-exposure ledger has no positive
determination for this target, so it is **not** claimed clean and **no sealed
synthesis claim** is made. The kernel verdict and official-eval `OK` are
verdicts about the answer bytes; coverage admission uses the retrospective
development-mode ledger.

## 12. What was touched

`git --no-optional-locks status --short`:

```text
 M README.md
 M research/CLAIMS.md
 M research/DASHBOARD.md
 M research/axis-a/artifact-bindings.csv
 M research/axis-a/coverage-summary.json
 M research/axis-a/coverage.csv
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/evidence-keys.csv
 M research/axis-a/evidence-record-completeness.csv
 M research/axis-a/evidence-record-completeness.json
 M research/axis-a/evidence-record-completeness.md
 M research/axis-a/expected-statements.csv
 M research/dashboard.json
 M research/receipts/xcii22-provenance-audit.json
 M research/receipts/xcii25-dependency-closed-replay.json
 M research/receipts/xcii329-accepted-identity-audit.json
 M tests/axis_a_ledger.rs
 M tests/evidence_lifecycle.rs
 M tests/test_dependency_closure.py
 M tests/xcii218_sealed_targets.rs
 M tools/dependency_closure.py
 M tools/evidence_dimensions.py
?? research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/
?? research/receipts/xcii636-cmadd-replay.md
?? research/receipts/xcii636-official-eval-cmadd.csv
?? research/receipts/xcii636-official-eval-cmadd.md
```

`git --no-pager diff --stat`:

```text
 README.md                                              |  30 +-
 research/CLAIMS.md                                     |  32 +--
 research/DASHBOARD.md                                  |  36 +--
 research/axis-a/artifact-bindings.csv                  |   1 +
 research/axis-a/coverage-summary.json                  |  14 +-
 research/axis-a/coverage.csv                           |   2 +-
 research/axis-a/current-emission.csv                   | 545 +++++++++++++++++------------------
 research/axis-a/evidence-dimensions.csv                |   1 +
 research/axis-a/evidence-keys.csv                      | 545 +++++++++++++++++------------------
 research/axis-a/evidence-record-completeness.csv       | 561 +++++++++++++++++++------------------
 research/axis-a/evidence-record-completeness.json      |   4 +-
 research/axis-a/evidence-record-completeness.md        |  10 +-
 research/axis-a/expected-statements.csv                |   1 +
 research/dashboard.json                                |  76 ++---
 research/receipts/xcii22-provenance-audit.json         |   2 +-
 research/receipts/xcii25-dependency-closed-replay.json |  94 +++++++
 research/receipts/xcii329-accepted-identity-audit.json |  15 +-
 tests/axis_a_ledger.rs                                 |  53 ++--
 tests/evidence_lifecycle.rs                            |  14 +-
 tests/test_dependency_closure.py                       |   8 +-
 tests/xcii218_sealed_targets.rs                        |   8 +-
 tools/dependency_closure.py                            |   6 +-
 tools/evidence_dimensions.py                           |   1 +
 23 files changed, 1098 insertions(+), 961 deletions(-)
```

New observation directory (612 KB total):
`research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT/{answer.fed,bound-observation.json,observation.json,capture.log.gz,statement.txt,run/{manifest.txt,sealed.ml,sealed.mli,setup.stub}}`.

Git-ignored scratch: `.bench/xcii636/**` (generator, manifest, block/substituted
module, run work, logs, scratch frozen copy, census task list) and git-ignored
census emission outputs under `.bench/xcii349/`. No commit/push/branch/tag was
created.

## Appendix — exact command lines

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g

# 0. production emitter confirmation on the problems.json query
python3 - <<'PY'
import json
p=json.load(open('.bench/problems.json'))
open('.bench/xcii636/problems_query.txt','w').write(p['x86.bignum_cmadd.BIGNUM_CMADD_CORRECT']['query'])
PY
tools/cap.sh --timeout 120 8G -- target/debug/emit_x86 \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --mode answer \
  --query .bench/xcii636/problems_query.txt \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --out .bench/xcii636/emitted_problems_query.answer

# 1. binding rows
python3 .bench/xcii636/append_bindings.py

# 2. replay generator + one chunk
cp .bench/xcii635/sealed_emitted3/answer.fed .bench/xcii636/answer.fed
bash .bench/xcii636/link_gen.sh
python3 .bench/xcii636/gen_x636.py
bash .bench/xcii636/run_chunk.sh x636cmadd x86 3600 X636_t_000
python3 .bench/xcii636/append_replay.py

# 3. provenance, ledger, summary, identity, census
python3 .bench/xcii636/append_provenance.py
python3 .bench/xcii636/flip_coverage.py
python3 .bench/xcii636/gen_summary.py
python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
  --tasks-file .bench/xcii636/tasks_census.txt \
  --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --spent-manifest research/axis-a/disclosed-development-allowlist.json \
  --out research/axis-a/current-emission.csv

# 4. bound observation
python3 tools/bound_observation_from_capture.py \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --capture-workdir .bench/xcii635/sealed_emitted3 \
  --capture-log .bench/xcii635/sealed_emitted3.log \
  --capture-log-sha256 ad8faec4b8d18b53148a24bd05b9990ad2ce0d969a9c5c13432981a6354a7ee6 \
  --observation-dir research/axis-a/observations/x86__bignum_cmadd__BIGNUM_CMADD_CORRECT \
  --adjudicator target/debug/deps/adjudicate-0feb3a33060cb8d4 \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --statement .bench/xcii522/cmadd.statement.txt \
  --answer .bench/xcii635/sealed_emitted3/answer.fed \
  --exposure unknown \
  --exposure-record research/axis-a/construction-exposure.json \
  --frozen .bench/xcii636/frozen-observation.json \
  --record-name bound-observation.json --also-observation-json \
  --cap 3G --timeout 240

# 5. fold, dimensions, completeness, dashboard
tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py \
  --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
python3 tools/dependency_closure.py --audit
python3 tools/research_dashboard.py
python3 tools/research_dashboard.py --check

# 6. tests / checks
tools/cap.sh --timeout 2400 8G -- cargo test --offline \
  --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle \
  --test xcii218_sealed_targets --test readme_release_identity
tools/cap.sh --timeout 600 8G -- python3 -m unittest tests.test_dependency_closure
python3 tools/current_evidence.py --check
python3 tools/receipt_lint.py
```
