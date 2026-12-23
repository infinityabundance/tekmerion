# T11.120.8 follow-up — byte-order group kernel verification and admission

- **Date:** 2026-12-23
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `50192717` (`main` also `50192717`).
- **Scope:** review-directed follow-up to
  `research/receipts/t11_120_8_byte_order_repair.md`: (1) kernel-check all 16
  derived byte-order rows, not the 4 previously sampled; (2) diagnose the x86
  second-attempt kernel check; (3) one batched refreeze, re-emit, evaluator
  rehearsal, and admission attempt; (4) confirm the `.bench/` path mapping note;
  (5) re-run relevant tests; (6) honest strict count.
- **Limits:** no protected sealed path (`research/sealed/queries/`,
  `research/axis-a/proof-consultations.jsonl`, sealed answers/evidence) was
  written; the only `research/sealed/` writes are the sanctioned refreeze
  `research/sealed/frozen.json` and two new content-addressed artifacts; no
  sealed reserve target was spent; no Python interpreter was invoked; no `.py`
  file was edited; and nothing was committed or pushed. All heavy commands ran
  through `tools/cap.sh 16G --` or `tools/cap_cargo.sh --timeout <s> 16G --`,
  one at a time.

## 0. Resource record

`free -g` before the kernel suite (evidence
`t11_120_8_byte_order_kernel_admission_measurements/free_g_before.txt`):
available **66G**. Before the test re-runs (`free_g_before_tests.txt`):
available **53G**. Evaluator preflights recorded `available_gb=54` and `56`.
Every run used the 16G cap; no cap fired. Kernel group peaks ranged
**203,980–307,412 kB**; the evaluator run peaked at **787,856 kB** group /
742,756 kB single process. The 16G cap requires ≥48G available, satisfied at
every preflight.

## 1. All 16 byte-order rows kernel-checked (16/16 CHECKED)

The 16 answers were re-emitted from the current tree (debug emitters;
`emit16.summary`: all `rc=0`) and checked sequentially with
`tools/sealed_capture.sh --cap 16G --timeout 1800 --workdir <absolute>`.
Evidence: `kernel16_per_row_verdicts.txt` (per-row verbatim `CheckedVerdict`,
`===EXEC CTOR===`, `attempt` and `sealed: CHECKED` lines) and
`x86_attempt1_failures.txt`.

Each row produced:

- a `CheckedVerdict` with `hyp=0 frees=0 mask=[1, 2, 3]`;
- `sealed: CHECKED: kernel rc=0, adjudicator rc=0`.

| task | answer sha256 | conclusion sha256 | object sha256 | hyp | frees | mask | constructor / attempt | verdict |
|---|---|---|---|---|---|---|---|---|
| `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | `8409b5d95818738c323010dd81453ae305ff566612f62637e2ba021270a2e23e` | `4f8e4e3623ae2354614fc90e8b0517c7355acef5897f5638feb4bc1301c176f1` | `8af6abdcffa56647cc490fbbc7f71251497800255ba9de2665a828995dfaba4c` | 0 | 0 | [1, 2, 3] | ARM_MK_EXEC_RULE / 1 (retried=0) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | `2feffd26d84de72036b5fd842e9b137905ae84665acffce64fc067cfb520c77e` | `322ca7e166321a5679bf7871eac125bdb7c0403aa3f97aa1a582010d48f91139` | `8af6abdcffa56647cc490fbbc7f71251497800255ba9de2665a828995dfaba4c` | 0 | 0 | [1, 2, 3] | ARM_MK_EXEC_RULE / 1 (retried=0) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | `5cb71a1f6b4851a44c729819a4f3b44306b10364f5282a9cacba3ec84e9171ae` | `f1876dcdcf2655e9247716180932b11a72641e1336d2b718d674cbfcf9b1b457` | `696c300fc554e5978cc0bf20e01097ca79cbc189452b5cb25f876e00e6b70baf` | 0 | 0 | [1, 2, 3] | ARM_MK_EXEC_RULE / 1 (retried=0) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | `c4d809800aa4dcbe2c77c508d8ffe2c01fb27789e20e3e9b320430b3911aeaea` | `aff3573f3dac29f0d4d0a258f734eb430f8a1aa481688909503d7b64af38712e` | `696c300fc554e5978cc0bf20e01097ca79cbc189452b5cb25f876e00e6b70baf` | 0 | 0 | [1, 2, 3] | ARM_MK_EXEC_RULE / 1 (retried=0) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | `d12d11e919330e995f34f133b175d3a144a35d2f0b21fc29d49f2cc748c42c84` | `6714820044cec781e63d219ecf24c77786896d07d4ca53b978e973a1d5599754` | `3b5d940354f32393a9ffc965b1158e1093adefbcde1b205075eb7c35821c4bd6` | 0 | 0 | [1, 2, 3] | ARM_MK_EXEC_RULE / 1 (retried=0) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | `520d21c750a04a4a0d8ed9b2607a7ba63e46fc00360b3db98a50729c201c4efd` | `ac94bf285b39833bb9a25a7da75913ea678c6063c30b6b6ad601b961908647b3` | `3b5d940354f32393a9ffc965b1158e1093adefbcde1b205075eb7c35821c4bd6` | 0 | 0 | [1, 2, 3] | ARM_MK_EXEC_RULE / 1 (retried=0) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | `03a6f6821639b871588e1f9a4f379fb87e20167b1587c4729dcf7920c7c6f8bb` | `ea5986c5e06cb36dfe1db9612ef35f51c7a6a813481af3fef539501dba83ae6b` | `af256c4bfb273b0103528bfa244bc232e52f8fb29f3adf28490cf4660b5f7729` | 0 | 0 | [1, 2, 3] | ARM_MK_EXEC_RULE / 1 (retried=0) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | `6f70272561f6e402eefbc4c582c8117207dc7c6cf5c702de2c2ba980d14d756a` | `82fa96d62ca513a560b4ba35839ec42654f779225ad766ee448bad1cfe708f59` | `af256c4bfb273b0103528bfa244bc232e52f8fb29f3adf28490cf4660b5f7729` | 0 | 0 | [1, 2, 3] | ARM_MK_EXEC_RULE / 1 (retried=0) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | `b7857c23a74a43e58259e3cacc9d03b8c7f1703f0a0200ffb32fd694c7dbb164` | `16bcf6628d9c72d03109dd23d8bf4c6df5400e437d33b93fd06b7259ae364f3d` | `94d072f104d2e266b26ae0f7486869ce1e6a755803ec0db52b083263aaeed902` | 0 | 0 | [1, 2, 3] | X86_MK_CORE_EXEC_RULE / 2 (attempt 1 structural switch) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | `1608afb992ee3b9d46aa8f82f56b1677eba8e445bcfa6472ba2d92155a2000f9` | `3b114126eb137dc806f2455bd372e4dac05738fb6663f39aa386753e1daf9480` | `94d072f104d2e266b26ae0f7486869ce1e6a755803ec0db52b083263aaeed902` | 0 | 0 | [1, 2, 3] | X86_MK_CORE_EXEC_RULE / 2 (attempt 1 structural switch) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | `e1feaa8874fb60b2566f6025e3a59d962753357676883456f83c0a9566a09f25` | `5f50194fa39dfc00edd60d849550bb9e8441729c8204be2b87f09e46dc383fd0` | `bfd27fb16b3a9afca710abcae1dcaf4c8e5a5b23b29de9621cef5ccbcf4431bf` | 0 | 0 | [1, 2, 3] | X86_MK_CORE_EXEC_RULE / 2 (attempt 1 structural switch) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | `8fa17d2d3ef2f57f0e748520f18cf723c18057dc9b6706ac11bdc411016c0017` | `627ddb32f1bb8a75c9393f72c260aab2e588d3ae6bf9d6450a3f7c4be330df5f` | `bfd27fb16b3a9afca710abcae1dcaf4c8e5a5b23b29de9621cef5ccbcf4431bf` | 0 | 0 | [1, 2, 3] | X86_MK_CORE_EXEC_RULE / 2 (attempt 1 structural switch) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | `cd4c6373c3f6005e7318453896b439b5e452765a2e6f5ba1b9f043110e8567aa` | `b89d5399ec4788807588add2199214500cd7b3dc22185fbe1688c45aad3838dc` | `42d21a77f2bf3e238863f320f1c91be4c7de4d29b7d2dce7f594368b28b8e16a` | 0 | 0 | [1, 2, 3] | X86_MK_CORE_EXEC_RULE / 2 (attempt 1 structural switch) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | `777c13180c1670a2265aee8a933325445830fa05f6c4dcca9a44802ff5098aaa` | `45884268ec1fd2208ba7487ff9b24f56454a51f8a798af3363635b64ff8ee170` | `42d21a77f2bf3e238863f320f1c91be4c7de4d29b7d2dce7f594368b28b8e16a` | 0 | 0 | [1, 2, 3] | X86_MK_CORE_EXEC_RULE / 2 (attempt 1 structural switch) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | `3af2f458420b891dfce8f9d270afbe74e8693b7d16646562ca48261e685052ff` | `25809994705cef2dc839a0a398a5419d68a06b8552b673364682a17e3f42c3e2` | `013ca3f82f4a44a8c32ee6a7ff9ce2196561c6074c549426d1045f6e6fb97cec` | 0 | 0 | [1, 2, 3] | X86_MK_CORE_EXEC_RULE / 2 (attempt 1 structural switch) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |
| `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | `eb412c0e345654b29ae0707d5308af0702d1e50e0976c5ac9de5055969691839` | `32b2c42465e19a64d439efa41381fec2cc4776bf3da5c69cc343a7d12e5e91bc` | `013ca3f82f4a44a8c32ee6a7ff9ce2196561c6074c549426d1045f6e6fb97cec` | 0 | 0 | [1, 2, 3] | X86_MK_CORE_EXEC_RULE / 2 (attempt 1 structural switch) | `sealed: CHECKED: kernel rc=0, adjudicator rc=0` |

The release emitters pinned in the refrozen `research/sealed/frozen.json` were
also run over the same 16 tasks and produced the exact same answer digests as
the debug-emitted answers checked above (`release_vs_debug_emit.txt`: 16
`MATCH` lines, 0 `DIFF`).

## 2. x86 second-attempt diagnosis (first failure recorded next to the pass)

This is **not** a retry of an identical deterministic kernel run. The harness's
x86 constructor dispatch is structural, as already documented in `README.md`:
default `X86_MK_EXEC_RULE`, one retry with `X86_MK_CORE_EXEC_RULE` when the
first transcript contains the `can't find bytes_loaded` signature (`README.md`
records 108 admitted x86 tasks needing that retry and 13 not needing it).

For each of the 8 x86 rows, attempt 1 built the unit with
`constructor=X86_MK_EXEC_RULE` and failed at tactic time:

```
attempt 1 constructor=X86_MK_EXEC_RULE rc=0 adjudicator_rc=None status=failed reason=bytes_loaded-constructor-mismatch switch_kind=default automatic_retry=False manual_switch=False hand_choice=False ... failure_class=structural_signature message_bytes=323 message_lines=3
```

The transcribed failure is `Failure("X86_CONV: can't find \`bytes_loaded .. ..
<base>_tmc\` from ths")` for each x86 base (`bignum_bigendian_4`,
`bignum_bigendian_6`, `bignum_littleendian_4`, `bignum_littleendian_6`; see
`x86_attempt1_failures.txt`). The 8 derived x86 goals use
`bytes_loaded ... (BUTLAST <base>_tmc)`, so the default constructor cannot find
the matching `bytes_loaded` fact. The sealed-capture harness then made its
documented structural automatic switch to `X86_MK_CORE_EXEC_RULE`; attempt 2
ran and only that transcript was adjudicated:

```
attempt 2 constructor=X86_MK_CORE_EXEC_RULE rc=0 adjudicator_rc=0 status=passing reason=adjudicated-checked switch_kind=automatic_retry automatic_retry=True ...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=1 attempts=2 manual_switch=0 hand_choice_count=0
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

The kernel is deterministic and was not re-run on identical input; the first
attempt used a structurally different constructor and failed before
adjudication. No resource limit, timeout, kill, or environment flake was
involved (all `rc=0`; no cap fired). The 8 ARM rows used
`ARM_MK_EXEC_RULE` once, `attempts=1`, `retried=0`.

## 3. One batched refreeze and fixture refresh

- `target/debug/freeze_sealed_engine` was run twice to
  `target/t11_120_8_kernel16/frozen.{first,second}.json`; both are byte
  identical and equal to the installed `research/sealed/frozen.json`, sha256
  `c96dc657f2e1686aebb8296a86948b3911711df33625f87a22c6405ee79de86e`
  (previous committed `ce40796c24d54f8d45d1311451dd4b9d1f92fed327fceb3725dae58726f332a0`).
  The only changed entries are the two engine binary digests/bytes:
  `emit` 6,174,872 / `70bb1497…` → 8,875,600 / `1cddc74e…`; `emit_x86`
  6,321,592 / `80f7a098…` → 9,017,128 / `8353b2ea…` (`frozen_json.diff`).
- `target/debug/frozen_artifact store --manifest research/sealed/frozen.json`:

```
store: emit digest=1cddc74e3b40b934059469beb4d3ac0f7d9d423406d0f2c0ac8e40c3108aa73e uncompressed=8875600 stored=2875852 path=research/sealed/artifacts/sha256/1cddc74e3b40b934059469beb4d3ac0f7d9d423406d0f2c0ac8e40c3108aa73e.xz
store: emit_x86 digest=8353b2eacade7804509087dd76a75d28e34e14873d990aabf861f7934c409a18 uncompressed=9017128 stored=2901556 path=research/sealed/artifacts/sha256/8353b2eacade7804509087dd76a75d28e34e14873d990aabf861f7934c409a18.xz
store=ok stored=2 total_store_bytes=104659256 budget_bytes=20971520
```

  Both new blobs are < 8 MB (2,875,852 B and 2,901,556 B).
- `fixture_refresh` refreshed only the two fixtures pinning the freeze, using
  written-reason manifest
  `t11_120_8_byte_order_kernel_admission_measurements/fixture_refresh_manifest.json`
  (sources under `refresh_sources/`): `tests/fixtures/t11_131_7h/cli_refusals.json`
  (sha256 `f770c37e…`) and `tests/fixtures/t11_131_7h/xcii703.json` (sha256
  `bd11f91c…`). Check after apply:

```
fixture_refresh: OK target=tests/fixtures/t11_131_7h/cli_refusals.json
fixture_refresh: OK target=tests/fixtures/t11_131_7h/xcii703.json
fixture_refresh: OK entries=2 manifest=./research/receipts/t11_120_8_byte_order_kernel_admission_measurements/fixture_refresh_manifest.json
```

## 4. Official evaluator rehearsal (16/16 OK)

Python execution is banned by AGENTS.md rule 11, so the Python setup script
`combine-answer-and-setup.py` was **not** executed. The rehearsal script
`target/t11_120_8_kernel16/run_official_eval.sh` transcribes that setup using
`bash` + `jq` (per-problem query, template head and timeout from the committed
`problems.json`/`timeout-map.json`/`timeouts.json`; the same `bench_run`
wrapper with `timeout + 30`, axioms-before/after check and `PROFILE` output),
then runs the **unmodified** `synchk.sh` and `run-answers.sh` in
`.bench/s2n-bignum-bench/`. This is a rehearsal transcription, not the Python
combine script.

- `official_eval_prepare.log`: all 16 rows `syntactic check PASSED`.
- Eval dir `.bench/s2n-bignum-bench/eval-20261223_192302/`: 8 `.ml` units, 16
  `bench_run` entries (2 per unit), timeout 120 s per problem.
- Clean run (`official_eval_run_clean.log`): cap `rc=0`, elapsed 395.000 s,
  group peak 787,856 kB; the initial run had an auxiliary `.bench_run_code.ml`
  picked up as an extra unit (compile failure, harmless; moved to
  `target/t11_120_8_kernel16/eval_aux/`); the quoted clean rerun has no
  auxiliary unit.
- All 16 `*.judge.txt` are `OK`; all 16 `PROFILE` lines end `OK`
  (`official_eval_judge_profile.txt`):

```
PROFILE arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT 0.720 OK
PROFILE arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT 0.740 OK
PROFILE arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT 1.445 OK
PROFILE arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT 1.460 OK
PROFILE arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT 0.692 OK
PROFILE arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT 0.695 OK
PROFILE arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT 1.387 OK
PROFILE arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT 1.383 OK
PROFILE x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT 0.406 OK
PROFILE x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT 0.403 OK
PROFILE x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT 0.792 OK
PROFILE x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT 0.757 OK
PROFILE x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT 0.329 OK
PROFILE x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT 0.326 OK
PROFILE x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT 0.678 OK
PROFILE x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT 0.659 OK
```

## 5. Admission attempt and exact blockers (strict remains 246)

No sealed reserve was spent. The sanctioned admission tool
`re_adjudicate` was tried on one row into a scratch out-dir:

1. **Committed emission census is fail-closed/stale (decision 0034).**

```
refuse arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: emitted-answer-differs-without-different-emission-census:census-matches='yes':emitted=8409b5d95818738c323010dd81453ae305ff566612f62637e2ba021270a2e23e:audit=ad2453981b78538d6782e53cdb2922ae11fed50be68ff5049c44ebe835912a76
```

   The committed `research/axis-a/current-emission.csv` still records
   `matches=yes` for the old answers, so a changed emission is refused unless a
   census row records the new emission (`matches=no`).
2. A trial census was generated into scratch
   (`emission_census_trial.txt`: all 16 rows show the new emitted digests with
   `matches=no`), and the admission was retried; it then refused on the
   semantic model:

```
refuse arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: semantics-model-missing:arm/proofs/base.ml
```

   `.bench/s2n-bignum/{arm,x86}/proofs` is mode `0000` and locked
   (`proof_access status`: `"locked": true`, arm/proofs 362 files; decision
   0002 / XCII.684), so the admission path cannot read the semantics model.
   The committed census was restored byte-identically
   (`current_emission_restore_check.txt`: both sha256
   `8fd0aba8…`; `git status` clean for that file). No census write was kept.

**Result:** strict count remains **246** (`self_containment_status --check`),
with 33 pending; clean-provenance count remains **1**. Strict 262 is **not**
claimed. Unblocking admission requires authorization for either a sanctioned
census re-emission refresh for these 16 rows or an admission path that does
not read the locked proof-tree semantics model; both are decisions outside a
subagent's authority (decision 0002 proof lock; re-emission/fail-closed census
decision 0034).

Evidence of the current counts after all work:

```
$ target/debug/self_containment_status --check
self_containment_status: OK official_accepted=279 self_contained_accepted=246 pending_repair_unbound=33 strict_headline='246 self-contained accepted + 33 pending repair'

$ target/debug/self_containment_replay --check
self_containment_replay: OK accepted=279 self_contained=246 unbound=33 replay_verified=11 evidence_derived=268 unrun=0 overall_pass=246 overall_fail=33

$ target/debug/clean_provenance_status --check
clean_provenance_status: OK official_accepted=279 strict_self_contained=246 included=1 post_lock_rows=3 excluded=2 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
```

## 6. Tests (verbatim counts after fixture refresh)

All runs used `tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline`.

```
tests/xcii228_sealed_freeze.rs                                 5 passed; 0 failed
tests/t11_120_8_pending_self_containment_repair.rs             8 passed; 0 failed
tests/t11_131_7h_experiments_batch3.rs                         9 passed; 2 failed
tests/t11_131_6b_mutation_sealed_tools.rs                     13 passed; 0 failed
tests/t11_120_math_dependency_metrics.rs                       2 passed; 0 failed
tests/t11_131_2b_evidence_dimensions.rs                       10 passed; 2 failed
tests/evidence_lifecycle.rs                                   25 passed; 1 failed
```

The fixture refresh fixed the two freeze-pinning failures
(`widened_cli_refusals_match_python`, `xcii703_reemit_and_sweep_helpers_match_python_fixtures`).

All four remaining failures are **pre-existing at base HEAD** and unrelated to
this working tree (which changes only `frozen.json`, two fixtures, and new
artifacts/receipts):

- `t11_131_7h`: `xcii708_report_matches_python_fixture`,
  `xcii713_report_and_demo_parsing_match_python_fixture` — source drift in
  `src/tools/arith_derive/relationship_discovery.rs` (actual 67,444 bytes vs
  fixture 58,195 bytes).
- `t11_131_2b`: `cli_modes_match_recorded_python_outputs` and
  `historical_generation_matches_recorded_python_outputs`; `evidence_lifecycle`:
  `regenerated_dimensions_reproduce_the_hand_guided_row` — all three are the
  same drift: construction records pin `src/tools/emit.rs` sha
  `e331b1d8…` (commit `bae7b3c8`), but commits `87352c38` and `50192717`
  changed `emit.rs` to `82e09828…` and then `957f331f…` (current). Evidence:
  `pre_existing_source_drift.txt`; the failure excerpts show
  `evidence[0]-sha256-mismatch:src/tools/emit.rs:claimed=e331b1d8…:actual=957f331f…`
  and `construction_records 2 invalid 5`.

Per-test summaries are in
`t11_120_8_byte_order_kernel_admission_measurements/tests_*_summary.txt`.

## 7. `.bench/xcii39/spent-union.json` path mapping note

The historical `.bench/xcii39/spent-union.json` path named by 36 accepted
observation `emit.log` files (and `current-emission.csv`) maps to the committed
permit copy `research/axis-a/spent-union.json`: both files are 5,939 bytes with
sha256 `faf24481e138a6295d3d2d8337d9151210e71d9196d7c42d053ac975677fe170`.
The mapping note is already recorded in
`research/receipts/t11_120_8_byte_order_repair.md` §4, `README.md` and
`CHANGELOG.md`, and remains accurate after this work (re-verified by sha256).

## 8. Changed / added files (working tree; not committed, not pushed)

- `M research/sealed/frozen.json` — one batched refreeze of release
  `emit`/`emit_x86`.
- `A research/sealed/artifacts/sha256/1cddc74e….xz` (2,875,852 B),
  `A …/8353b2ea….xz` (2,901,556 B) — content-addressed frozen artifacts.
- `M tests/fixtures/t11_131_7h/cli_refusals.json`,
  `M tests/fixtures/t11_131_7h/xcii703.json` — native `fixture_refresh` with
  written-reason manifest.
- `A research/receipts/t11_120_8_byte_order_kernel_admission_measurements/` —
  evidence files (`free_g_before*.txt`, `emit16.summary`,
  `kernel16_per_row_verdicts.txt`, `x86_attempt1_failures.txt`,
  `official_eval_prepare.log`, `official_eval_run_clean.log`,
  `official_eval_judge_profile.txt`, `frozen_json.diff`, `refreeze_sha256.txt`,
  `frozen_artifact_verify.txt`, `fixture_refresh_manifest.json`,
  `fixture_refresh_check.txt`, `refresh_sources/`,
  `admission_trial_refusal_current.txt`, `admission_trial_step2.txt`,
  `emission_census_trial.txt`, `current_emission_restore_check.txt`,
  `proof_access_status.json`, `pre_existing_source_drift.txt`,
  `release_vs_debug_emit.txt`, `tests_*_summary.txt`).
- `A research/receipts/t11_120_8_byte_order_kernel_admission.md` (this
  receipt).
- `M TODO.md` (T11.120.8 progress; condensed to stay under the 100,000-byte
  limit), `M research/todo-index.json` / `.md` (regenerated/checked),
  `M README.md` / `M CHANGELOG.md` (byte-order status only where the strict
  sentence is stated; strict 246, clean-provenance 1, no 262 claim).
- Untracked `Tekmerion 898 proof compiler roadmap.md` was pre-existing and left
  untouched. No `.py` file was modified.

## 9. Remaining work / blockers

- Strict count stays **246 + 33 pending**; clean-provenance **1**. The 16
  byte-order rows now have all-16 kernel `CheckedVerdict`s and an evaluator
  rehearsal 16/16 `OK`, but cannot be admitted until the two blockers in §5
  are resolved by authorized decisions (fail-closed census refresh and/or a
  proof-access-compatible admission path).
- 17 rows remain pending: 8 p384 `swlemma`/`mmlemma` (deferred to mod-p solve),
  2 `BIGNUM_FROM_MEMORY_LT_P521`, 2 p256k1, 1 Karatsuba, 2 shift, 2 negmodinv.

## 10. Process notes

- The very first invocation of the kernel batch script used a relative
  `--workdir`; the capture harness then failed all rows with `rc=127`
  (`…/work/<slug>/work/<slug>/sealed.exe: No such file or directory`). The
  script was fixed to pass an absolute workdir and the batch was re-run; the
  rc=127 transcripts were overwritten by the clean rerun, so this is recorded
  from the session console, not as a kernel result.
- The initial evaluator rehearsal had an auxiliary `.bench_run_code.ml` inside
  the eval directory that `run-answers.sh` compiled as an extra unit (compile
  failure, harmless); it was moved to `target/t11_120_8_kernel16/eval_aux/` and
  the clean rerun quoted in §4 has no auxiliary unit.
- All heavy commands were capped and sequential; no proof build was run in the
  foreground of a second concurrent heavy command; no cap fired; no sealed
  reserve was spent.
