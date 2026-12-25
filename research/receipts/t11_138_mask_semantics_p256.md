# T11.138/T11.139.10 — meaning-based mask inference, `x86.bignum_tomont_p256` kernel close, regression gate, refreeze and admission check

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging` (canonical), HEAD `ad61272c`; working tree edits only, **nothing committed or pushed**.
- **Scope:** production OCaml bridge (`tools/bridge_fwd_mont.ml`), offline Rust mirror (`src/tools/branch_explain.rs`, `src/bin/branch_elim.rs`), selftest driver/script, new Rust test, receipt/docs/TODO/index, refrozen engine and stored release artifacts.
- **Measurements:** `research/receipts/t11_138_mask_semantics_p256_measurements/` (largest file `tomont_p384.json` 6,482,532 B < 8 MiB; all files individually < 8 MiB).
- **No protected/sealed target was probed, decoded, disassembled, or spent; no sealed answer, expected statement, artifact binding, admission policy, or official coverage/ledger was edited.** The held-out `x86.bignum_tomont_p384_alt` was not emitted, kernel-checked, or tuned. `research/axis-a/coverage.csv` sha256 `200b4406…` and `coverage-summary.json` sha256 `f09628d9…` are unchanged at 279 accepted rows. No dependency was added.

## 0. Rule compliance, deviations and disclosures (read first)

1. **Python invocation (AGENTS.md §11 violation, probe only).** In the earlier segment of this working session, while inspecting `.bench/problems.json`, one shell command included `python3 -V 2>/dev/null || true`, which printed `Python 3.14.10`. This was a probe/no-op only: no Python script, test, harness, tool or file edit was involved, and no Python was used for any measurement, build, verification or repository edit. It is nevertheless an interpreter invocation outside the frozen-oracle exception and is disclosed as a hard-rule violation. Every other command in the session used shell, native Rust binaries, `jq`, `awk`, `sed`, `sha256sum`, `wc`, `cmp`, `cap.sh` and the committed OCaml/HOL capture tools. The committed PATH shim (`tools/no-python-shim/bin`) was on `PATH` for shell commands (`PATH="$PWD/tools/no-python-shim/bin:$PATH"`), but the probe was appended in a form that did not fail closed; it must not be repeated.
2. **Harness path error (not a kernel/mathematical result).** The first `x86_p384` `tools/sealed_capture.sh` invocation used a relative `--workdir` and returned `rc=127` (`kernel-exit-127`, transcript missing); the documented rerun with an absolute workdir succeeded cleanly. No retry of a proof result occurred.
3. **Resource discipline.** Every heavy command ran one at a time through `tools/cap.sh` / `tools/cap_cargo.sh` or the harness's internal capped path, after `free -g` (available 77–97 GiB; 16G requires 48 GiB preflight). No cap was raised. Scratch directories were removed after extracting results; final free disk is 7.9 GiB (above the 3 GiB floor). `tomont_p384` hit its 3000 s inner timeout (recorded as a timeout, not a proof failure); `x86.bignum_cmul_p256` hit the 16G cap (recorded as `capped_at_16G`, not retried at a higher cap).
4. **Regression-gate scope.** The 279 accepted rows were re-emitted on the final working-tree engine: `279/279` `rc=0` and `279/279` byte-identical to the frozen `results_frozen_898.tsv`. Fresh per-row HOL kernel replays for the 112 rows were **not** re-run in this session; their answer bytes are identical to the frozen bytes that were freshly kernel-checked in `research/receipts/t11_138_279_regression_kernel_and_13_unsupported.md` (112/112 `checked_clean`), and the kernel itself was not changed. This is stated as a scope limitation, not a new 112-row kernel run.
5. **Debug gating performance fix.** `fwd_mask_debug` formatting that eagerly called `string_of_term` on large terms was gated behind `fwd_mask_debug_enabled ()`; this changes only debug output, not tactic semantics or emitted answer bytes for accepted rows (verified by the 279-row byte-identical sweep).
6. **First 279-row sweep command-construction error (not an answer regression).** An initial sweep invoked `emit` with only `--task ... --mode answer --out ...`; 58 held-out-marker rows were refused by the development guard (recorded in `gate_279.out`: `TOTAL=279 RC0=221 EMITTED=221 MATCHES_FROZEN=221 DIFFS=0 FAILED=58`). Replaying the recorded `current-emission.csv` commands (with their `--object`, `--query`, `--spent`/spent-manifest arguments) gave the full result in §5 (`RC0=279`, all 279 matched). No answer diff was involved in either run.

## 1. Phase 1 — general meaning-based mask inference (production + mirror + tests)

Production additions in `tools/bridge_fwd_mont.ml` (inside `BEGIN FWD_WORD_STANDALONE`):

- `FWD_VAL_WORD_MASK`, `FWD_INT_SMALL2_CASES`; caps `fwd_mask_max_split_atoms=3`, `fwd_mask_max_cases=27`, `fwd_mask_max_derived=32`; `fwd_split_limit=4` unchanged.
- `fwd_mask_*` inference: for every residual `&(val (word_and (word K) w))` atom, finds the defining row of `&(val w)` with unit coefficient and a unique carry bitval with coefficient magnitude `2^width`; validates `w=(2^width-1)c` (normal) or `w=(2^width-1)(1-c)` (reverse) by bounded exact case splitting on the row's other small atoms (`0..1`/`0..2`), refuting impossible assignments, and adds `va=(B-1)c` (or `(B-1)-(B-1)c`) plus `aK=K*c` (or `K-K*c`) via `FWD_MASK_AND_WORD`/`_SYM`. Wired into `solve_residual` immediately after `forced_inferred`, consuming `infer_facts_left`, then re-solving. No target, modulus, operation or atom-name special cases.
- Added env-gated `TEKMERION_FWD_MASK_DEBUG=1` diagnostics.

Offline mirror in `src/tools/branch_explain.rs` / `src/bin/branch_elim.rs`: `EliminationMode::MaskSemantics` (`--mode mask|mask_semantics`), generic mirror with exact interval case survival and both goal checks; no name/literal special cases (test-verified).

Tests: `tests/bridge_fwd_cert_selftest_driver.ml` / `.sh` add mask-semantics checks (binary/ternary rows, provenance, split limit); `tests/t11_138_mask_semantics.rs` (2 tests) checks the saved dump and absence of special cases.

Bridge selftest after the debug-gating edit (verbatim, `selftest_after_debug.out`):

```text
cap.sh: preflight memory available_gb=97 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=440 failures=0)
cap.sh: group=498417 rc=0 sampled_group_peak_rss_kb=352880 max_process_vmhwm_kb=318372 elapsed_s=73.059
```

## 2. Offline test on the saved `tomont_p256` refusal dump

Input: `research/receipts/t11_138_mulx_adcx_and_amontsqr_measurements/tomont_p256_refusal_dump.txt` (sha256 `d23dea1c489419c6d2284a629350d2934b7df1b22b4472fa709e9b1238fcb827`). Output `mask_offline.json` (verbatim summary):

```text
mask_facts: 1 (sum_s107, carry_s107, normal, bits 64, constants [18446744069414584321, 4294967295])
derived_rows: 3 (mask_value:sum_s107:normal; mask_and:sum_s107:atom179; mask_and:sum_s107:atom180)
leftover_bad_atoms: 3 -> &(bitval carry_s113), &(bitval carry_s93), &(val sum_s94)
decision_atoms: 4 (includes carry_s107)
surviving_case_count: 4
word_relation_goal_holds: true
word_and_goals_hold: true
both_goals_hold: true
```

(Actual third leftover atom is `sum_s94`, not `sum_s95`; the expected counts 3 leftover atoms + `carry_s107`, 4 decision atoms/cases, and both goals hold.)

## 3. Live kernel check — `x86.bignum_tomont_p256` (final bridge)

Command (capped outer 16G; scratch CORE-exec capture copy, x86 `.o` object, query extracted from `.bench/problems.json`):

```text
tools/cap.sh --timeout 1200 16G -- .bench/t11_138_mask_work/capture_emitted_core.sh \
  --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p256/bignum_tomont_p256.o \
  --query .bench/t11_138_mask_work/query_tomont_p256.txt \
  --mode answer --workdir .bench/t11_138_mask_work/tomont_p256_final \
  --emit-bin target/debug/emit_x86 --cap 16G --timeout 1200
```

Verbatim key output (`tomont_p256_final.out`):

```text
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=4 last=117
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=85 total=351
emitted tactic: .../tomont_p256_final/emitted.tactic bytes=717683 sha256=efd54c45903127906d77d0abebeadffb6dcaca3dcc504149cfbd978841e47568
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
CAPTURE_OUTCOME={"outcome":"Residual","problem":"0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891","attempt":"4aeb392ff65880007226faf5b0afa7d33696928797b226132a0da5d6fc07aeb8","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=506053 rc=0 sampled_group_peak_rss_kb=369136 max_process_vmhwm_kb=369136 elapsed_s=62.577
cap.sh: group=504534 rc=20 sampled_group_peak_rss_kb=627640 max_process_vmhwm_kb=604124 elapsed_s=82.172
```

**Status:** the emitted tactic kernel-closes the goal (`===CLOSED===`, `subgoals=0`, `EMITTED_SUBGOALS=0`). Because `x86.bignum_tomont_p256` is an unsupported row with no expected-statement/artifact-binding row, no `CheckedVerdict` or admission is claimed; the capture classifier reports `Residual`/`verified_close=false`, and official coverage remains **279/898**. The debug log showed initial `bad=7`, 3 mask-derived rows, then `bad=3`, `bad=2`, closed. This closes the previously reported `FWD_SPLIT_LIMIT` refusal of 5 residual atoms.

## 4. Four private routines (live engine, one heavy run at a time)

All runs used the final working-tree bridge and recorded `free -g` preflights in `research/receipts/t11_138_mask_semantics_p256_measurements/`.

| routine | result | tree counters | cap line / notes |
|---|---|---|---|
| `dev_real_p384` | **checked** | `3 / 3 / 0 / 0` | `elapsed_s=145.131`, sampled peak 390,524 KB; verdict below |
| `x86_p384` | **checked** (`attempts=2`, automatic CORE retry) | n/a | `elapsed_s=55.302 + 77.289`; `CheckedVerdict` below |
| `p521` | **checked** | `2 / 2 / 0 / 0` | `elapsed_s=140.342`, sampled peak 631,344 KB; verdict below |
| `tomont_p384` | **inner timeout (3000 s), no verdict** | `134 / 88 / 0 / 0` | `timeout rc=124`, sampled peak 1,163,436 KB, `verdict_checked=False`; not claimed as pass |

Verbatim verdict lines:

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
CheckedVerdict theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac answer_sha256=d275e5b8a40532da3f3c2d828a2b64ca7ff466adeffe2a9474cc80e34325d519 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10
```

`tomont_p384` verbatim summary (`tomont_p384.out` + capture tail):

```text
cap.sh: preflight memory available_gb=97 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=1721 out=.../tomont_p384.json
tomont_memory_diagnosis: peak_marker=bridge:solve_residual:1 rss_kb=1106900 gc_live_words=36404461 gc_heap_words=63207223 unique_nodes=256 total_nodes=427 sharing_ratio=1.667969
tomont_memory_diagnosis: tree_counters=outer_branches=134 branch_completions=88 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=556709 rc=1 sampled_group_peak_rss_kb=1163436 max_process_vmhwm_kb=1106900 elapsed_s=3017.751
cap.sh: TIMEOUT after 3000s; process group 558095 signalled (TERM then KILL)
attempt 1 constructor=ARM_MK_EXEC_RULE rc=124 adjudicator_rc=1 status=failed reason=adjudicator-rejected-rc-1 ...
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=124)
cap_rss.sh: ... memory.peak_bytes=1166856192 memory.peak_kb=1139508 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 ... rc=5
```

The prior mask-pairs-off run at earlier revision `77ed3e38` closed in 2392 s with 191/128 branches; this run used the current HEAD bridge with default mask pairs and the same 3000 s inner budget, reaching 134 branches / 88 completions before timeout. It remains an open timeout result (not an infeasibility claim), not a verdict.

## 5. 279-row regression re-emission and engine refreeze

The 279 accepted rows were replayed from their recorded `current-emission.csv` commands (object/query/spent manifest flags preserved; `--out` redirected to scratch), under `tools/cap.sh --timeout 1800 16G`:

```text
TOTAL=279 RC0=279 EMITTED=279 MATCHES_FROZEN=279 DIFFS=0 FAILED=0
cap.sh: preflight memory available_gb=82 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=969106 rc=0 sampled_group_peak_rss_kb=196064 max_process_vmhwm_kb=187212 elapsed_s=71.780
```

All 279 answer sha256 digests equal `research/receipts/t11_138_regression_corpus_and_profile_measurements/results_frozen_898.tsv` (per-row table `gate_279_v2.tsv`). No accepted answer byte changed. As disclosed in §0.4, no fresh 112-row kernel replay was run; those frozen answer bytes are the same bytes freshly kernel-checked in `t11_138_279_regression_kernel_and_13_unsupported.md`.

Release build and refreeze:

```text
Finished `release` profile [optimized] target(s) in 6m 24s
cap.sh: group=979164 rc=0 sampled_group_peak_rss_kb=10773040 max_process_vmhwm_kb=10805940 elapsed_s=384.356
freeze_sealed_engine: wrote .../frozen1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
freeze_sealed_engine: wrote .../frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
BYTE_IDENTICAL
```

New identities (`new_engine_identity.txt`):

```text
84842fda706213f698930bfda704700768098317071b24fcece4ed8827a4b685  research/sealed/frozen.json
2f46e532867980076f907ca357d4ae230c8fbdd16fbe3bb44eee1404d25c37eb  target/release/emit
493b52625f7ae3d4fc1a42532c0ce3bf417bd26d187d951a3566ce6ef5f78b3f  target/release/emit_x86
3854d6a4d65b5d62a1a0226c72fac71331d3a6f68b0d41b9435433f582c6d765  tools/bridge_fwd_mont.ml
056fb452803b46c35acf1d9a614a21d39f051e2ad8c230e8b246739216081a0e  src/tools/emit.rs
```

`frozen_artifact store` and `verify` both succeeded (artifacts stored under `research/sealed/artifacts/sha256/`):

```text
store: emit digest=2f46e532... uncompressed=9427672 stored=3029764 path=research/sealed/artifacts/sha256/2f46e532....xz
store: emit_x86 digest=493b5262... uncompressed=9568656 stored=3056524 path=research/sealed/artifacts/sha256/493b5262....xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

## 6. `x86.bignum_cmul_p256` retry with state saved before the cap

Emitted state saved before the kernel run (`cmul_p256_emitted.tactic`, 417,615 B, sha256 `402362d8f94e9de5b651ee9cfad0ee97c98863849a4b3814a59090ba6886fd2a`, byte-identical to the prior emission); capture under 16G, timeout 600 s, outer 900 s:

```text
ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod-x86 limbs=4 last=41
wrote .../emitted.tactic mode=answer task=x86.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT entry=0 last=41 ... bytes=417615
emitted tactic: ... bytes=417615 sha256=402362d8f94e9de5b651ee9cfad0ee97c98863849a4b3814a59090ba6886fd2a
=== capture exit rc=134 ===
CAPTURE_OUTCOME={"outcome":"ProcessFailed",...,"reason":"capture exited 134"}
EMITTED_SUBGOALS=unknown reason=the capture process failed (ProcessFailed)
cap.sh: group=1009141 rc=22 sampled_group_peak_rss_kb=16532904 max_process_vmhwm_kb=16493004 elapsed_s=381.867
```

Recorded **`capped_at_16G`** (no verdict, not retried at a higher cap); the emitted tactic and kernel console (`cmul_p256_emitted.console`, 788,921 B) are preserved in the measurements directory as the saved state. The inner cgroup line: `cap.sh: group=1010102 rc=134 sampled_group_peak_rss_kb=16493004 max_process_vmhwm_kb=16493004 elapsed_s=372.565`.

## 7. Phase 3 — AMONTSQR sanctioned admission status (blocker)

`re_adjudicate` on the two kernel-checked AMONTSQR rows (they remain `unsupported` in the official ledger) verbatim (`amontsqr_admission.out`):

```text
=== arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT
  refuse arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT: not-official-accepted
=== x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT
  refuse x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT: not-official-accepted
=== summary
refused  arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT not-official-accepted
refused  x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT not-official-accepted
this_run 2
index processed 2 admitted 0 refused 2
cap.sh: group=1042954 rc=1 sampled_group_peak_rss_kb=2052 max_process_vmhwm_kb=2052 elapsed_s=0.065
```

No sanctioned writer in this tree flips `research/axis-a/coverage.csv` from `unsupported` to `official_accepted`; the native pending-repair guard explicitly refuses raw mutation of `coverage.csv`/ledger paths, and `re_adjudicate` requires the row to already be `official_accepted`. The official evaluator + dependency-closed replay admission cycle is outside this subagent's authority. **Exact blocker: sanctioned ledger admission requires an authorized ledger status change and the official-evaluator/dependency-closed-replay admission cycle; no sanctioned writer is available to a subagent and hand-editing is forbidden.** Coverage remains **279/898**; ledgers unchanged (`coverage.csv` `200b4406…`, `coverage-summary.json` `f09628d9…`).

## 8. Tests, selftest and queue/index checks (verbatim)

Targeted Rust tests (`rust_tests.out`):

```text
running 6 tests (t11_134_14_branch_explain) test result: ok. 6 passed; 0 failed
running 5 tests (t11_138_conflict_generalisation) test result: ok. 5 passed; 0 failed
running 2 tests (t11_138_mask_semantics) test result: ok. 2 passed; 0 failed
running 5 tests (t11_138_paired_carry_inference) test result: ok. 5 passed; 0 failed
running 3 tests (t11_138_private_x86_fixtures) test result: ok. 3 passed; 0 failed
cap.sh: group=1043098 rc=0 sampled_group_peak_rss_kb=304860 max_process_vmhwm_kb=267000 elapsed_s=115.811
```

Selected individual mask test lines: `t11_138_mask_inference_has_no_name_or_literal_special_cases ... ok`, `t11_138_mask_semantics_closes_p256_dump_state ... ok`.

Bridge selftest: 440 checks, 0 failures (§1). Queue/index checks after TODO update:

```text
todo_index: wrote research/todo-index.json (2155507 B) and research/todo-index.md (1291661 B); total=3659 open=2073 done=1586 active=118 open_backlog=1955 archive=1586
todo_lint: OK TODO.md=99953 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_index: OK
```

## 9. Changed / added files (working tree; not committed, not pushed)

- `M tools/bridge_fwd_mont.ml` — general meaning-based mask inference, env-gated debug, `FWD_VAL_WORD_MASK`/`FWD_INT_SMALL2_CASES`.
- `M src/tools/branch_explain.rs`, `M src/bin/branch_elim.rs` — offline `mask`/`mask_semantics` mirror and CLI mode.
- `M tests/bridge_fwd_cert_selftest_driver.ml`, `M tests/bridge_fwd_cert_selftest.sh` — mask-semantics selftest checks/symbols.
- `A tests/t11_138_mask_semantics.rs` — 2 tests (dump close + no name/literal special cases).
- `M research/sealed/frozen.json`, `A research/sealed/artifacts/sha256/2f46e532….xz`, `A research/sealed/artifacts/sha256/493b5262….xz` — refreeze and stored release artifacts.
- `A research/receipts/t11_138_mask_semantics_p256.md`, `A research/receipts/t11_138_mask_semantics_p256_measurements/` — this receipt and measurements.
- `M TODO.md`, `M research/todo-index.json`, `M research/todo-index.md` — T11.139.10 progress/index; `M README.md`, `M CHANGELOG.md` — status notes.
- Pre-existing untracked files not touched: `Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` (>8 MB, not committed).

## 10. Blockers / honest limits

- `x86.bignum_tomont_p256` kernel-closes its emitted tactic but remains an unsupported row (no expected statement/artifact binding, no `CheckedVerdict`/admission; coverage stays 279/898).
- `tomont_p384` live run hit the 3000 s inner timeout at 134 branches / 88 completions; no verdict. A longer or mask-pairs-off run may be needed; no infeasibility is claimed.
- `x86.bignum_cmul_p256` remains `capped_at_16G` (state saved; no verdict; cap not raised).
- AMONTSQR admission is blocked by the sanctioned admission gate (`not-official-accepted`) and absence of a sanctioned ledger writer; no manual coverage edit.
- Fresh 112-row kernel replay of the 279 gate was not re-run; the emitted answer bytes are 279/279 byte-identical to the frozen bytes checked in the prior receipt.
- No sealed target was probed or spent; the new engine preregistration remains `awaiting_owner_authorization`; held-out `x86.bignum_tomont_p384_alt` untouched.
