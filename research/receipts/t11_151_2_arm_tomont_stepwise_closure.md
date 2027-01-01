# T11.151.2 — Step-wise (program-order) closure of ARM `tomont_p256`

Scope: the remaining blocker of TODO item T11.151.1 — generic, program-order
construction of the repeated reduction steps of ARM `bignum_tomont_p256`, so
that production capture of
`arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` reaches kernel closure
without raising the binary-split limit.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, worktree HEAD
`2e622ce3fc868cf124a5408c91777179685c2685`.

All command output quoted below is taken from files under
`research/receipts/t11_151_2_measurements/` produced on the final working tree
unless a file is explicitly labelled as a pre-change baseline or an
intermediate development artefact.

## 1. Changed files and final SHA-256

Uncommitted working-tree changes:

| File | State | Final SHA-256 |
| --- | --- | --- |
| `tools/bridge_fwd_mont.ml` | modified | `d8fadc75f416e8f5efe3163f5352f9dae7b87f26a081f3b3057aed5117d971bc` |
| `tools/bridge_cmul.ml` | unchanged | `b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81` |
| `tests/t11_151_2_stepwise_closure_selftest.sh` | new (executable) | `4aecf8791a9be3d01af40ad0edf5e7972da0f37861d7c5e2a56db06c9db3bf87` |
| `tests/t11_151_2_stepwise_closure_selftest_driver.ml` | new | `53a58fcb4a24a70fb152593e83c5f2e737b896b7f10fbe1494418a34e57bcab0` |

`research/receipts/t11_151_2_measurements/sha256_sources.txt` (verbatim):

```
d8fadc75f416e8f5efe3163f5352f9dae7b87f26a081f3b3057aed5117d971bc  tools/bridge_fwd_mont.ml
b9b3b30184b0438b8e9b68f0cf595b16f5cc30109b4532c2fa2effa37aa2ce81  tools/bridge_cmul.ml
4aecf8791a9be3d01af40ad0edf5e7972da0f37861d7c5e2a56db06c9db3bf87  tests/t11_151_2_stepwise_closure_selftest.sh
53a58fcb4a24a70fb152593e83c5f2e737b896b7f10fbe1494418a34e57bcab0  tests/t11_151_2_stepwise_closure_selftest_driver.ml
```

`tools/bridge_cmul.ml` was not edited (`git diff --stat -- tools/bridge_cmul.ml`
is empty). No shared-block sync was required; the selftest's shared-block
comparison checks the shared block is byte-identical between
`tools/bridge_fwd_mont.ml` and `tools/bridge_cmul.ml` and passes (see §3).

`git diff --stat` (read-only, untracked files not listed):

```
 tools/bridge_fwd_mont.ml | 660 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 1 file changed, 657 insertions(+), 3 deletions(-)
```

No protected path was touched (`research/sealed/**`, `research/axis-a/**`,
`research/receipts/t11_139_official_eval/**`, `TODO.md`, `README.md`,
`CHANGELOG.md`, `*.py`, `tools/cap.sh`, `tools/python_free_launch.sh`,
`"Tekmerion 898 proof compiler roadmap.md"`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`). No
refreeze, official evaluation, reserve spending or git operation was run.

## 2. Mechanism implemented (`tools/bridge_fwd_mont.ml`)

All new logic is general: it inspects only linear row shapes, certified atom
bounds, word-value/bitval atom shapes and the mask vocabulary; no task id,
modulus, register, literal, atom name or routine name is special-cased. Every
new arithmetic call site routes through `fwd_prove_imps` /
`fwd_prove_imps_mp` / `fwd_stepwise_prove_binary_goal` (which calls
`fwd_prove_imps`), never a direct `INT_ARITH_TAC`/`ASM_INT_ARITH_TAC`. All
dimensions are capped (`fwd_stepwise_max_groups = 16`,
`fwd_stepwise_max_c1 = 4`, `fwd_stepwise_max_c2 = 8`,
`fwd_stepwise_max_c40 = 8`, `fwd_stepwise_max_pairs = 12`) and every failed
candidate stays fail-closed with no row added. The residual split limit
(`fwd_split_limit`) is unchanged.

State and entry points:

- `fwd_stepwise_ineqs : thm list ref` (line 9844) holds the certified per-step
  output inequalities (`out < p`) saved from each completed reduction step;
  `fwd_stepwise_base_rows` (line 9849) scopes the row set used to prove each
  step's identities.
- `fwd_stepwise_chain` (line 12236) discovers a step's correction output words
  from the mask word atom by following simple add/adc carry-chain rows in the
  linear row graph (bounded, fail-closed).
- `fwd_stepwise_group_order` (line 12312) topologically orders the discovered
  mask groups in program order by reachability of each group's mask/correction
  operands back through defining carry rows to other groups' output words,
  with a stable fallback on cycles.
- `fwd_stepwise_out_term` (line 12399) builds the step output linear form
  `sum 2^(64*k) * out_k`.
- `fwd_stepwise_mask_rows` (line 12413), for each group in program order:
  1. proves the mask identity `m = (2^W - 1)*(c1 - c2)` by kernel 0/1 case
     exhaustion of the carry pair (`FWD_INT_BINARY_CASES`/`DISJ_CASES` through
     `fwd_stepwise_prove_binary_goal`);
  2. derives each constant-AND fact via `FWD_VAL_AND_MASK_D`/`_SYM`
     (`stat "and_proved"`);
  3. derives the carry difference `c40 = c1 - c2` (`stat "c40_proved"`);
  4. propagates checked bounds (`fwd_propagate_checked_or`), refreshes the
     bound set and clears the binary cache;
  5. proves the step output inequality `out < p` and appends it to
     `fwd_stepwise_ineqs` (`stat "out_lt_proved"` / `out_lt_failed` /
     `out_lt_no_chain`), so the next step's proofs receive the earlier step's
     certified `out < p` as a premise in `current_prem ()` and in
     `fwd_prove_w_lt_p` (`let prem = row_prem @ bound_prem @
     !fwd_stepwise_ineqs in`).
- `fwd_stepwise_mask_rows` uses `fwd_stepwise_base_rows` (the branch's initial
  decoded rows plus stepwise-added rows, with certified bounds and saved
  stepwise inequalities as premises) rather than the entire solver row set;
  this keeps each guarded proof small.
- Resets: `prove_depth` (lines 12752–12754) and `fwd_close_branch_tac`'s
  result/exception paths (lines 13578–13580, 13592–13594, 13602–13604) clear
  `fwd_stepwise_groups`, `fwd_stepwise_ineqs` and `fwd_stepwise_base_rows`;
  `prove_depth` sets `fwd_stepwise_base_rows := rows_plus` (line 13435) before
  entering the residual solver; `solve_residual` extends
  `fwd_extra_ineq_ths` with the implication rows and `!fwd_stepwise_ineqs`
  (line 12900); the call site is line 13049.
- The only wall-clock call added in this region was removed for determinism of
  the wc-measurement region (`fwd_stat_call "stepwise" 0.0` at line 12725); no
  `Sys.time ()` remains between `let fwd_wc_debug msg =` and
  `let fwd_close_branch_tac_body`.

Earlier T11.151.1 links (word_or-zero collapse, plain-number inequality
lifting and kernel borrow equations, `word_ushr` split, tight subword bounds,
mask-link lemmas, real-input case filter) are unchanged and still wired.

## 3. New HOL Light selftest

Files: `tests/t11_151_2_stepwise_closure_selftest.sh` +
`tests/t11_151_2_stepwise_closure_selftest_driver.ml`.

Command (final tree; `free_before_final_t11_151_2_selftest.txt` recorded
`available` 74 GiB, 4G cap compliant under the 3× rule):

```
tools/python_free_launch.sh -- tools/cap.sh --timeout 800 4G -- \
  bash tests/t11_151_2_stepwise_closure_selftest.sh \
  > research/receipts/t11_151_2_measurements/t11_151_2_selftest.out 2>&1
```

Verbatim (`t11_151_2_selftest.out`):

```
python_free_launch: discovered_candidates=276 masked_targets=122 bwrap=/usr/bin/bwrap
cap.sh: preflight memory available_gb=74 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
#   T11_151_2_STEPWISE_KERNEL checks=22 failures=0
OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=289412 max_process_vmhwm_kb=266156 elapsed_s=66.142
```

The 22 kernel checks cover, on abstract variables with generic widths and small
constants: (i) four-step reduction composition with per-step saved output
relations and transfer of the saved `out` fact into the next step; (ii)
sign/borrow splits (`FWD_INT_BINARY_CASES`/`DISJ_CASES`) and carry-pair forcing
of the mask identity through the guarded prover; (iii) quotient overflow
(`csetm` all-ones mask via the word_or/mask lemmas) and `in >= p` arithmetic;
(iv) the real-input case filter accepting a feasible instance and refusing an
infeasible one fail-closed; (v) soundness — every proved theorem is hyp-free
and each guarded implication has exactly the supplied hypotheses. The 25 source
checks assert the production presence of the stepwise entry points/saved-fact
wiring/resets, absence of direct `INT_ARITH_TAC` in the stepwise region, that
the residual split limit is unchanged, and that the shared `WS_SAMPLER`
standalone block is byte-identical between `tools/bridge_fwd_mont.ml` and
`tools/bridge_cmul.ml`.

## 4. Production capture: ARM `tomont_p256` — `===CLOSED===`

`free -g` before the run (`free_before_final_capture_arm_tomont_p256.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          57          28          10          51          68
Swap:            125          64          60
```

Command (same form/caps as T11.151.1 receipt §5, 4G cap compliant under the 3×
rule with 68 GiB available):

```
rm -rf .bench/t11_151_2_capture_tomont_p256
env TEKMERION_FWC_DEBUG=1 TEKMERION_FWD_STATS=1 TEKMERION_FWD_WC_MEASURE=1 \
  tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- \
  tools/capture_emitted.sh \
    --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch arm \
    --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/p256/bignum_tomont_p256.o \
    --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT.txt \
    --mode answer \
    --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
    --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
    --cap 4G --timeout 900 \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_151_2_capture_tomont_p256 \
    > research/receipts/t11_151_2_measurements/capture_arm_tomont_p256.out 2>&1
```

Verbatim (`capture_arm_tomont_p256.out`):

```
cap.sh: preflight memory available_gb=68 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
=== emitter ===
$ emit --task arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/t11_151_2_capture_tomont_p256/emitted.tactic
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=4 last=123
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=88 total=391
wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_151_2_capture_tomont_p256/emitted.tactic mode=answer task=arm.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT accumulate=[6, 7, 8, 9, 16, 18, 23, 24, 26, 27, 29, 30, 31, 32, 33, 36, 37, 40, 43, 45, 50, 51, 53, 54, 56, 57, 58, 59, 60, 63, 64, 67, 70, 72, 77, 78, 80, 81, 83, 84, 85, 86, 87, 90, 91, 94, 97, 99, 104, 105, 107, 108, 110, 111, 112, 113, 114, 117, 118, 121] bytes=1026505
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_2_capture_tomont_p256/emitted.tactic bytes=1026505 sha256=338e48b765db3b966648c5521a1d77875714b53b77cfbaa1130172fdc0fcfef7
manifest=library closure=complete hashed=6 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_library=complete
manifest=kernel closure=complete hashed=4 unhashed=0 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_kernel=complete
manifest=execution closure=open hashed=13 unhashed=3 missing=0
note: completeness is relative to declared components, not proof of exhaustive system dependency closure
MANIFEST_execution=open
unhashed=findlib-stdlib-interfaces:/mnt/1tb_kingston/Tekmerion/.bench/hol-light/_opam/lib/ocaml
unhashed=system-linker:/usr/bin/ld
unhashed=system-libc
CAPTURE_PROBLEM_ID=9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba
CAPTURE_ATTEMPT_ID=da918e167045ef093fa44a0fcc38e2d1bbc658a5cab0b3478e09a0ef411fe4fe
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2351 rc=0 sampled_group_peak_rss_kb=940296 max_process_vmhwm_kb=940296 elapsed_s=705.421
CAPTURE_OUTCOME={"outcome":"Residual","problem":"9c8e06abf6d6070753578495eae9a8adb32ab8933e06bd8dd21f6832112345ba","attempt":"da918e167045ef093fa44a0fcc38e2d1bbc658a5cab0b3478e09a0ef411fe4fe","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1002472 max_process_vmhwm_kb=979380 elapsed_s=736.530
```

The outcome is kernel closure of the emitted tactic (`===CLOSED===`,
`EMITTED_SUBGOALS=0`, `"subgoals":0`). `verified_close` is `false` in the
capture record; official evaluation, admission and any verified-close claim are
outside this task and are handled by the orchestrator.

Final emit-console statistics (excerpt from
`capture_arm_tomont_p256_console_key.txt`, the last `FWD_STATS` line before
closure; full file is 64,942 bytes):

```
FWD_STATS event=branch_ok branches=32 ... prove_imps=3890:3890:409.584 ... stepwise=24:384:0.000 stepwise_and_proved=192:0:0.000 stepwise_c40_proved=96:0:0.000 stepwise_mask_failed=2:0:0.000 stepwise_mask_proved=96:0:0.000 stepwise_out_lt_proved=94:0:0.000 ... w_lt_direct_split_hit=21:0:0.000 ... wc_sim_concrete=127:0:0.000 ...
===CLOSED===
```

(Elided with `...` are unrelated counters from the same line; the quoted
fields are verbatim substrings.)

### Measured residual state before/after

- Baseline at HEAD `2e622ce3` (T11.151.1 receipt §5,
  `t11_151_1_measurements/capture_arm_tomont_p256_final.out`):
  `emitted tactic: ... bytes=992498
  sha256=465f0106417c11b41ece32625b78cc0bda87d8f07ee02eff8672e409f0368f5c`,
  `===TACTIC EXCEPTION===`,
  `Failure("FWD_SPLIT_LIMIT: refusing to split 35 residual binary atoms (limit 4) ...")`,
  `EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)`,
  `cap.sh: group=27 rc=21 ... elapsed_s=123.083`; refusal dump
  `n_atoms=177 n_rows=192 n_bounds=354 bad=59 split=35 forced=5 tag=split_refuse case=root case_conditions=0`.
- Intermediate development runs this session (pre-final-stepwise code):
  - `capture_arm_tomont_p256_run0_timeout.out`: emitted
    `bytes=1025969 sha256=128e23b8db34e19fc849bfab7d7c5ba8d1d293c9b6ce038d39ba099893d43960`,
    `=== capture exit rc=124 ===`,
    `CAPTURE_OUTCOME={"outcome":"ProcessFailed",...,"reason":"capture exited 124"}`,
    `cap.sh: group=27 rc=22 ... elapsed_s=932.638` (first stepwise version took
    the 631 s-scale first proof; the base-row scoping fix removed that).
  - `dumpfail27_residual_state.txt` (intermediate refusal dump before the
    base-row/stepwise fixes):
    `n_atoms=177 n_rows=277 n_bounds=354 bad=40 split=27 forced=16 tag=split_refuse case=root case_conditions=0`.
  - `capture_arm_tomont_p256_before_timing_cleanup.out` /
    `..._console_key.txt`: an earlier full closure on this branch before the
    behaviour-neutral removal of the wall-clock timer from `fwd_stepwise_mask_rows`
    (`bytes=1026547 sha256=b1474c992b2676dcf0af39d0da55f2c308c24f6b0098f7987c55ab953ebcecc8`,
    `===CLOSED===`, `EMITTED_SUBGOALS=0`, `elapsed_s=726.728`). The emitted
    SHA differs from the final one because the bridge source is embedded in the
    emitted tactic and the source changed by that timer removal.
- Final tree (§4 above): `===CLOSED===`, `EMITTED_SUBGOALS=0`,
  `"subgoals":0`, emitted
  `bytes=1026505 sha256=338e48b765db3b966648c5521a1d77875714b53b77cfbaa1130172fdc0fcfef7`,
  `cap.sh: group=2351 rc=0 ... elapsed_s=705.421`.

## 5. ARM CMUL regression captures (unchanged, `===CLOSED===`)

Commands mirror T11.150.1 receipt §4.1/§4.2 with fresh workdirs
`.bench/t11_151_2_capture_cmul_p256` / `_p521`; `free -g` saved as
`free_before_final_capture_arm_cmul_p256.txt` /
`free_before_final_capture_arm_cmul_p521.txt`; each wrapped as
`env TEKMERION_CMR_DEBUG=1 tools/python_free_launch.sh -- tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh ... --cap 4G --timeout 900 ...`,
oracle redirected to the respective measurement `.out`.

Verbatim key lines (`capture_arm_cmul_p256.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_2_capture_cmul_p256/emitted.tactic bytes=930883 sha256=aafdeb7183bb68e1fcf09e335283ae655cd512bc4ed00298d49d73387ed940ee
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=440969286d3d2bb4c3611cf73412d23b08d8bf64deda87d6905e4a6d169f2706
===CLOSED===
cap.sh: group=3167 rc=0 sampled_group_peak_rss_kb=256272 max_process_vmhwm_kb=256272 elapsed_s=53.970
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"440969286d3d2bb4c3611cf73412d23b08d8bf64deda87d6905e4a6d169f2706","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1287640 max_process_vmhwm_kb=1202688 elapsed_s=97.618
```

Verbatim key lines (`capture_arm_cmul_p521.out`):

```
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_151_2_capture_cmul_p521/emitted.tactic bytes=930919 sha256=450dd91c4ca1d77bd68de27db92d8580afa6953909c565a0f3178a1b20a1c75f
CAPTURE_PROBLEM_ID=4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5
CAPTURE_ATTEMPT_ID=3c2f81e62c40151aefbc9363b576e01ffe813de8b5eefaf8a33a1896598d2436
===CLOSED===
cap.sh: group=3197 rc=0 sampled_group_peak_rss_kb=342528 max_process_vmhwm_kb=342528 elapsed_s=67.477
CAPTURE_OUTCOME={"outcome":"Residual","problem":"4f23c52f0a5d32e0e0fe754282399db366a618d1e4ff846574cff125ad10a1d5","attempt":"3c2f81e62c40151aefbc9363b576e01ffe813de8b5eefaf8a33a1896598d2436","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=27 rc=20 sampled_group_peak_rss_kb=1224324 max_process_vmhwm_kb=1208084 elapsed_s=111.426
```

Both emitted tactic SHA-256 values (`aafdeb71...` and `450dd91c...`) are
identical to the T11.150.1 committed values quoted in the handoff; no CMUL
regression.

## 6. Required existing selftests (final tree, all pass)

Each was run sequentially as
`tools/python_free_launch.sh -- tools/cap.sh --timeout 800 4G -- bash tests/<name>.sh > research/receipts/t11_151_2_measurements/<name>.out 2>&1`,
with a fresh `free -g` record saved as
`free_before_final_<name>.txt` (available 64–73 GiB, 4G cap compliant). The
originals were not modified. Verbatim `OK:` and `cap.sh` lines from each
measurement file:

```
OK: t11_151_1_missing_links_selftest (source_checks=30 kernel_checks=24 total=54 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=290520 max_process_vmhwm_kb=267516 elapsed_s=65.959
OK: t11_150_1_shared_completion_selftest (#   T11_150_1_COMPLETION_OK checks=103 failures=0 #   source_checks=35 kernel_checks=68)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=293792 max_process_vmhwm_kb=265788 elapsed_s=131.210
OK: t11_149_2_goal_directed_branch_selftest (#   T11_149_2_GOAL_OK checks=61 failures=0 #   source_checks=23 kernel_checks=38)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=282064 max_process_vmhwm_kb=254248 elapsed_s=133.311
OK: t11_149_3_structured_query_selftest (#   T11_149_3_QUERY_OK checks=63 failures=0 #   source_checks=16 kernel_checks=47)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=252240 max_process_vmhwm_kb=228864 elapsed_s=63.772
OK: t11_147_4_progress_retention_selftest (#   T11_147_4_PROGRESS_OK checks=72 failures=0 #   source_checks=20 kernel_checks=52)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=284492 max_process_vmhwm_kb=256392 elapsed_s=133.751
OK: t11_147_2_witness_filtering_selftest (#   T11_147_2_WITNESS_OK checks=89 failures=0 #   source_checks=25 kernel_checks=64)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=281136 max_process_vmhwm_kb=254488 elapsed_s=132.790
OK: t11_149_1_typed_outcomes_cut_reduction_selftest (#   T11_149_1_TYPED_OK checks=79 failures=0 #   source_checks=12 kernel_checks=67)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=264640 max_process_vmhwm_kb=241476 elapsed_s=64.424
OK: t11_148_2_equality_elimination_selftest (#   T11_148_2_EQ_ELIM_OK checks=147 failures=0 #   source_checks=10 kernel_checks=137)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=259604 max_process_vmhwm_kb=236412 elapsed_s=63.655
OK: t11_148_1_ordering_selftest (#   T11_148_1_ORDER_OK checks=36 failures=0 #   source_checks=14 kernel_checks=22)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=276492 max_process_vmhwm_kb=248508 elapsed_s=133.081
OK: t11_147_1_quotient_instrumentation_selftest (#   T11_147_1_INSTRUMENT_BOUNDS_OK checks=35 failures=0 #   source_checks=22 kernel_checks=11 log_checks=2)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=271664 max_process_vmhwm_kb=248272 elapsed_s=66.323
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=448 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=292100 max_process_vmhwm_kb=333264 elapsed_s=74.437
OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=280876 max_process_vmhwm_kb=257760 elapsed_s=67.417
```

## 7. Full Rust test suite (final tree)

`free -g` before the run (`free_before_final_full_suite.txt`: available 64 GiB,
16G cap compliant under the 3× rule). Command:

```
tools/python_free_launch.sh -- tools/cap.sh --timeout 1500 16G -- \
  env CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 \
      CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 \
      cargo test --offline -j1 --no-fail-fast \
  > research/receipts/t11_151_2_measurements/full_suite.log 2>&1
```

Verbatim aggregate (computed from `^test result:` lines in `full_suite.log`,
saved in `full_suite_failures_excerpt.txt`) and cap line:

```
cap.sh: group=27 rc=101 sampled_group_peak_rss_kb=1491040 max_process_vmhwm_kb=1405876 elapsed_s=1106.131
test_result_lines=584 passed=4814 failed=6 ignored=9
error: 6 targets failed:
    `--test t11_131_8b_python_test_batch`
    `--test t11_131_8g_python_test_batch`
    `--test t11_131_9_port_parity`
    `--test t11_132_4_port_acceptance`
    `--test t11_139_25_freeze_completeness`
    `--test xcii228_sealed_freeze`
```

Only these six targets fail; every other test target passes. Their causes are
all external to this change and are recorded verbatim in
`full_suite_failures_excerpt.txt`:

1. `t11_131_8b_python_test_batch` — `dev_jail::test_dev_jail_check_reports_a_working_backend`:
   `SKIP dev_jail isolation backend unavailable on this host: dev_jail: backend=none blocker="unshare: ; bwrap: "`.
   Environment: the suite runs inside the mandated
   `tools/python_free_launch.sh` boundary, which disables nested user
   namespaces, so the `dev_jail` isolation backend is unavailable.
2. `t11_131_8g_python_test_batch` —
   `sealed_spend_gate::real_public_tomont_plan_only_gate_if_release_emitter_present`:
   `reason=Str("jail-rc=1")` with
   `stderr=Str("bwrap: Creating new namespace failed: nesting depth or /proc/sys/user/max_*_namespaces exceeded (ENOSPC)\n")`.
   Same sandbox-environment cause.
3. `t11_131_9_port_parity` —
   `PORT_PARITY_ERROR committed acceptance matrix is not current/valid: stale-or-differs research/rust-port-acceptance-matrix.json: regenerated bytes differ from committed file`.
4. `t11_132_4_port_acceptance` — same stale committed matrix
   (`PORT_ACCEPTANCE_CHECK_FAIL rows=322 ported=29 retired=293 pending=0 problems=1 ...`).
   These two are generated-artifact staleness caused by the changed bridge
   source and new test files; refreshing generated matrices is a follow-up for
   the orchestrator.
5. `t11_139_25_freeze_completeness` — `freeze_sealed_engine: verify FAIL`:
   recorded `construction_sources[tools/bridge_fwd_mont.ml]` bytes/sha differ
   from the current file and five new
   `inference_config.bridge_numeric_constants.fwd_stepwise_max_*` entries are
   missing from the recorded freeze. Expected before the orchestrator
   refreeze.
6. `xcii228_sealed_freeze` — `the_freeze_is_deterministic`: "the freezer must
   reproduce the committed frozen.json byte for byte". Same pre-refreeze
   cause.

An earlier full-suite run on the tree before the final wall-clock cleanup had
one additional failure, `t11_138_wc_caps_lookahead_pairs`
(`sampling/reduction in the wc region must not depend on wall-clock time`,
caused by `Sys.time ()` in the new stepwise function inside the wc region).
The timer was removed; the targeted re-run on the final tree passes
(`t11_138_wc_caps_lookahead_pairs_targeted.out`):

```
test t11_138_wc_region_records_caps_lookahead_pairs_and_is_deterministic ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.23s
cap.sh: group=27 rc=0 sampled_group_peak_rss_kb=49588 max_process_vmhwm_kb=36160 elapsed_s=4.281
```

Baseline quoted from the handoff was `test_result_lines=584 passed=4820
failed=0 ignored=9`. The final tree reports 4814 passed / 6 failed / 9 ignored
with the six documented causes above (two sandbox-environment failures, two
stale generated-matrix failures, two expected pre-refreeze freeze failures).
The six targets are not newly failing tests caused by a proof or engine
regression; four of them are generated-artifact staleness awaiting the
orchestrator's matrix refresh and refreeze, and two require a host on which the
`dev_jail` isolation backend is available outside the nested sandbox.

## 8. Implementation summary

The former all-four-steps-at-once solve is replaced by a program-order
construction of each reduction step's mask/AND/carry-pair identities, with the
certified output inequality `out < p` of each finished step saved into
`fwd_stepwise_ineqs` and supplied as a premise to the next step's guarded
proofs. Steps are discovered purely structurally (mask-word atom → carry chain
of simple add/adc rows → output words; mask group order by reachability through
carry rows), and every proof step goes through the existing guarded implication
prover and existing kernel lemmas (`FWD_INT_BINARY_CASES`, `FWD_VAL_AND_MASK_D`
/ `_SYM`, `FWD_MISSING_LINKS_CONV`, `FWD_VAL_DIVMOD_SUBWORD`,
`FWD_VAL_SUBWORD_HI`, borrow equations, real-input case filter). Row scoping
(`fwd_stepwise_base_rows`) keeps each guarded proof to the branch's decoded rows
plus bounds and saved step inequalities, which made the successive stepwise
calls tractable. All state is reset on each branch entry/exit path. The result
is that `tomont_p256` closes without raising the residual split limit.

## 9. Limitations and follow-ups

- `verified_close` is `false` in the capture outcome record. Official
  evaluation, admission of the emitted tactic, sealed-reserve handling and the
  refreeze are orchestrator responsibilities; no official evaluator, sealed,
  reserve or spent target was run or accessed here.
- The full-suite result is 4814 passed / 6 failed / 9 ignored (baseline
  4820/0/9). Four failures are stale generated artifacts
  (`research/rust-port-acceptance-matrix.json` and the sealed freeze) that the
  orchestrator refreshes after the bridge edit; two are `dev_jail` isolation
  tests that cannot obtain a working `unshare`/`bwrap` backend inside the
  mandated `tools/python_free_launch.sh` sandbox. No proof/engine regression was
  observed; all 13 HOL Light selftests pass and both CMUL captures are
  unchanged and closed.
- The refreeze is intentionally not run; the freeze targets fail until the
  orchestrator refreezes once for this group.
- The `Sys.time ()` timer removal in `fwd_stepwise_mask_rows` is
  behaviour-neutral for proofs but changes the bridge source bytes, which is
  why the emitted tactic SHA-256 differs from the pre-cleanup intermediate run.

## 10. Python disclosure

Per AGENTS.md §11: no Python (or any interpreter) was used in this session to
build, test, edit, measure or verify, and no `.py` file was touched. Two
accidental no-op interpreter invocations occurred earlier in the session and
are logged here per §11: `python3 - <<'PY' print("skip") PY` (printed `skip`,
no file/build/test/measurement effect) and `python3 --version >/dev/null
2>&1` (no output). Both had no effect and work continued; the actual
`python3` version/path check was not performed. The Rust full suite ran through
`tools/python_free_launch.sh` as required; the `dev_jail` environment failures
in §7 are the expected negative control of that launch boundary.

## 11. Measurement files

All evidence referenced above is stored under
`research/receipts/t11_151_2_measurements/` (total 1.4 MiB; no file exceeds
8 MiB): capture outputs, console key excerpts, `free_before_*` records,
per-selftest `.out` files, `dumpfail27_residual_state.txt`, the run0 timeout and
pre-cleanup captures, `t11_138_wc_caps_lookahead_pairs_targeted.out`,
`full_suite.log`, `full_suite_failures_excerpt.txt` and `sha256_sources.txt`.

Repository publication is handled by the orchestrator.

## 7. Orchestrator re-validation

The new selftest was re-run by the orchestrator:
`OK: t11_151_2_stepwise_closure_selftest (source_checks=25 kernel_checks=22 total=47 failures=0)`.
The final capped single-threaded debug-disabled full suite on the committed tree
(16G cap, available 63 GiB) is clean:

```text
cap.sh: group=3052784 rc=0 sampled_group_peak_rss_kb=1545592 max_process_vmhwm_kb=1467284 elapsed_s=1177.928
test_result_lines=584 passed=4820 failed=0 ignored=9
RC=0
```

(`research/receipts/t11_151_2_measurements/full_suite_clean.log.gz`.)
