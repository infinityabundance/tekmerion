# XCII.649 — official-evaluator-OK `x86.bignum_demont_p256` admitted to the canonical coverage ledger (+1 coverage)

- **Date:** 2026-12-15
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `c498985b49d5375158f87f3bc9f1017532b3a686` at dispatch (verified; no commit, push, branch, tag or stash was made)
- **Deliverable:** admit `x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT`, already kernel-checked in the XCII.649 sealed capture (`.bench/xcii649/p256.log`, `CheckedVerdict theorem=BIGNUM_DEMONT_P256_CORRECT ... hyp=0 frees=0 mask=[1, 2, 3]`, `sealed: CHECKED: kernel rc=0, adjudicator rc=0`), through the sanctioned XCII.584/XCII.636 evidence cycle: frozen unmodified official-evaluator receipt, append-only binding rows, one dependency-closed replay chunk, measured provenance append, ledger flip, summary, identity audit, emission census, bound observation, canonical fold and checks, dashboard, tests.
- **Result in one line:** the 1,970-byte answer (`sha256 1cf34f3b…`) is **`OK`** under the unmodified official evaluator and **`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`** in the genuine stamped session; the ledger moves **273 → 274 / 898 accepted** (x86 **145 → 146 / 435**, unsupported **625 → 624**), and the new row is `official_accepted`, `solver-free`, measured `mixed`, `generated:research/receipts/xcii649-demont-p256-coverage.md`, `currently_admissible=yes`, `currently_reproducible=yes`, `dependency_closed=yes`.

No `TODO.md`, `README.md`, sealed inputs, benchmark evaluator/problem/setup files, or historical receipts were modified. Scratch lives under git-ignored `.bench/xcii649/**`.

## 0. Resource record

`free -g` at dispatch:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          27          81           0          18          98
Swap:            125          68          57
```

Disk: `62G` available on `/mnt/1tb_kingston`. Before the census/replay runs, `free -g` reported available memory `97` GB (≥ 3 × 12 G). Every heavy command ran through `tools/cap.sh`; one HOL/evaluator process at a time; no cap fired.

### Verbatim `cap.sh:` lines

```text
# official evaluator combine (12G / 3000 s)
cap.sh: group=4127218 rc=0 sampled_group_peak_rss_kb=302444 max_process_vmhwm_kb=182936

# official evaluator run-answers (12G / 3000 s)
cap.sh: group=4127378 rc=0 sampled_group_peak_rss_kb=1132788 max_process_vmhwm_kb=1059724

# replay chunk x649demontp256 (compile module, compile main, link)
cap.sh: group=4130176 rc=0 sampled_group_peak_rss_kb=30572 max_process_vmhwm_kb=13428
cap.sh: group=4130248 rc=0 sampled_group_peak_rss_kb=31040 max_process_vmhwm_kb=13688
cap.sh: group=4130283 rc=0 sampled_group_peak_rss_kb=37876 max_process_vmhwm_kb=23272

# replay run (12G / 3600 s)
cap.sh: group=4130322 rc=0 sampled_group_peak_rss_kb=303932 max_process_vmhwm_kb=303932

# emission census (274 tasks, 12G / 1800 s; run twice, second with full log under .bench/xcii649/census.err)
cap.sh: group=4136587 rc=0 sampled_group_peak_rss_kb=330544 max_process_vmhwm_kb=187144

# canonical fold --bound-observations (8G / 1200 s)
cap.sh: group=4134895 rc=0 sampled_group_peak_rss_kb=68636 max_process_vmhwm_kb=70444

# Rust tests (8G / 2400 s; readme_release_identity fails on stale README, see §9.1)
cap.sh: group=4136069 rc=101 sampled_group_peak_rss_kb=509672 max_process_vmhwm_kb=291012

# xcii218_sealed_targets (8G / 600 s)
cap.sh: group=4136419 rc=0 sampled_group_peak_rss_kb=116576 max_process_vmhwm_kb=84636

# Python dependency-closure suite (8G / 600 s)
cap.sh: group=4136496 rc=0 sampled_group_peak_rss_kb=66120 max_process_vmhwm_kb=33144
```

The reused orchestrator sealed capture (not re-run) is `.bench/xcii649/p256.log` sha256 `f93e934995a151412ddfeda455c239091e0538f8520ba6ba66a37ecf781705ca`; its log tail records `cap.sh: group=4120587 rc=0 sampled_group_peak_rss_kb=305168 max_process_vmhwm_kb=305168` and `cap.sh: group=4120396 rc=0 sampled_group_peak_rss_kb=29904 max_process_vmhwm_kb=13776`.

## 1. Inputs — exact adjudicated bytes

```console
$ sha256sum /tmp/probe_xp256.answer \
    .bench/xcii578/answers/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
    .bench/xcii649/cap-p256/answer.fed \
    .bench/s2n-bignum/x86/p256/bignum_demont_p256.o \
    .bench/xcii578/queries/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
    .bench/xcii649/p256.log
1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3  /tmp/probe_xp256.answer
1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3  .bench/xcii578/answers/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt
1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3  .bench/xcii649/cap-p256/answer.fed
16e211b5f27780a7cdfb321a50af2730453d7f8ab079851129b7285c5fbfb47d  .bench/s2n-bignum/x86/p256/bignum_demont_p256.o
27ad28e8c03a182994da2cf359ff3c4125be1afca3189de551e526a3f40524c9  .bench/xcii578/queries/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt
f93e934995a151412ddfeda455c239091e0538f8520ba6ba66a37ecf781705ca  .bench/xcii649/p256.log
$ wc -c .bench/xcii649/cap-p256/answer.fed
1970 .bench/xcii649/cap-p256/answer.fed
```

Decisive capture-log lines (`.bench/xcii649/p256.log`):

```text
===EXPECTED=== d34ab7ca39ed2e5c723c3337fae7deda4c5e5dd614fcc6004c1adc356359dc9a
===VERDICT=== status=checked theorem=BIGNUM_DEMONT_P256_CORRECT conclusion_sha256=d34ab7ca39ed2e5c723c3337fae7deda4c5e5dd614fcc6004c1adc356359dc9a hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=16e211b5f27780a7cdfb321a50af2730453d7f8ab079851129b7285c5fbfb47d
CheckedVerdict theorem=BIGNUM_DEMONT_P256_CORRECT conclusion_sha256=d34ab7ca39ed2e5c723c3337fae7deda4c5e5dd614fcc6004c1adc356359dc9a answer_sha256=1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3 object_sha256=16e211b5f27780a7cdfb321a50af2730453d7f8ab079851129b7285c5fbfb47d hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

## 2. Official evaluator (one run, unmodified)

Fresh single-task work dir `.bench/s2n-bignum-bench/work-xcii649-p256/<TASK>/answer.txt` (sha256 `1cf34f3b…`, 1970 B). Unmodified `combine-answer-and-setup.py`, `run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`.

```console
$ tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii649-p256 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT: syntactic check PASSED
eval-20261215_173122
cap.sh: group=4127218 rc=0 sampled_group_peak_rss_kb=302444 max_process_vmhwm_kb=182936

$ tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261215_173122 1
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261215_173122/ml_files_x86_p256_scalarmulbase.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261215_173122/ml_files_x86_p256_scalarmulbase.ml: Running
cap.sh: group=4127378 rc=0 sampled_group_peak_rss_kb=1132788 max_process_vmhwm_kb=1059724

$ od -c eval-20261215_173122/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261215_173122/ml_files_x86_p256_scalarmulbase.run.outlog
PROFILE x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 1.206 OK
$ wc -c eval-20261215_173122/*.run.errlog
0 eval-20261215_173122/ml_files_x86_p256_scalarmulbase.run.errlog
$ sha256sum eval-20261215_173122/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.judge.txt
565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3  eval-20261215_173122/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.judge.txt
```

**Verdict `OK`**, exit `0`, no cap fired. Recorded in `research/receipts/xcii649-official-eval-demont-p256.csv` (`sha256 30cbf1ce470d4cdc7aeb9e89e5e6ae2262f60bdecc80649fc3c5d1dfed6f1b54`):

```csv
Problem,Verdict
x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT,OK
```

`xcii649-official-eval-demont-p256.csv` was added to `VERDICT_RECEIPTS` in `tools/evidence_dimensions.py` and to the verdict-receipt list in `tests/axis_a_ledger.rs`; `official_ok_rows()` and the ledger agree (**274** OK rows).

## 3. Binding rows (append-only)

`.bench/xcii649/append_bindings.py` (adapted from `.bench/xcii636/append_bindings.py`) derived every field from the XCII.649 capture log/workdir manifest and the benchmark `problems.json`, refusing on any mismatch; it appended CRLF rows:

```console
$ python3 .bench/xcii649/append_bindings.py
x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
  expected d34ab7ca39ed2e5c723c3337fae7deda4c5e5dd614fcc6004c1adc356359dc9a
  statement 27ad28e8c03a182994da2cf359ff3c4125be1afca3189de551e526a3f40524c9 .bench/xcii578/queries/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt
  object 16e211b5f27780a7cdfb321a50af2730453d7f8ab079851129b7285c5fbfb47d .bench/s2n-bignum/x86/p256/bignum_demont_p256.o
appended 1 expected-statements row
appended 1 artifact-bindings row
```

```csv
x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT,.bench/xcii578/queries/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt,d34ab7ca39ed2e5c723c3337fae7deda4c5e5dd614fcc6004c1adc356359dc9a,"specification statement `.bench/xcii578/queries/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt` sha256 27ad28e8c03a182994da2cf359ff3c4125be1afca3189de551e526a3f40524c9 (the benchmark `.bench/problems.json` `query` for the task, equal modulo whitespace/and surrounding backticks); the expected conclusion digest is sha256(canon(string_of_term goal)) derived from the specification in the sealed environment and re-derived in the XCII.649 sealed capture (===EXPECTED=== == verdict conclusion), with no upstream proof on the load path"
```

```csv
x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT,.bench/s2n-bignum/x86/p256/bignum_demont_p256.o,16e211b5f27780a7cdfb321a50af2730453d7f8ab079851129b7285c5fbfb47d,sha256sum .bench/s2n-bignum/x86/p256/bignum_demont_p256.o
```

## 4. Dependency-closed replay (one chunk, 12G / 3600 s)

`.bench/xcii649/gen_x649.py` (adapted from `gen_x636.py`) inserts the adjudicated answer **verbatim** as binding `x649_tac` and proves the located `BIGNUM_DEMONT_P256_CORRECT` statement; the located statement is cross-checked to the benchmark `problems.json` query (equal modulo whitespace/backticks). It refuses unless `sha256 == 1cf34f3b…` and length == 1970. Shared XCII.34 harness links the genuine inlined `X25` prelude/defs; the cheated `ml_files` corpus is never loaded.

```console
$ python3 .bench/xcii649/gen_x649.py
[X649_t_000] x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
  block lines 109..159  answer 1cf34f3be7fb… (1970 B)
  stripped prefix: ['needs "x86/proofs/base.ml";;', 'let p_256 = new_definition `p_256 = 115792089210356248762697446949407573530086143415290314195533631308867097853951`;;']
generated 1 task modules; moduli=['p_256']

$ bash .bench/xcii649/run_chunk.sh x649demontp256 x86 3600 X649_t_000
=== COMPILE X649_t_000 17:33:14 ===
=== COMPILE MAIN 17:33:14 ===
=== LINK 17:33:14 ===
=== RUN x649demontp256 17:33:14 timeout=3600s ===
=== DONE x649demontp256 rc=0 17:34:11 ===
```

Decisive lines from `.bench/xcii649/work/x649demontp256.out`:

```text
X58_TASK_START x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 1797356050.028307
X58_TASK x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT PASS 1,2,3
X58_NHYPS x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 0
X58_NFREES x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 0
X58_REGISTRY x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 3
X58_AXIOMS x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 3
X58_TASK_END x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT 1797356051.249170
X34_CHUNK x649demontp256
```

Task-local wall `1.220863 s`; acceptance (`PASS 1,2,3`, `NHYPS 0`, `NFREES 0`) met.

```console
$ python3 .bench/xcii649/append_replay.py
before_sha256 b69848092adc68b74036ea0a7d8cfa36f902a72490a9694d4b80c5e6e69384c8
after_sha256 3c528e19cf8ccb11870242d5e5b0378d2ba7d58f30c696c81ca5d44db4c78f93
rows 273 -> 274
new_top_level_key xcii649_extension
wall_s_task_local 1.220863
cap_line cap.sh: group=4130322 rc=0 sampled_group_peak_rss_kb=303932 max_process_vmhwm_kb=303932
existing_rows_byte_identical True
```

`research/receipts/xcii25-dependency-closed-replay.json` grows **273 → 274** (append-only, verified byte-preserving).

## 5. Provenance — measured `mixed`

```console
$ python3 .bench/verify-xcii65/measure.py .bench/xcii649/cap-p256/answer.fed \
    .bench/s2n-bignum/x86/proofs/bignum_demont_p256.ml
body=231 token_run=158 token_lcs=212 token_coverage=0.683983 lcs_coverage=0.917749
$ for t in CSAT_TAC CSAT_PROVE CSAT_REFUTE BRIDGE_FINISH_KEEP_TAC; do grep -o "$t" .bench/xcii649/cap-p256/answer.fed | wc -l; done
0
0
0
0
```

`classify_coverage(0.917749)` is **`mixed`** (`0.88 <= 0.917749 < 0.99`), not `structural`; the ledger records the measured class. `research/receipts/xcii22-provenance-audit.json` grows **273 → 274** (byte-preserving for the prior tasks):

```console
$ python3 .bench/xcii649/append_provenance.py
x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT: mixed (body 231, token_lcs 212, lcs_coverage 0.917749)
before_sha256 22a258068cee442efbdee59df3c602cf48947ebd125c1d35e71c058630b71c32
after_sha256 d637910f032bafdad0bec5dcedbe9551c8c6115f204c506f3499069fc28c2c16
tasks 273 -> 274
existing_tasks_byte_identical True
```

## 6. Ledger flip, summary, identity audit, census

### 6.1 `coverage.csv`

```diff
-"x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT","x86","demont","p256","unsupported","","",""
+"x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT","x86","demont","p256","official_accepted","solver-free","mixed","generated:research/receipts/xcii649-demont-p256-coverage.md"
```

`solver-free`: measured 0 occurrences of `CSAT_TAC`/`CSAT_PROVE`/`CSAT_REFUTE`/`BRIDGE_FINISH_KEEP_TAC` in the 1,970-byte answer. `provenance=mixed` (§5). `construction=generated:research/receipts/xcii649-demont-p256-coverage.md`.

### 6.2 `coverage-summary.json` — before → after

Before: `official_accepted 273`, `unsupported 625`, x86 145/435, provenance 124/78/71, construction 229/44.

After (regenerated by `.bench/xcii649/gen_summary.py`, sha256 `a7fcc45089289b2d4b8cdc0232ff4f478e3ed81e0b523f0a86d3a3e6fd183edc`):

```json
{
 "total": 898,
 "arm": 463,
 "x86": 435,
 "official_accepted": 274,
 "official_failure": 0,
 "superseded": 0,
 "unsupported": 624,
 "by_arch": {
  "arm": {"accepted": 128, "official_failure": 0, "superseded": 0, "unsupported": 335},
  "x86": {"accepted": 146, "official_failure": 0, "superseded": 0, "unsupported": 289}
 },
 "provenance": {"structural": 124, "ported": 78, "mixed": 72},
 "construction": {"generated": 230, "transplanted": 44}
}
```

The `source` prose gains `+ xcii649-official-eval-demont-p256.csv (1; the x86 demont_p256 close)`.

### 6.3 Identity audit refresh

```console
$ python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
BASE_ROWS 274
EVENTS_APPLIED 160
REJECTIONS 0
ACCEPTED_TASKS 274
RESOLVED_IDENTITIES 274
MISSING 0
ledger_sha256 3c528e19cf8ccb11870242d5e5b0378d2ba7d58f30c696c81ca5d44db4c78f93
target_manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine_sha256 3452b0ab12ec2af148537293eea035c8149b217bac30e45aad9163d4443a4cb1
kernel_environment_sha256 1e9f1b3901ced3a0c23b869542e4023ff4d0fa77c2a49d706ec320ca268506d4
```

### 6.4 Emission census

`tools/emission_census.py --tasks-file .bench/xcii649/tasks_census.txt` (274 tasks = the XCII.636 list plus this task) under `tools/cap.sh --timeout 1800 12G --`. The task list is `.bench/xcii649/tasks_census.txt`; full log at `.bench/xcii649/census.log`, stderr at `.bench/xcii649/census.err`. The second run produced the identical `current-emission.csv` sha256 `d07171f484d24b1528e0a54448bd3660c2b19f7115225085e11a0e0f5586fd96`.

```console
wrote research/axis-a/current-emission.csv rows=274
compiler_revision c498985b49d5375158f87f3bc9f1017532b3a686
emitter_source_sha256 83d31a8ded921485c6a20a81b7bd04989676ca7dfad73fef4820b054bf2bc144
  x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT emitted=1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3 audit=1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3 matches=yes emitter=605301686e1a724c3c2b29c4efc223e0c4418395c57a0053ad97d87f7884b242
cap.sh: group=4136587 rc=0 sampled_group_peak_rss_kb=330544 max_process_vmhwm_kb=187144
```

Before: 273 rows, `matches`: 227 yes / 46 no. After: 274 rows, `matches`: **228 yes / 46 no**. The new row's command:

```text
target/debug/emit_x86 --task x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT --mode answer --out .bench/xcii349/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.answer.txt --object .bench/s2n-bignum/x86/p256/bignum_demont_p256.o --query .bench/xcii349/queries/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt
```

Per-arch emitter: arm `8231527f…` (128 rows), x86 `60530168…` (146 rows); one `emitter_source_sha256` (`83d31a8d…`) over all 274 rows.

## 7. Bound observation

Capture-time adjudicator bytes: `target/debug/adjudicate` sha256 `0396fb50e9e26eb0a2c7493e0b8b2a331ec9f319b5a34d6ea36a19a54d3e372d` (matches the capture manifest). Capture log `.bench/xcii649/p256.log` sha256 `f93e934995a151412ddfeda455c239091e0538f8520ba6ba66a37ecf781705ca`.

**Pre-existing freeze drift (recorded honestly).** As in XCII.636, the sealed `research/sealed/frozen.json` pins Cargo.lock at the 0.5.1 digest `ceea1699…`, while the committed 0.5.2 `Cargo.lock` is `2e996d2f…` (2392 B). The sealed descriptor was not modified; the tool was invoked with `--frozen .bench/xcii649/frozen-observation.json`, a scratch copy whose only change is the measured current `cargo_lock` entry. The fold therefore records `engine_freeze_match=no` for this row alongside the pre-existing `freeze_authenticity: no`. This is a separate freshness cell and does not invalidate the captured observation; `currently_admissible=yes`.

Observation command (`--exposure unknown`, `--cap 3G --timeout 240`):

```console
$ python3 tools/bound_observation_from_capture.py \
    --task x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT \
    --capture-workdir .bench/xcii649/cap-p256 \
    --capture-log .bench/xcii649/p256.log \
    --capture-log-sha256 f93e934995a151412ddfeda455c239091e0538f8520ba6ba66a37ecf781705ca \
    --observation-dir research/axis-a/observations/x86__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT \
    --adjudicator target/debug/adjudicate \
    --object .bench/s2n-bignum/x86/p256/bignum_demont_p256.o \
    --statement .bench/xcii578/queries/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
    --answer .bench/xcii649/cap-p256/answer.fed \
    --exposure unknown \
    --exposure-record research/axis-a/construction-exposure.json \
    --frozen .bench/xcii649/frozen-observation.json \
    --record-name bound-observation.json --also-observation-json \
    --cap 3G --timeout 240
task x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
record research/axis-a/observations/x86__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/bound-observation.json
record research/axis-a/observations/x86__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/observation.json
artifact 16e211b5f27780a7cdfb321a50af2730453d7f8ab079851129b7285c5fbfb47d
statement_file 27ad28e8c03a182994da2cf359ff3c4125be1afca3189de551e526a3f40524c9
statement d34ab7ca39ed2e5c723c3337fae7deda4c5e5dd614fcc6004c1adc356359dc9a
certificate 1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3
semantics 0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527
target_manifest 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine 5db88f73e068bfd5a120847279d40f0804872b3649e4c5b98811c448f75ff7a8
kernel c3a42a87e9af48a4975266dfb5ac880578dcbcd81bdbc70916f4602953e62be3
configuration acecae1a11ea2b49386f1a0f86e47373c5bb086e96b77a32d06657f4041778ec
transcript f93e934995a151412ddfeda455c239091e0538f8520ba6ba66a37ecf781705ca bytes=792669
adjudicator 0396fb50e9e26eb0a2c7493e0b8b2a331ec9f319b5a34d6ea36a19a54d3e372d
K_proof b25c0f13e6a30ff9c9015f0ac61856ad75edd4d16f5e21c06a1f0b649f51d380
K_construction 6a1432e0df28361dd2ab70a7ca82e3c411cf98a997233c4b609ecba79cc027ee
K_observation 05278451ca07629d0c021f1ce5bfe5f2d180dbb618df25e1fdd62b84ddaa1e29
audit_answer 1cf34f3be7fb804bb793fdba493c71ed262106482f821aa60bb39b695149fdf3
audit_identity_same True
```

Observation identity: `sealed-capture-adjudication/unknown`, `exposure=unknown`, `exposure_record=research/axis-a/construction-exposure.json`; verdict `conclusion_sha256=d34ab7ca…`, `object_sha256=16e211b5…`, `hyp=0`, `frees=0`, `mask=[1,2,3]`.

## 8. Canonical fold and checks

### 8.1 `--bound-observations` (verbatim)

```console
$ tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 274
observation_denominator 241 admitted, 33 refused, of 274 (benchmark 241/274, extra 0/0)
current_emission_rows 274
policy_differences 0 rows 0 negative-preservation
construction_records 1 invalid 0
historically_accepted: yes=274 no=0 unknown=0
valid_proof: yes=274 no=0 unknown=0
currently_reproducible: yes=228 no=46 unknown=0
dependency_closed: yes=274 no=0 unknown=0
artifact_bound: yes=274 no=0 unknown=0
independently_constructed: yes=0 no=45 unknown=229
statement_bound: yes=274 no=0 unknown=0
revoked: yes=0 no=274 unknown=0
currently_admissible: yes=274 no=0 unknown=0
evidence_key: available=241 unavailable=33
proof_key: available=241 unavailable=33
construction_key: available=241 unavailable=33
observation_key: available=241 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=274 type=ordered-log
evidence_key_admitted 241 refused 33
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=241 unavailable=0 current_artifact_superseded=31
freeze_authenticity: no
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=faa272584d2351d042d319a75f27014f645eacbf9dd49c3bdbd8d532d163df72
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=86af029e6c9c66dff9a1b3febad8ea0d08cf58e4a88cabb7c1703b33c9142c85
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d
bindings: statement=274/274 executable=274/274 certificate=259/274 semantics=274/274 dependencies=274/274 target_manifest=274/274 kernel=241/274 engine=241/274 configuration=241/274 ledger=274/274 observation=274/274 transcript=241/274 verdict=274/274
cap.sh: group=4134895 rc=0 sampled_group_peak_rss_kb=68636 max_process_vmhwm_kb=70444
```

`evidence-dimensions.csv` diff is exactly one added row (+1 line); the new row is `currently_admissible=yes`, `currently_reproducible=yes`, `dependency_closed=yes`, `independently_constructed=unknown`, `evidence_key=b25c0f13…` (`K_proof`), `engine_freeze_match=no`.

`--refresh-emission`:

```console
$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
refreshed research/axis-a/evidence-dimensions.csv
  rows 274
  changed 0
  emitter_source_sha256 83d31a8ded921485c6a20a81b7bd04989676ca7dfad73fef4820b054bf2bc144
```

### 8.2 `--check-dimensions`

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 274
dimensions_checked 2466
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
rows 274
components 17
evidence_record_complete 241/274
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

The gap profile is unchanged (33 refused captures, 246 gaps); the new row is fully complete and absent from the gap table.

### 8.4 Tool/test population constants updated

- `tools/evidence_dimensions.py`: `VERDICT_RECEIPTS` gains `xcii649-official-eval-demont-p256.csv`.
- `tools/dependency_closure.py`: `ACCEPTED_ROWS = 274` (plus the `/274` and `274 accepted rows` prose).
- `tests/axis_a_ledger.rs`: verdict list gains xcii649; accepted `273 → 274`; `csv_ok 273 → 274`; solver-free set gains `x86.bignum_demont_p256`; measured provenance `mixed 71 → 72`, population `272 → 273` (structural/ported unchanged at 123/78); construction `generated 228 → 229`, population `272 → 273`.
- `tests/evidence_lifecycle.rs`: `independently_constructed unknown 228 → 229`; `currently_reproducible yes=227 → yes=228`; `currently_admissible yes=272 → yes=273` (with `no=1` for the 256th row); `observation_denominator 241 admitted, 33 refused, of 274 (benchmark 241/274, extra 0/0)`.
- `tests/xcii218_sealed_targets.rs`: retrospective official set `273 → 274`.
- `tests/test_dependency_closure.py`: `274 × 17`, `/274`, population `274` (gap counts unchanged: 246 / 33 / 0 / 231 / 15).

## 9. Tests and checks — verbatim

### 9.1 Rust tests

```console
$ tools/cap.sh --timeout 2400 8G -- cargo test --offline --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle --test xcii218_sealed_targets --test readme_release_identity
   Compiling tekmerion v0.5.2 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.92s

     Running tests/admissibility_guard.rs

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/axis_a_ledger.rs

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/evidence_lifecycle.rs

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.66s

     Running tests/readme_release_identity.rs

test readme_names_the_cargo_version_as_the_published_release ... ok
test readme_ledger_counts_equal_coverage_csv ... FAILED
test readme_coverage_ledger_matches_summary_and_csv ... FAILED
  readme_ledger_counts_equal_coverage_csv: assertion `left == right` failed: README Total accepted must equal coverage.csv accepted (274)
    left: 273
   right: 274
  readme_coverage_ledger_matches_summary_and_csv: assertion `left == right` failed: README x86 accepted must equal coverage-summary.json by_arch.x86.accepted
    left: 145
   right: 146
cap.sh: group=4136069 rc=101 sampled_group_peak_rss_kb=509672 max_process_vmhwm_kb=291012

$ tools/cap.sh --timeout 600 8G -- cargo test --offline --test xcii218_sealed_targets
running 5 tests
test result: ok. 5 passed; 0 failed
cap.sh: group=4136419 rc=0 sampled_group_peak_rss_kb=116576 max_process_vmhwm_kb=84636
```

The two failures are **only** the stale `README.md` headline counts (README still records `273` accepted / x86 `145`; it is outside the permitted write set and was not edited). All other Rust tests pass.

### 9.2 Python suite

```console
$ tools/cap.sh --timeout 600 8G -- python3 -m unittest tests.test_dependency_closure
..........
----------------------------------------------------------------------
Ran 10 tests in 0.925s

OK
cap.sh: group=4136496 rc=0 sampled_group_peak_rss_kb=66120 max_process_vmhwm_kb=33144

$ python3 tools/test_research_dashboard.py
........
----------------------------------------------------------------------
Ran 8 tests in 3.089s

OK
```

### 9.3 Dashboard, current-evidence, receipt lint

```console
$ python3 tools/research_dashboard.py
research_dashboard: wrote research/DASHBOARD.md (17089 bytes), research/dashboard.json (32561 bytes), updated research/CLAIMS.md metrics block; accepted=274/898 unsupported=624
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=274/898, unsupported=624; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/current_evidence.py --check
BASE_ROWS 274
EVENTS_APPLIED 160
REJECTIONS 0
ACCEPTED_TASKS 274
RESOLVED_IDENTITIES 274
MISSING 0
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

**Note on `research/CLAIMS.md`:** the tool rewrites only the generated metrics block; `--check` also validates current-count prose outside that block. The current-state prose lines in `research/CLAIMS.md` were updated to the derived 274/898, 624, 229, 228 yes/46 no and 241/274 values (historical 255/256-row passages kept revision-labelled) so `--check` passes; the generated block was written solely by `tools/research_dashboard.py`.

## 10. Coverage before / after

| measure | before | after |
|---|---:|---:|
| accepted (`official_accepted`) | 273 / 898 | **274 / 898** (30.51%) |
| unsupported | 625 | **624** |
| ARM accepted | 128 / 463 | 128 / 463 |
| x86 accepted | 145 / 435 | **146 / 435** |
| provenance (structural / ported / mixed) | 124 / 78 / 71 | **124 / 78 / 72** |
| construction (generated / transplanted) | 229 / 44 | **230 / 44** |
| solver (free / assisted) | 204 / 69 | **205 / 69** |
| generated text-structural headline | 122 / 898 | 122 / 898 |
| evidence rows / admissible | 273 / 273 | **274 / 274** |
| currently reproducible | 227 yes / 46 no | **228 yes / 46 no / 0 unknown** |
| evidence-record complete | 240 / 273 | **241 / 274** |

## 11. Exposure disclosure

The construction is the production emitter's generated answer (`target/debug/emit_x86`, recorded as `generated:research/receipts/xcii649-demont-p256-coverage.md`), solver-free with measured `mixed` token provenance. For the bound observation the exposure is recorded as **`unknown`** (identity `sealed-capture-adjudication/unknown`, `exposure_record = research/axis-a/construction-exposure.json`). The XCII.649 sealed manifest records `upstream_proof=…/bignum_demont_p256.ml reachable=no read=no` for the capture path, but the repository's construction-exposure ledger has **no exact entry** for this target and its ruling states that the four x86 demont census targets remain **unknown and must not be described as clean**; the XCII.578 unsupported census also emitted this target. Therefore the exposure is **not** claimed clean and **no sealed synthesis claim** is made. The kernel verdict and official-eval `OK` are verdicts about the answer bytes; coverage admission uses the retrospective development-mode ledger.

## 12. What was touched

`git --no-optional-locks status --short`:

```text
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
?? research/axis-a/observations/x86__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/
?? research/receipts/xcii649-official-eval-demont-p256.csv
```

Plus this receipt (`research/receipts/xcii649-demont-p256-coverage.md`). New observation directory (124 KB total):
`research/axis-a/observations/x86__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT/{answer.fed,bound-observation.json,observation.json,capture.log.gz,statement.txt,run/{manifest.txt,sealed.ml,sealed.mli,setup.stub}}`.

Git-ignored scratch: `.bench/xcii649/**` (generator, manifest, block/substituted module, replay work/logs, frozen copy, census task list/log). No commit, push, branch or tag was created. `TODO.md` and `README.md` were not modified.

## Appendix — exact command lines

```sh
cd /mnt/1tb_kingston/Tekmerion
free -g

# 1. official evaluator (fresh work dir)
mkdir -p .bench/s2n-bignum-bench/work-xcii649-p256/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT
cp .bench/xcii649/cap-p256/answer.fed \
   .bench/s2n-bignum-bench/work-xcii649-p256/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT/answer.txt
cd .bench/s2n-bignum-bench
../../tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii649-p256 1
../../tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261215_173122 1
cd /mnt/1tb_kingston/Tekmerion

# 2. binding rows
python3 .bench/xcii649/append_bindings.py

# 3. replay generator + one chunk
bash .bench/xcii649/link_gen.sh
python3 .bench/xcii649/gen_x649.py
bash .bench/xcii649/run_chunk.sh x649demontp256 x86 3600 X649_t_000
python3 .bench/xcii649/append_replay.py

# 4. provenance, ledger, summary, identity, census
python3 .bench/verify-xcii65/measure.py .bench/xcii649/cap-p256/answer.fed \
  .bench/s2n-bignum/x86/proofs/bignum_demont_p256.ml
python3 .bench/xcii649/append_provenance.py
python3 .bench/xcii649/flip_coverage.py
python3 .bench/xcii649/gen_summary.py
python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
  --tasks-file .bench/xcii649/tasks_census.txt \
  --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --spent-manifest research/axis-a/disclosed-development-allowlist.json \
  --out research/axis-a/current-emission.csv

# 5. bound observation
cp .bench/xcii636/frozen-observation.json .bench/xcii649/frozen-observation.json
python3 tools/bound_observation_from_capture.py \
  --task x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT \
  --capture-workdir .bench/xcii649/cap-p256 \
  --capture-log .bench/xcii649/p256.log \
  --capture-log-sha256 f93e934995a151412ddfeda455c239091e0538f8520ba6ba66a37ecf781705ca \
  --observation-dir research/axis-a/observations/x86__bignum_demont_p256__BIGNUM_DEMONT_P256_CORRECT \
  --adjudicator target/debug/adjudicate \
  --object .bench/s2n-bignum/x86/p256/bignum_demont_p256.o \
  --statement .bench/xcii578/queries/x86.bignum_demont_p256.BIGNUM_DEMONT_P256_CORRECT.txt \
  --answer .bench/xcii649/cap-p256/answer.fed \
  --exposure unknown \
  --exposure-record research/axis-a/construction-exposure.json \
  --frozen .bench/xcii649/frozen-observation.json \
  --record-name bound-observation.json --also-observation-json \
  --cap 3G --timeout 240

# 6. fold, dimensions, completeness, dashboard
tools/cap.sh --timeout 1200 8G -- python3 tools/evidence_dimensions.py \
  --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
python3 tools/dependency_closure.py --audit
python3 tools/research_dashboard.py
python3 tools/research_dashboard.py --check

# 7. tests / checks
tools/cap.sh --timeout 2400 8G -- cargo test --offline \
  --test axis_a_ledger --test admissibility_guard --test evidence_lifecycle \
  --test xcii218_sealed_targets --test readme_release_identity
tools/cap.sh --timeout 600 8G -- cargo test --offline --test xcii218_sealed_targets
tools/cap.sh --timeout 600 8G -- python3 -m unittest tests.test_dependency_closure
python3 tools/test_research_dashboard.py
python3 tools/current_evidence.py --check
python3 tools/receipt_lint.py
```
