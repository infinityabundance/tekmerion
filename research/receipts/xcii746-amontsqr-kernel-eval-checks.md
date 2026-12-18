# XCII.746 — T11.114.5 almost-Montgomery square kernel checks and official evaluation

- **Date:** 2026-12-18
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Base commit:** `2f5fe0a0e3ddebeedf2d7af6c7dc9c25f0949a05` (short `2f5fe0a0`)
- **State at write time (`tools/receipt_state.sh`):**

```text
base=2f5fe0a0e3ddebeedf2d7af6c7dc9c25f0949a05 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

- **Deliverable:** re-emit/verify the four XCII.712 `_alt` almost-Montgomery
  square answers with the current frozen engine, kernel-check each sequentially
  through no-prefix sealed kernel replay using public objects/queries/answers
  only under `tools/cap.sh --timeout 900 16G`, run the unmodified official
  evaluator for all four, and admit only if all checks pass.
- **Outcome in one line:** all four answers re-emit byte-identically with the
  current frozen release engine (`emit 1fd7e735…`, `emit_x86 465e7133…`); sealed
  kernel replay checks `arm.bignum_montsqr_p256_alt` and
  `x86.bignum_montsqr_p256_alt` (`status=checked`, `hyp=0 frees=0
  axiom_mask=1,2,3`), while `arm.bignum_montsqr_p384_alt` refuses at compile
  (`Error: Unbound value mmlemma`) and `x86.bignum_montsqr_p384_alt` refuses at
  compile (`Error: Unbound value swlemma`); the unmodified official evaluator
  returns `OK` for all four; because two kernel checks fail, **no sanctioned
  admission or coverage change was made** (coverage remains **279 / 898**).
  Proof exposure log remains **0** lines.

No `src/**`, `Cargo.lock`, `research/sealed/frozen.json`, coverage ledger,
evidence-dimension, reserve or frozen-artifact file changed. Scratch lives under
git-ignored `.bench/t11_114_5/**`.

## 0. Resources, caps and limits

Final `free -g`, `df -h .` and proof-access status:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          74          24           0          24          50
Swap:            125          54          71
/dev/nvme1n1p1  1.3T  1.2T  100G  93% /mnt/1tb_kingston
```

Available memory stayed at 50–51 GiB during the runs, above the 48 GiB
preflight requirement for the 16 GiB cap (`3 × 16G`). Every kernel check ran
sequentially, one heavy process at a time, as:

```text
tools/cap.sh --timeout 900 16G -- tools/sealed_capture.sh ... --cap 16G --timeout 900
```

Each wrapper printed `preflight memory available_gb=50|51 requested_cap_kb=16777216
required_available_kb=50331648 safety_factor=3 verdict=allow override=0`.
Official evaluator invocations ran sequentially under
`tools/cap.sh --timeout 3000 16G`. Cargo/Python validation ran under
`tools/cap_cargo.sh`/`tools/cap.sh` at 6 GiB. No cap or timeout fired.

Proof tree locked and exposure log empty (no proof file was opened, listed or
chmodded):

```text
$ python3 tools/proof_access.py status
"content_read": false,
"locked": true
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Main harness ledger (`tools/session_budget.py --ledger .bench/t11_114_5/sessions.jsonl`):

```text
kernel_sessions=37 elapsed_s=586.629 max_session_s=80.545 nonzero_rc=5
```

The five nonzero entries are the four compile-failure wrapper entries (two
kernel compile refusals, each inner `rc=2` + outer `rc=1`) plus the first full
Python suite `rc=1` before the TODO-derived reports were refreshed (four
derived-report drift assertions after the TODO edit and one timing-sensitive
`bounded_parallel` assertion that passed on isolated rerun). Verification and
derived refresh after that used `.bench/t11_114_5/verify_sessions.jsonl`
(`kernel_sessions=9 elapsed_s=62.038 max_session_s=57.244 nonzero_rc=0`).

## 1. Engine and answer identity

Current frozen engine release binaries match `research/sealed/frozen.json`
(`sha256 20de5259…`):

```text
1fd7e73575cfbdff0cbf7cd9a3733de888e7119245b672ebe361bd1852f10324  target/release/emit          matches_frozen=True 6175352 B
465e7133b2d25b6da4bce33cacd380934af4e7538b1484d0b7982a35ad5866c7  target/release/emit_x86      matches_frozen=True 6321848 B
```

Public queries were copied verbatim from `.bench/problems.json` to
`research/experiments/xcii746/queries/`; `harness-manifest.json` binds the four
query/object digests (`sha256 de9862451ea1c95269c959b41b050e508fd870e852446e2a38215255bef70881`).
The ARM p256_alt query is byte-identical to the XCII.712 committed query.

Re-emission with the current frozen release engine produced answers
byte-identical to the XCII.712 answers (all four `cmp` IDENTICAL):

```text
297b8d16062be1d9971a0bce10f7b892e930f4ed8e76cb5bd62fe80e6412c4fe  3896 B  arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT
4271695cec0989408ef77795e918b04bb457d3582dc95acf5e898858f6dfe11d  5025 B  arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT
aac1507c1fb019df49b76a710af8695ee15620608ab8d0f3590b2ebfe938f8e1  3936 B  x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT
ef40690cba9aabbf4099dea1ba88636233d353522aa5dca11225ae3aa6365ef3  5846 B  x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT
```

## 2. Sealed kernel replay checks (public inputs only)

All four ran from `.bench/s2n-bignum-bench`-independent public inputs under
`tools/cap.sh --timeout 900 16G -- tools/sealed_capture.sh`:

- ARM targets used `--exec-ctor ARM_MK_EXEC_RULE`.
- x86 targets used `--exec-ctor X86_MK_CORE_EXEC_RULE` (matching the XCII.681
  deamont x86 captures; the queries name `BUTLAST <base>_tmc`).
- `--library-dir .bench/xcii34/gen`, `--sealed-manifest
  research/experiments/xcii746/harness-manifest.json`, public `.o` object and
  the re-emitted answer; no preloaded image.

### 2.1 `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`

```text
===VERDICT=== status=checked theorem=BIGNUM_AMONTSQR_P256_ALT_CORRECT conclusion_sha256=e26e0bbfadf31a0e183c3b5f01de85c57ddec1449ad6313f5383e49e564546c9 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=e6733ba2e1e3e5026b3f8fc912f979d78da2842deecde335ff0e9a010e24103a
===RESIDUAL===
===CLOSED===
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=2473645 rc=0 sampled_group_peak_rss_kb=32256 max_process_vmhwm_kb=20252 elapsed_s=35.845
```

Inner kernel cap line: `cap.sh: group=2473919 rc=0 sampled_group_peak_rss_kb=217968 max_process_vmhwm_kb=217968 elapsed_s=34.893`.
Manifest bindings: `expected_statement_sha256=e26e0bbf…`,
`expected_object_sha256=e6733ba2…`, `answer_fed` sha256 `297b8d16…`.

### 2.2 `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`

```text
===VERDICT=== status=checked theorem=BIGNUM_AMONTSQR_P256_ALT_CORRECT conclusion_sha256=1a9434e830bae9d88575203398fd6bcf419146983cae07b1dac6b61df8a158b8 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=98f70feed43f468d0bf9ad8cbaa685b09ce2802d80ec9ccf672bc238254cc8e0
===RESIDUAL===
===CLOSED===
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=2476153 rc=0 sampled_group_peak_rss_kb=40044 max_process_vmhwm_kb=20664 elapsed_s=60.751
```

Inner kernel cap line: `cap.sh: group=2476436 rc=0 sampled_group_peak_rss_kb=335384 max_process_vmhwm_kb=335384 elapsed_s=59.861`.
Manifest bindings: `expected_statement_sha256=1a9434e8…`,
`expected_object_sha256=98f70fee…`, `answer_fed` sha256 `aac1507c…`.

### 2.3 `arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT` — compile refusal

The answer uses `mmlemma` without defining it in the answer; the no-prefix
sealed environment supplies only the public object and statement, so the unit
does not compile:

```text
sealed: COMPILE FAILED
File "sealed.ml", line 304, characters 40-47:
304 |   RULE_ASSUM_TAC(fun th -> try MATCH_MP mmlemma th with Failure _ -> th) THEN
                                              ^^^^^^^
Error: Unbound value mmlemma
cap.sh: group=2476068 rc=2 sampled_group_peak_rss_kb=28412 max_process_vmhwm_kb=14212 elapsed_s=0.235
cap.sh: group=2475972 rc=1 sampled_group_peak_rss_kb=25344 max_process_vmhwm_kb=20616 elapsed_s=0.403
```

No `===VERDICT===` line was produced. The XCII.712 receipt §7 already noted
that the ARM p384 close relies on the benchmark setup's `mmlemma`; this is the
exact sealed-replay blocker.

### 2.4 `x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT` — compile refusal

The answer defines `mmlemma` locally but uses `swlemma` without defining it:

```text
sealed: COMPILE FAILED
File "sealed.ml", line 315, characters 32-39:
315 |     RULE_ASSUM_TAC(REWRITE_RULE[swlemma]) THEN
                                      ^^^^^^^
Error: Unbound value swlemma
Hint:   Did you mean mmlemma?
cap.sh: group=2479960 rc=2 sampled_group_peak_rss_kb=19200 max_process_vmhwm_kb=14292 elapsed_s=0.238
cap.sh: group=2479864 rc=1 sampled_group_peak_rss_kb=24888 max_process_vmhwm_kb=20528 elapsed_s=0.406
```

No `===VERDICT===` line was produced.

## 3. Official evaluator (unmodified, one run per answer)

Fresh single-task work dirs `.bench/s2n-bignum-bench/work-t11_114_5-<short>/<TASK>/answer.txt`
with the answer hashes in §1. Unmodified `combine-answer-and-setup.py`,
`run-answers.sh`, `problems.json`, `ml_files/**`, `objfiles/`; all run
sequentially from `.bench/s2n-bignum-bench` under
`tools/cap.sh --timeout 3000 16G` with `num_cores=1`.

| task | eval dir | syntactic check | judge.txt | PROFILE | errlog |
|---|---|---|---|---|---|
| `arm.bignum_montsqr_p256_alt…` | `eval-20261218_222426` | `PASSED` | `OK` (`565339bc…`) | `PROFILE arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT 3.602 OK` | 0 B |
| `arm.bignum_montsqr_p384_alt…` | `eval-20261218_222515` | `PASSED` | `OK` (`565339bc…`) | `PROFILE arm.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT 16.098 OK` | 0 B |
| `x86.bignum_montsqr_p256_alt…` | `eval-20261218_222617` | `PASSED` | `OK` (`565339bc…`) | `PROFILE x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT 4.985 OK` | 0 B |
| `x86.bignum_montsqr_p384_alt…` | `eval-20261218_222730` | `PASSED` | `OK` (`565339bc…`) | `PROFILE x86.bignum_montsqr_p384_alt.BIGNUM_AMONTSQR_P384_ALT_CORRECT 21.046 OK` | 0 B |

Each `judge.txt` is exactly `OK` sha256
`565339bc4d33d72817b583024112eb7f5cdf3e5eef0252d6ec1b9c9a94e12bb3`; each
`run-answers.sh` process returned `rc=0`. Exact cap lines:

```text
combine arm256: cap.sh: group=2480137 rc=0 sampled_group_peak_rss_kb=233496 max_process_vmhwm_kb=183728 elapsed_s=2.554
run     arm256: cap.sh: group=2480269 rc=0 sampled_group_peak_rss_kb=698992 max_process_vmhwm_kb=670544 elapsed_s=40.011
combine arm384: cap.sh: group=2481896 rc=0 sampled_group_peak_rss_kb=234756 max_process_vmhwm_kb=183840 elapsed_s=2.565
run     arm384: cap.sh: group=2482027 rc=0 sampled_group_peak_rss_kb=686224 max_process_vmhwm_kb=669540 elapsed_s=53.422
combine x86256: cap.sh: group=2483819 rc=0 sampled_group_peak_rss_kb=269700 max_process_vmhwm_kb=184224 elapsed_s=2.775
run     x86256: cap.sh: group=2483962 rc=0 sampled_group_peak_rss_kb=820044 max_process_vmhwm_kb=744540 elapsed_s=64.518
combine x86384: cap.sh: group=2486075 rc=0 sampled_group_peak_rss_kb=313576 max_process_vmhwm_kb=183968 elapsed_s=2.835
run     x86384: cap.sh: group=2486223 rc=0 sampled_group_peak_rss_kb=859428 max_process_vmhwm_kb=749588 elapsed_s=80.545
```

The evaluator passes the two p384 rows because the benchmark template supplies
the proof-local `mmlemma`/`swlemma` bindings; that does not satisfy this task's
no-prefix sealed kernel replay requirement.

## 4. Admission decision and blocker

**Not admitted; no coverage claim.** The task requires all four kernel checks to
pass before following the sanctioned admission cycle. Only two of four passed;
the two p384 sealed replays failed to compile because the emitted answers are
not self-contained at the lemma level:

- `arm.bignum_montsqr_p384_alt`: uses `mmlemma` without defining it.
- `x86.bignum_montsqr_p384_alt`: uses `swlemma` without defining it (it does
  inline `mmlemma`).

Consequently `research/axis-a/coverage.csv` (`sha256
200b4406db2d49e3f2032bef86bada4a839452e113bdc538395b1e7bfcda8dd4`),
`coverage-summary.json` (`f09628d9…`), `current-emission.csv`,
`evidence-dimensions.csv`, `expected-statements.csv`, `artifact-bindings.csv`,
`research/receipts/xcii25-dependency-closed-replay.json`,
`xcii22-provenance-audit.json`, and all observations/construction records are
unchanged. No admission, ledger flip, replay row, provenance measurement or
official-evaluator verdict CSV was added. The exact blocker for a follow-up
constructor task is: the emitted p384 answers must define (or avoid) their
proof-local `mmlemma`/`swlemma` helper lemmas so the no-prefix sealed replay
compiles, and only then can the sanctioned admission cycle run on all four.

## 5. Validation, derived reports and checks

Targeted Rust tests (`tools/cap_cargo.sh --timeout 1800 6G -- cargo test
--offline --test axis_a_ledger --test xcii228_sealed_freeze
--test readme_release_identity --test evidence_lifecycle`):

```text
test result: ok. 7 passed; 0 failed (axis_a_ledger)
test result: ok. 26 passed; 0 failed (evidence_lifecycle)
test result: ok. 3 passed; 0 failed (readme_release_identity)
test result: ok. 5 passed; 0 failed (xcii228_sealed_freeze)
cap.sh: group=2489587 rc=0 sampled_group_peak_rss_kb=97800 max_process_vmhwm_kb=67208 elapsed_s=10.051
```

Full Rust suite (`--offline --no-fail-fast`, 6G cap):

```text
208 "test result: ok" suites; passed=2641 failed=0 ignored=9
cap.sh: group=2490238 rc=0 sampled_group_peak_rss_kb=396172 max_process_vmhwm_kb=516408 elapsed_s=55.135
```

Full Python suite before derived refresh failed 5 tests: four were
TODO-derived-report drift (`lifecycle_perf_receipt` and
`performance_ambitions_report` hashed the edited `TODO.md`) and one was
`test_bounded_parallel...determinism` (`max_active=1`), which passed alone on
rerun (`Ran 1 test in 4.383s OK`). After refreshing the derived reports, the
full suite passed:

```text
$ tools/cap.sh --timeout 1800 6G -- python3 -m unittest discover -s tests -p 'test_*.py'
Ran 426 tests in 57.165s
OK (skipped=1)
cap.sh: group=2517900 rc=0 sampled_group_peak_rss_kb=553712 max_process_vmhwm_kb=523800 elapsed_s=57.244
```

Derived refresh commands run under the verification ledger:

```text
marginal_cost: accepted=279/898 windows=9 measured_receipts=59 measured_kernel_sessions=2700 measured_elapsed_s=104837.710 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=489258
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=48138
lifecycle_perf_receipt: wrote json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md runs=3 stages=10
performance_ambitions_report: wrote research/axis-a/performance-ambitions.json (98519 bytes)
performance_ambitions_report: wrote research/axis-a/performance-ambitions.md (45250 bytes)
research_dashboard: wrote research/DASHBOARD.md (39490 bytes), research/dashboard.json (64998 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
```

Because this receipt adds a new measured footer, `marginal_cost.py` and
`lifecycle_perf_receipt.py` are refreshed once more after the receipt is
written; their `--check` and the dashboard/receipt-lint/blob-size/proof-exposure
checks are re-run and reported in the task summary.

## 6. Files added/changed

| path | role | sha256 |
|---|---|---|
| `research/experiments/xcii746/queries/*.txt` | four public queries from `.bench/problems.json` | `ceddcb2c…`, `43338787…`, `f0e64d8e…`, `88d046cb…` |
| `research/experiments/xcii746/harness-manifest.json` | public query/object digest bindings | `de9862451ea1c95269c959b41b050e508fd870e852446e2a38215255bef70881` |
| `research/experiments/xcii746/results.json` | machine-readable kernel/evaluator/blocker record | `de3aea2979b33086904bddaf224b14fe1c92cac710575e3fb3cdb5c23d989d1d` |
| `research/experiments/xcii746/README.md` | result summary and commands | `7131cb770f71e24fbf6e12145b87f70f34b1ef778c393443eee3f852b02ce22e` |
| `research/receipts/xcii746-amontsqr-kernel-eval-checks.md` | this receipt | (this file) |
| `TODO.md` | T11.114.5 marked done with blocker note | committed with derived refresh |
| `research/DASHBOARD.md`, `research/dashboard.json`, `research/CLAIMS.md` | dashboard refresh after TODO mark | derived |
| `research/axis-a/lifecycle-perf-receipt.{json,md}`, `research/axis-a/performance-ambitions.{json,md}`, `research/axis-a/marginal-cost.{json,md}` | derived report refresh | derived |

All changed/new files are below the 8,388,608-byte blob limit; the largest is
well under 500 KB. No artifact, proof, `src/**` or `Cargo.lock` file changed.

## 7. Honesty, limits and notes

- The two kernel-checked rows are not admitted because the task requires all
  four checks to pass and the admission cycle to be all-or-nothing; no partial
  coverage claim is made.
- The official evaluator `OK` verdicts are recorded as actual results, but they
  do not substitute for the failed no-prefix sealed kernel checks.
- No human proof file was opened, listed or chmodded; all proof-input bindings
  were public queries/objects and emitted answers. The sealed capture manifest
  records `upstream_proof=… reachable=no read=no`.
- The `arm.bignum_montsqr_p256_alt` and `x86.bignum_montsqr_p256_alt` verdicts
  are development kernel checks of public production rows, not held-out,
  reserve or admission claims.
- T11.116.26 is supported by the exact p384 self-containedness blocker recorded
  here; T11.116.26 itself remains open.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=37 elapsed_s=586.629 max_session_s=80.545 nonzero_rc=5
<!-- END TEKMERION_HARNESS_SESSIONS -->
