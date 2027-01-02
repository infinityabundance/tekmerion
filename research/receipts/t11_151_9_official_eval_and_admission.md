# T11.151.9 — Decision-0043 official evaluator `OK` and sanctioned admission of ARM `tomont_p256`

Date: 2027-01-02. Task: `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`.
Repository publication is handled by the orchestrator.

## 1. Candidate and preconditions

- Construction time on the frozen T11.151.8 tree: debug-disabled capture
  inner elapsed `90.318 / 90.373 / 91.402` s (stats `91.977` s),
  `tactic_total=58.103` s, `===CLOSED===`, `EMITTED_SUBGOALS=0`, peak RSS
  1.82 GB. Receipt: `research/receipts/t11_151_8_construction_time_optimisation.md`.
- Frozen manifest before this cycle: `research/sealed/frozen.json` SHA-256
  `d90cbc7c6f42474738b17e3281543e5203819071c427686241d0c2b2fc8a8ab2`
  (`freeze_sealed_engine --verify` = ok). Release emitters
  `target/release/emit` `1f48f29a…` (9,828,960 B) and `emit_x86` `bbc2eae1…`
  (9,615,824 B) match `frozen.json`.
- Staged answer: the emitted tactic from the T11.151.8 debug-disabled capture,
  `1,217,808` bytes SHA-256
  `035ca07d6cd6ba5288124611216d26e978b26730fa2363300ce23437d1008976`, copied
  to `.bench/t11_151_8_official_eval/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT/work/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT/answer.txt`
  (byte-identical, same SHA-256).
- Unchanged official per-problem budget for this task in
  `.bench/s2n-bignum-bench/timeout-map.json`: `timeout_sec = 120`
  (`prove_secs = 6.926`).
- Decision 0043 identity (`research/decisions/0043-isolated-official-evaluator-python-exception.md`
  SHA-256 `ff474e8f73b1723897eb0f82e5d8eea5191ff8e38d6d7944bd2e61df16c29c6b`).
- Evaluator code digests (unchanged, pinned in the receipt below):
  `assess_answer.py` `3f179149…`, `combine-answer-and-setup.py`
  `b0896376…`, `collect-problems.py` `85c17fbe…`, `collect-verdicts.py`
  `3dfe47bc…`, `answer_csv_format.py` `de2278b0…`, `problems.json`
  `74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4`.

## 2. Decision-0043 isolated official evaluator (orchestrator-only)

`free -g` before stage 1: available 72 GiB (4G cap compliant under the 3×
rule). The evaluator ran in two `bwrap --unshare-net` stages with the
repository read-only and only git-ignored `.bench` writable.

Stage 1 (combine): a first invocation passed the work directory instead of its
`work` subdirectory and failed closed with
`subdirectory work in ... is not a valid problem name` (rc=1, no eval dir
created, cap line `group=3900825 rc=1 elapsed_s=0.293`); the corrected call
passed the directory whose children are problem ids and succeeded:

```text
$ bwrap --unshare-net --dev-bind / / --ro-bind /mnt/1tb_kingston/Tekmerion /mnt/1tb_kingston/Tekmerion \
    --bind /mnt/1tb_kingston/Tekmerion/.bench /mnt/1tb_kingston/Tekmerion/.bench -- \
    /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 600 4G -- \
    /usr/bin/python3 combine-answer-and-setup.py \
    /mnt/1tb_kingston/Tekmerion/.bench/t11_151_8_official_eval/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT/work 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT: syntactic check PASSED
eval-20270102_121206
cap.sh: group=3900899 rc=0 sampled_group_peak_rss_kb=432464 max_process_vmhwm_kb=283904 elapsed_s=5.430
```

Stage 2 (run answers, linear 1), eval directory
`.bench/s2n-bignum-bench/eval-20270102_121206`:

```text
$ bwrap --unshare-net --dev-bind / / --ro-bind /mnt/1tb_kingston/Tekmerion /mnt/1tb_kingston/Tekmerion \
    --bind /mnt/1tb_kingston/Tekmerion/.bench /mnt/1tb_kingston/Tekmerion/.bench -- \
    /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 1200 4G -- bash run-answers.sh eval-20270102_121206 1
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20270102_121206/ml_files_arm_bignum_tomont_p256.ml: Compiling
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20270102_121206/ml_files_arm_bignum_tomont_p256.ml: Running
cap.sh: group=3901191 rc=0 sampled_group_peak_rss_kb=1958196 max_process_vmhwm_kb=1779272 elapsed_s=134.730
```

Outcome: the judge file
`.bench/s2n-bignum-bench/eval-20270102_121206/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.judge.txt`
contains `OK` (2 bytes, SHA-256
`565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3`), and the
run outlog ends with the verbatim profile line:

```text
PROFILE arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT 59.101 OK
```

The judged run is `59.101` s, inside the unchanged `120` s per-problem budget.
The full evidence copies are under
`research/receipts/t11_139_official_eval/evidence/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT/`
(`judge.txt` `565339bc…`, `combine_bwrap.stdout` `42d04c6b…`,
`combine_bwrap.stderr` `44669cee…`, `run_bwrap.stdout` `544a2841…`,
`run_bwrap.stderr` `be93e694…`, `run.outlog` `52f4a5d4…`, 201,131 bytes). The
decision-0043 receipt
`research/receipts/t11_139_official_eval/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT.json`
records the task, answer digest/bytes, exact commands, environment
(`isolated=true`, `network=false`, `writes_to_repository=false`), rc=0,
stream digests, judge content/path/digest, `verdict = "OK"`.

## 3. Sanctioned admission transaction

`free -g` before check: available 72 GiB (16G cap compliant):

```text
$ tools/cap.sh --timeout 3600 16G -- target/debug/admit_candidates --root . \
    --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT
admit_candidates: checking arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT
admit_candidates: all 1 candidates pass; check-only mode (use --apply to transact)
cap.sh: group=3910814 rc=0 sampled_group_peak_rss_kb=1839960 max_process_vmhwm_kb=1779364 elapsed_s=163.477
```

`free -g` before apply: available 74 GiB:

```text
$ tools/cap.sh --timeout 3600 16G -- target/debug/admit_candidates --root . \
    --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --apply
admit_candidates: checking arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT
=== admitted 1
  admit arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT
coverage_before_sha256 18d4e91e7bb8d131552cb9961a85e71071f55a6ea07e9a88708f43703fa9c1c9
coverage_after_sha256 dab0bee75e4a2dd93765ee7e9ecb68fdca8c1699dfdae1a37577b2ab30eab326
transaction research/receipts/t11_138_admission_transaction.json
cap.sh: group=3941097 rc=0 sampled_group_peak_rss_kb=1831264 max_process_vmhwm_kb=1770608 elapsed_s=162.513
```

New artefacts written by the transaction:

- `research/receipts/t11_138_admission_records/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT.json`
- `research/receipts/t11_138_admission_transaction.json` (updated)
- `research/axis-a/observations/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT/`
  (`observation.json`, `answer.fed`, `emitted.answer`, `capture.log.gz` 51,394 B,
  `run/sealed.ml` 1,229,866 B; largest file 3.7 MB directory total)
- `research/axis-a/construction-records/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.construction.json`
- `research/axis-a/text-provenance/arm__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT.json`
- `research/axis-a/coverage.csv` (293 `official_accepted`, 605 `unsupported`),
  `coverage-summary.json`, `artifact-bindings.csv`, `current-emission.csv`,
  `evidence-dimensions.csv`, `evidence-keys.csv`, `expected-statements.csv`
  (updated by the transaction) and `research/receipts/t11_138_admission_verdicts.csv`.

## 4. Live-count reconciliation and census refresh

- `src/tools/dependency_closure.rs`: `ACCEPTED_ROWS` `292 -> 293`.
- `src/tools/self_containment_status.rs`: `EXPECTED_ACCEPTED_ROWS` `292 -> 293`,
  `EXPECTED_SELF_CONTAINED` `259 -> 260` (`EXPECTED_PENDING_REPAIR` stays 33).
  Rebuilt with `cargo build --offline --bins` (8G cap, rc=0).
- `answer_self_containment --root . --write`: `accepted=293 self_contained=260
  unbound_rows=33 distinct_unbound=12`.
- `self_containment_status --root . --write`: `official_accepted=293
  self_contained_accepted=260 pending_repair_unbound=33
  strict_headline='260 self-contained accepted + 33 pending repair'`.
- `dependency_closure --audit`: `gaps 246`, `gap_rows 33`,
  `class permanently-unrecorded 231`, `policy-superseded 15`,
  `recoverable-from-stored-bytes 0`.
- Authoritative 293-task emission census (T11.151.9 procedure, 16G cap,
  available 82 GiB):
  `emission_census --tasks-file research/receipts/t11_151_9_measurements/accepted_293_tasks.txt
  --audit research/receipts/xcii329-accepted-identity-audit.json --out research/axis-a/current-emission.csv
  --spent-manifest .bench/xcii39/spent-union.json --spent-manifest .bench/xcii558/spent-arm-demont.json
  --spent-manifest research/axis-a/disclosed-development-allowlist.json`
  -> `wrote research/axis-a/current-emission.csv rows=293`,
  `compiler_revision e70b6449fc87e6b83dd3089303feaa595f24ba01`,
  `emitter_source_sha256 3c256d25ab960f9c011e772032c4d9f2ab49ec6f6e4a0b8ed14d4d18fa7f2bb2`,
  `cap.sh: group=4039056 rc=0 ... elapsed_s=334.159`; `matches` 145 yes / 148 no.
  Because `src/tools/sampled_mutation.rs` (`EXPECTED_ELIGIBLE_ROWS` 259 -> 260) was
  then updated, the source identity moved; the census was re-run on the final
  source tree (16G cap, available 72 GiB; output
  `research/receipts/t11_151_9_measurements/census_refresh_run2.out`):
  `wrote research/axis-a/current-emission.csv rows=293`,
  `compiler_revision e70b6449fc87e6b83dd3089303feaa595f24ba01`,
  `emitter_source_sha256 d95ee1ba4c4395cf4e990570e54a83a41416b146c316fcc9b4fb20451960dc5a`,
  `cap.sh: group=1577 rc=0 ... elapsed_s=100.988`; `matches` 145 yes / 148 no;
  per-arch debug emitter identities arm `8f44d988…` (133 rows), x86
  `b9b38d61…` (160 rows). The earlier census output is superseded and its values
  are not claimed.
- `evidence_dimensions --refresh-emission research/axis-a/evidence-dimensions.csv`:
  `rows 293`, `changed 0` on the final census, `emitter_source_sha256 d95ee1ba…`.
  Current values: `independently_constructed: yes=0 no=65 unknown=228`;
  `currently_reproducible: yes=145 no=148 unknown=0`;
  `currently_admissible: yes=272 no=21 unknown=0`;
  `construction_records 21 invalid 0`; `observation_denominator 260 admitted,
  33 refused, of 293 (benchmark 260/293, extra 0/0)`.
- `research/CLAIMS.md` prose reconciled to these facts (293/898 = 32.63%,
  605 unsupported, 260/293 complete rows, strict 260 + 33, 145 yes / 148 no,
  yes 0 / no 65 / unknown 228, 249 generated / 44 transplanted, 21 recorded
  constructions, census identity `e70b6449…` / `d95ee1ba…`, admission mention);
  `research_dashboard --root . --check` = `OK (accepted=293/898,
  unsupported=605; ...)`.
- Native refreeze after the admission: `research/sealed/frozen.json` SHA-256
  `15625fbf80ff070942ddd73d203c4276d6f03f3a504757c99ee03b130724fbc0`
  (`freeze_sealed_engine --verify` = ok), `frozen_artifact store` ok,
  `template_provenance --refresh-evidence`/`--write`
  (`templates=81 consulted=44 ... rows=293 rows_matched=114 ... census=ok`),
  plan-only entry-point rehearsals merged into
  `research/receipts/t11_118_18-entrypoint-rehearsal.json` (both records carry
  the new frozen digest), frozen-digest fixtures `t11_131_7h` updated,
  `generation_ed.csv` / `generation_keys.csv` / `generation_stdout.txt`
  refreshed (293 rows), `t11_131_3` snapshots and `fixture_refresh` updated
  (`OK entries=12`), ripple chain `CHAIN_DONE` with all `RC=0`,
  `semantic_coverage_metrics` `accepted=293 strict_self_contained=260`.

## 5. Counts after admission

| Quantity | Before | After |
|---|---:|---:|
| Official accepted rows | 292 / 898 | **293 / 898** (32.63%) |
| Unsupported | 606 | **605** |
| Strict self-contained accepted | 259 | **260** |
| Pending strict repair rows | 33 | 33 |
| Evidence-record complete rows | 259 / 292 | **260 / 293** |
| Current-emission matches | 144 yes / 148 no | **145 yes / 148 no** |
| independently_constructed | 0 / 64 / 228 | **0 / 65 / 228** |
| currently_admissible | 272 yes / 20 no | 272 yes / 21 no |

## 6. Limitations

- The judged run was 59.101 s against the unchanged 120 s budget on a host
  observed at load average 3.88; the development capture variance recorded in
  the T11.151.8 receipt (`90.3–91.4` s inner) leaves ~29 s of margin.
- The T11.151.5 fourteen-target held-out preregistration remains the prepared
  artifact at freeze `66d1ca5f…`. This admission is of a development target
  and does not execute, spend or modify the protected reserve; the
  preregistration must be superseded once more at a final freeze before any
  protected execution.
- No protected target, object, query or proof was accessed; the only Python
  execution was the orchestrator-run frozen official evaluator under
  decision 0043 (`bwrap --unshare-net`, repository read-only).
