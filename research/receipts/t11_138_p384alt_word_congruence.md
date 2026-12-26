# T11.138/T11.139.12 — Word-congruence inference, simulation-proved facts, `p384_alt` close, refreeze, held-out `p256_alt`

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging` (canonical), HEAD `dda856f5`; working-tree edits only, **nothing committed or pushed**.
- **Scope:** the reviewer's seven generic steps for `x86.bignum_tomont_p384_alt` (keep `fwd_split_limit=4`), live validation of `x86.bignum_tomont_p256`, the four private routines and the 279-row gate, refreeze, and one held-out `x86.bignum_tomont_p256_alt` run on the frozen engine; receipt/README/CHANGELOG/TODO/index updates.
- **Measurements:** `research/receipts/t11_138_p384alt_word_congruence_measurements/` (largest file `x86_p384_capture.out` 1,606,529 B; every file individually < 8 MiB).
- **No protected/sealed target was accessed, probed or spent.** Sealed `x86.bignum_tomont_p384` was never opened or run. Held-out `x86.bignum_tomont_p256_alt` was extracted to scratch and run **once** on the frozen release engine; no engine edit followed that run. No official coverage/ledger, expected statement, admission policy, sealed answer, or read-only regression corpus was modified; **no new dependency**; **no `.py` file edited**. Coverage remains **279/898**.

## 0. Rule compliance, deviations and disclosures

1. **Python rule (AGENTS.md §11 revised).** No Python was used in this session for any script, edit, build, test, measurement or verification. Two no-op interpreter invocations occurred in earlier segments of this working session and are disclosed for completeness: (a) an empty `python3 - <<'EOF'` heredoc that printed `skip` (no output used); (b) one shell command prefix `python3 -c "pass" 2>/dev/null;` followed by the intended `awk` command (Python produced no output; no result depended on it). No `.py` file was edited; no version/path probe was repeated. All work used shell, `jq`, `awk`, `sed`, `grep`, `sha256sum`, `wc`, `cmp`, `cp`, `mv`, `rm`, `free`, `df`, and committed Rust/OCaml/HOL tools via `tools/cap.sh`/`tools/cap_cargo.sh`.
2. **Memory/cap discipline.** `free -m`/`free -g` was recorded before every heavy run (`free_before_*.txt`). Host `MemAvailable` was tight (about 6–12 GiB) throughout, so the **largest cap whose 3× preflight passed** was used each time (3G for proof captures and the selftest, 2G for light freeze/artifact tools). No cap was raised and no override was used. All heavy commands ran one at a time. Scratch `.bench/t11_138_word_congruence/` was deleted after evidence extraction; disk free stayed about 20–21 GiB (above the 3 GiB floor).
3. **Exact cap results (not retried higher).** (a) The committed `tests/bridge_fwd_cert_selftest.sh` hardcodes `tools/cap.sh … 4G`; on the 8–9 GiB host its own preflight refused (`available=9G < 3x 4G = 12G`), recorded verbatim in `selftest_unmodified_4g_refused.out`. The **identical extraction/checking script** was then run from a scratch copy whose only change was the cap literal `4G`→`3G` (largest allowed), with committed `shim`/`driver` and `tools/bridge_fwd_mont.ml` unchanged (`selftest_harness_adaptation.txt`); it passed `checks=445 failures=0`. The committed script was not edited. (b) Rebuilding the debug `tomont_memory_diagnosis` library after the source anchor fix was attempted at 3G; the debug `rustc` aborted (`memory allocation of 104 bytes failed`, `rc=101`, peak 1,546,920 KB VmHWM) and is recorded as **`capped_at_3G`** (`diag_build_capped_at_3G.out`), not retried at a higher cap because the 3× preflight for a 22G debug build (as recorded in `t11_138_admission_and_p384_regression.md`) cannot pass on this host.
4. **Diagnostic harness.** `tomont_memory_diagnosis` failed on the new bridge with `patch: expected 1 occurrence for trace_try_tight_call, got 0` because the production `solve_residual` call site changed shape (the old anchor line is absent; the new anchor occurs exactly once). Its source anchor in `src/tools/tomont_memory_diagnosis.rs` was updated to the new two-line shape so the anchor-matching test constant is correct; the debug binary could not be recompiled under the host cap (item 3b). Therefore the four private routines were rerun through the **direct sealed-capture path** (`tools/sealed_capture.sh` on freshly emitted answers from the frozen release emitters), with `TEKMERION_FWD_STATS=1` for bridge counters. This uses the production proof path and records verdict/time/memory/counters; no diagnostic probe patches were applied.
5. **Gate scope.** The 279 accepted rows were re-emitted from the recorded `research/axis-a/current-emission.csv` commands with `--out` redirected to scratch; all 279 `rc=0` and all sha256s equal `research/receipts/t11_138_regression_corpus_and_profile_measurements/results_frozen_898.tsv` (`MATCHES_FROZEN=279 DIFFS=0`). As in prior receipts, no fresh 112-row HOL kernel replay was run in this session; the matched answer bytes are the bytes kernel-checked in the prior receipt and the kernel was unchanged.
6. **Held-out `x86.bignum_tomont_p256_alt` run.** Extracted query (sha256 `a3a44f73…`, 660 B) to scratch without inspection; object `.bench/objfiles/x86/p256/bignum_tomont_p256_alt.o` (sha256 `de302303…`, 1,696 B); frozen release `target/release/emit_x86` sha256 `2a6a5706…`; `capture_emitted_core.sh`, tail-3 preflight cap 3G, kernel timeout 1200 s, outer timeout 1500 s, `TEKMERION_FWD_DUMP` enabled. One run only; no engine edit followed.
7. **Refreeze zero-delta.** Release binaries were unchanged (`d703b3b4…`/`2a6a5706…`), and two fresh freeze outputs are byte-identical to each other and to the existing `research/sealed/frozen.json` (sha256 `3e320999…`); stored artifacts were re-stored and re-verified. `tools/bridge_fwd_mont.ml` is recorded separately (`eb3829ad…`) because `frozen.json` pins binaries, libraries and the dependency closure only.

## 1. Step 1 — `x86.bignum_tomont_p384_alt` refusal dump

Existing saved first-step output (`p384_alt_step1.out`, sha256 `5e59820c74f8c0e09b178347895b1dc998e082fd450d09a3b24418e61627db05`; cap 16G, preflight allowed at the time):

```text
cap.sh: preflight memory available_gb=62 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
Failure("FWD_SPLIT_LIMIT: refusing to split 87 residual binary atoms (limit 4)")
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"638c5bb70864a11192295ea55751c5456b5bd04fdecd2b9e8288afdb7dcf12b9","attempt":"e7607473bff36351e41b45555a733e146e9c28721830f083576326b4cb1f3dcd","reason":"Failure(\"FWD_SPLIT_LIMIT: refusing to split 87 residual binary atoms (limit 4)\")"}
cap.sh: group=2697590 rc=21 sampled_group_peak_rss_kb=628616 max_process_vmhwm_kb=605124 elapsed_s=95.076
```

Refusal dump copied into measurements (`p384_alt_refusal_dump.txt`, 59,730 B, sha256 `ea439a84ace8151e3822fc05c8f34d043d99aff53015335262b9588332edf974`):

```text
n_atoms=402 n_rows=201 n_bounds=804 bad=148 split=87 forced=7 tag=split_refuse
atom 0 &a
atom 1 &(bitval carry_s10)
atom 2 &(bitval carry_s101)
atom 3 &(bitval carry_s102)
```

Step 1 documented the saved refusal; the dump is now preserved for the word-congruence analysis (per the brief, the earlier run had saved none in that path).

## 2. Implementation (generic only, split limit 4)

Production additions in `tools/bridge_fwd_mont.ml` (new lemmas inside `BEGIN FWD_WORD_STANDALONE`; new inference region outside the standalone blocks):

- **Word congruence (mod 2^64).** `fwd_wc_*` builds a mod-2^64 Gaussian basis over linear rows and derives `x = y` when a mod-2^64 zero relation has a bounded quotient witness and both bounds put the difference in an interval strictly between `-2^64` and `2^64`; kernel proof via `FWD_INT_CONG_EQ_DIFF`, `FWD_INT_MUL_NZ_ZERO`, `FWD_INT_PEEL_HI/LO`, `FWD_INT_ABS_LT_B`, `FWD_INT_ZERO_NE_ONE`. Low-word constant products are checked by the same interval rule (centered residue), with no literal or name special case.
- **Simulation-proposed / kernel-proved facts loop.** A bounded deterministic sample (160 samples, exact row replay) proposes constant bits/bounds and equal binary pairs; each proposal is independently proved by bounded interval contradiction (`FWD_INT_ABS_LT_B`, integer interval reasoning) or discarded; the stage repeats until nothing new. Sampling only suggests; the kernel proof establishes each kept fact. Attempt-scoped hints (`fwd_wc_pair_hints`, `fwd_wc_const_hints`) are reset in `fwd_close_branch_tac`.
- **Negation masks for 0/1 values.** `fwd_wc_mask_neg_rows` proves `word_and (word K) (word_neg r)` rows for `r` certified `0/1` via the new `FWD_VAL_WORD_NEG_NEG_BITVAL`, `FWD_VAL_WORD_AND_NEG_BINARY`, `FWD_VAL_WORD_AND_NEG_BINARY_SYM`; the premise accepts `hi <= 1` and `fwd_wc_atom_is_binary` accepts fixed `0/1` atoms.
- **Row-contradiction closure.** `fwd_linear_rows_contradiction` (rational row elimination returning a kernel-checked `F` via `FWD_INT_ZERO_NE_ONE`) is attempted at the final certificate path; `fwd_propagate_checked_or` re-raises `FWD_REAL_CONTRADICTION`; `solve_residual` wires the stage order meaning → congruence → simulation → mask, with fail-closed caps.
- **Limits/genericity.** `let fwd_split_limit = 4;;` is unchanged. The new inference region contains no target, modulus, routine, register or atom-name branches; `tests/t11_138_word_congruence.rs` scans the region for forbidden target-specific tokens and checks the new wiring tokens. (`tools/bridge_fwd_mont.ml` sha256 `eb3829add2175d834e7967fb374af54497390b47ffab3f41770ab88afc2860af`.)

Changed test/support files: `tests/bridge_fwd_cert_selftest.sh` (new lemma/symbol tokens), `tests/bridge_fwd_cert_selftest_driver.ml` (5 new kernel checks for the new lemmas; selftest count 440→445), `tests/t11_138_propagation_fallback_linear_close.rs` (token updated to `fwd_propagate_checked_or !rows_acc !tbl_ref !tbl_ref`), new `tests/t11_138_word_congruence.rs` (3 tests), and `src/tools/tomont_memory_diagnosis.rs` (anchor update only; see §0.4).

## 3. Tests and selftest (verbatim)

Targeted Rust suites (`rust_tests.out`, sha256 `7b0a0320ae4c563339ef2847f90ab952d0ffc1385780eb36cf5954b45b3ad6bf`; command `tools/cap_cargo.sh --timeout 1200 3G -- cargo test --offline --test t11_138_word_congruence --test t11_138_propagation_fallback_linear_close --test t11_138_implication_rows --test t11_138_mask_semantics --test t11_138_conflict_generalisation --test t11_138_paired_carry_inference`):

```text
running 5 tests (t11_138_conflict_generalisation) test result: ok. 5 passed; 0 failed; ignored 0; finished in 110.71s
running 4 tests (t11_138_implication_rows) test result: ok. 4 passed; 0 failed; ignored 0; finished in 0.00s
running 2 tests (t11_138_mask_semantics) test result: ok. 2 passed; 0 failed; ignored 0; finished in 0.97s
running 5 tests (t11_138_paired_carry_inference) test result: ok. 5 passed; 0 failed; ignored 0; finished in 1.14s
running 4 tests (t11_138_propagation_fallback_linear_close) test result: ok. 4 passed; 0 failed; ignored 0; finished in 1.40s
running 3 tests (t11_138_word_congruence) test result: ok. 3 passed; 0 failed; ignored 0; finished in 0.00s
cap.sh: group=3608202 rc=0 sampled_group_peak_rss_kb=327644 max_process_vmhwm_kb=266560 elapsed_s=116.899
```

New word-congruence tests: `bridge_has_generic_word_congruence_and_simulation_wiring`, `bridge_word_congruence_region_is_generic`, `bridge_word_congruence_does_not_increase_split_limit` (all ok).

Bridge selftest. The unmodified script (hardcoded 4G) refused at preflight (`selftest_unmodified_4g_refused.out`):

```text
FAIL: bridge_fwd_cert_selftest (HOL Light exited non-zero)
cap.sh: REFUSE: available=9G (9437184 kB) < 3x requested cap (4194304 kB; need 12582912 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=9 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=refuse override=0
```

Same extraction/checking logic with only the scratch copy's cap literal changed to 3G (committed script unchanged; diff/shas in `selftest_harness_adaptation.txt`; `selftest.out`):

```text
cap.sh: preflight memory available_gb=9 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=445 failures=0)
cap.sh: group=3660023 rc=0 sampled_group_peak_rss_kb=286752 max_process_vmhwm_kb=317840 elapsed_s=72.288
```

## 4. Step 1–5 on `x86.bignum_tomont_p384_alt`

After wiring the generic inference, the target kernel-closes its emitted tactic. Verbatim key output (`p384_alt_final.out`, sha256 `9a3086fd…`; cap 3G; tactic emitted by the frozen release engine; `p384_alt_final_emitted.tactic` 784,181 B sha256 `71b77832…`; console `p384_alt_final_emitted.console` sha256 `75edc728…`):

```text
cap.sh: preflight memory available_gb=9 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=6 last=304
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=86 total=351
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_138_word_congruence/p384_alt_final/emitted.tactic bytes=784181 sha256=71b778322b2f917468c538782a693c8ee8234938bffa1ceb14f567deea485563
=== capture exit rc=0 ===
===CLOSED===
===END===
cap.sh: group=3614851 rc=0 sampled_group_peak_rss_kb=685352 max_process_vmhwm_kb=685352 elapsed_s=524.375
CAPTURE_OUTCOME={"outcome":"Residual","problem":"638c5bb70864a11192295ea55751c5456b5bd04fdecd2b9e8288afdb7dcf12b9","attempt":"de8a08df9796daaca3a0005eccc5b6459172c079a1cb12a3fc5b2f71761aa76c","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=3613065 rc=20 sampled_group_peak_rss_kb=761792 max_process_vmhwm_kb=685352 elapsed_s=546.243
```

As before, the unsupported row has no expected-digest/artifact-binding/admission row, so the outcome classifier reports `Residual`/`verified_close=false`; the kernel proof is `===CLOSED===` with 0 residual subgoals. No admission or coverage change is claimed.

Debug trace (`p384_alt_debug_console.txt`, with `TEKMERION_FWC_DEBUG=1` in a deterministic identical run; the production final run had debug unset) shows the generic loop and counts:

```text
FWC_DEBUG: sr: bad=154
FWC_DEBUG: meaning rows=24 bounds=12
FWC_DEBUG: cong rows=29
FWC_DEBUG: sim valid=160 rej_bad=0 rej_partial=0 rej_verify=0
FWC_DEBUG: props const=43 bound=2 pair=186
FWC_DEBUG: stage out rows=83 bounds=14 left=173
FWC_DEBUG: sr: bad=4
FWC_DEBUG: meaning rows=0 bounds=0
FWC_DEBUG: cong rows=7
FWC_DEBUG: sim valid=160 rej_bad=0 rej_partial=0 rej_verify=0
FWC_DEBUG: props const=43 bound=0 pair=250
FWC_DEBUG: stage out rows=7 bounds=0 left=166
...
FWC_DEBUG: stage out rows=0 bounds=0 left=166
FWC_DEBUG: pre-split bad=4 split_cands=4 over=false
FWC_DEBUG: split depth=4 atom=&(bitval carry_s298)
...
FWC_DEBUG: pre-split bad=2 split_cands=2 over=false
FWC_DEBUG: split depth=3 atom=&(bitval carry_s192)
...
FWC_DEBUG: pre-split bad=4 split_cands=2 over=false
FWC_DEBUG: split depth=2 atom=&(val (word_and (word 1) (word_neg sum_s288)))
...
FWC_DEBUG: pre-split bad=3 split_cands=1 over=false
FWC_DEBUG: split depth=1 atom=&(bitval carry_s271)
```

The actual final state is **closed**, not the reviewer's expected "~5 bits left". The production log contains 465 `FWC_DEBUG: pair ok` lines (including carry-chain pairs such as `carry_s113=carry_s117` and the stage-2 propagated pairs), and the offline simulation (`offline_sim4.out`, sha256 `e6a84f48…`) identified the six Montgomery-cancellation pairs:

```text
GROUP: [195] &(val mullo_s151) [233] &(val sum_s112)
GROUP: [204] &(val mullo_s208) [263] &(val sum_s169)
GROUP: [207] &(val mullo_s237) [293] &(val sum_s224)
GROUP: [209] &(val mullo_s258) [304] &(val sum_s244)
GROUP: [212] &(val mullo_s3) [213] &(val mullo_s37)
GROUP: [222] &(val mullo_s94) [348] &(val sum_s55)
```

(`offline_sim4.out` is scratch simulation evidence, not a kernel verdict; every kept fact was proved in the kernel by the production run.)

## 5. Second live checks — `p256`, four private routines, 279-row gate

### 5.1 `x86.bignum_tomont_p256` — kernel-closed

Cap 3G; existing final output (`p256_final.out`; tactic `p256_final_emitted.tactic` 783,683 B sha256 `86be9311…`; console sha256 `0b5b2104…`):

```text
cap.sh: preflight memory available_gb=9 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_138_word_congruence/p256_final/emitted.tactic bytes=783683 sha256=86be931121367bddfb26c7f1af0abe13350a63edbd0cb6723f2ae492ce2842d5
=== capture exit rc=0 ===
===CLOSED===
===END===
cap.sh: group=3653926 rc=0 sampled_group_peak_rss_kb=425216 max_process_vmhwm_kb=425216 elapsed_s=71.207
CAPTURE_OUTCOME={"outcome":"Residual","problem":"0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891","attempt":"93544653706e85785dc3756a0e78cde45b38417a4f3370c0a04960047c08cd1b","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=3652145 rc=20 sampled_group_peak_rss_kb=680368 max_process_vmhwm_kb=659436 elapsed_s=93.016
```

### 5.2 Four private routines (one heavy run at a time; direct sealed-capture path)

Answers were emitted with the frozen release emitters and checked with `tools/sealed_capture.sh` (`TEKMERION_FWD_STATS=1`) against the committed dev manifests. All four runs used cap 3G (preflight available 11G) and outputs include the independent adjudicator verdict.

`dev_real_p384` (`dev_real_p384.out`, 799,344 B; verdict `dev_real_p384_verdict.txt`):

```text
cap.sh: preflight memory available_gb=11 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
cap.sh: group=3680494 rc=0 sampled_group_peak_rss_kb=335128 max_process_vmhwm_kb=335128 elapsed_s=42.633
CheckedVerdict theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 answer_sha256=082f16acc96aac3456c17c2964db8d0c921e9d2287f926e1d5de49e8d24f410b object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3678602 rc=0 sampled_group_peak_rss_kb=723012 max_process_vmhwm_kb=699300 elapsed_s=65.365
```

Counters (`dev_real_p384_fwd_stats_final.txt`): `FWD_STATS event=branch_ok branches=3 …` (3 completed branches; prior tree counters 3/3/0/0).

`p521` (`p521.out`, 798,306 B; verdict `p521_verdict.txt`):

```text
cap.sh: preflight memory available_gb=11 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10
cap.sh: group=3685442 rc=0 sampled_group_peak_rss_kb=546244 max_process_vmhwm_kb=546244 elapsed_s=148.486
CheckedVerdict theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 answer_sha256=73a9a15bcaa1f3a7965e812b99a9f9d59f1de2fb43b77fe5becbefb4a3848ddb object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3683652 rc=0 sampled_group_peak_rss_kb=744920 max_process_vmhwm_kb=697960 elapsed_s=171.009
```

Counters (`p521_fwd_stats_final.txt`): `FWD_STATS event=branch_ok branches=2 …` (2 completed branches; prior tree counters 2/2/0/0).

`x86_p384` (`x86_p384_capture.out`, 1,606,529 B; verdict `x86_p384_verdict.txt`; automatic CORE retry, attempts=2):

```text
cap.sh: preflight memory available_gb=11 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93
cap.sh: group=3703649 rc=0 sampled_group_peak_rss_kb=629800 max_process_vmhwm_kb=629800 elapsed_s=134.749
exec_ctor_attempts=2
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=1 attempts=2 manual_switch=0 hand_choice_count=0
CheckedVerdict theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac answer_sha256=c8cf5d6f323d67f1f55687694f540a0c08627750de509b150408db19a55d5319 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT
attempts=2 final=2 outcome=checked hand_choice_count=0
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3696073 rc=0 sampled_group_peak_rss_kb=734860 max_process_vmhwm_kb=686664 elapsed_s=235.155
```

Counters (`x86_p384_fwd_stats_final.txt`): `FWD_STATS event=branch_ok branches=6 …`.

`tomont_p384` (development spent row, `.bench/t11_138_exp/harness-manifest.json`; output `tomont_p384_capture.log`, 866,464 B; refusal and dump preserved): **refused**.

```text
cap.sh: preflight memory available_gb=11 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 10 residual binary atoms (limit 4)")
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 10 residual binary atoms (limit 4)")
cap.sh: group=3715682 rc=0 sampled_group_peak_rss_kb=606056 max_process_vmhwm_kb=606056 elapsed_s=1144.270
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=3713900 rc=5 sampled_group_peak_rss_kb=722268 max_process_vmhwm_kb=698732 elapsed_s=1167.167
```

Counters: `FWD_STATS event=branch_exn branches=44 …`; 26 `event=branch_ok` and 18 `event=branch_exn` lines (42 kernel-completed branches, 18 exception attempts; max `branch_exn` branches=44; solver_states=180, distinct_state_hashes=119, wc_basis=1565, wc_pair=1672, wc_sim_const=76). Refusal dump `tomont_p384_refusal_dump.txt` (64,307 B, sha256 `a6b165f5…`): `n_atoms=295 n_rows=523 n_bounds=590 bad=14 split=10 forced=118 tag=split_refuse`. This is an **open regression** vs the prior pairs-off `tomont_p384` close (191/128, 2488.0 s); it is recorded as a result, not retried, and the split limit was not changed.

### 5.3 279-row accepted regression gate

Command: `tools/cap.sh --timeout 1800 3G -- bash .bench/.../gate.sh` (recorded `current-emission.csv` commands; `--out` redirected to scratch). Verbatim (`gate_279.out`; per-row table `gate_279.tsv`, 280 lines, all `matches_frozen=yes`):

```text
cap.sh: preflight memory available_gb=11 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
TOTAL=279 RC0=279 EMITTED=279 MATCHES_FROZEN=279 DIFFS=0 FAILED=0
cap.sh: group=3796821 rc=0 sampled_group_peak_rss_kb=191640 max_process_vmhwm_kb=186380 elapsed_s=70.398
```

## 6. Refreeze and artifacts

Freeze outputs (`freeze_run.out`) are byte-identical to each other and to the existing `research/sealed/frozen.json`:

```text
freeze_sealed_engine: wrote .bench/t11_138_word_congruence/freeze/frozen1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
freeze_sealed_engine: wrote .bench/t11_138_word_congruence/freeze/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
BYTE_IDENTICAL
MATCHES_EXISTING_FROZEN
```

`frozen_artifact store` and `verify` (`frozen_artifact_store.out`, `frozen_artifact_verify.out`):

```text
store=ok stored=2 total_store_bytes=122923356 budget_bytes=20971520
verify: emit ok digest=d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f bytes=9435568 stored=3034532 path=research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz
verify: emit_x86 ok digest=2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163 bytes=9576552 stored=3060452 path=research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Pinned identities (`new_engine_identity.txt`):

```text
3e320999d32742a0e96434a1c2dff37943d479e67914b5f5f635d597cad86f69  research/sealed/frozen.json
d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  target/release/emit
2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  target/release/emit_x86
eb3829add2175d834e7967fb374af54497390b47ffab3f41770ab88afc2860af  tools/bridge_fwd_mont.ml
33d365d58936e3aa28f7c64fb2f50b90cc9dc5befdebe21f2e4235ffa68a1a8d  research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz
a73e932597fff84e1398b7fc52ad3a9bfa3765bc2433d47c2da4a4d08fe53b9d  research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz
```

`frozen.json` and the stored artifacts are unchanged; `bridge_fwd_mont.ml` is the current working-tree bridge sha recorded separately.

## 7. Step 7 — held-out `x86.bignum_tomont_p256_alt`, ONE run on the frozen engine

Query extracted from `.bench/problems.json` to scratch without reading: 660 B sha256 `a3a44f733800fa4b632d64af25bd91e05bab3d2b1ca9a212e8479ad8e4f16097`; object `.bench/objfiles/x86/p256/bignum_tomont_p256_alt.o` 1,696 B sha256 `de30230399f3c54af33535b1ef418e012698f6b722116a9aa99f9eee78d6a453`; frozen release `target/release/emit_x86` sha256 `2a6a5706…`; cap 3G (preflight available 10G, largest allowed); `capture_emitted_core.sh`, kernel timeout 1200 s, outer timeout 1500 s, `TEKMERION_FWD_DUMP` enabled. **No engine edit followed.**

Verbatim (`p256_alt.out`; tactic `p256_alt_emitted.tactic` 783,787 B sha256 `2f327800…`; console `p256_alt_emitted.console` sha256 `f6c2e57a…`):

```text
cap.sh: preflight memory available_gb=10 requested_cap_kb=3145728 required_available_kb=9437184 safety_factor=3 verdict=allow override=0
=== emitter ===
$ emit --task x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/t11_138_word_congruence/p256_alt/run/emitted.tactic
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=4 last=167
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=86 total=351
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_138_word_congruence/p256_alt/run/emitted.tactic bytes=783787 sha256=2f3278001b5fa6dccd4140d0d0a8a94e8cf4e71bb63ee23e749ce773f347cd90
=== capture exit rc=0 ===
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 28 residual binary atoms (limit 4)")
===RESIDUAL===
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"497694a541457f06afde4d2d1ff4a0f35d45fc8cfa63ab1c6ce0c4bc3a4b027f","attempt":"332795ef94cb72fa4cde56ceffb215626386a3d41e0946138ba532e25c16ff57","reason":"Failure(\"FWD_SPLIT_LIMIT: refusing to split 28 residual binary atoms (limit 4)\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=3803697 rc=21 sampled_group_peak_rss_kb=706924 max_process_vmhwm_kb=683416 elapsed_s=107.007
```

Refusal dump `p256_alt_refusal_dump.txt` (29,369 B, sha256 `75b0ba3c67139e4288b5f6d5dce7c0054035dd3a44bd65f3021376865a4404b6`):

```text
n_atoms=203 n_rows=151 n_bounds=406 bad=28 split=28 forced=5 tag=split_refuse
atom 0 &a
```

**Result:** no verdict; exact refusal `FWD_SPLIT_LIMIT: refusing to split 28 residual binary atoms (limit 4)` in 107.0 s, 706,924 KB sampled peak. Because the run refused, **no fresh sealed-spend preregistration was written** (the brief requires a new preregistration only if it proves); the sealed `x86.bignum_tomont_p384` spend remains unauthorised and unspent. No tuning, retry, or engine edit followed.

## 8. Changed / added files (working tree; not committed, not pushed)

- `M tools/bridge_fwd_mont.ml` — generic mod-2^64 word-congruence inference, deterministic-simulation-proposed/kernel-proved constant-bound and equal-pair loop, binary negation-mask rows, rational row-contradiction fallback, new kernel lemmas; `fwd_split_limit=4` unchanged.
- `M tests/bridge_fwd_cert_selftest.sh` — required new lemma tokens.
- `M tests/bridge_fwd_cert_selftest_driver.ml` — 5 new kernel checks for the new lemmas (selftest 445 checks).
- `M tests/t11_138_propagation_fallback_linear_close.rs` — updated wiring token to `fwd_propagate_checked_or`.
- `A tests/t11_138_word_congruence.rs` — 3 generic wiring/split-limit tests.
- `M src/tools/tomont_memory_diagnosis.rs` — source-only anchor update for the new `solve_residual` shape; not recompiled (3G debug build cap fired, disclosed §0.3–0.4); no engine binary changed.
- `M TODO.md`, `M research/todo-index.json`, `M research/todo-index.md` — T11.139.12 progress recorded and index regenerated (`todo_lint: OK TODO.md=99917 bytes limit=100000 …`; `todo_index: OK`).
- `M README.md`, `M CHANGELOG.md` — status and changelog entries.
- `A research/receipts/t11_138_p384alt_word_congruence.md` — this receipt.
- `A research/receipts/t11_138_p384alt_word_congruence_measurements/` — preflight files, all verbatim outputs/verdicts/stats, Step-1 dump, p384_alt final tactic/console, p256 final tactic/console, four-routine outputs and refusal dump, gate TSV/out, freeze/store/verify/identity files, held-out p256_alt output/dump/tactic/console, offline simulation evidence (`offline_sim4.out`, `offline_montgomery_pairs.txt`), selftest/diagnostic-build evidence (all files individually < 8 MiB).
- Pre-existing untracked files left untouched: `Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`.

## 9. Blockers and honest limits

- **Held-out `x86.bignum_tomont_p256_alt`:** refused with `FWD_SPLIT_LIMIT` 28 residual binary atoms (107.0 s); no verdict, no admission, no coverage change. Dump preserved (`75b0ba3c…`).
- **`x86.bignum_tomont_p384_alt`:** kernel-closes (`===CLOSED===`, 0 subgoals) but remains an unsupported, unadmitted row (`Residual`/`verified_close=false`); coverage stays **279/898**. The actual final state is closed, not the expected ~5 leftover bits.
- **`x86.bignum_tomont_p256`:** kernel-closes (`===CLOSED===`, 0 subgoals) but unsupported/unadmitted (no expected-digest/artifact binding); coverage unchanged.
- **`tomont_p384` regression:** the current working-tree engine (with the new generic inference and default mask pairs off) refused `FWD_SPLIT_LIMIT` at branch 44 with 10 residual binary atoms after 1167.2 s, whereas the prior pairs-off engine closed 191/128 in 2488.0 s. This is recorded as an open blocker/regression, not a pass; the split limit was not raised. The prior run used the `tomont_memory_diagnosis` probe path (`--skip-decoded`, `objects 0`, `top-relations 1`), while this run used the direct sealed-capture path; the difference is noted.
- **Host memory / build cap:** the debug `tekmerion` library rebuild needed for the diagnostic harness anchor fix hit the 3G cap (`capped_at_3G`, rc=101); the 4G selftest script preflight also refused on the 8–9 GiB host. The selftest was instead run at 3G from a scratch copy with only the cap literal changed (committed script unchanged); the diagnostic anchor fix is source-only and not compiled. The 22G debug build precedent in `t11_138_admission_and_p384_regression.md` means this host cannot recompile the debug library without more free memory.
- **Scope limits:** the 279-row gate verified emission `rc=0` and byte-identical digests to the frozen `results_frozen_898.tsv`; no fresh 112-row HOL kernel replay was run in this session. AMONTSQR admission and CMUL diagnosis remain separate tasks; sealed `x86.bignum_tomont_p384` was not accessed or spent; no commit or push was performed.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
