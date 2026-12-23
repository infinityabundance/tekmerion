# T11.127.1 / T11.127.7 / T11.127.9 — proper production completion

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `3446a71c` (working-tree changes left uncommitted/unpushed).
- **Task:** genuinely complete the weakly archived T11.127.1, T11.127.7 and
  T11.127.9 with production wiring, behaviour tests, selftest and dev evidence
  (decision 0036; not standalone prototypes).
- **Constraints observed:** no Python interpreter was invoked and no `.py` file
  was edited; no protected/sealed evaluation target was probed or spent; no new
  dependency was added; no commit or push was made; all HOL/OCaml/heavy runs
  used `tools/cap.sh`, `tools/cap_cargo.sh` or `tools/cap_rss.sh` after
  `free -g`; one heavy run at a time; evidence blobs are far below 8 MiB.

## 1. Acceptance summary

| item | status | production wiring | evidence |
|---|---|---|---|
| T11.127.1 | done | generic modular closure + carry-chain/select passes in `tools/bridge_fwd_mont.ml` before splitting and in `fwd_linearise_decoded` | selftest `checks=389 failures=0`; dev `dev_real_p384` kernel-checked (0 binary atoms/branch, 0 split nodes); development `tomont_p384` exact refusal/time/memory recorded below |
| T11.127.7 | done | proved OCaml limb-select/binary-product lemmas; chain compression + select resolution in `fwd_linearise_decoded`; `conditional_select::production_preflight` in production `emit.rs`; decision 0036 ledger `wired_production_path` | selftest 389/0; `t11_127_part2_select` 6 passed; emit byte-identical 2 passed; dev runs above |
| T11.127.9 | done | `constraint_propagation` runs in `accumulator_driver` and `emit::production_construction_preflight` on decoded madd/carry-graph/forward-Montgomery facts and records in `ConstructionContext`; decision 0036 ledger `wired_production_path` | selftest 389/0; `t11_127_part2_propagation` 6 passed; decoded-madd convergence 1 passed; measured reductions below |

No target/modulus/literal/atom-name special case was added. `FWD_WC_TEL_2`
and `FWD_WC_TEL_3` remain absent (`grep` count 0) and `fwd_split_limit = 4`
(`tools/bridge_fwd_mont.ml:2212`).

## 2. Implementation

### T11.127.1 — bridge modular closure and generic elimination

Changed `tools/bridge_fwd_mont.ml`:

- `fwd_modular_reduce rows residual modulus`: generic sparse Gaussian
  elimination over exact `Num` integers modulo the supplied modulus, pivot
  inverse via `fwd_mod_egcd`, bounded by `fwd_mod_max_rows = 512` and
  `fwd_mod_max_columns = 512`. It recomputes `residual - Σ multiplier·row`
  exactly, checks every coefficient and the constant are divisible by the
  modulus, and kernel-replays the exact multipliers through
  `fwd_elim_combine_theorems`/`fwd_elim_row_form` before returning
  `("closed", diff, multiplier_count)`. Every cap, rational coefficient,
  non-invertible pivot or replay mismatch returns the original residual
  unchanged (`refused_*` / `not_in_span`).
- Standalone-local atom collection (`fwd_word_collect_atoms`) so the extracted
  answer has no forward reference to the bridge's later `fwd_collect_atoms`.
- `solve_residual` calls `fwd_modular_reduce` on the current residual before
  `bad`/split processing whenever the residual is not already divisible by the
  modulus and dimensions are within caps; only a verified `"closed"` result
  replaces the residual (fail-closed otherwise).

### T11.127.7 — select lemma, binary product, chain compression and select resolution

Changed `tools/bridge_fwd_mont.ml`:

- Proved generic lemmas in the word standalone block:
  `FWD_WORD_NE_01`, `FWD_BITVAL_INT_EQ_ONE/ZERO`, `FWD_SELECT_WORD_BOOL`,
  `FWD_SELECT_WORD_GEN` (`word_sub (word 0) b` mask), `FWD_SELECT_WORD_NEG_GEN`
  (`word_neg b` mask), `FWD_SELECT_WORD_EQ`, `FWD_LIMB_SELECT_LEMMA`
  (limb-list `MAP2` select by a binary flag), and
  `FWD_BINARY_PRODUCT_LEMMA` (exact `z = b*v` inequalities `0<=z`,
  `z<=v`, `z<=m*b`, `v - m*(1-b) <= z`, split into proved zero/one cases).
- `fwd_select_mask_parts`, `fwd_select_word_parts`, `fwd_row_forced_value`,
  `fwd_select_resolve_rows`: recognise the select word mask (both `word_neg`
  and `word_sub (word 0)` spellings, either operand order), resolve a flag
  forced to 0/1 from the current single-term rows through the proved select
  lemma, and emit a kernel-replayed equality row; conflicting/absent forces
  refuse without adding rows.
- `fwd_build_carry_chains`, `fwd_chain_combine`,
  `fwd_compress_carry_chains`: build the carry/borrow dataflow graph from the
  structural row shape (one bitval coefficient of magnitude `2^64` and at most
  one unit bitval carry-in), find maximal chains, cancel intermediate carries
  by exact rational weights cleared to integers, replay through
  `fwd_elim_combine_theorems`, normalise to a primitive telescope row and cap
  chains/length/added rows (64 each), failing closed on ambiguity/cycles/caps.
- `fwd_linearise_decoded` runs select resolution and chain compression and
  exposes the remaining select flags to the split ordering; splits remain
  limited by `fwd_split_limit = 4`.

Changed Rust wiring:

- `src/tools/conditional_select.rs`: `ProductionSelectPreflight`,
  `ProductionSelectPreflight::to_json`, and `production_preflight(arch, steps,
  limb_count)` verifying `LimbSelectLemmaCertificate::derive`,
  `prove_binary_product_linearisation`, maximal decoded carry chains replaced
  by checked `TelescopingLinearCertificate` instances of the chain length
  (intermediate carries cancelled), and concrete select instances for the
  actual limb count.
- `src/tools/emit.rs`: `production_construction_preflight` is called in
  `build_arm_with_spec_mode` and `build_x86_with_spec_mode` immediately after
  disassembly. The select/binary-product checks are mandatory and fail closed;
  an unsupported decoded carry graph keeps the existing route without
  inventing facts; emitted answer bytes are unchanged unless a trace env var
  is set.

### T11.127.9 — certified constraint propagation in construction

Changed `src/tools/constraint_propagation.rs`:

- `affine_from_linear_equation` (constant degree-1 base polynomials evaluated
  at the word base), `madd_relation_facts` (all decoded madd equations plus
  64-bit interval facts for accumulator/carried/carry-pair and relabelled
  register words), `propagate_madd_relations`.
- `propagate_construction_steps(arch, steps)`: builds the architecture-neutral
  `CarryGraph` from actual decoded steps, asserts exact width intervals, decoded
  segment affine equations, binary flags and exact widening-product
  intervals/equations, and runs `propagate`; returns `Ok(None)` when the decoded
  stream is not modelled by the adapter.
- `propagate_forward_mont_obligation(exponent, modulus)`: exact values for
  `2^exponent` and the actual modulus plus a quotient relation, propagated to a
  fixed point with determined-variable elimination.
- `record_propagation_in_context`: records semantics digest, derived/eliminated
  counts, dependency and residual discharge/obstruction in
  `ConstructionContext`.

Changed `src/tools/emit.rs`:

- `accumulator_driver` runs `propagate_madd_relations` and records the outcome
  in the shared construction context; an obstruction refuses construction
  fail-closed.
- `production_construction_preflight` runs `propagate_construction_steps` and,
  for `Conclusion::NatForwardMont`, `propagate_forward_mont_obligation`;
  non-fixed-point outcomes are construction refusals.

Decision 0036 ledger `research/decision-0036-module-audit.json` and rendered
`research/decision-0036-module-audit.md` promote `conditional_select.rs` and
`constraint_propagation.rs` to `wired_production_path` with checked `emit.rs`
needles (counts: 3 wired production, 1 wired shared, 26 prototype, 15
diagnostic; total 45).

## 3. OCaml selftest and parse check (actual output)

Command:

```bash
tools/cap.sh --timeout 300 4G -- bash tests/bridge_fwd_cert_selftest.sh
```

Actual output (`research/receipts/t11_127_1_7_9_measurements/selftest.out`):

```text
cap.sh: preflight memory available_gb=64 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=389 failures=0)
cap.sh: group=3412066 rc=0 sampled_group_peak_rss_kb=279232 max_process_vmhwm_kb=310528 elapsed_s=71.382
```

The selftest driver gained section 12 (new behavioural checks, total 389
including the existing add/sub chain fixtures): proved select word/limb and
binary-product theorem shapes; exact modular closure/outside-span and
fail-closed rational-modulus, non-invertible-pivot, nonpositive-modulus and
empty-system cases; carry-chain compression for add/sub chains length 2..9 with
and without a final select (telescope replays, intermediate carries cancelled,
single-row no-add, ambiguous-producer refusal); limb-select forced flag 1/0,
conflicting/unforced refusal, and `word_sub` mask recognition. The shim copies
the small support helpers used by the standalone block (`bridge_word_width`,
`bridge_finty`, `fwd_two`, `fwd_pow2`, `fwd_collect_atoms`) with the source
changed only to keep the standalone extraction self-contained.

Full-file OCaml parse check through the stamped HOL Light camlp5:

```text
CAML_LD_LIBRARY_PATH="$PWD/.bench/hol-light/_opam/lib/stublibs" \
  tools/cap.sh --timeout 120 4G -- \
  .bench/hol-light/_opam/bin/camlp5o pa_lexer.cmo pa_extend.cmo q_MLast.cmo \
  -I .bench/hol-light-stamp3 pa_j.cmo -impl tools/bridge_fwd_mont.ml
rc=0
cap.sh: group=3419268 rc=0 sampled_group_peak_rss_kb=18276 max_process_vmhwm_kb=24148 elapsed_s=0.507
```

## 4. Rust tests (actual output, verbatim result lines)

All outputs are stored in
`research/receipts/t11_127_1_7_9_measurements/rust_tests.txt`. Commands used
(one at a time under `tools/cap_cargo.sh --timeout ... 16G --`):

```text
cargo test --offline --test t11_127_part2_select --test t11_127_part2_propagation \
  --test t11_127_branch53_elimination --test t11_127_construction_boundary \
  --test t11_137_2_modular_closure_solve --test t11_136_14_decision_0036_audit
cargo test --offline --test t11_118_19_production_convergence t11_127_9 -- --nocapture
cargo test --offline --test tools_emit answers_are_byte_identical
cargo test --offline --test t11_127_part2_propagation production_ -- --nocapture
cargo test --offline --test t11_127_part2_select production_preflight -- --nocapture
```

Actual test results:

```text
t11_127_branch53_elimination: 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.78s
t11_127_construction_boundary: 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
t11_127_part2_propagation: 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
t11_127_part2_select: 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
t11_136_14_decision_0036_audit: 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
t11_137_2_modular_closure_solve: 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.57s
t11_118_19_production_convergence (filtered t11_127_9): 1 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out
tools_emit (filtered answers_are_byte_identical): 2 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out
```

Measured production-wiring diagnostics from those tests:

```text
T11_127_7_PREFLIGHT carry_graph_built=true chains_checked=1 chains_symbolic_verified=1 intermediate_carries_cancelled=2 select_lemma=true binary_product=true limb_count_instances=2
T11_127_9_MADD facts=25 derived=0 iterations=1 eliminated=0 original_affine=11 remaining_affine=11 context_digest=77291cb53a8cac4e713be77c5c90c9a0e035dae119d40540c8690df531630e35
T11_127_9_CONSTRUCTION facts=44 derived=9 iterations=4 eliminated=0 original_affine=9 remaining_affine=9
T11_127_9_FORWARD_MONT facts=10 derived=7 iterations=3 eliminated=4 original_affine=0 remaining_affine=0
```

The decoded madd relation system reaches a checked fixed point (11 affine
facts, 25 total facts; no further narrowing on this relation-only fact set)
and records/discharges its residual in the construction context. The decoded
construction steps derive 9 facts in 4 iterations, and the real forward-
Montgomery obligation at p384 derives 7 facts and eliminates 4 determined
variables (quotient and remainder verified exactly against `divmod(2^384,p)`).
Every derived fact was independently re-checked by `check_derivation` in the
tests.

## 5. Development runs (actual outputs)

Preflight memory (`free -g` observed available 58–66 GiB before the capped
runs; the wrapper preflight lines captured verbatim in the outputs below are
`available_gb=64` for the selftest and `available_gb=65` for both dev runs;
caps were 4G for the selftest/dev_real_p384 and 8G reserve for tomont_p384,
all above the rule-7a minimum):

### 5.1 Private witness `dev_real_p384` — kernel-checked

Command (fresh workdir/out under ignored `.bench/t11_127_1_7_9/`; 4G cap,
2G inner cap, timeout 1200 s):

```bash
tools/cap.sh --timeout 1200 4G -- target/debug/tomont_memory_diagnosis \
  --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_127_1_7_9/dev_real_p384_c --full-gc all --cap 2G \
  --inner-timeout 900 --outer-timeout 1100 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_127_1_7_9/dev_real_p384_c.json
```

Actual output (`research/receipts/t11_127_1_7_9_measurements/dev_real_p384.out`):

```text
cap.sh: preflight memory available_gb=65 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_127_1_7_9/dev_real_p384_c.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=239104 gc_live_words=15076596 gc_heap_words=16051393 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: tree_counters=outer_branches=4 branch_completions=4 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=3379716 rc=0 sampled_group_peak_rss_kb=351056 max_process_vmhwm_kb=306148 elapsed_s=200.631
```

Verdict line (verbatim from the ignored summary
`.bench/t11_127_1_7_9/dev_real_p384_c.json`; copied summary in
`research/receipts/t11_127_1_7_9_measurements/dev_real_p384_summary.txt`):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Tree counters: `outer_branches=4`, `branch_completions=4`, `split_nodes=0`,
`max_binary_atoms_per_branch=0`; 200.6 s, peak RSS 306,148 KB (≲1 GiB, minutes).
This is an actual kernel-checked verdict, not a synthetic claim.

### 5.2 Development `tomont_p384` — exact refusal, no kernel verdict

Same documented spent-development target setup as `t11_135.1` (fresh
workdir/out under `.bench/t11_127_1_7_9/`, `tools/cap_rss.sh --policy reserve
--cap 8G --reserve 8G`, one run at a time; the pinned answer was passed only
as a flag and never read; no protected target was probed and no new spend was
performed). The fresh bridge and updated `target/debug/emit` were used.
Wrapper timeout was 1200 s, inner timeout 1000 s, outer timeout 1100 s.

Actual wrapper/outcome output (`research/receipts/t11_127_1_7_9_measurements/tomont_p384.out`):

```text
mem_policy: policy=reserve exclusive_host=0 cap_bytes=8589934592 cap_kb=8388608 available_bytes=70148775936 available_kib=68504664 available_gib=65.331 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=17179869184 required_available_kb=16777216 max_safe_cap_bytes=61558841344 max_safe_cap_gb=57 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/app-dev.zed.Zed@6b1e70ed2278471f85d93bc58d777386.service cgroup_current_bytes=9877061632 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none
cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied (memory is enforced by the outer cgroup v2 memory.max)
tomont_memory_diagnosis: markers=737 out=.bench/t11_127_1_7_9/tomont_p384_run.json
tomont_memory_diagnosis: peak_marker=bridge:solve_residual:1 rss_kb=756372 gc_live_words=27445545 gc_heap_words=44006691 unique_nodes=48625 total_nodes=121679 sharing_ratio=2.502396
tomont_memory_diagnosis: tree_counters=outer_branches=1 branch_completions=0 split_nodes=0 max_binary_atoms_per_branch=12
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p3398405-i36950923.scope rss_cap_bytes=8589934592 rss_cap=8G rc=1 memory.max=8589934592 memory.swap.max=0 memory.peak_bytes=77230080 memory.peak_kb=75420 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=3398380 rc=1 sampled_group_peak_rss_kb=826016 max_process_vmhwm_kb=767020 elapsed_s=132.916 rlimit_as=disabled
```

Exact refusal from the capture transcript
(`research/receipts/t11_127_1_7_9_measurements/tomont_p384_refusal.txt`):

```text
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)")
```

This is an exact, reproducible fail-closed refusal (no kernel verdict): root
still has 12 residual binary atoms, `split_nodes=0`, `outer_branches=1`,
`branch_completions=0`, 132.9 s, peak RSS 756,372 KB. No verdict is claimed.

## 6. Changed files

- `tools/bridge_fwd_mont.ml` — modular closure, select/chain/binary-product
  lemmas and passes, `fwd_linearise_decoded` wiring, standalone atom helper.
- `tests/bridge_fwd_cert_shim.ml`, `tests/bridge_fwd_cert_selftest.sh`,
  `tests/bridge_fwd_cert_selftest_driver.ml` — support copies, token checks,
  section 12 behavioural checks (389 checks).
- `src/tools/conditional_select.rs` — production preflight.
- `src/tools/constraint_propagation.rs` — construction/madd/forward-Montgomery
  propagation wiring and context recording.
- `src/tools/emit.rs` — production construction preflight call sites and
  accumulator propagation with fail-closed refusal.
- `tests/t11_127_part2_select.rs`, `tests/t11_127_part2_propagation.rs`,
  `tests/t11_118_19_production_convergence.rs` — behavioural production
  wiring tests and measured assertions.
- `research/decision-0036-module-audit.json`,
  `research/decision-0036-module-audit.md`,
  `tests/t11_136_14_decision_0036_audit.rs` — wired status/evidence and counts.
- `TODO.md`, `research/todo-archive/T11.127.md`, `README.md`, `CHANGELOG.md`,
  `research/todo-index.*` (regenerated) — status/intake/documentation.
- `research/receipts/t11_127_1_7_9_proper_completion.md` and
  `research/receipts/t11_127_1_7_9_measurements/` — this receipt and verbatim
  measurement outputs.

## 7. Remaining exact blockers / limits

- **Development `tomont_p384` has no kernel verdict.** With the fresh bridge it
  fails closed at `FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms
  (limit 4)` in 132.9 s at outer branch 1, peak RSS 756,372 KB. Further generic
  cancellation of those residual binary atoms (including the `carry_s48`
  two-way cases and top-limb-not-max case) remains open; the reviewer's new
  asks are queued as `TODO.md` T11.137.8.
- **`dev_real_p384` is checked, but no coverage row or sealed claim changes**;
  the forced `carry_s48=0`/`carry_s36=0` rows still have no standalone kernel
  proof.
- **Madd relation propagation derives no new narrowing** on the relation-only
  decoded fact set (`derived=0`, fixed point, 11 affines); construction-step
  facts (`derived=9`) and the forward-Montgomery obligation (`derived=7`,
  `eliminated=4`) demonstrate measured certified reduction.
- No Python was invoked; no protected target was probed or spent; no commit or
  push was performed.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
