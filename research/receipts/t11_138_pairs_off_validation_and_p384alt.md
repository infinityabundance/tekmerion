# T11.138/T11.139 — Mask pairs off by default: p256, four private routines, 279-row gate, refreeze; T11.139 prereg withdrawn unspent; one held-out p384_alt run

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging` (canonical), HEAD `a31271fb`; working-tree edits only, **nothing committed or pushed**.
- **Scope:** keep the two pre-existing working-tree edits (mask pairs off by default in `tools/bridge_fwd_mont.ml`; guard token in `tests/t11_138_implication_rows.rs`); validate the new default on `x86.bignum_tomont_p256`, the four private routines and the 279-row accepted gate; refreeze the engine; withdraw the T11.139 new-engine preregistration unspent; run held-out `x86.bignum_tomont_p384_alt` once on the frozen engine; write this receipt and update docs/TODO/index and `AGENTS.md` §11 wording.
- **Measurements:** `research/receipts/t11_138_pairs_off_validation_and_p384alt_measurements/` (largest file `tomont_p384_capture.log` 6,857,324 B < 8 MiB; every file individually < 8 MiB).
- **No protected/sealed target was probed, decoded, disassembled, or spent.** `x86.bignum_tomont_p384` was not accessed, opened, probed or spent. The held-out `x86.bignum_tomont_p384_alt` was run **once** as explicitly permitted; no engine edits occurred after that run. No sealed answer, expected statement, artifact binding, admission policy, or official coverage/ledger was edited (`coverage.csv` sha256 `200b4406…`, `coverage-summary.json` sha256 `f09628d9…`, 279 accepted rows unchanged). No dependency was added. No `.py` file was edited.

## 0. Rule compliance, deviations and disclosures

1. **Python rule (owner-directed revision applied).** `AGENTS.md` §11 was amended to the owner's wording: never use Python to run a script, edit a file, build, test, measure or verify; if that happens, stop, discard the affected output and report it; a version/path check (`python3 -V`, `which python3`) is not needed and should not be done; if one happens, log one line in the receipt and CONTINUE; never edit `.py` files; the existing read-only committed frozen-gate-oracle exception is retained. **No Python was invoked in this session** — no script, build, test, measurement or verification used Python (only shell, `jq`, `awk`, `sed`, `sha256sum`, `wc`, `cmp`, `grep`, `tail`, `tr`, `cut`, `comm`, `join`, `sort`, `cp`, `rm`, `mkdir`, `free`, `df`, and committed Rust tools/HOL harness via `tools/cap.sh`).
2. **First p256 invocation path error (not a proof result).** The first `capture_emitted_core.sh` path used the new receipt directory by mistake and returned `rc=127` (`No such file or directory`) before any emission or kernel run. It was rerun with the existing committed measurement script path (`research/receipts/t11_138_mask_semantics_p256_measurements/capture_emitted_core.sh`). No proof attempt was retried or altered.
3. **Resource discipline.** `free -g` was recorded before every heavy run (`free_before_*.txt`); available memory was 73 GiB for p256/private routines, 57 GiB for the 279-row gate (16G cap requires 48 GiB), 56 GiB for the release build, and 67 GiB for the freeze and p384_alt runs. All heavy commands ran one at a time through `tools/cap.sh` / `tools/cap_cargo.sh`; no cap was raised; no OOM occurred (`memory.events.oom=0`, `oom_kill=0`). Scratch `.bench/t11_138_pairs_off_validation/` (329 MB) was deleted after extracting results; disk free stayed 22 GiB (above the 3 GiB floor).
4. **Regression-gate scope.** The 279 accepted rows were re-emitted with the working-tree `target/debug/emit`/`emit_x86` using the recorded `research/axis-a/current-emission.csv` commands (with `--out` redirected to scratch; object/query/`--spent-manifest` arguments preserved): `279/279` `rc=0` and `279/279` sha256 equal to `research/receipts/t11_138_regression_corpus_and_profile_measurements/results_frozen_898.tsv`. As in the prior receipt, no fresh 112-row HOL kernel replay was run in this session; the matched answer bytes are the bytes freshly kernel-checked in `t11_138_mulx_adcx_and_amontsqr_measurements/kernel_gate_112_final_results.tsv` and the kernel was not changed.
5. **Held-out `x86.bignum_tomont_p384_alt` run.** This was the one owner-permitted held-out run on the frozen release engine (`target/release/emit_x86` sha256 `2a6a5706…`, current bridge `011aae48…`), with `capture_emitted_core.sh`, cap 16G, kernel timeout 2700 s, outer timeout 3300 s. The emitted tactic and kernel console are preserved in the measurements directory; no engine edit was made after the run. It returned a tactic refusal, not a verdict.
6. **Refreeze change.** Release binaries were rebuilt from the current working tree because `src/tools/mod.rs` had changed after the previous release build (the T11.139.11 `admit_candidates` module); the new release binaries and artifacts are recorded below. `tools/bridge_fwd_mont.ml` changed as the pre-existing mask-pairs-off edit; bridge sha256 is recorded separately because `frozen.json` pins binaries, libraries and dependency closure only.

## 1. Kept pre-existing working-tree edits (confirmed diff)

`git --no-pager diff` before any further edit:

```diff
diff --git a/tests/t11_138_implication_rows.rs b/tests/t11_138_implication_rows.rs
index f2b1bed5..4af5542a 100644
--- a/tests/t11_138_implication_rows.rs
+++ b/tests/t11_138_implication_rows.rs
@@ -93,7 +93,8 @@ fn bridge_has_mask_pair_timing_and_disable_switch() {
     for token in [
         "let fwd_branch_seq = ref 0",
         "incr fwd_branch_seq",
-        "try Sys.getenv \"TEKMERION_FWD_DISABLE_MASK_PAIRS\" = \"1\"",
+        "try Sys.getenv \"TEKMERION_FWD_DISABLE_MASK_PAIRS\" <> \"0\"",
+        "with Not_found -> true;",
         "let fwd_disable_mask_pairs =",
         "if fwd_disable_mask_pairs then []",
         "FWD_MASK_PAIRS branch=%d elapsed_s=%.3f records=%d derived=%d disabled=%b",
diff --git a/tools/bridge_fwd_mont.ml b/tools/bridge_fwd_mont.ml
index 9a8d272c..e6320d35 100644
--- a/tools/bridge_fwd_mont.ml
+++ b/tools/bridge_fwd_mont.ml
@@ -6809,13 +6809,17 @@ let fwd_derive_mask_pairs_raw base_rows rows_plus tbl mask_records =
         fwd_stat_call "dm_proof" (Sys.time () -. dm_t3) 0) mask_records;
   List.rev !out;;
 
-(* T11.138: generic mask-pair switch and per-branch timing.  The step is
-   observational (a derived-row optimisation); disabling it via
-   TEKMERION_FWD_DISABLE_MASK_PAIRS=1 must still close through the remaining
-   generic inference.  No target, modulus or name is inspected. *)
+(* T11.138/T11.139: generic mask-pair switch and per-branch timing.  The step
+   is observational (a derived-row optimisation); it is disabled by default
+   because the pre-existing pair derivation spent ~201 s of a 240 s P384
+   window (receipt t11_138_admission_and_p384_regression.md) while the
+   remaining generic inference closes without it.  The switch remains:
+   TEKMERION_FWD_DISABLE_MASK_PAIRS=0 re-enables the step; any other value,
+   including the historical =1, keeps it disabled.  No target, modulus or name
+   is inspected. *)
 let fwd_disable_mask_pairs =
-  try Sys.getenv "TEKMERION_FWD_DISABLE_MASK_PAIRS" = "1"
-  with Not_found -> false;;
+  try Sys.getenv "TEKMERION_FWD_DISABLE_MASK_PAIRS" <> "0"
+  with Not_found -> true;;
 
 let fwd_derive_mask_pairs base_rows rows_plus tbl mask_records =
   let t0 = Sys.time () in
```

Pre-run identity (`pre_run_identity.txt`):

```text
011aae48bb9231112e5942b3dee5c576f67918a434a39cf19cff9168f89c16b4  tools/bridge_fwd_mont.ml
09575b1db17f8c65b2262e15736976ea9cab2b436e344d463a012eba79dd2ed7  target/debug/emit
a3eaee6a149bf9a44c9eca4ad2b8f08c81a1597a55074df99d4e4123f512a664  target/debug/emit_x86
d3e0a26f92a0a71ed40af6a9a062cbc93cf5e46fd8a23bf450b4f9842ac09cc1  tools/cap.sh
```

## 2. `x86.bignum_tomont_p256` first under cap — kernel-closed (new default OK)

`free -g` before (`free_before_p256.txt`): available 73 GiB. Command (env guards unset so the new default applies; outer cap 16G, timeout 1500 s; inner capture cap 16G, timeout 1200 s):

```text
tools/cap.sh --timeout 1500 16G -- \
  research/receipts/t11_138_mask_semantics_p256_measurements/capture_emitted_core.sh \
  --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p256/bignum_tomont_p256.o \
  --query research/receipts/t11_138_mask_semantics_p256_measurements/query_tomont_p256.txt \
  --mode answer --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_138_pairs_off_validation/p256 \
  --emit-bin target/debug/emit_x86 --cap 16G --timeout 1200
```

Verbatim key output (`tomont_p256.out`):

```text
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=4 last=117
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=85 total=351
wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_138_pairs_off_validation/p256/emitted.tactic mode=answer task=x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT entry=8 last=117 neg=false accumulate=[...] bytes=717946
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_138_pairs_off_validation/p256/emitted.tactic bytes=717946 sha256=bc7cd6cb81a8237365fe3fd275bbfc59711bf9632dd18a3c0cac02304fc320bb
CAPTURE_PROBLEM_ID=0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891
CAPTURE_ATTEMPT_ID=8bb1df994e7145f902fa0f1fbbcd301d3abd08791214f44ccdf86e95a8f69eb9
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2016111 rc=0 sampled_group_peak_rss_kb=370520 max_process_vmhwm_kb=370520 elapsed_s=62.314
CAPTURE_OUTCOME={"outcome":"Residual","problem":"0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891","attempt":"8bb1df994e7145f902fa0f1fbbcd301d3abd08791214f44ccdf86e95a8f69eb9","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=2003648 rc=20 sampled_group_peak_rss_kb=628236 max_process_vmhwm_kb=604816 elapsed_s=81.978
```

The new default did not break p256: the emitted tactic still kernel-closes (`===CLOSED===`, `EMITTED_SUBGOALS=0`). As before, the unsupported row has no expected-digest/admission row, so the classifier reports `Residual`/`verified_close=false`; coverage stays 279/898. (Emitted tactic bytes changed from the pairs-on run because the bridge source inlined into the tactic changed.)

## 3. Four private routines (one heavy run at a time)

### 3.1 `dev_real_p384` — checked

`free -g` before (`free_before_dev_real.txt`): available 73 GiB. Outer cap 16G / timeout 900 s, inner cap 2G, `--full-gc all`, `--objects 8 --top-relations 8 --limb-width 6`.

Verbatim (`dev_real_p384.out`, `dev_real_verdict.txt`):

```text
cap.sh: preflight memory available_gb=73 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=277 out=research/receipts/t11_138_pairs_off_validation_and_p384alt_measurements/dev_real_p384.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=238864 gc_live_words=15163071 gc_heap_words=15990346 unique_nodes=17087 total_nodes=32848 sharing_ratio=1.922397
tomont_memory_diagnosis: tree_counters=outer_branches=3 branch_completions=3 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2030637 rc=0 sampled_group_peak_rss_kb=400684 max_process_vmhwm_kb=343564 elapsed_s=146.666
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

### 3.2 `x86_p384` — checked (`CheckedVerdict`, automatic CORE retry)

`free -g` before (`free_before_x86_p384.txt`): available 73 GiB. `emit_x86` capped 4G (`x86_p384_emit.out`), then `sealed_capture.sh` capped 16G / timeout 600 s / wrapper 900 s (`x86_p384_capture.out`). Emitted answer sha256 `2d001583bd7f8911b63fe245a2992befa72140b5e190cb2dc00c4d01c85ca007` (718,270 B).

Verbatim key output (`x86_p384_verdict.txt`; attempt 1 is the documented `bytes_loaded` constructor mismatch, automatically retried with `X86_MK_CORE_EXEC_RULE`, `hand_choice_count=0`):

```text
cap.sh: group=2076820 rc=0 sampled_group_peak_rss_kb=308620 max_process_vmhwm_kb=308620 elapsed_s=55.056
sealed: RETRY: first transcript shows the bytes_loaded constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE
===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93
cap.sh: group=2098831 rc=0 sampled_group_peak_rss_kb=508380 max_process_vmhwm_kb=508380 elapsed_s=77.584
CheckedVerdict theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac answer_sha256=2d001583bd7f8911b63fe245a2992befa72140b5e190cb2dc00c4d01c85ca007 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT
attempts=2 final=2 outcome=checked hand_choice_count=0
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=2074408 rc=0 sampled_group_peak_rss_kb=658956 max_process_vmhwm_kb=607964 elapsed_s=171.635
```

### 3.3 `p521` — checked

`free -g` before (`free_before_p521.txt`): available 73 GiB. Outer cap 16G / timeout 900 s, policy reserve 8G, inner 480 s / outer 600 s, `--skip-decoded --objects 0 --top-relations 1 --max-nodes 256`, limb-width 9.

Verbatim (`p521.out`, `p521_verdict.txt`):

```text
cap.sh: preflight memory available_gb=73 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=221 out=research/receipts/t11_138_pairs_off_validation_and_p384alt_measurements/p521.json
tomont_memory_diagnosis: peak_marker=phase:answer_end rss_kb=534136 gc_live_words=62755266 gc_heap_words=63541620 unique_nodes=0 total_nodes=0 sharing_ratio=0.0
tomont_memory_diagnosis: tree_counters=outer_branches=2 branch_completions=2 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2119006 rc=0 sampled_group_peak_rss_kb=584824 max_process_vmhwm_kb=534136 elapsed_s=140.290
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10
```

### 3.4 `tomont_p384` — checked (new default; 191/128)

`free -g` before (`free_before_tomont_p384.txt`): available 73 GiB. `TEKMERION_FWD_STATS=1`, env guards unset (new default), outer cap 16G / policy reserve 8G / wrapper timeout 3300 s, inner 2700 s / outer 3000 s, `--full-gc off --skip-decoded --objects 0 --top-relations 1 --max-nodes 256`, limb-width 6.

Verbatim (`tomont_p384.out`, `tomont_p384_verdict.txt`, `tomont_p384_capture_tail.txt`):

```text
cap.sh: preflight memory available_gb=73 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=2405 out=.bench/t11_138_pairs_off_validation/tomont_p384.json
tomont_memory_diagnosis: peak_marker=bridge:solve_residual:2 rss_kb=785224 gc_live_words=64965238 gc_heap_words=70984660 unique_nodes=256 total_nodes=427 sharing_ratio=1.667969
tomont_memory_diagnosis: tree_counters=outer_branches=191 branch_completions=128 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=2162097 rc=0 sampled_group_peak_rss_kb=847768 max_process_vmhwm_kb=785224 elapsed_s=2487.988
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=41ad628aacb572737e5c5b12503e492e024dcfe974e628f796a54dac2edd497c hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da
attempts=1 final=1 outcome=checked hand_choice_count=0
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2162403-i48285176.scope rss_cap_bytes=17179869184 rss_cap=16G rc=0 memory.max=17179869184 memory.swap.max=0 memory.peak_bytes=827559936 memory.peak_kb=808164 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=/mnt/1tb_kingston/Tekmerion/.bench/t11_138_pairs_off_validation/tomont_p384/rss-samples.jsonl rss_samples=2488 rss_sampler_rc=0 decision=none rlimit_as=16777216
```

Final cumulative `FWD_STATS` (`tomont_p384_fwd_stats_final.txt`; key fields):

```text
FWD_STATS event=branch_ok branches=191 duplicate_goal_branches=0 solver_states=978 distinct_state_hashes=617 ... derive_mask_pairs=214:0:0.000 ... mask_infer=385:22:44.456 ... cert_lp_ok=5778:0:152.799 ... rel_congruence_total=194 ... w_lt_propagate_limit=3:0:0.000
```

`derive_mask_pairs=214:0:0.000` confirms the step is disabled by default; `mask_infer=385:22` still fires. Answer sha256 `7a834bec241c68913a2ccdf26a33bfcb500632af1b506a4c796c056185b549fb` (prof.answer, 756,933 B); phase.answer `5a9492a1…`; capture.log `55f8d92e…`.

## 4. 279-row accepted regression gate

`free -g` before (`free_before_gate_279.txt`): available 57 GiB. One capped loop over all 279 recorded `current-emission.csv` commands (`--out` redirected to scratch), under `tools/cap.sh --timeout 1800 16G`.

Verbatim (`gate_279.out`; per-row table `gate_279.tsv`, 280 lines):

```text
cap.sh: preflight memory available_gb=57 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
TOTAL=279 RC0=279 EMITTED=279 MATCHES_FROZEN=279 DIFFS=0 FAILED=0
cap.sh: group=2471981 rc=0 sampled_group_peak_rss_kb=199032 max_process_vmhwm_kb=187776 elapsed_s=83.835
```

All 279 answer sha256s equal `results_frozen_898.tsv`; no accepted answer byte changed. Scope note in §0.4.

## 5. Release rebuild, refreeze and artifacts

`free -g` before (`free_before_release_build.txt`): available 56 GiB. Release build on the current working tree (`src/tools/mod.rs` changed after the previous release build):

```text
tools/cap_cargo.sh --timeout 1800 16G -- cargo build --release --offline --bin emit --bin emit_x86
Finished `release` profile [optimized] target(s) in 7m 06s
cap.sh: group=2496229 rc=0 sampled_group_peak_rss_kb=11165736 max_process_vmhwm_kb=11138188 elapsed_s=426.553
```

New release binaries: `emit` 9,435,568 B sha256 `d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f`; `emit_x86` 9,576,552 B sha256 `2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163`.

Refreeze (`free_before_freezes.txt`: available 67 GiB; `freeze_run.out`):

```text
freeze_sealed_engine: wrote .bench/t11_138_pairs_off_validation/frozen1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
freeze_sealed_engine: wrote .bench/t11_138_pairs_off_validation/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
BYTE_IDENTICAL
store: emit digest=d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f uncompressed=9435568 stored=3034532 path=research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz
store: emit_x86 digest=2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163 uncompressed=9576552 stored=3060452 path=research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz
store=ok stored=2 total_store_bytes=122923356 budget_bytes=20971520
verify: emit ok digest=d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f bytes=9435568 stored=3034532 path=research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz
verify: emit_x86 ok digest=2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163 bytes=9576552 stored=3060452 path=research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Recorded pinned identities (`new_engine_identity.txt`):

```text
3e320999d32742a0e96434a1c2dff37943d479e67914b5f5f635d597cad86f69  research/sealed/frozen.json
d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  target/release/emit
2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  target/release/emit_x86
011aae48bb9231112e5942b3dee5c576f67918a434a39cf19cff9168f89c16b4  tools/bridge_fwd_mont.ml
056fb452803b46c35acf1d9a614a21d39f051e2ad8c230e8b246739216081a0e  src/tools/emit.rs
963f164642107633fb4c7baa435c984d6034e4b880d91973632cc8ab839ea05e  target/debug/adjudicate
5de44190aefea3ae01ffee7a460d5dc6037a30bcca488b3c54e23fa1ff406924  target/debug/capture_outcome
```

`research/sealed/frozen.json` old sha256 `84842fda…` → new `3e320999…`.

## 6. T11.139 new-engine preregistration withdrawn unspent (immutable record preserved)

`research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_new_engine.json` (old sha256 `996b5102…`, new sha256 `12f7c09078c1b76f2d75c60c51dc50e5716844afe329db107505f07e76b60bed`): `status = "withdrawn_unspent"`, `owner_authorization.withdrawn_unspent = true`, and a `withdrawal` record were added; every original field was preserved unchanged. `jq empty` valid. Predecessor `preregistration.json` remains `withdrawn_unspent` and untouched. No spend, probe, kernel replay or cold replay of `x86.bignum_tomont_p384` occurred.

## 7. Held-out `x86.bignum_tomont_p384_alt` — ONE run on frozen engine, tactic refused

`free -g` before (`free_before_p384_alt.txt`): available 67 GiB. Frozen release engine `target/release/emit_x86` sha256 `2a6a5706…`, bridge `011aae48…`; query extracted from `.bench/problems.json` to scratch (sha256 `a89cace1…`), object `.bench/objfiles/x86/p384/bignum_tomont_p384_alt.o` sha256 `f4de5290…`; `capture_emitted_core.sh`, cap 16G, kernel timeout 2700 s, outer wrapper timeout 3300 s, mode answer. **No engine edit was made after this run.**

Verbatim (`p384_alt.out`):

```text
cap.sh: preflight memory available_gb=67 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
=== emitter ===
$ emit --task x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/t11_138_pairs_off_validation/p384_alt/emitted.tactic
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=6 last=304
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=85 total=351
wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_138_pairs_off_validation/p384_alt/emitted.tactic mode=answer task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT entry=9 last=304 neg=true accumulate=[3, 7, 9, 10, 12, 14, 15, 17, 19, 20, 22, 24, 25, 27, 29, 30, 34, 37, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 54, 55, 56, 57, 59, 60, 61, 62, 63, 65, 66, 67, 68, 69, 71, 72, 73, 74, 75, 77, 78, 79, 80, 81, 83, 84, 85, 86, 87, 91, 94, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 111, 112, 113, 114, 116, 117, 118, 119, 120, 122, 123, 124, 125, 126, 128, 129, 130, 131, 132, 134, 135, 136, 137, 138, 140, 141, 142, 143, 144, 148, 151, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 168, 169, 170, 171, 173, 174, 175, 176, 177, 179, 180, 181, 182, 183, 185, 186, 187, 188, 189, 191, 192, 193, 194, 195, 197, 198, 199, 200, 201, 205, 208, 211, 212, 213, 214, 215, 216, 217, 218, 219, 220, 221, 222, 224, 225, 226, 227, 228, 229, 230, 231, 234, 237, 240, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251, 255, 258, 261, 262, 263, 264, 265, 266, 267, 268, 269, 270, 271, 272, 277, 279, 281, 283, 285, 287, 288, 293, 294, 295, 296, 297, 298] bytes=718444
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_138_pairs_off_validation/p384_alt/emitted.tactic bytes=718444 sha256=b7898e3143322447a5945869193157b3dc4287850941b991bcb494ecb0cdd58a
CAPTURE_PROBLEM_ID=638c5bb70864a11192295ea55751c5456b5bd04fdecd2b9e8288afdb7dcf12b9
CAPTURE_ATTEMPT_ID=e7607473bff36351e41b45555a733e146e9c28721830f083576326b4cb1f3dcd
=== capture exit rc=0 ===
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 87 residual binary atoms (limit 4)")
===RESIDUAL===
CAPTURE_OUTCOME={"outcome":"TacticFailed","problem":"638c5bb70864a11192295ea55751c5456b5bd04fdecd2b9e8288afdb7dcf12b9","attempt":"e7607473bff36351e41b45555a733e146e9c28721830f083576326b4cb1f3dcd","reason":"Failure(\"FWD_SPLIT_LIMIT: refusing to split 87 residual binary atoms (limit 4)\")"}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=2541028 rc=21 sampled_group_peak_rss_kb=627140 max_process_vmhwm_kb=603596 elapsed_s=99.083
```

Kernel console tail (`p384_alt_emitted.console`, 802,382 B, sha256 `bbfccd8c…`; emitted tactic saved, 718,444 B, sha256 `b7898e31…`) shows the residual goal and the refusal:

```text
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 87 residual binary atoms (limit 4)")
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 87 residual binary atoms (limit 4)")
===RESIDUAL===
1 subgoal (1 total)
...
cap.sh: group=2564826 rc=0 sampled_group_peak_rss_kb=472960 max_process_vmhwm_kb=472964 elapsed_s=75.654
```

**Result:** no verdict; exact refusal `FWD_SPLIT_LIMIT: refusing to split 87 residual binary atoms (limit 4)`. The emitted tactic changed (718,444 B, sha256 `b7898e31…`) versus the earlier 0a443748 check (702,263 B, `ef137b4d…`), but the obstruction count is the same 87 residual binary atoms. This is recorded as the one held-out result; no tuning, no retry, no engine edit afterwards.

## 8. Changed / added files (working tree; not committed, not pushed)

- `M tools/bridge_fwd_mont.ml` — kept pre-existing mask-pairs-off-by-default switch and comment.
- `M tests/t11_138_implication_rows.rs` — kept pre-existing guard token update (`<> "0"`, `Not_found -> true`).
- `M AGENTS.md` — §11 wording revised per owner directive (Python for work forbidden; version/path probe not needed and logged-then-continue if it happens; never edit `.py`; frozen-oracle read-only exception retained).
- `M research/sealed/frozen.json` — refrozen to release binaries `d703b3b4…`/`2a6a5706…` (sha256 `3e320999…`).
- `A research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz`, `A research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz` — stored release artifacts (<8 MB each).
- `M research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_new_engine.json` — `withdrawn_unspent`; original fields preserved.
- `A research/receipts/t11_138_pairs_off_validation_and_p384alt.md` — this receipt.
- `A research/receipts/t11_138_pairs_off_validation_and_p384alt_measurements/` — preflights, verbatim outputs, identity/sha files, gate TSV, tomont_p384 capture log/meta/stats, p384_alt tactic/console, guard test output (all individual files <8 MiB).
- `M TODO.md`, `M research/todo-index.json`, `M research/todo-index.md` — progress notes and regenerated index; `M README.md`, `M CHANGELOG.md` — status notes.
- Pre-existing untracked files not touched: `Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`.

## 8b. Guard-token test (verbatim)

`free -g` before (`free_before_guard_test.txt`): available 66 GiB. `tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline --test t11_138_implication_rows` (`guard_test.out`):

```text
running 4 tests
test bridge_has_generic_big_m_implication_wiring ... ok
test bridge_has_mask_pair_timing_and_disable_switch ... ok
test bridge_implication_and_classification_region_is_generic ... ok
test selftest_driver_checks_implication_lemmas_and_classification ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=2596002 rc=0 sampled_group_peak_rss_kb=25820 max_process_vmhwm_kb=25976 elapsed_s=0.193
```

## 9. Blockers and honest limits

- **Held-out `x86.bignum_tomont_p384_alt`:** tactic refused with `FWD_SPLIT_LIMIT` 87 residual binary atoms; no `===VERDICT===`/`CheckedVerdict`, no coverage or admission change. The row remains unsupported (`279/898`).
- **`x86.bignum_tomont_p256`:** kernel-closes (`===CLOSED===`, 0 subgoals) but remains an unsupported row with no expected-digest/artifact binding, so no `CheckedVerdict` or admission is claimed; covered only as a development/unsupported check.
- **Sealed `x86.bignum_tomont_p384`:** not accessed, probed, or spent; both preregistrations are `withdrawn_unspent`. Any spend requires an owner-authorised protocol outside this task.
- **Scope limits:** the 279-row gate verified emission `rc=0` and byte-identical digests to the frozen `results_frozen_898.tsv`; the 112 fresh kernel replays were not rerun in this session (their bytes were freshly kernel-checked in the prior receipt; kernel unchanged). Admission of AMONTSQR rows and `x86.bignum_cmul_p256` remain separate tasks, untouched here.
- **No engine edits after the held-out run.** No commit or push performed.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
