# T11.137.2 — `carry_s36` simulation, synthetic bound tightening, exact infeasibility certificate, kernel plan and fail-closed write gate

- **Date:** 2026-12-23
- **Repo:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base HEAD `87352c38e8fccdb45c6a4f37745582afb9c2083a`; `main` same)
- **State:** working-tree edits only; **nothing committed or pushed** by this subagent.
- **Scope guard:** no Python runtime was invoked; no `.py` file was edited; no protected/sealed path was probed or spent; `tools/bridge_fwd_mont.ml` was not edited; no new dependencies. Every heavy command ran through `tools/cap.sh` or `tools/cap_cargo.sh` with the 16G cap after recording `free -g`.

## 0. Environment and caps

```text
$ free -g
              total        used        free      shared  buff/cache   available
Mem:            125          52          67           0           5          72
Swap:           125         124           0
```

`free_g.txt` (captured at measurement copy time) reported 73G available; earlier runs in this task recorded 75G/74G/73G/72G available, all ≥ 48G required for the 16G cap at the 3× rule. Heavy commands used:

```text
tools/cap_cargo.sh --timeout 900 16G -- cargo build --offline --bin branch_elim --bin cross_family_transfer --bin emit --bin emit_x86 --bin todo_lint --bin todo_index
tools/cap.sh --timeout 120 16G -- target/debug/branch_elim --mode infeasibility /tmp/root_dump_s36_1.txt
tools/cap.sh --timeout 120 16G -- target/debug/branch_elim --mode joint tests/fixtures/t11_137_2/root_dump.txt
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --no-fail-fast --test t11_137_2_carry_s36_contradiction --test t11_137_2_carry_s36_simulation --test t11_137_2_synthetic_bounds --test t11_137_2_plan_only_output_write_gate --test t11_137_2_modular_closure_solve --test t11_134_14_branch_elim -- --nocapture
```

## 1. Decoded-code simulation of ARM dev `tomont_p384` (Phase 2.1)

Native decoded-code interpreter: `src/tools/concrete_counterexample.rs` (`compile_routine`, `execute`) over the public development object `.bench/s2n-bignum/arm/p384/bignum_tomont_p384.o`, sha256 `ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da`, 202 decoded instructions. The test first verifies the instruction mapping against the bridge's carry numbering:

```text
lines[35] == "adcs x6, x6, xzr"   // instruction 36
lines[36] == "adc x11, x11, xzr" // instruction 37
lines[47] == "adc x6, x6, x11"   // instruction 48
lines[201] == "ret"
```

Input population: 7 extremes (`0`, `1`, `p-1`, `p`, `p+1`, `2^384-1` all-ones limbs, `top_limb_base = 2^384 - 2^320`) plus 2000 random values below `2^384`, 500 `branch_ltp` values in `[top_limb_base, p)` (`a < p` with top limb maximal), and 500 `branch_gep` values in `[p, 2^384)` — 3007 cases.

```text
$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --test t11_137_2_carry_s36_simulation -- --nocapture
decoded tomont_p384: cases=3007 outputs_ok=3007 c36_nonzero=0 c48_ones=2505 branch_ltp=500 branch_ltp_c48_nonzero=0 row_mismatches=0
test decoded_tomont_p384_carry_s36_is_zero_and_carry_s48_is_recorded ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Recorded honestly:

- `carry_s36` (carry-out of instruction 36, `adcs x6, x6, xzr`) was **0 in all 3007 sampled cases** (also 0 in the earlier temporary 4006-case probe, which was deleted and is not used as evidence here). This is sampled evidence, not a proof of universal zero.
- `carry_s48` (mathematical carry-out of instruction 48, `adc x6, x6, x11`) is **not globally zero**: 2505 of 3007 samples were 1 (`0`, `1`, `p`, max, random and `branch_gep` include ones). It was 0 on all 500 `branch_ltp` samples and on `p-1`/`top_limb_base`; only the dump/root branch (`a < p` with top limb maximal) forces `carry_s48=0`.
- Every sampled output matched `2^384 * a mod p`, and the native accumulator-row identity checks matched (`row_mismatches=0`).

## 2. Generic tightened synthetic bounds (Phase 2.2)

In `src/tools/branch_explain.rs`, `joint_tighten_qr_from_source` tightens the synthetic quotient/remainder bounds of a derived quotient-remainder relation from the source word atom's actual bounds: for `x = 2^k q + r`, `0 <= r < 2^k`, it propagates `qlo = floor(xlo/2^k)`, `qhi = floor(xhi/2^k)`, `rlo = max(0, xlo - 2^k qhi)`, and caps `rhi` by `xhi` when `xhi < 2^k - 1`. It inspects no atom name, routine, modulus or target width and is applied generically in the `word_ushr`, `word_subword` and `word_and` derived-row branches. The low-half mask atom is also tightened to the remainder bounds.

On the root dump this yields:

```text
root_joint_tightened.json:
  derived entry sum_s37 (x_atom 194):
    x_bounds       = {lo: "0", hi: "1"}
    quotient_bounds= {lo: "0", hi: "0"}   (atom 1303 quo_32(sum_s37))
    remainder_bounds={lo: "0", hi: "1"}   (atom 1302 rem_32(sum_s37))
  modular_closure_direct:
    closed=true
    status="closed_by_exact_modular_row_combination"
    rows=290, basis_dimension=229, multiplier_count=3
    multiplier rows=[269, 288, 289]
    certificate_verification.all_ok=true
      coefficients_checked=20, rows_checked=290,
      recomputed_combination_identity=true,
      residual_minus_combination_divisible_by_modulus=true,
      constant_divisible_by_modulus=true
  rows_summary:
    initial_dump_rows=262, derived_rows_added=24,
    elimination_rows_added=2, final_rows=290
    forced_rows:
      80  &(bitval carry_s48)=0
      1302 &synthetic rem_32(sum_s37)=0
  result.status="no_bad_binary_atoms", criterion.met=true
```

The previous receipt `t11_137_2_sum_s37_and_output_write_check.md` reported the root joint leaving atom 1302 with loose synthetic bounds; that root-remainder failure is **superseded** by this generic tightening, not silently dropped. Atom 1302 is equal to the low-half mask atom 245 by derived row 269, and row 145 equates 245 with atom 73 `carry_s36`; forcing 1302 to 0 is equivalent to `carry_s36=0` through those rows (the forced row itself names atom 1302).

Honest effect on other fixtures: making bounded synthetic remainder atoms genuine binary atoms (bounds `0..1`) tightens the criterion. In the committed `t11_134_14_branch_elim.rs`, updated outcomes are:

- `branch19`: criterion still met (`true`), but one capped round (22 target columns, 55 relevant rows, rank 22, left nullity 33, 32 rows added) and four forcing events (`carry_s138=0`, `carry_s48=0`, `rem_32(sum_s127)=0`, `rem_32(sum_s37)=0`); final bad binary 0, bad atoms 2.
- `run11`: criterion is now honestly **not met**: `bad_binary_atoms` contains `rem_32(sum_s157)` (bounds now `0..1`), two active splits retain it and two have bad constant; previously the loose generic bound let the alias hide behind a non-binary synthetic name.
- `run7`: criterion is now honestly **not met**: `rem_32(sum_s157)` remains bad in one active split (the other split meets); rounds are 3 (`added_rows`, `added_rows`, `fixed_point_no_new_rows`), final bad binary 1.

No target/modulus/atom-name special cases were added; the tests assert these tightened values. `tests/t11_137_2_synthetic_bounds.rs` adds 4 generic tests (root `sum_s37`, small source bound, wide source bound, singleton source bound).

## 3. Offline exact contradiction for `carry_s36 = 1` (Phase 2.3)

Modified root dump (copy at `root_dump_s36_1.txt`; 39,999 bytes; sha256 `40a1920e39e7a38f66748234b480b09123c76bc73d84ac56e1f3ef270cdb1772`):

```text
sed 's/n_rows=262/n_rows=263/' tests/fixtures/t11_137_2/root_dump.txt > /tmp/root_dump_s36_1.txt
printf 'row 262 c=-1 73:1\n' >> /tmp/root_dump_s36_1.txt
```

Row 262 is `-1 * atom73 = 1`, i.e. the assumption `carry_s36 = 1`. Exact linear infeasibility check:

```text
$ tools/cap.sh --timeout 120 16G -- target/debug/branch_elim --mode infeasibility /tmp/root_dump_s36_1.txt
...
result.status = "infeasible"
result.infeasible = true
result.rounds = 4
result.bound_tightenings = 46
result.contradiction_atom = {atom: 70, name: "&(bitval carry_s33)",
  derived_lower: "1", derived_upper: "18446744073709551615/18446744073709551616"}
result.certificate.verified = true
result.certificate.verification:
  equality_rows_used = 10
  bound_inequalities_used = 19
  multipliers_nonnegative = true
  lhs_cancelled_to_zero = true
  rhs = "-1/18446744073709551616"
  rhs_negative = true
  variables_checked = 25
  recomputed_weighted_sum = "sum(lambda_i * row_i) + sum(mu_j * bound_j) = 0 <= -1/18446744073709551616"
result.certificate.weighted_sum:
  lhs = "0"
  normalized_scale = "18446744073709551616"
  normalized_rhs = "-1"
  normalized_inequality = "0 <= -1"
  equivalent_contradiction = "1 <= 0"
  rhs_negative = true
```

The certificate is an exact rational weighted sum of dump equality rows and bound inequalities: equality rows `97, 98, 99, 100, 109, 110, 111, 112, 121, 262` (row 262 carries the `carry_s36=1` assumption) and 19 bounds on atoms `9, 68, 69, 70, 71, 72, 93, 101, 117, 118, 120, 128, 188, 190, 191, 192, 193, 221, 226`. `verify_linear_proof` independently replays the LHS cancellation to exactly `0` and the RHS to `-1/2^64`, i.e. after scaling `0 <= -1` (equivalent contradiction `1 <= 0`); there is no integer rounding. Without the added assumption the same mode returns `status="no_certificate_found"`, `infeasible=null`, and the test asserts it does not report infeasibility. The full JSON is `root_infeas_s36_1.json`.

## 4. Kernel plan and blocker (Phase 2.4)

**No kernel verdict is claimed or produced here.** Facts recorded from the tree and prior receipts:

- `tools/bridge_fwd_mont.ml` has render-only/root-dump helpers (`fwd_dump_render`, `fwd_root_dump`) but **no replay-from-dump entry point**; the offline dump stores display strings and rational rows, not instantiated HOL terms/row theorems against `bignum_tomont_p384_mc`.
- The live dev `tomont_p384` run3 stopped at `FWD_SPLIT_LIMIT` depth 4 (`t11_135_1-measurements/t11_136_tomont_p384_run3_markers.txt`) before the force attempts.
- The generic contradiction/forcing mechanism was exercised in the kernel by the prior bridge selftest (`bridge_fwd_cert_selftest`: 343 checks, 0 failures, recorded in `t11_137_2_sum_s37_and_output_write_check.md`); it was not re-run in this task and is not a proof of these atoms.

Planned kernel replay when a live proof state is available:

1. Replay the `carry_s36=1` contradiction certificate (10 equality rows, 19 bound inequalities) through `fwd_cert_int_plan` / `fwd_cert_interval_contradiction` and `fwd_guarded_int_arith` to derive `~(carry_s36 = 1)`; then apply `FWD_INT_BINARY_CASES` with `fwd_cert_force_value_from_contradiction` to obtain `carry_s36 = 0`.
2. Kernel-check the 3-multiplier modular combination (rows 269/288/289) or the tightened joint closure as the second step.

Blocker: this requires the live proof-state row theorems/instantiated terms and a replay path; neither exists offline, and live bridge wiring remains T11.135.1 WIP. `tools/bridge_fwd_mont.ml` was left untouched.

## 5. Write gate fail-closed (Phase 2.5)

`src/tools/emit.rs` `output_write_refusal_with` now fails closed when the plan-only output-write check cannot resolve its inputs:

- empty result, zero digits, non-word/invalid `limb_bits`, or output-span overflow → refusal;
- missing `C_ARGUMENTS` ABI mapping, result not a declared argument, or result not resolvable to a 64-bit register → refusal;
- unknown or indexed/scaled memory addressing (or an unresolvable pointer offset) → refusal with `"addressing could not be resolved statically ... refusing instead of failing open"`;
- the former `unknown || intervals.is_empty()` fail-open path was removed; only resolved routines are accepted.

Tests (`tests/t11_137_2_plan_only_output_write_gate.rs`, 10 tests pass) include `unknown_indexed_addressing_is_refused`, `unresolvable_pointer_offset_is_refused`, `missing_abi_mapping_or_non_word_span_is_refused`, and `resolved_arm_and_x86_routines_remain_accepted`.

T11.118.20 preregistration refresh reason: `src/tools/emit.rs` is a frozen source and its digest changed from `82e098289073c4095f8cbbdeda5500f05e557fffb596a7eb6354bf2087e97370` to `957f331fe2cf30bfa678aba41d05b5cea48b2c992ff7cdd303c7ff13becb1bee` solely because of the fail-closed plan-only gate; no fixture file was refreshed (`fixture_refresh` was not used). The preregistration was refreshed through the native sanctioned path and the measurement re-run:

```text
$ target/debug/cross_family_transfer --check-prereg ...   # before refresh
cross_family_transfer: refused: freeze record differs from live state
  recorded emit.rs sha 82e098... vs live 957f33... (all other 11 digests matched)

$ tools/cap.sh --timeout 120 16G -- target/debug/cross_family_transfer --write-prereg research/receipts/t11_118_20_preregistration.json --fixture-manifest tests/fixtures/t11_118_20/manifest.json
cross_family_transfer: wrote preregistration research/receipts/t11_118_20_preregistration.json protocol_digest=1a496ada27eaa3a36ec8365aa5f89a0bda7334144e0d9b88c958124092c083a8

$ tools/cap.sh --timeout 120 16G -- target/debug/cross_family_transfer --check-prereg research/receipts/t11_118_20_preregistration.json --fixture-manifest tests/fixtures/t11_118_20/manifest.json
cross_family_transfer: preregistration OK

$ tools/cap.sh --timeout 600 16G -- target/debug/cross_family_transfer --run --prereg research/receipts/t11_118_20_preregistration.json --fixture-dir tests/fixtures/t11_118_20 --emit-bin target/debug/emit --emit-x86-bin target/debug/emit_x86 --out research/receipts/t11_118_20_measurements/measurement.json
cross_family_transfer: wrote research/receipts/t11_118_20_measurements/measurement.json
```

New digests: preregistration `b23a38f3f25efdda7a1c9039fc8ff5d593b16d67be4637a5d3d1309971df0ab4` (old `ad6312a4…`); measurement `3c26ce76c0ca73f6709176dfe929fb1dad46b095d8189891f12915ca0fbb6ffb` (old `a4af9dc9…`).

## 6. Tests (verbatim commands and counts)

Targeted suite (log `targeted_tests.txt`):

```text
$ tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --no-fail-fast \
    --test t11_137_2_carry_s36_contradiction \
    --test t11_137_2_carry_s36_simulation \
    --test t11_137_2_synthetic_bounds \
    --test t11_137_2_plan_only_output_write_gate \
    --test t11_137_2_modular_closure_solve \
    --test t11_134_14_branch_elim -- --nocapture
t11_134_14_branch_elim:               6 passed; 0 failed
t11_137_2_carry_s36_contradiction:    3 passed; 0 failed
t11_137_2_carry_s36_simulation:       1 passed; 0 failed
t11_137_2_modular_closure_solve:      5 passed; 0 failed
t11_137_2_plan_only_output_write_gate:10 passed; 0 failed
t11_137_2_synthetic_bounds:           4 passed; 0 failed
total: 29 passed; 0 failed; 0 ignored
```

New contradiction test output line:

```text
carry_s36=1 infeasibility: verified=true eq_rows=10 bounds=19 rhs=-1/18446744073709551616
```

Related tests (log `related_tests.txt`):

```text
$ tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline --no-fail-fast \
    --test tools_emit --test t11_134_14_branch_explain --test t111_118_3_tomont_routing
tools_emit:                 4 passed; 0 failed
t11_134_14_branch_explain:  6 passed; 0 failed
t111_118_3_tomont_routing: 18 passed; 0 failed
total: 28 passed; 0 failed
```

Cross-family transfer after the sanctioned refresh (log `t11_118_20_test.txt`):

```text
$ tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline --test t11_118_20_cross_family_transfer
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

TODO/index checks:

```text
$ wc -c TODO.md
99648 TODO.md
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99648 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2138966 B) and research/todo-index.md (1280361 B); total=3634 open=2065 done=1569 active=110 open_backlog=1955 archive=1569
$ target/debug/todo_index --root . --check
todo_index: OK
$ target/debug/receipt_lint .
receipt_lint: 0 offender(s), 2 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion
```

## 7. Changed / added files (working tree; not committed)

Modified:

- `src/tools/branch_explain.rs` — `LinearInfeasibility` mode and exact rational certificate/provenance verification (`linear_infeasibility_proof`, `verify_linear_proof`, `run_linear_infeasibility_experiment`); generic `joint_tighten_qr_from_source` tightening.
- `src/bin/branch_elim.rs` — `--mode infeasibility|linear_infeasibility`.
- `src/tools/emit.rs` — plan-only output-write gate fail-closed on unresolved addressing/ABI/span.
- `tests/t11_137_2_plan_only_output_write_gate.rs` — new fail-closed and resolved-routine tests (10 total).
- `tests/t11_137_2_modular_closure_solve.rs` — root joint now closes with tightened bounds (rows 290, basis 229, 3 multipliers, forced 80/1302; test renamed to `..._closes_with_exact_modular_combination`).
- `tests/t11_134_14_branch_elim.rs` — updated honest outcomes for tightened synthetic bounds (run11/run7 criteria not met; branch19 capped one round; root-derived bounds).
- `TODO.md`, `README.md`, `CHANGELOG.md` — updated results, supersession note, gate fail-closed and remaining kernel blocker.
- `research/receipts/t11_118_20_preregistration.json`,
  `research/receipts/t11_118_20_measurements/measurement.json` — re-frozen/rerun through the native path because `emit.rs` changed.

Added:

- `tests/t11_137_2_carry_s36_simulation.rs`
- `tests/t11_137_2_carry_s36_contradiction.rs`
- `tests/t11_137_2_synthetic_bounds.rs`
- `research/receipts/t11_137_2_carry_s36_contradiction.md` (this receipt)
- `research/receipts/t11_137_2_carry_s36_contradiction_measurements/` — `root_dump_s36_1.txt`, `root_infeas_s36_1.json`, `root_joint_tightened.json`, `targeted_tests.txt`, `related_tests.txt`, `t11_118_20_test.txt`, `cross_family_transfer_run.txt`, `prereg_refresh_diff.txt`, `prereg_check.txt`, `free_g.txt`, `digests.txt` (total ~564 KB; every blob < 8 MB; `digests.txt` lists SHA-256s).

Key source hashes (for reproducibility):

```text
b5e67292a3f149ac9c80649a767c3c568e7e1879f6f3b7b6129cb4d6f1364900  src/tools/branch_explain.rs
957f331fe2cf30bfa678aba41d05b5cea48b2c992ff7cdd303c7ff13becb1bee  src/tools/emit.rs
b7b00bbfc5105f1fd6df99eccadcd255b62688e63f79dd4948b8f136340152e3  src/bin/branch_elim.rs
778a3eb32b448d0558df4b76f654ba4a86e2bb3c12a1f5bf688caf6b89a022d5  tests/t11_137_2_carry_s36_simulation.rs
4cccc8632bd4a59ba504dfd5dc4329ac3daf154ffd6c39323e2cf9115295a461  tests/t11_137_2_carry_s36_contradiction.rs
e63d4f3d5eeea106bf3010b00fa4e33c245b6e2e5fbad3e88817b06cb339d62c  tests/t11_137_2_synthetic_bounds.rs
70abb7d32e984c089645fd23f7478a6659e26dc47718af795e342cc4e9b44eba  tests/t11_137_2_plan_only_output_write_gate.rs
4e146e6e807cc1e1faf49ee85fb051ed0a87162e5143a4026d241b370440c838  tests/t11_134_14_branch_elim.rs
db7fbd17af35e4c5ea677486846a860ae053352a305f99d5f38fae2541158c09  tests/t11_137_2_modular_closure_solve.rs
b23a38f3f25efdda7a1c9039fc8ff5d593b16d67be4637a5d3d1309971df0ab4  research/receipts/t11_118_20_preregistration.json
3c26ce76c0ca73f6709176dfe929fb1dad46b095d8189891f12915ca0fbb6ffb  research/receipts/t11_118_20_measurements/measurement.json
```

## 8. Blockers and remaining work

- **Kernel proof:** none produced. The offline `carry_s36=1` contradiction and the 3-multiplier joint closure are diagnostic results over the dump; kernel replay needs live proof-state row theorems/instantiated terms and a replay path in `tools/bridge_fwd_mont.ml` (not edited), and the live dev run3 stopped at `FWD_SPLIT_LIMIT` depth 4. Planned sequence is recorded in §4.
- **Live solver wiring** remains T11.135.1: generic modular closure and forced-row replay must be wired before further splits; root dump is now offline-closed with tightened bounds, but no kernel verdict exists.
- **Stricter criterion outcomes:** `run11` and `run7` joint diagnostics are now honestly not met because tightened synthetic remainders become binary targets; prior tests were updated to the stricter truth rather than keeping the loose-bound false pass. Full-suite confirmation remains the repository's broader task.
- **No commit/push:** left for the orchestrator.
