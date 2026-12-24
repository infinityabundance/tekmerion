# T11.138 — split conditions as atoms (generic conditional-select linearisation)

- **Task:** stop `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` from splitting every
  correction-round condition up front; linearise constant-branch conditionals
  with `bitval c` as a 0/1 atom, resolve nested conditionals (`word_not`), add
  the bitval-complement link, call the solver once, and split on a leftover
  condition bitval only when it cannot be settled; keep `fwd_split_limit=4`
  fail-closed and preserve premise dependencies. Validate on `dev_real_p384`,
  OCaml selftest, relevant Rust tests and development `tomont_p384`.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`; HEAD
  `beee73e9` (also `main`). Edits are left in the working tree; nothing was
  committed or pushed.
- **Date:** 2026-12-24.
- **Scope:** `tools/bridge_fwd_mont.ml`, `src/tools/tomont_memory_diagnosis.rs`,
  `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}`, this
  receipt and `research/receipts/t11_138_split_conditions_measurements/`. No
  dependency was added. No protected/sealed path was read, named, hashed or
  spent; the live development run used the development copies under
  `.bench/t11_138_exp/` and `.bench/s2n-bignum/arm/p384/`. Nothing here claims
  sealed, blind or coverage status; the coverage ledger is unchanged (279/898).
- **Process rules §7a:** `free -g` was recorded before every heavy run
  (`free_before_*.txt`; available 71–78 GiB, at least 48 GiB for a 16G cap).
  Every HOL/OCaml/cargo/proof command ran through `tools/cap.sh` or
  `tools/cap_cargo.sh`; one heavy session was live at a time. A separate
  parallel launch attempt of the 8f and 8b test invocations was made in one
  tool call: the heavy-session lock refused the 8f launch (`cap.sh:
  heavy-session lock busy`, rc=75) while 8b ran; no two heavy sessions
  executed simultaneously. This was still a dispatch mistake and is recorded
  here.
- **Process violation (disclosed, not hidden):** in the previous session of
  this task I accidentally issued a read-only `python3 --version` probe. It
  printed a version string and touched no file; no Python code, script, test,
  or file was edited, created or relied on. AGENTS.md §11 forbids any Python
  invocation outside the frozen-oracle exception, so it is recorded as a
  process violation. No Python command was issued in the remainder of this
  task.

## 1. Intake

- **Mentorship asks (recorded in this receipt / TODO):** adaptive,
  obstruction-guided selective mathematical refinement (CEGAR principles);
  the engine must recognise when stronger reasoning is needed; fresh
  invocation without captured timeout states, manually selected constraints
  or external hints; evaluate against the frozen baseline and unfamiliar
  obligations under unchanged budgets/admission; optimise unnecessary search
  rather than branch count; resource exhaustion is never a contradiction; no
  separate refinement framework when the existing product lattice,
  propagation, quotient calculus and certificates suffice.
- **Reviewer diagnosis:** branches came from `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC`
  splitting every condition before the solver ran; 7 conditions gave 128
  branches (branch−1 in binary = rounds fired).

## 2. Structural change (`tools/bridge_fwd_mont.ml`)

All changes are generic: no target, modulus, literal, atom-name or routine
special case. `fwd_split_limit = 4` is unchanged and remains fail-closed.

1. **Conditional linearisation (`fwd_cond_eliminate_term` and helpers):**
   - Every conditional `&(val (if c then x else y))` with constant branches is
     rewritten by the proved `FWD_INT_VAL_COND_SELECT` lemma into
     `&(val y) + &(bitval c) * (&(val x) - &(val y))`; the `bitval c` 0/1 atom
     is kept, and for `~t` the proved `FWD_BITVAL_NOT` link rewrites the
     coefficient to `&1 - &(bitval t)` (linking the condition bitval to the
     carry bitval).
   - `word_not (if ...)` is rewritten with `FWD_VAL_WORD_NOT`; the cache is
     then resolved recursively into its right-hand side so nested conditional
     atoms disappear completely (`resolve`). The resulting rewrite theorem is
     closed and is embedded in the transformed assumptions and in
     `w_eq_int_th` (`TRANS`), preserving premise hypotheses exactly; no extra
     branch-local fact is asserted.
   - Unsupported conditional shapes still refuse fail-closed
     (`FWD_COND_REFUSED` / `FWD_COND_NONCONSTANT`).
2. **Lazy condition splitting (`BRIDGE_FWD_MONT_DECODED_TAC` /
   `fwd_decoded_after_flag_tac`):**
   - `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` is no longer called up front.
     `BRIDGE_FWD_MONT_DECODED_TAC` ends with `fwd_decoded_after_flag_tac`.
   - The solver records condition bitval atoms (`fwd_cond_b_atoms` /
     `fwd_cond_b_map`). If a condition bitval atom is left residual and bounds
     cannot settle it, the close raises the tagged
     `FWD_COND_SPLIT_REQUEST`; the decoded tactic splits that condition at the
     word-level point where conditionals are still visible (`fwd_keep_split_tac`)
     and retries. If it cannot certify a residual while a conditional is still
     present in the word-level state (including non-constant select artifacts),
     it splits one such condition and retries; if none remain it propagates
     the original failure unchanged (fail-closed). This is the adaptive
     refinement path; no upstream timeout state, constraint or hint is used.
   - The per-attempt scratch refs (`fwd_cond_b_atoms`, `fwd_cond_b_map`,
     `fwd_cond_request`) are cleared in `fwd_close_branch_tac`; the transaction
     scoping and cache clearing tests remain green.
   - `prove_split` keeps the original depth semantics: depth-4 is unchanged.
3. **Supporting proved lemmas (word selftest block):**
   `FWD_BITVAL_INT_CASES`, `FWD_INT_VAL_COND`, `FWD_INT_COND_LINEAR`,
   `FWD_INT_VAL_COND_SELECT`, `FWD_INT_DIFF_BOUNDS`,
   `FWD_BINARY_PRODUCT_SIGNED` are pure `INT` proofs (no new rules). The
   signed binary-product lemma is available for non-constant branch
   differences but is **not yet wired** into `fwd_cond_eliminate_term`;
   non-constant selects are currently handled by the word-level lazy split
   fallback. This is the main mathematical blocker for the ~12-branch target
   (see §5).
4. **Diagnostic source patch:** `src/tools/tomont_memory_diagnosis.rs`
   `DECODED_OLD`/`DECODED_NEW` were updated to the new
   `BRIDGE_FWD_MONT_DECODED_TAC` shape (keeps the `bridge:decoded:*` probes on
   the pre-split chain). `target/debug/tomont_memory_diagnosis` was rebuilt
   under `cap_cargo`; `target/debug/emit` reads `tools/bridge_fwd_mont.ml` at
   runtime and needed no rebuild.

## 3. OCaml selftest (verbatim)

Command:
`tools/cap.sh --timeout 900 16G -- tests/bridge_fwd_cert_selftest.sh`

```text
cap.sh: preflight memory available_gb=78 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=434 failures=0)
cap.sh: group=3327303 rc=0 sampled_group_peak_rss_kb=352380 max_process_vmhwm_kb=318896 elapsed_s=71.986
```

## 4. Live validation (development copies, unchanged specs/budgets)

### 4.1 `dev_real_p384` — kernel checked; measured change 4 → 3 branches

`free_before_dev_final.txt`: 71 GiB available. Command (same shape as T11.138,
16G wrapper / 2G inner cgroup, 480 s inner timeout):

```bash
tools/cap.sh --timeout 900 16G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_138_cond_probe/fix1/dev_real_p384_d --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_138_cond_probe/fix1/dev_real_p384_d.json
```

Verbatim (`dev_real_p384_final.out`):

```text
cap.sh: preflight memory available_gb=71 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=277 out=.bench/t11_138_cond_probe/fix1/dev_real_p384_d.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=240628 gc_live_words=15161549 gc_heap_words=15965770 unique_nodes=17087 total_nodes=32848 sharing_ratio=1.922397
tomont_memory_diagnosis: tree_counters=outer_branches=3 branch_completions=3 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=3540588 rc=0 sampled_group_peak_rss_kb=377432 max_process_vmhwm_kb=331144 elapsed_s=148.380
```

Verdict (`dev_real_p384_verdict.txt`, verbatim):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Inner cgroup (`capture.log`): `memory.peak_bytes=409436160`,
`memory.max=2147483648`, `oom=0`, `oom_kill=0`, `rc=0`.

The prior T11.138 receipt recorded **4** outer branches for `dev_real_p384`
(HEAD `beee73e9`). The measured change is **4 → 3**, **not 1**: the two
non-constant conditions (`~carry_s199`, `carry_s167`) are still handled by
word-level condition splits rather than by the binary-product/linear route.

### 4.2 Development `tomont_p384` — bounded run, **timeout, no verdict**

`free_before_tomont_final.txt`: 78 GiB available. Command (16G outer and
cgroup cap, `--policy reserve --reserve 8G`, 1800 s inner timeout; one bounded
run, not a 10-hour rerun):

```bash
TEKMERION_FWD_STATS=1 tools/cap.sh --timeout 1950 16G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest .bench/t11_138_exp/harness-manifest.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_138_cond_probe/fix1/tomont11 --full-gc off \
  --skip-decoded --objects 0 --top-relations 1 --max-nodes 256 \
  --cap 16G --policy reserve --reserve 8G \
  --inner-timeout 1800 --outer-timeout 1860 --limb-width 6 \
  --out .bench/t11_138_cond_probe/fix1/tomont11.json
```

Verbatim (`tomont_final.out`):

```text
cap.sh: preflight memory available_gb=78 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=1363 out=.bench/t11_138_cond_probe/fix1/tomont11.json
tomont_memory_diagnosis: peak_marker=bridge:solve_residual:1 rss_kb=968028 gc_live_words=31167923 gc_heap_words=55646103 unique_nodes=256 total_nodes=427 sharing_ratio=1.667969
tomont_memory_diagnosis: tree_counters=outer_branches=104 branch_completions=66 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=3354821 rc=1 sampled_group_peak_rss_kb=1022264 max_process_vmhwm_kb=968028 elapsed_s=1816.798
```

Inner cgroup (`capture.log`): `memory.peak_bytes=1076142080`,
`memory.max=17179869184`, `memory.swap.max=0`, `oom=0`, `oom_kill=0`, `rc=5`.
`capture.log` ended with `cap.sh: TIMEOUT after 1800s` and
`FWD_STATS event=timeout_timeout_signal_-11 branches=104 duplicate_goal_branches=0 solver_states=502 distinct_state_hashes=296 ...`
(`tomont_final_stats.txt`). There is **no kernel verdict** for this bounded
run and no mathematical infeasibility claim.

Measured branch count: **104 outer branches / 66 completions** at the 1800 s
timeout. The expected collapse of the 128-branch countdown to ~12 or fewer was
**not achieved**; the countdown is still large (the run had not finished at
104 branches). The measured change versus the HEAD development verdict is a
bounded timeout rather than a completed verdict.

Intermediate probes on the same working tree (not verdicts):

```text
# recursive conditional-atom fix only, tomont_probe_recursive_only.out
tomont_memory_diagnosis: tree_counters=outer_branches=1 branch_completions=0 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=3104923 rc=1 sampled_group_peak_rss_kb=407300 max_process_vmhwm_kb=329080 elapsed_s=53.143
# exception: FWD_SPLIT_LIMIT: refusing to split 24 residual binary atoms (limit 4)

# tactic-level lazy condition split, before the word-level fallback,
# tomont_probe_lazy_no_fallback.out / ..._exception.txt
tomont_memory_diagnosis: tree_counters=outer_branches=18 branch_completions=8 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=3245698 rc=1 sampled_group_peak_rss_kb=610556 max_process_vmhwm_kb=561064 elapsed_s=320.853
ANSWER_EXCEPTION: Failure("FWD_UNCERTIFIABLE_ATOM: 6 of 6 residual quotient atoms not decidable to 0/1; atoms: &(val (word_and (word 18446744073709551614) sum_s37)), &(val (word_and (word 4294967295) sum_s37)), &(val (word_ushr (word_sub (word 0) sum_s21) 32)), &(val (word_subword (word_sub (word 0) sum_s21) (0,32))), &(val (word_ushr sum_s23 32)), &(val (word_subword sum_s23 (0,32))); first: FWD_UNCERTIFIABLE_ATOM: target is not certified binary (range 0..18446744073709551614)")
```

## 5. Blockers and honest scope

1. **No branch collapse.** The structural change removes the up-front
   `BRIDGE_SPLIT_CONDITIONS_KEEP_TAC` and does keep condition bitvals as 0/1
   atoms while linearising constant-branch conditionals, but the live
   development obligation still needs many condition/word-level splits: at the
   1800 s timeout it had reached 104 outer branches / 66 completions (no
   verdict). The expected ~12-or-fewer collapse is not demonstrated.
2. **Missing general inference.** `FWD_BINARY_PRODUCT_SIGNED` /
   `FWD_INT_DIFF_BOUNDS` are proved and available, but non-constant branch
   differences are not yet linearised into signed product certificates; the
   fallback is the word-level lazy split. For `tomont_p384`, non-constant
   `~carry_s12` select artifacts (the top-limb-not-max residual family
   `word_and (word 18446744073709551614) sum_s37`, `word_ushr`/`word_subword`
   of `word_sub (word 0) sum_s21`, etc.) force additional word-level splits.
   A per-round decomposition/chaining (six rounds of two cases) was not
   implemented; the remaining missing inference is the local/round-wise
   elimination that would keep each condition's two cases independent.
3. **Development-only scope.** The `dev_real_p384` result is a development
   kernel-checked verdict (4 → 3 branches). The `tomont_p384` bounded run is a
   timeout, not a verdict. No sealed-corpus, blind-corpus, admission or
   coverage claim is made; the coverage ledger is unchanged (279/898).

## 6. Other validation (verbatim summaries)

Commands under `tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline ...`:

```text
t11_131_8b_python_test_batch bridge_cache_retention::  : ok. 9 passed; 0 failed
t11_131_8e_python_test_batch mathematical_transaction:: : ok. 9 passed; 0 failed
t11_131_8f_python_test_batch memory_ledger::            : ok. 22 passed; 0 failed
t11_131_8d_python_test_batch bridge_fwd_cert::          : FAILED. 16 passed; 1 failed
  (pre-existing failure: bridge_call_sites_route_through_dispatcher at
   tests/t11_131_8d_batch/bridge_fwd_cert.rs:361, `!after.contains("INT_ARITH_TAC")`,
   unchanged at base HEAD)
t11_138_conflict_generalisation                          : ok. 5 passed; 0 failed
t11_138_paired_carry_inference                           : ok. 5 passed; 0 failed
```

Measurement files are in `research/receipts/t11_138_split_conditions_measurements/`
(largest 70,713 bytes, all < 8 MB).

## 7. Changed files (working tree; not committed or pushed)

- `tools/bridge_fwd_mont.ml` — generic conditional-select linearisation and
  recursive resolution; condition-bitval tracking; lazy word-level condition
  split in `BRIDGE_FWD_MONT_DECODED_TAC` (`fwd_decoded_after_flag_tac`,
  `fwd_all_condition_terms`, `fwd_cond_request`); supporting proved conditional
  and signed-product lemmas; comments.
- `src/tools/tomont_memory_diagnosis.rs` — `DECODED_OLD`/`DECODED_NEW`
  updated to the new decoded tactic shape (probe patches preserved).
- `research/receipts/t11_138_split_conditions_as_atoms.md` and
  `research/receipts/t11_138_split_conditions_measurements/*`.
- `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}`.
