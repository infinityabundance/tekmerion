# T11.140 — Admission candidate, evaluation-population and T11.139 status audit (T11.140.1, T11.140.2, T11.140.5)

- **Date (Coordinated Universal Time):** 2026-12-29
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `1d047a7da92e012dd72ec894a718745e87b470cc`
- **Status:** audit receipt; no git write operation was performed; no source, test, documentation, TODO, decision, coverage, admission, observation, expected-statement or artifact-binding file was edited.
- **Write set:** this receipt and `research/receipts/t11_140_candidate_and_population_audit_measurements/` only. Every file in the measurement directory is smaller than 8,388,608 bytes (largest 30,976 bytes).
- **Measurements:** `research/receipts/t11_140_candidate_and_population_audit_measurements/` (verbatim command outputs, lists, digests and the admission check result).

**Abbreviations:** ARM means Advanced RISC Machine; CMUL means constant-multiply; ISA means instruction set architecture; RISC means Reduced Instruction Set Computer; KB means kilobytes; SHA-256 means Secure Hash Algorithm 256-bit; SHLD, SBB and NOT are x86 instruction mnemonics (shift left double, subtract with borrow, bitwise complement).

## 0. Compliance, resources and evidence discipline

- **Python rule:** no Python interpreter (no `python3`, no `python`) was executed for any inspection, measurement, edit, build or verification, and no `.py` file was edited. The frozen official evaluator was not run.
- **Protected state:** no sealed or protected target was probed, decoded, captioned or spent; no protected query was opened; the locked proof tree `.bench/s2n-bignum/*/proofs` was not unlocked or read. The proof-consultation log `research/axis-a/proof-consultations.jsonl` remains 0 lines with Secure Hash Algorithm 256-bit (SHA-256) digest `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` (the empty-file digest).
- **Pre-existing scratch files:** the two pre-existing files named in the brief (the roadmap document and the Rust test fallback output) were not read or modified.
- **Heavy-command discipline:** one heavy command at a time; all commands ran through `tools/cap.sh` with an explicit 16 GiB cap and timeout. `free -g` before the admission check was total 125, used 59, free 43, available 65 GiB; disk free 116 GiB. `free -g` after was total 125, used 59, free 43, available 65 GiB; disk free 116 GiB. No cap was overridden.
- **Official evaluator and `--apply`:** neither was run (orchestrator-only). The sanctioned admission tool ran in default check-only mode and wrote no repository file.

## 1. Admission candidate audit (T11.140.1)

### 1.1 Baseline and candidate identification

Committed `research/axis-a/coverage.csv` SHA-256 `5c7edd2900286ce4287fbd3f80b7cc20b85389c9a7937183c5e42db38a99d30c` has 898 rows: 286 `official_accepted` and 612 `unsupported` (286 + 612 = 898). Both requested candidate rows are `unsupported`:

| task | coverage status | receipted closure evidence |
|---|---|---|
| `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | `unsupported` | `research/receipts/t11_139_quotient_envelope_implementation.md` §5 (capture `===CLOSED===`, inner 65.971 s, freeze `28e4800c…`); `research/receipts/t11_139_certificate_substitution.md` §5 and §9/§10 (capture `===CLOSED===`, inner 66.825 s, freeze `535daf1b…`); `research/receipts/t11_139_monotonicity_and_cost.md` (monotonicity table row `28e4800c…`) |
| `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` | `unsupported` | `research/receipts/t11_139_quotient_envelope_implementation.md` §5 (capture `===CLOSED===`, inner 704.907 s, freeze `28e4800c…`); `research/receipts/t11_139_certificate_substitution.md` §5 and §9/§10 (capture `===CLOSED===`, inner 731.177 s, freeze `535daf1b…`); `research/receipts/t11_139_monotonicity_and_cost.md` (monotonicity table row `28e4800c…`) |

These two rows are the only unsupported rows that are closed by receipted evidence and are ordinary development candidates. Every other target with a `===CLOSED===` or `CheckedVerdict` closure in the T11.139 receipts is already `official_accepted`, except two sealed-reserve spent targets:

- `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` — receipted `CheckedVerdict` closure in `research/receipts/t11_139_seven_construction_verification.md` (and prior receipts); listed in `research/axis-a/sealed-reserve-spent.json`, coverage `unsupported`.
- `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` — receipted `CheckedVerdict` closure in `research/receipts/t11_139_final_spend.md` (owner-authorised protected attempt); listed in `research/axis-a/sealed-reserve-spent.json`, coverage `unsupported`.

Both are protected reserve targets consumed by preregistered sealed attempts, not ordinary admission candidates; neither was probed or processed in this audit. Note for the orchestrator: `admit_candidates::policy_guard` reads a `tasks` array from `sealed-reserve-spent.json`, whereas that manifest stores its ids under the `spent` object, so that file alone does not add the spent ids to the guard set; no code was changed here (out of write scope) and the two spent targets must not be treated as candidates.

The Stage-A transfer attempts in `research/receipts/t11_139_quotient_envelope_implementation.md` §6 for `x86.bignum_cmul_p384`, `x86.bignum_cmul_p521`, `x86.bignum_cmul_p25519_alt`, `x86.bignum_cmul_p256k1`, `x86.bignum_cmul_p256k1_alt`, `x86.bignum_cmul_sm2` and `x86.bignum_cmul_sm2_alt` were emitter refusals (sealed reserve or held-out marker), not closures.

Consequently, admitting the two eligible candidates would move coverage from 286 to 288 of 898 rows. The TODO target of 290 would require two further receipted-closed unsupported rows that this audit did not find; no other such row exists among the T11.139 closed evidence once protected spent targets are excluded.

### 1.2 Sanctioned check-only run

The binary `target/debug/admit_candidates` was already built (SHA-256 `f841f900b40f544466f499ef0a56f40073bbb541ac5ef89e0e6890e8a06792af`), so no cargo build was needed.

**First attempt — relative workdir path (diagnostic failure).** The invocation used `--workdir .bench/t11_140_admission_check` and refused in 3.3 s before any kernel capture because `tools/sealed_capture.sh` changes directory into the workdir and then executes the relative workdir path a second time (`.../derive/.bench/.../derive/sealed.exe: No such file or directory`, kernel rc 127). Verbatim output (`admission_check_relative_workdir.out`) and result (`admission_check_relative_workdir_result.json`) are stored:

```text
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
admit_candidates: checking x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT
admit_candidates: checking x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT
admit_candidates: REFUSED 2 of 2 candidates
  refuse x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT: derive-expected:rc=7:expected-lines=0
  refuse x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT: derive-expected:rc=7:expected-lines=0
cap.sh: group=2021920 rc=1 sampled_group_peak_rss_kb=144732 max_process_vmhwm_kb=150460 elapsed_s=3.301
rc=1
```

**Second attempt — absolute workdir path (full fresh check).** Command:

```text
tools/cap.sh --timeout 2400 16G -- target/debug/admit_candidates \
  --root /mnt/1tb_kingston/Tekmerion \
  --tasks x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT \
          x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_140_admission_check \
  --cap 16G --timeout 1800 \
  --out research/receipts/t11_140_candidate_and_population_audit_measurements/admission_check_result.json
```

Verbatim terminal output (`admission_check.out`):

```text
cap.sh: preflight memory available_gb=65 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
admit_candidates: checking x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT
admit_candidates: checking x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT
admit_candidates: REFUSED 2 of 2 candidates
  refuse x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT: existing-admission:official-evaluator-ok-verdict-missing (decision 0043 receipt required at research/receipts/t11_139_official_eval/x86__bignum_cmul_p384_alt__BIGNUM_CMUL_P384_ALT_CORRECT.json; the isolated frozen official evaluator is an external judge run by the orchestrator, not by this tool)
  refuse x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT: existing-admission:official-evaluator-ok-verdict-missing (decision 0043 receipt required at research/receipts/t11_139_official_eval/x86__bignum_cmul_p521_alt__BIGNUM_CMUL_P521_ALT_CORRECT.json; the isolated frozen official evaluator is an external judge run by the orchestrator, not by this tool)
cap.sh: group=2036297 rc=1 sampled_group_peak_rss_kb=745632 max_process_vmhwm_kb=678740 elapsed_s=1128.954
rc=1
```

The check completed the full fresh machinery for both candidates (expected-statement derivation, frozen release-emitter double emission, answer self-containment, fresh sealed kernel capture with the independent adjudicator, and the staged evidence builder). The only recorded blocker for each candidate is the missing decision-0043 official-evaluator receipt; all other staged checks passed.

| item | `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` | `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` |
|---|---|---|
| emitted answer bytes / SHA-256 | 586,503 B / `e4e36eaf3453dba109ddfcc5a13dd2d22a479ca709e5fca2bd141043d1998d88` | 586,509 B / `9fff6ee6c8e6efcf60f1d784ebca30d7faffa07861483ad690b328942737050a` |
| solver label | `solver-assisted` | `solver-assisted` |
| frozen emitter deterministic reproduction | true | true |
| freshly derived conclusion SHA-256 | `781ae7919019bed973e1b2806b1f38920465f62eb57963f85495c2e89ef15cc1` | `51eeaa535629976d63ac85cd7d312719e4481a2d49a15058aabc068f6c9ca23d` |
| staged new expected-statement row | true | true |
| object path / SHA-256 | `.bench/s2n-bignum/x86/p384/bignum_cmul_p384_alt.o` / `8f1d9588dcec57d4fdffb628ad33ac0aa9058401fdd4e0eb69f8ef0797226b7e` | `.bench/s2n-bignum/x86/p521/bignum_cmul_p521_alt.o` / `84d733c964a4d078eec5bca3810db11a930b5e721a3fc9de89eb6065269ede51` |
| staged new artifact-binding row | true | true |
| kernel verdict | `status=checked`, `hyp=0`, `frees=0`, `mask=1,2,3`, `exec_ctor=X86_MK_CORE_EXEC_RULE`, `capture_rc=0` | `status=checked`, `hyp=0`, `frees=0`, `mask=1,2,3`, `exec_ctor=X86_MK_CORE_EXEC_RULE`, `capture_rc=0` |
| capture transcript SHA-256 | `09655393ee4e463387cc5888331189213831f1da0b0bd94ff1a178495199b7e8` | `a793bfc7597d7f2e25809953f7796e69cc530cc10ab5c83d39a109a71296a10a` |
| kernel capture elapsed (capped) | 67.692 s, peak 398,128 KB | 757.697 s, peak 531,416 KB |
| emitter derivation / overall per-candidate stage timings | 56.374 s derive; 67.692 s capture; 161.059 s full stage | 56.811 s derive; 757.697 s capture; 851.502 s full stage |

Verbatim capture outcome excerpts from the two `capture.out` logs:

```text
x86.bignum_cmul_p384_alt:
===VERDICT=== status=checked theorem=BIGNUM_CMUL_P384_ALT_CORRECT conclusion_sha256=781ae7919019bed973e1b2806b1f38920465f62eb57963f85495c2e89ef15cc1 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=8f1d9588dcec57d4fdffb628ad33ac0aa9058401fdd4e0eb69f8ef0797226b7e
===CLOSED===
cap.sh: group=2083930 rc=0 sampled_group_peak_rss_kb=398128 max_process_vmhwm_kb=398128 elapsed_s=67.692
sealed: CHECKED: kernel rc=0, adjudicator rc=0

x86.bignum_cmul_p521_alt:
===VERDICT=== status=checked theorem=BIGNUM_CMUL_P521_ALT_CORRECT conclusion_sha256=51eeaa535629976d63ac85cd7d312719e4481a2d49a15058aabc068f6c9ca23d hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=84d733c964a4d078eec5bca3810db11a930b5e721a3fc9de89eb6065269ede51
===CLOSED===
cap.sh: group=2128907 rc=0 sampled_group_peak_rss_kb=531416 max_process_vmhwm_kb=531416 elapsed_s=757.697
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

The check staged, under the git-ignored workdir `.bench/t11_140_admission_check/staged/`, the prospective expected-statement and artifact-binding rows, the replay extension, audit, emission, dimensions/keys rows, construction records, text-provenance records, observations, admission records and transaction. No repository ledger or observation file was written by the check. The two pre-existing output/observation directories for these tasks were absent before the run and remain absent in the committed tree.

### 1.3 Exact remaining orchestrator actions (not performed here)

1. Run the decision-0043 isolated frozen official evaluator (external judge; Python exception, `bwrap --unshare-net`, repository read-only, only `.bench` writable) for the two candidate answer files under `.bench/t11_140_admission_check/`/respective emitted answers, one at a time, with the pinned evaluator and problem digests recorded by the decision-0043 validator.
2. Place each judge receipt at `research/receipts/t11_139_official_eval/x86__bignum_cmul_p384_alt__BIGNUM_CMUL_P384_ALT_CORRECT.json` and `research/receipts/t11_139_official_eval/x86__bignum_cmul_p521_alt__BIGNUM_CMUL_P521_ALT_CORRECT.json`, with judge evidence under the matching `evidence/<slug>/` directory, matching the schema `tekmerion.official-evaluator-receipt/v1` and the validator in `src/tools/admission_lifecycle.rs`.
3. Re-run the sanctioned check (with an absolute `--workdir`) and confirm both candidates report `all 2 candidates pass; check-only mode`.
4. Run the sanctioned transactional `--apply` as orchestrator (not by this subagent) to apply the staged expected-statement/artifact-binding rows, coverage rows, observations, construction records and derived registries. This is expected to move coverage from 286 to 288 of 898 rows; the exact transaction and post-apply digests must be recorded by the orchestrator.

No coverage, admission, observation, expected-statement or artifact-binding file was edited by this audit.

## 2. T11.139 acceptance status audit (T11.140.5)

### 2.1 T11.139.29 on the current tree

`research/todo-archive/T11.139.md` contains 40 `- [x]` items and no `- [ ]` item; `TODO.md` contains no open T11.139 item. `research/decisions/0050-certificate-substitution-and-refreeze.md` is marked `Accepted (orchestrator finalised)`. The T11.139.29 receipt `research/receipts/t11_139_certificate_substitution.md` has SHA-256 `b04034b781e578c17795b66dbef00bd9c396347560892d973bccf0474286d42d`.

Per-obligation status for T11.139.29:

| obligation | evidence on current tree | status |
|---|---|---|
| Complete audit of every general-search callsite in `tools/bridge*.ml` | decision 0050 §1; receipt §2; `research/receipts/t11_139_certificate_substitution_measurements/audit/summary.txt` reports `callsites_actual=516 class_A=382 class_B=134 class_C=0` (382 + 134 = 516); classified table has 516 data rows | closed |
| Exact rational/integer certificate substitution in `tools/bridge.ml` | current `tools/bridge.ml` SHA-256 `d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e`, 349,071 bytes; `blc_*` block markers present (`blc_guarded_int_arith`, `blc_int_arith_guard_limit = 8`, `blc_intring_cache_reset`); decision 0050 §2; receipt §3 | closed |
| Exact substitution of the two runtime `tools/bridge_cmul.ml` callsites | current `tools/bridge_cmul.ml` SHA-256 `c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27`, 202,337 bytes; `cmr_linear_cert_prove` present and called at lines 1068, 1114, 2693, 4590; decision 0050 §3; receipt §3 | closed |
| `tools/bridge_fwd_mont.ml` left unchanged by T11.139.29 | receipt §1 records pre-work digest `57bbddf2…`; `git diff --stat 22ba9d8f..HEAD` shows `tools/bridge_fwd_mont.ml` changed only later by commit `e0a036e5` (T11.137), not by T11.139.29; current digest is `c3cbbd0936d9ec19185e66d5d600b0f32b9921435d80b6ff823bab49e46a3f83` | closed (unchanged by T11.139.29) |
| Kernel selftests and four CMUL captures | decision 0050 §4 records cache-retention 69/0, CMUL certificate 79/0, CMUL quotient 170/0, forward 445/0 and four `===CLOSED===` captures; current fresh admission check re-closed `p384_alt` in 67.692 s and `p521_alt` in 757.697 s under freeze `840f5b0f…` (see §1.2) | closed for receipted selftests; two of four captures reconfirmed fresh here |
| Native refreeze, artifact store, ripple and live-state refresh | current `research/sealed/frozen.json` SHA-256 `840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107` with `freeze_sealed_engine --verify` output `verify=ok`; closure digest `92822331a4af27ae3d7a1ab5af98d74e1cc6d2dce829943e2c9f5f3a96d135eb`; release `emit` `8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75` and `emit_x86` `bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f`; `frozen_artifact verify` reports `verify=ok artifacts=2`; current `frozen.json` is a later refreeze (T11.137 commit `e0a036e5`; `t11_137_6_8_dump_case_condition.md` records `535daf1b…` to `840f5b0f…`), and decision 0050's `535daf1b…` is its historical state | closed; later freeze supersedes only the manifest digest, and the T11.139.29 bridge digests remain bound |
| Validation and accepted-row gate | receipt §7 recorded a host-memory blocker for the fresh Rust suite at that session; orchestrator finalisation §10 and decision 0050 §6 record the later full no-fail-fast suite with 573 test-result lines, 4,737 passed, 0 failed, 9 ignored, and the accepted-row gate `TOTAL=286 RC0=286 EMITTED=286 MATCHES_CURRENT=192 MATCHES_FROZEN=206 DIFFS=94 FAILED=0` | closed on the orchestrator finalisation record; the earlier memory-blocked checkpoint is superseded |
| Honest limits retained | decision 0050 and receipt §9 retain: p521 slower after substitution, dead guarded helper retained, one accidental `python3 -V` disclosure, and no fresh kernel replay claim for 73 changed frozen rows | retained |

Earlier checkpoint and blocker supersession: commit `b342b556` is the local T11.139.29 checkpoint whose receipt §7 recorded the host-memory refusal; the later commit `22ba9d8f` is the final T11.139.29 commit on `staging`. In `git diff --stat 22ba9d8f..HEAD`, only `research/sealed/frozen.json` and `tools/bridge_fwd_mont.ml` changed in the audited paths; `tools/bridge.ml` and `tools/bridge_cmul.ml` retain the decision-0050 digests. The parallel commit `e49da9fe` exists on the remote `main` / mirror history, not on `staging`; `staging` contains `22ba9d8f`.

### 2.2 All T11.139 archived obligations

The following table lists every T11.139 item in `research/todo-archive/T11.139.md` with its archive status and principal receipt. All 40 are closed in the archive; none is open in `TODO.md`.

| item | title | archive receipt | status |
|---|---|---|---|
| T11.139.18 | Compositional semantic lifting and shared certified arithmetic normal forms | `research/receipts/t11_139_shared_normal_forms.md` | closed |
| T11.139.19 | Counterexample-directed conjecture refinement | `research/receipts/t11_139_counterexample_refinement.md` | closed |
| T11.139.21 | Capability monotonicity and cost accounting | `research/receipts/t11_139_monotonicity_and_cost.md` | closed |
| T11.139.22 | Semantic coverage and capability metrics | `research/receipts/t11_139_semantic_coverage_metrics.md` | closed |
| T11.139.29 | Domain-specific certificate substitution | `research/receipts/t11_139_certificate_substitution.md` | closed |
| T11.139.38 | P384/P521 CMUL obstruction + general quotient-error envelope recovery | `research/receipts/t11_139_p384_p521_quotient_envelope.md` | closed |
| T11.139.20 | General SHLD and SBB-mask semantic relationships | `research/receipts/t11_139_shld_sbb_mask.md` | closed |
| T11.139.39 | Exact SBB/NOT mask composition | `research/receipts/t11_139_sbb_not_mask.md` | closed |
| T11.139.35 | Additional admission to 286/898 | `research/receipts/t11_139_admission35.md` | closed |
| T11.139.40 | Real-cap rehearsal, attestation finalisation and guarded protected attempt | `research/receipts/t11_139_final_spend.md` | closed |
| T11.139.32 | Exact sealed-pipeline rehearsal on `x86.bignum_tomont_p384_alt` | `research/receipts/t11_139_sealed_pipeline_rehearsal_realcap.md` | closed |
| T11.139.36 | Instrumentation anchor unit-test validation | `research/receipts/t11_139_instrumentation_anchor_validation.md` | closed |
| T11.139.37 | Superseding immutable preregistration with corrected stopping rule | `research/receipts/t11_139_superseding_preregistration.md` | closed |
| T11.139.34 | Quotient-inference transfer on frozen engine | `research/receipts/t11_139_cmul_quotient_transfer_p384_p521.md` | closed |
| T11.139.33 | Immutable sealed preregistration for `x86.bignum_tomont_p384` | `research/receipts/t11_139_final_preregistration.md` | closed |
| T11.139.26 | Sealed-readiness failure classification | `research/receipts/t11_139_sealed_readiness_classification.md` | closed |
| T11.139.31 | Final-engine regression evidence (no engine edits) | `research/receipts/t11_139_final_engine_regression_evidence.md` | closed |
| T11.139.4 | Kernel-check `x86.bignum_tomont_p256` and `x86.bignum_cmul_p256` on updated engine under cap | `research/receipts/t11_139_cmul_quotient_invariant.md` | closed |
| T11.139.28 | CMUL quotient-error invariant + general quotient certificates | `research/receipts/t11_139_cmul_quotient_invariant.md` | closed |
| T11.139.27 | Seven-construction capability verification on one candidate engine | `research/receipts/t11_139_seven_construction_verification.md` | closed |
| T11.139.25 | Freeze completeness | `research/receipts/t11_139_freeze_completeness.md` | closed |
| T11.139.24 | Self-test failure-drift repair + test-authority separation | `research/receipts/t11_139_test_failure_repair.md` | closed |
| T11.139.30 | Test-authority separation | `research/receipts/t11_139_test_failure_repair.md` | closed |
| T11.139.16 | Full self-test validation under compliant resources | `research/receipts/t11_139_full_selftest_validation.md` | closed |
| T11.139.23 | CMUL closure allocation correction | `research/receipts/t11_139_cmul_closure_correction.md` | closed |
| T11.139.17 | CMUL p256 allocation-amplification diagnosis | `research/receipts/t11_139_cmul_allocation_diagnosis.md` | closed |
| T11.139.15 | Launch-level Python enforcement | `research/receipts/t11_139_launch_python_sandbox.md` | closed |
| T11.139.2 | Bind and admit the two AMONTSQR rows | `research/receipts/t11_139_admission_lifecycle.md` | closed |
| T11.139.14 | Sanctioned admission completion (283/898) under decisions 0042/0043 | `research/receipts/t11_139_admission_official_eval_and_apply.md` | closed |
| T11.139.1 | Withdraw the p384 preregistration unspent | `research/receipts/t11_138_pairs_off_validation_and_p384alt.md` | closed |
| T11.139.3 | Add `mulx`, `adcx`, `adox` to `x86_forward_mont_accumulate` | `research/receipts/t11_138_mulx_adcx_and_amontsqr.md` | closed |
| T11.139.5 | Missing-equation refusal before the kernel | `research/receipts/t11_138_mulx_adcx_and_amontsqr.md` | closed |
| T11.139.6 | Private x86 fixtures with `mulx`/`adcx`/`adox`, `shld`, and `sbb r,r` carry masks | `research/receipts/t11_138_mulx_adcx_and_amontsqr.md` | closed |
| T11.139.7 | Leave `x86.bignum_tomont_p384_alt` alone; rerun 279-row gate; freeze engine; new preregistration; no spend | `research/receipts/t11_138_mulx_adcx_and_amontsqr.md` | closed |
| T11.139.8 | Next leads | `research/receipts/t11_138_mulx_adcx_and_amontsqr.md` | closed |
| T11.139.9 | Execution-level Python prevention | `research/receipts/t11_138_mulx_adcx_and_amontsqr.md` | closed |
| T11.139.10 | General meaning-based mask inference and p256 close | `research/receipts/t11_138_mask_semantics_p256.md` | closed |
| T11.139.11 | Admission path and P384 ablation | `research/receipts/t11_138_admission_and_p384_regression.md` | closed |
| T11.139.12 | Word-congruence inference, simulation facts, p384_alt close | `research/receipts/t11_138_p384alt_word_congruence.md` | closed |
| T11.139.13 | Reviewer 7 steps + mentorship | `research/receipts/t11_138_cap_lookahead_coeffpairs.md` | closed |

### 2.3 Explicit boundaries retained

- **(a) Montgomery width recognition for widths 4 through 9 is not restored.** `research/receipts/t11_137_closure.md` closes T11.137.3 on the exact-blocker branch: `classify_mont_word` in `src/tools/shape.rs` returns `montgomery-word-limb-count` for any limb count other than 4 or 6 (`if !matches!(limbs, 4 | 6) { return Err("montgomery-word-limb-count"); }`), and `find_word_rotation` returns `montgomery-word-no-nprime-multiply` when the N-prime multiply is absent; widths 4 through 9 were produced through committed OCaml helpers, not the Rust emitter, and no recognition or restoration is claimed.
- **(b) The 140 census `matches=no` rows are not failures and are not fresh verification successes.** `research/axis-a/current-emission.csv` SHA-256 `b1bfce00274e4c2d65b8e92b3622e25f00e22ba0b06a2a3bb5260145e799d99b` has 146 `matches=yes` and 140 `matches=no` rows. `research/receipts/t11_137_7_byte_order_admission_base_ml_and_census.md` and `research/receipts/t11_137_closure.md` record that the 140 rows are current-emitter byte differences against historical accepted identities, mostly because the inlined bridge library grew; they are neither failures nor fresh kernel verification successes. Decision 0050 §6 and §5 likewise state that the 73 changed historical frozen rows are not claimed as fresh kernel replays.

## 3. Evaluation population audit (T11.140.2)

### 3.1 Authoritative sources and policy classes

Committed sources read: `research/axis-a/sealed-reserve.json` (`size=31`, file SHA-256 `8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3`), `research/axis-a/sealed-reserve-spent.json` (9 spent ids, file SHA-256 `c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431`), `research/axis-a/construction-exposure.json` (91 targets, file SHA-256 `5d26d2e006f540004b0390db682df8716f857ce5b697e3b4bdce6c98caf17221`), `research/axis-a/disclosed-development-allowlist.json` (69 manifest entries plus 13 grammar-blocked census ids equals 82 disclosed; file SHA-256 `0bf9f2b91413b1c89dc93e4ce172508635ba4e9371fe7566469766406df1eefc`), `research/axis-a/heldout-reemission.json` (34 tasks; file SHA-256 `bbe5af3d219c9576c9533d4c577d08b78a1fd0a86881b9c11c2c4af5a1f0d438`), `research/sealed/population3-plan.json` (SHA-256 `57798fd235b11ed21a18a267e4abb2fcc51900e5654e379e455e1d6af9f74c9a`), `research/sealed/reserve-populations.json` (SHA-256 `3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329`), `research/axis-a/current-emission.csv` (SHA-256 `b1bfce00274e4c2d65b8e92b3622e25f00e22ba0b06a2a3bb5260145e799d99b`), the guard implementation `src/tools/guard.rs`, the T11.137.7 census receipt, the XCII.578 diagnostic census, and the `t11_139_*` receipts.

- **Held-out markers (from `src/tools/guard.rs`):** `DEFAULT_HELD_OUT = ["25519", "secp256k1", "p256k1", "sm2"]`, matched case-insensitively against the requested task id, path and object path. In the current unsupported set, 230 task ids carry a marker token, 233 rows carry a marker in the id or the resolved local object path (the three object-only rows are the `bignum_mod_n256k1` ARM/x86 variants whose objects live under `secp256k1/`).
- **Sealed reserve:** 31 active protected ids (including 31 unsupported rows) and 9 spent ids; 5 of the 9 spent ids are still `unsupported` in coverage (`arm.bignum_deamont_p256`, `arm.bignum_emontredc`, `arm.bignum_tomont_p384`, `x86.bignum_amontmul`, `x86.bignum_tomont_p384`). The active 31 overlap `research/sealed/reserve-populations.json` (33 rows, of which the two `tomont_p384` ids are now spent/removed); the registry has 31 active and 2 spent-era ids.
- **Construction exposure:** 91 targets, classes `development-exposed=87`, `unknown=4`, `candidate-clean=0`; `human_proof_consulted_yes=4`, `human_proof_consulted_no=0`, `human_proof_consulted_unknown=87`; `kernel_checked=1`. Among the 612 unsupported rows, 73 appear in this ledger: 72 `development-exposed` and 1 `unknown`. The ledger's own rule says no target in it is candidate-clean and disclosure is permanent.
- **Disclosure:** the 82 disclosed ids are permanently development-exposed and removed from every future sealed population; 69 are in the allow-list manifest and 13 are grammar-blocked census ids. Among the 612 unsupported rows, 58 are in `disclosed-development-allowlist.json`.
- **Development populations 1, 2 and 3:** 12 pilot ids, 35 population-2 ids, and 12 population-3 selected ids, 59 distinct ids; 52 of them are still `unsupported`. They are development fixtures, not blind evidence.
- **Other spent and disclosure sets:** `research/axis-a/spent-union.json` has 60 spent ids (0 currently unsupported); `heldout-reemission.json` has 34 tasks (0 currently unsupported); `sealed-reserve-spent.json` has 9 ids (5 currently unsupported).

### 3.2 Exact eligible-population definition and counts

Definition used for this audit (the four named policy screens): take all `unsupported` rows in `coverage.csv`, exclude (i) every id in the active or spent sealed reserve, (ii) every id with a default held-out marker in its id or its local object path, (iii) every id in `construction-exposure.json`, `disclosed-development-allowlist.json` or its 13 grammar-blocked ids, (iv) every id in development populations 1, 2 or 3, `heldout-reemission.json` or `spent-union.json`, and require (v) a canonical `parse_task_id` shape (`<arch>.<base>.<BASE_UPPERCASE>_CORRECT`) and a local object under `.bench/s2n-bignum/<arch>/`. The active 31-id reserve is left untouched as the separate protected population for future research.

Measured funnel (`population_counts.txt` and lists in the measurement directory):

| stage | count |
|---|---:|
| unsupported rows in `coverage.csv` | 612 |
| with held-out marker in id or object path | 233 |
| unsupported after marker exclusion | 379 |
| policy-screened after excluding reserve, spent, exposure, disclosure, populations 1 to 3, heldout-reemission and spent-union | 311 |
| canonical task id | 162 |
| canonical and local object present | 162 |
| canonical/object rows not named in non-generic receipts or experiments | 81 |
| canonical/object rows also outside the XCII.578 emission census and the XCII.694/712 classification receipts | 57 |
| rows with a positive `candidate-clean` exposure determination | 0 |

Class breakdown of the 162 canonical policy-eligible rows: 85 ARM and 77 x86; principal operation classes include x86 `mod` 11, ARM `p256` 7, ARM `p521` 7, x86 `p256` 7, x86 `p384` 7, ARM `p384` 6, ARM `mod` 6, x86 `p521` 6, ARM `mlkem` 6, x86 `mlkem` 6, ARM `mldsa` 5, x86 `mldsa` 5, ARM `sha3` 4, ARM `montmul` 4, ARM `montsqr` 4, ARM `cmul` 4, x86 `cmul` 3, x86 `mul` 3, x86 `sqr` 3, ARM `mul` 3, ARM `sqr` 3, plus single and paired members of the remaining operations. The full 162-id list is `eligible_policy_canonical_object_162.txt`; the 57 least-referenced subset is `cleanest_pool_57.txt`.

**Honest shortfall result.** Under the authoritative exposure policy, `candidate-clean` is the only clean class, the ledger records 0 candidate-clean targets among its 91 targets, and absence of an exposure record is treated as unknown/not clean rather than clean. In addition, the 162-row policy pool includes development-worked routines (for example `x86.bignum_cmul_p384_alt` and `x86.bignum_cmul_p521_alt`, which §1 and T11.139 show were emitted, closed and iterated on) and every one of the 162 ids is named in the generic 898-row census/registry fixtures. Therefore a fully clean 18-target batch does not exist today: the strict candidate-clean count is **0**, the shortfall against 18 is **18**, and no sealed or generalisation claim can be made from the 162-row pool without an exposure assessment and owner authorisation. The cleanest available pool is the 57-row least-referenced subset (no non-generic receipt/experiment mention beyond the generic census/registry and baseline tables), followed by the 81-row subset (adds XCII.578 census-only rows) and the full 162-row policy-eligible pool.

### 3.3 Proposed 18-target batch (policy-eligible, not certified clean; not preregistered)

No preregistration was written and no target was probed. If the owner elects to treat the least-referenced policy-eligible pool as acceptable after an exposure review, an illustrative 18-target batch drawn deterministically from the 57-row subset is listed below. Every row is `unsupported` in coverage, canonical, has a local object, is outside the active/spent reserve, has no held-out marker in its id or object path, and is outside the exposure ledger, disclosure manifest and populations 1 to 3. It remains **not candidate-clean** and must not be presented as independent synthesis until the exposure policy is satisfied.

| arch | task | local object |
|---|---|---|
| arm | `arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | `.bench/s2n-bignum/arm/p256/bignum_cmul_p256.o` |
| arm | `arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` | `.bench/s2n-bignum/arm/p384/bignum_cmul_p384.o` |
| arm | `arm.bignum_cmul_p521.BIGNUM_CMUL_P521_CORRECT` | `.bench/s2n-bignum/arm/p521/bignum_cmul_p521.o` |
| arm | `arm.bignum_coprime.BIGNUM_COPRIME_CORRECT` | `.bench/s2n-bignum/arm/generic/bignum_coprime.o` |
| arm | `arm.bignum_deamont_p384.BIGNUM_DEAMONT_P384_CORRECT` | `.bench/s2n-bignum/arm/p384/bignum_deamont_p384.o` |
| arm | `arm.bignum_deamont_p521.BIGNUM_DEAMONT_P521_CORRECT` | `.bench/s2n-bignum/arm/p521/bignum_deamont_p521.o` |
| arm | `arm.bignum_emontredc_8n.BIGNUM_EMONTREDC_8N_CORRECT` | `.bench/s2n-bignum/arm/fastmul/bignum_emontredc_8n.o` |
| arm | `arm.bignum_emontredc_8n_cdiff.BIGNUM_EMONTREDC_8N_CDIFF_CORRECT` | `.bench/s2n-bignum/arm/fastmul/bignum_emontredc_8n_cdiff.o` |
| arm | `arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` | `.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o` |
| x86 | `x86.bignum_amontifier.BIGNUM_AMONTIFIER_CORRECT` | `.bench/s2n-bignum/x86/generic/bignum_amontifier.o` |
| x86 | `x86.bignum_cmul.BIGNUM_CMUL_CORRECT` | `.bench/s2n-bignum/x86/generic/bignum_cmul.o` |
| x86 | `x86.bignum_coprime.BIGNUM_COPRIME_CORRECT` | `.bench/s2n-bignum/x86/generic/bignum_coprime.o` |
| x86 | `x86.bignum_deamont_p256.BIGNUM_DEAMONT_P256_CORRECT` | `.bench/s2n-bignum/x86/p256/bignum_deamont_p256.o` |
| x86 | `x86.bignum_deamont_p521.BIGNUM_DEAMONT_P521_CORRECT` | `.bench/s2n-bignum/x86/p521/bignum_deamont_p521.o` |
| x86 | `x86.bignum_emontredc.BIGNUM_EMONTREDC_CORRECT` | `.bench/s2n-bignum/x86/generic/bignum_emontredc.o` |
| x86 | `x86.bignum_modifier.BIGNUM_MODIFIER_CORRECT` | `.bench/s2n-bignum/x86/generic/bignum_modifier.o` |
| x86 | `x86.bignum_modinv.BIGNUM_MODINV_CORRECT` | `.bench/s2n-bignum/x86/generic/bignum_modinv.o` |
| x86 | `x86.p256_montjadd_alt.P256_MONTJADD_ALT_CORRECT` | `.bench/s2n-bignum/x86/p256/p256_montjadd_alt.o` |

### 3.4 Required preregistration and stopping conditions

Any future batch must be preregistered before evaluation with: the exact target list and architecture split; the frozen complete construction-engine identity (freeze manifest digest, source closure, emitter and tool digests); the unchanged call conditions (caps, timeouts, kernel, adjudicator, query source `problems.json#query`, proof-access lock); one attempt per target, with no retry, rerun, substitution or cherry-pick; no engine edit between targets; publication of every outcome including emitted, checked, residual, refused, capped or crashed rows with separate denominators; preservation of the 31-id active sealed reserve and 9 spent ids; and an explicit stop before any spend awaiting owner authorisation. A cap that fires is recorded as the result, never retried. No protected target was probed and no sealed spend occurred in this audit; the active reserve remains 31 ids with file SHA-256 `8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3` and the spent set remains 9 ids with file SHA-256 `c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431`.

## 4. Verification, source digests and honest limits

### 4.1 Receipt lints

`target/debug/receipt_lint research/receipts` and `target/debug/receipt_lint .` were run after the receipt was written, with outputs stored in `receipt_lint_research_receipts.out` and `receipt_lint_root.out`:

```text
$ target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
rc_receipts=0

$ target/debug/receipt_lint .
receipt_lint: 2 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected TODO.md
  corrected Tekmerion 898 proof compiler roadmap.md
receipt_lint: 0 offender(s), 2 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion
rc_root=0
```

No acronym-undefined offender was present; the receipt defines the abbreviations it uses on first use and avoids the banned state-claim phrases.

### 4.2 Source digests (`source_sha256.txt`)

```text
5c7edd2900286ce4287fbd3f80b7cc20b85389c9a7937183c5e42db38a99d30c  research/axis-a/coverage.csv
6a63cc4d334cd06dab00fe7ab0c4933491b1a3649fb2257b7deab03d35538925  research/axis-a/coverage-summary.json
8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3  research/axis-a/sealed-reserve.json
c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431  research/axis-a/sealed-reserve-spent.json
5d26d2e006f540004b0390db682df8716f857ce5b697e3b4bdce6c98caf17221  research/axis-a/construction-exposure.json
0bf9f2b91413b1c89dc93e4ce172508635ba4e9371fe7566469766406df1eefc  research/axis-a/disclosed-development-allowlist.json
bbe5af3d219c9576c9533d4c577d08b78a1fd0a86881b9c11c2c4af5a1f0d438  research/axis-a/heldout-reemission.json
b1bfce00274e4c2d65b8e92b3622e25f00e22ba0b06a2a3bb5260145e799d99b  research/axis-a/current-emission.csv
840f5b0fee9d968a816db60f445cc436ba2117288165bd18ce7444c9acd86107  research/sealed/frozen.json
57798fd235b11ed21a18a267e4abb2fcc51900e5654e379e455e1d6af9f74c9a  research/sealed/population3-plan.json
3a891e75e509085c7819726b149a051100e027141abe7381dc9902c813fb0329  research/sealed/reserve-populations.json
d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e  tools/bridge.ml
c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27  tools/bridge_cmul.ml
c3cbbd0936d9ec19185e66d5d600b0f32b9921435d80b6ff823bab49e46a3f83  tools/bridge_fwd_mont.ml
b04034b781e578c17795b66dbef00bd9c396347560892d973bccf0474286d42d  research/receipts/t11_139_certificate_substitution.md
ff28d3de647b01e5b4ed2eefa88abeac1d279260834b67d1320928b0c7b94ee3  research/decisions/0050-certificate-substitution-and-refreeze.md
ff474e8f73b1723897eb0f82e5d8eea5191ff8e38d6d7944bd2e61df16c29c6b  research/decisions/0043-isolated-official-evaluator-python-exception.md
baba99a4e7f8927de00af1fd3b5b62336da438814f341b8b93f46b2a3ff27606  research/todo-archive/T11.139.md
8dd02cb1fb69bdd6bb6a9eda09c17c2f5e5fdeb4cd9a8a1a7d976efd0476145b  research/receipts/t11_139_quotient_envelope_implementation.md
d79d2cbb219addff814a66d6bbcabd941c6f005ca317fc5e028344b5b09f36f6  research/receipts/t11_139_admission_lifecycle.md
5d20ff8c41e3af4d5a34d130bd45712b7d3eb8be0b9742bbe492bfd84cd2e9ee  research/receipts/t11_139_admission_official_eval_and_apply.md
ef8d0b523697eb8fefd6d5d4d9d1170b530707353a39912ef9bf0a3bd34eeb56  research/receipts/t11_139_admission35.md
```

### 4.3 Honest limits

- This audit did not compile or run the Rust test suite; T11.139.29's full-suite result is cited from decision 0050 and the orchestrator finalisation record. Fresh work here is limited to the sanctioned check-only admission path for two candidates and read-only digests/checks.
- The admission check ran the full fresh kernel capture for both candidates; the `--apply` step and decision-0043 official evaluator were intentionally left to the orchestrator. Coverage remains 286 of 898 rows.
- The 162-row policy-eligible population is not certified clean: the exposure ledger covers 91 targets and records 0 candidate-clean, and several policy-pool targets have development receipts or iterative captures. The proposed 18-target batch is illustrative only, not preregistered and not a sealed claim.
- The relative-workdir failure of `tools/sealed_capture.sh` (`rc=127`) is a tooling path-resolution limitation observed under this invocation; it was worked around by passing an absolute workdir, and no source was changed (out of write scope).
- `admit_candidates::policy_guard` reads a `tasks` key from `sealed-reserve-spent.json` while that manifest stores spent ids under `spent`; this is recorded as an observation for the orchestrator and was not fixed here.
- The active reserve remains untouched; no proof tree content, protected query or sealed outcome was read; no protected target was probed and no spend occurred.
