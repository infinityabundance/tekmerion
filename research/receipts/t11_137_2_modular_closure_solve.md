# T11.137.2 — exact modular-closure solve on the saved `tomont_p384` refusal dump

- **Task:** T11.137.2 (P0) modular-closure linear solve mod p before splits;
  pulled forward as a blocker for T11.135.1/T11.118.13/T11.124/T11.127.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `5b826ffd`.
- **Date:** 2026-12-23.
- **Scope:** exact modular-closure verification and certificate emission in the
  native Rust `branch_explain` joint/modular path, an independent exact test,
  and the pass/fail result on the saved dump. No Python was invoked; no
  protected/sealed path was read/probed/spent; no OCaml bridge WIP was edited;
  no dependency was added; nothing was committed or pushed.

## 1. Acceptance criteria and result

Added pass/fail acceptance on the saved dump
`.bench/t11_136_1_2/tomont_p384_run3/capture/.bench/fwd_refusal_dump.txt`
(41,940 B, sha256
`9182a9daca3a10ca83482ec36fdb3ddcce779673193b89fe2e4216083a03fee1`;
copy committed under `research/receipts/t11_137_2_measurements/fwd_refusal_dump.txt`
and fixture copy under `tests/fixtures/t11_137_2/fwd_refusal_dump.txt`):

> either (a) PASS — return integer multipliers confirmed by an exact independent
> check (multipliers are integers; recomputed linear combination equals declared;
> residual-minus-combination has every coefficient AND constant divisible by p;
> rows are valid; no target/modulus/atom-name special cases), or (b) FAIL — a
> witness naming the exact missing fact (exact remainder).

**Result: PASS** on the saved dump via `--mode joint` (candidate modulus is the
p384 prime). The raw `--mode modular` invocation over the 292 dump rows fails
closed with 9 exact remainder entries; deriving the word rows in `--mode joint`
(322 working+derived rows) gives a verified 22-multiplier certificate.

Certificate verification (from
`research/receipts/t11_137_2_measurements/joint_verification_summary.json`):

```json
{
  "modular_closure_direct": {
    "closed": true,
    "status": "closed_by_exact_modular_row_combination",
    "basis_dimension": 244,
    "rows": 322,
    "multiplier_count": 22,
    "certificate_verification": {
      "all_ok": true,
      "coefficients_checked": 32,
      "constant_divisible_by_modulus": true,
      "multipliers_are_integers": true,
      "recomputed_combination_identity": true,
      "residual_minus_combination_divisible_by_modulus": true,
      "row_indices_valid": true,
      "rows_checked": 322,
      "rows_valid": true,
      "statement": "residual - sum(multiplier_i * row_i) has every coefficient and the constant divisible by the candidate modulus"
    },
    "exact_recomputation_identity": true,
    "all_coefficients_and_constant_divisible": true
  },
  "criterion": {
    "blocker": null,
    "flag_split_criterion_met": true,
    "met": true,
    "modular_closure_direct_met": true,
    "statement": "joint elimination over every binary atom (carries first, select flags last); success requires exact verified modular closure over the working+derived rows, or 0 bad binary atoms and constant divisible by p in every active select-flag split case (or 0 bad binary atoms unsplit with constant divisible by p)",
    "unsplit_constant_divisible_by_modulus": true,
    "unsplit_zero_bad_binary_atoms": false
  }
}
```

The full 22-multiplier certificate (row ids, centered values, row scales) and
the source summary are in
`research/receipts/t11_137_2_measurements/joint_modular_closure_certificate.json`;
the verbatim full stdout of both modes is in
`research/receipts/t11_137_2_measurements/joint_raw.json` and
`modular_raw.json`.
Candidate modulus:
`39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319`.

Raw `--mode modular` fail-closed result
(`research/receipts/t11_137_2_measurements/modular_fail_closed.json`):

```json
{
  "closed": false,
  "status": "not_in_row_span_mod_candidate_modulus",
  "basis_dimension": 218,
  "rows": 292,
  "remainder_nonzero_count": 9,
  "remainder_complete": true
}
```

Each of the 9 remainder entries now carries
`remainder_coefficient_mod_modulus` and `remainder_coefficient_centered` (exact
remainder, not only atom names).

## 2. Implementation (generic, no special cases)

Changed `src/tools/branch_explain.rs`:

- `modular_closure_solve` now takes the atom-name map, refuses structurally
  invalid working rows fail-closed, emits a `certificate_verification` object,
  and emits exact remainder coefficients on the non-span path.
- `verify_modular_certificate` checks: all multipliers are integers; every
  `row_id` is in range; every working/derived row is structurally valid (unique
  terms, nonzero denominators, named atoms); an independent accumulation
  (`recompute_row_combination`, separate from `combine_rows`) equals the declared
  combination; and `residual - sum(multiplier_i * row_i)` has every coefficient
  and the constant integer and divisible by the candidate modulus.
- Multipliers are emitted with the sign convention `residual - combination ≡ 0
  (mod p)`; centered representatives are used.
- `run_joint_binary_experiment` computes `modular_closure_direct` over the
  working+derived rows before/alongside flag splits and accepts
  `modular_closure_verified_closed` (available + closed + `certificate_verification.all_ok`)
  as criterion met; child split cases use the same check. The modular-mode
  `closed` path already used the verified closure result.
- No target, modulus literal, routine name, or atom-name special case was added
  (asserted by the new test).

Added `tests/t11_137_2_modular_closure_solve.rs` and fixture
`tests/fixtures/t11_137_2/fwd_refusal_dump.txt`. The decisive test parses the
dump rows itself, reconstructs the referenced rows from dump/round/forcing rows
in the emitted JSON, and independently recomputes
`residual - sum(multiplier_i * row_i)` with `BigRat`, asserting integer
multipliers and divisibility of every coefficient and the constant by p.

## 3. Preflight and commands (actual output)

Preflight `free -g` before the captured heavy/test runs (recorded in
`research/receipts/t11_137_2_measurements/free_g.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          48          70           0           6          76
Swap:            125         117           8
```

Build (capped, single job):

```text
$ tools/cap_cargo.sh --timeout 1200 16G -- cargo build --offline --bin branch_elim
...
    Finished `dev` profile [unoptimized] target(s) in 1m 16s
cap.sh: group=2012554 rc=0 sampled_group_peak_rss_kb=8044480 max_process_vmhwm_kb=8129996 elapsed_s=76.642
```

Joint run on the saved dump:

```text
$ tools/cap.sh --timeout 300 16G -- target/debug/branch_elim --mode joint research/receipts/t11_137_2_measurements/fwd_refusal_dump.txt
cap.sh: preflight memory available_gb=83 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2025764 rc=0 sampled_group_peak_rss_kb=11824 max_process_vmhwm_kb=11892 elapsed_s=7.359
```

Modular run on the saved dump:

```text
$ tools/cap.sh --timeout 300 16G -- target/debug/branch_elim --mode modular research/receipts/t11_137_2_measurements/fwd_refusal_dump.txt
cap.sh: preflight memory available_gb=82 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2026043 rc=0 sampled_group_peak_rss_kb=5812 max_process_vmhwm_kb=5812 elapsed_s=0.657
```

Targeted tests (captured verbatim in
`research/receipts/t11_137_2_measurements/targeted_tests.txt`):

```text
$ tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_137_2_modular_closure_solve --test t11_134_14_branch_elim --test t11_134_14_branch_explain
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.27s
running 6 tests
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
running 4 tests
test t11_137_2_dump_matches_saved_digest_and_receipt_copy ... ok
test t11_137_2_joint_modular_closure_certificate_verifies_independently ... ok
test t11_137_2_modular_closure_has_no_target_modulus_or_atom_name_special_cases ... ok
test t11_137_2_modular_mode_fails_closed_with_exact_remainder ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.74s
cap.sh: group=2073426 rc=0 sampled_group_peak_rss_kb=50168 max_process_vmhwm_kb=36308 elapsed_s=11.222
```

`todo_index --check` and `todo_lint` after the intake edits (captured in
`research/receipts/t11_137_2_measurements/`):

```text
todo_index: OK
todo_lint: OK TODO.md=99324 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

## 4. Exact blockers / remaining work

- **Live bridge wiring is not done:** `tools/bridge_fwd_mont.ml` was not edited
  (active T11.135.1 OCaml WIP; exact lines 4357/4668/4680/4796/4840 recorded in
  the T11.118.13 receipt). The OCaml forward-Montgomery proof path has no
  modular-closure call site; wiring it requires editing that WIP after T11.135.1
  lands and a single refreeze (also due because `emit.rs` changed).
- Raw dump rows (292) are not in the span mod p; only the working+derived row
  system (322 rows) closes. `--mode modular` therefore remains fail-closed with
  the 9 exact remainder entries.
- No protected target was probed or spent; no sealed run was performed; no
  kernel verdict is claimed.
- The other review asks in the 2026-12-23 intake were recorded in `TODO.md`
  (and the corresponding labels/docs/receipts corrected); they were not
  implemented here.
