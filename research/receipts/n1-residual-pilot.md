# Receipt — N1: proof-term residuals over the native calculus (pilot)

- **Date:** 2026-11-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging` at `576b3d8` (no commits were made for this receipt)
- **New files:** `src/tools/holes.rs`, `src/bin/holes.rs`, `tests/holes.rs`
- **Registration:** one line in `src/tools/mod.rs` (`pub mod holes;`)
- **Not touched:** `TODO.md`, `src/native/**`, existing tests, `Cargo.*`, `tools/`, Lean files
- **Network / dependencies:** none used. `cargo --offline`, no new crates, no Python, no
  solver invocation. The only proofs consumed are the two committed native fixtures.

## Environment before the runs

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          38          66           0          17          87
Swap:            125          27          98
```

87 GB available, above the 3× the 12 G cap floor. Every cargo command below ran under
`tools/cap.sh 12G`, strictly one at a time and each reported `rc=0`. The recorded runs peaked
at 39 MB (holes test), 0 MB (native test), 77 MB (clippy) and 4 MB (the binary); the largest
group peak observed anywhere in the session was 3.7 GB during an earlier test compilation,
still well under the cap.

## What was built

`src/tools/holes.rs` is a documented pilot instrument over the five native rules:

- `PTerm` is a partial derivation over `refl`, `sym`, `trans`, `congr`, `bitblast`, and
  `hole`. Every node carries the exact `Term` it derives; a hole carries its goal and the
  goal's `Sort`.
- `Residual { holes, hole_type_complexity, failure_pairs, size }`.
- `Policy::GoalSize` and `Policy::Residual`, a declared budget in **node expansions**, and
  deterministic termination (budget spent, no holes, or no expandable hole).
- `Premise` (proposition + CNF blob + LRAT blob) is the premise-set interface. The two
  premises are read from the committed fixtures with `Premise::from_certificate`.
- `SearchOutcome::verify` converts a **complete** `PTerm` to a `Certificate` and runs
  `native::check`; a partial derivation returns `Verdict::Incomplete` and no certificate is
  built.

### Definitions (exact, as implemented)

| field | definition |
|---|---|
| `budget` | declared maximum number of node expansions |
| `expanded` | node expansions actually performed; `expanded <= budget` |
| `complete` | the `PTerm` has no `hole` nodes |
| `stuck` | the search stopped early because no hole admitted a rule application whose children are not already ancestors of that hole (the ancestor guard breaks `sym` and congruence loops) |
| `holes` | number of `hole` nodes, pre-order |
| `hole_type_complexity` | **total constructor count of the hole goals**: each `Term` variant is one node, so `x = y` contributes 3 and `(x + y) = (y + x)` contributes 7 |
| `failure_pairs` | `(hole goal, premise proposition)` pairs whose first-order unification failed; `Var` is a metavariable slot of its own width, `Const`/`Add`/`Sub`/`Eq`/`Not`/Booleans are rigid, sorts are checked, occurs check applied. A pair is a **diagnostic**, never a closure test |
| `size` | number of `PTerm` nodes, holes included |
| `checker_accept` | `native::check` accepted the converted certificate; `false` for every partial derivation, which builds no certificate |

Expansion order for a hole: fewest children first (`refl`/`bitblast`, then `congr`, then
`sym`, then `trans`), then rule rank, then lexicographic rendering of the child goals.
`trans` middles are the subterm closure of the goal and the premises at the goal's width,
sorted and deduplicated. `GoalSize` expands the largest hole goal; `Residual` expands the
hole whose expansion leaves the smallest `(holes, hole_type_complexity)`.

## Commands and verbatim output

All five commands were run from `/mnt/1tb_kingston/Tekmerion`.

### `tools/cap.sh 12G -- cargo test --offline --test holes`

```
    Finished `test` profile [optimized + debuginfo] target(s) in 0.00s
     Running tests/holes.rs (target/debug/deps/holes-aecce878693aafcd)

running 13 tests
test premise_construction_checks_kinds_and_propositions ... ok
test checker_rejects_a_complete_derivation_with_a_substituted_premise ... ok
test budget_zero_leaves_exactly_the_root_hole ... ok
test residual_matches_hand_computation ... ok
test hole_count_is_not_monotone_in_budget ... ok
test equal_budget_rows_expand_equally_when_both_are_incomplete ... ok
test residual_policy_beats_goal_size_on_the_frontier_probe ... ok
test partial_derivations_never_report_acceptance ... ok
test complete_derivations_pass_the_native_checker ... ok
test both_policies_terminate_at_a_declared_budget ... ok
test completeness_is_monotone_in_budget ... ok
test search_is_deterministic ... ok
test policies_coincide_on_reachable_goals ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s

cap.sh: group=3481236 rc=0 sampled_group_peak_rss_kb=39544 max_process_vmhwm_kb=27176
```

### `tools/cap.sh 12G -- cargo test --offline --test native`

```
    Finished `test` profile [optimized + debuginfo] target(s) in 0.00s
     Running tests/native.rs (target/debug/deps/native-0dbf69c56b9ff69e)

running 71 tests
test bitblast_refuses_non_boolean_proposition ... ok
test cert_bitblast_digest_kind_clash_is_rejected ... ok
test cert_blob_kind_must_match_reference ... ok
test cert_construct_rejects_unknown_theorem ... ok
test cert_equational_rule_requires_equality_conclusion ... ok
test cert_parse_blob_digest_mismatch ... ok
test cert_parse_blob_length_mismatch ... ok
test bitblast_agrees_with_semantics_on_small_cases ... ok
test cert_parse_empty_field ... ok
test cert_parse_missing_field ... ok
test cert_parse_refl_requires_dash ... ok
test cert_parse_rejects_bad_magic ... ok
test cert_parse_rejects_non_canonical_u32 ... ok
test cert_blob_lookup_checks_kind ... ok
test cert_parse_rejects_non_canonical_order ... ok
test cert_parse_rejects_non_canonical_usize ... ok
test cert_parse_rejects_records_after_end ... ok
test cert_parse_rejects_unknown_record ... ok
test cert_parse_requires_end_line ... ok
test cert_parse_truncation_boundaries_are_asserted ... ok
test cert_refl_requires_identical_equality ... ok
test cert_step_conclusion_must_be_boolean ... ok
test cert_unreferenced_blob_is_rejected ... ok
test checker_path_contains_no_process_spawning ... ok
test dimacs_acceptance_is_exactly_the_canonical_rendering ... ok
test dimacs_refuses_empty_input ... ok
test dimacs_refuses_extra_header_fields ... ok
test dimacs_refuses_fewer_clauses_than_declared ... ok
test dimacs_refuses_literal_beyond_variable_count ... ok
test dimacs_refuses_more_clauses_than_declared ... ok
test dimacs_refuses_non_canonical_variable_count ... ok
test dimacs_refuses_non_canonical_clause_count ... ok
test dimacs_refuses_tokens_after_clause_terminator ... ok
test dimacs_refuses_too_many_clauses ... ok
test dimacs_refuses_too_many_variables ... ok
test dimacs_refuses_unterminated_clause ... ok
test hand_built_ill_typed_terms_are_refused_not_panicked ... ok
test lrat_ambiguous_clauses_are_refused ... ok
test lrat_bad_hint_and_missing_empty_clause_are_rejected ... ok
test lrat_blank_line_is_malformed ... ok
test lrat_clause_id_shape_is_checked ... ok
test lrat_deletion_annotation_is_checked ... ok
test lrat_deletion_list_is_checked ... ok
test lrat_deletion_of_absent_or_repeated_clause_is_refused ... ok
test lrat_field_separators_are_strict ... ok
test lrat_lone_newline_is_truncated ... ok
test lrat_negative_zero_is_rejected ... ok
test lrat_rup_failures_are_refused ... ok
test lrat_small_refutation_accepts_and_deletion_is_honoured ... ok
test lrat_truncated_literal_and_hint_lists_are_refused ... ok
test refl_sym_trans_congr_are_sound_and_checked ... ok
test tamper_cycle_is_rejected ... ok
test tamper_duplicate_field_is_rejected ... ok
test lrat_truncation_is_rejected_directly ... ok
test tamper_duplicate_step_is_rejected ... ok
test tamper_missing_step_is_rejected ... ok
test tamper_unknown_rule_is_rejected ... ok
test term_grammar_refuses_unknown_and_ambiguous_encodings ... ok
test tamper_truncated_file_is_rejected ... ok
test trans_and_congr_shape_refusals_are_asserted ... ok
test tamper_trailing_bytes_are_rejected ... ok
test tamper_reused_proof_for_a_different_statement_is_rejected ... ok
test tamper_cnf_is_rejected ... ok
test proves_add_comm_8_natively ... ok
test tamper_flip_one_hint_is_rejected ... ok
test tamper_flip_one_hint_sign_is_rejected ... ok
test tamper_lrat_unknown_literal_is_rejected ... ok
test tamper_delete_a_clause_is_rejected ... ok
test tamper_lrat_trailing_garbage_is_rejected ... ok
test proves_sub_add_64_natively ... ok
test determinism_same_verdict_and_digest ... ok

test result: ok. 71 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=3481293 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

### `cargo fmt --check`

```
```

(no output, exit status 0)

### `tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings`

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.02s
cap.sh: group=3481414 rc=0 sampled_group_peak_rss_kb=77104 max_process_vmhwm_kb=51692
```

### `tools/cap.sh 12G -- cargo run --offline --bin holes`

The table below is the complete stdout of the run. Cargo's two progress lines
(`Finished ...`, `Running target/debug/holes`) and the `cap.sh:` summary are stderr and are
reproduced after the table.

```
# N1 residual pilot: proof-term search with typed holes, native calculus
# policy order: GoalSize then Residual, at equal budget
# goal add_comm_8: (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# goal sub_add_64: (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# goal congr_add_comm_8: (eq bv8 (add bv8 (add bv8 (var bv8 x) (var bv8 y)) (var bv8 z)) (add bv8 (add bv8 (var bv8 y) (var bv8 x)) (var bv8 z)))
# goal congr_sub_add_64: (eq bv64 (add bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 z)) (add bv64 (var bv64 x) (var bv64 z)))
# goal sym_sub_add_64: (eq bv64 (var bv64 x) (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)))
# goal probe_x_eq_y_bv8: (eq bv8 (var bv8 x) (var bv8 y))
# goal probe_frontier_8: (eq bv8 (add bv8 (var bv8 y) (var bv8 x)) (add bv8 (add bv8 (var bv8 z) (var bv8 w)) (var bv8 v)))
# a partial derivation is never a proof claim; checker_accept is false for it
policy goal budget expanded complete holes hole_complexity failure_pairs checker_accept
GoalSize add_comm_8 0 0 false 1 7 1 false
Residual add_comm_8 0 0 false 1 7 1 false
GoalSize add_comm_8 1 1 true 0 0 0 true
Residual add_comm_8 1 1 true 0 0 0 true
GoalSize add_comm_8 2 1 true 0 0 0 true
Residual add_comm_8 2 1 true 0 0 0 true
GoalSize add_comm_8 4 1 true 0 0 0 true
Residual add_comm_8 4 1 true 0 0 0 true
GoalSize add_comm_8 8 1 true 0 0 0 true
Residual add_comm_8 8 1 true 0 0 0 true
GoalSize add_comm_8 16 1 true 0 0 0 true
Residual add_comm_8 16 1 true 0 0 0 true
GoalSize sub_add_64 0 0 false 1 7 1 false
Residual sub_add_64 0 0 false 1 7 1 false
GoalSize sub_add_64 1 1 true 0 0 0 true
Residual sub_add_64 1 1 true 0 0 0 true
GoalSize sub_add_64 2 1 true 0 0 0 true
Residual sub_add_64 2 1 true 0 0 0 true
GoalSize sub_add_64 4 1 true 0 0 0 true
Residual sub_add_64 4 1 true 0 0 0 true
GoalSize sub_add_64 8 1 true 0 0 0 true
Residual sub_add_64 8 1 true 0 0 0 true
GoalSize sub_add_64 16 1 true 0 0 0 true
Residual sub_add_64 16 1 true 0 0 0 true
GoalSize congr_add_comm_8 0 0 false 1 11 2 false
Residual congr_add_comm_8 0 0 false 1 11 2 false
GoalSize congr_add_comm_8 1 1 false 1 7 1 false
Residual congr_add_comm_8 1 1 false 1 7 1 false
GoalSize congr_add_comm_8 2 2 true 0 0 0 true
Residual congr_add_comm_8 2 2 true 0 0 0 true
GoalSize congr_add_comm_8 4 2 true 0 0 0 true
Residual congr_add_comm_8 4 2 true 0 0 0 true
GoalSize congr_add_comm_8 8 2 true 0 0 0 true
Residual congr_add_comm_8 8 2 true 0 0 0 true
GoalSize congr_add_comm_8 16 2 true 0 0 0 true
Residual congr_add_comm_8 16 2 true 0 0 0 true
GoalSize congr_sub_add_64 0 0 false 1 11 2 false
Residual congr_sub_add_64 0 0 false 1 11 2 false
GoalSize congr_sub_add_64 1 1 false 1 7 1 false
Residual congr_sub_add_64 1 1 false 1 7 1 false
GoalSize congr_sub_add_64 2 2 true 0 0 0 true
Residual congr_sub_add_64 2 2 true 0 0 0 true
GoalSize congr_sub_add_64 4 2 true 0 0 0 true
Residual congr_sub_add_64 4 2 true 0 0 0 true
GoalSize congr_sub_add_64 8 2 true 0 0 0 true
Residual congr_sub_add_64 8 2 true 0 0 0 true
GoalSize congr_sub_add_64 16 2 true 0 0 0 true
Residual congr_sub_add_64 16 2 true 0 0 0 true
GoalSize sym_sub_add_64 0 0 false 1 7 2 false
Residual sym_sub_add_64 0 0 false 1 7 2 false
GoalSize sym_sub_add_64 1 1 false 1 7 1 false
Residual sym_sub_add_64 1 1 false 1 7 1 false
GoalSize sym_sub_add_64 2 2 true 0 0 0 true
Residual sym_sub_add_64 2 2 true 0 0 0 true
GoalSize sym_sub_add_64 4 2 true 0 0 0 true
Residual sym_sub_add_64 4 2 true 0 0 0 true
GoalSize sym_sub_add_64 8 2 true 0 0 0 true
Residual sym_sub_add_64 8 2 true 0 0 0 true
GoalSize sym_sub_add_64 16 2 true 0 0 0 true
Residual sym_sub_add_64 16 2 true 0 0 0 true
GoalSize probe_x_eq_y_bv8 0 0 false 1 3 2 false
Residual probe_x_eq_y_bv8 0 0 false 1 3 2 false
GoalSize probe_x_eq_y_bv8 1 1 false 1 3 2 false
Residual probe_x_eq_y_bv8 1 1 false 1 3 2 false
GoalSize probe_x_eq_y_bv8 2 2 false 2 10 4 false
Residual probe_x_eq_y_bv8 2 2 false 2 10 4 false
GoalSize probe_x_eq_y_bv8 4 4 false 3 17 5 false
Residual probe_x_eq_y_bv8 4 4 false 2 10 4 false
GoalSize probe_x_eq_y_bv8 8 8 false 3 17 5 false
Residual probe_x_eq_y_bv8 8 8 false 3 17 5 false
GoalSize probe_x_eq_y_bv8 16 11 false 2 10 4 false
Residual probe_x_eq_y_bv8 16 11 false 2 10 4 false
GoalSize probe_frontier_8 0 0 false 1 9 1 false
Residual probe_frontier_8 0 0 false 1 9 1 false
GoalSize probe_frontier_8 1 1 false 1 9 1 false
Residual probe_frontier_8 1 1 false 1 9 1 false
GoalSize probe_frontier_8 2 2 false 2 16 2 false
Residual probe_frontier_8 2 2 false 2 16 2 false
GoalSize probe_frontier_8 4 4 false 3 23 4 false
Residual probe_frontier_8 4 4 false 1 9 1 false
GoalSize probe_frontier_8 8 8 false 5 33 6 false
Residual probe_frontier_8 8 8 false 3 19 4 false
GoalSize probe_frontier_8 16 16 false 7 35 10 false
Residual probe_frontier_8 16 16 false 5 25 7 false
# failure pairs at budget 16 (hole goal, premise proposition)
# GoalSize probe_x_eq_y_bv8 | (eq bv8 (var bv8 y) (add bv8 (var bv8 y) (var bv8 x))) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# GoalSize probe_x_eq_y_bv8 | (eq bv8 (var bv8 y) (add bv8 (var bv8 y) (var bv8 x))) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# GoalSize probe_x_eq_y_bv8 | (eq bv8 (add bv8 (var bv8 y) (var bv8 x)) (var bv8 x)) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# GoalSize probe_x_eq_y_bv8 | (eq bv8 (add bv8 (var bv8 y) (var bv8 x)) (var bv8 x)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# Residual probe_x_eq_y_bv8 | (eq bv8 (var bv8 y) (add bv8 (var bv8 y) (var bv8 x))) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# Residual probe_x_eq_y_bv8 | (eq bv8 (var bv8 y) (add bv8 (var bv8 y) (var bv8 x))) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# Residual probe_x_eq_y_bv8 | (eq bv8 (add bv8 (var bv8 y) (var bv8 x)) (var bv8 x)) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# Residual probe_x_eq_y_bv8 | (eq bv8 (add bv8 (var bv8 y) (var bv8 x)) (var bv8 x)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# GoalSize probe_frontier_8 | (eq bv8 (add bv8 (var bv8 y) (var bv8 x)) (var bv8 w)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# GoalSize probe_frontier_8 | (eq bv8 (var bv8 w) (add bv8 (var bv8 z) (var bv8 w))) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# GoalSize probe_frontier_8 | (eq bv8 (var bv8 w) (add bv8 (var bv8 z) (var bv8 w))) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# GoalSize probe_frontier_8 | (eq bv8 (var bv8 v) (var bv8 w)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# GoalSize probe_frontier_8 | (eq bv8 (add bv8 (add bv8 (var bv8 z) (var bv8 w)) (var bv8 v)) (var bv8 x)) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# GoalSize probe_frontier_8 | (eq bv8 (add bv8 (add bv8 (var bv8 z) (var bv8 w)) (var bv8 v)) (var bv8 x)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# GoalSize probe_frontier_8 | (eq bv8 (var bv8 x) (var bv8 w)) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# GoalSize probe_frontier_8 | (eq bv8 (var bv8 x) (var bv8 w)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# GoalSize probe_frontier_8 | (eq bv8 (var bv8 v) (add bv8 (var bv8 z) (var bv8 w))) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# GoalSize probe_frontier_8 | (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x))) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# Residual probe_frontier_8 | (eq bv8 (add bv8 (var bv8 z) (var bv8 w)) (add bv8 (var bv8 x) (var bv8 y))) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# Residual probe_frontier_8 | (eq bv8 (var bv8 w) (var bv8 v)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# Residual probe_frontier_8 | (eq bv8 (var bv8 x) (add bv8 (add bv8 (var bv8 z) (var bv8 w)) (var bv8 v))) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# Residual probe_frontier_8 | (eq bv8 (var bv8 x) (add bv8 (add bv8 (var bv8 z) (var bv8 w)) (var bv8 v))) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# Residual probe_frontier_8 | (eq bv8 (var bv8 w) (var bv8 x)) <> (eq bv8 (add bv8 (var bv8 x) (var bv8 y)) (add bv8 (var bv8 y) (var bv8 x)))
# Residual probe_frontier_8 | (eq bv8 (var bv8 w) (var bv8 x)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
# Residual probe_frontier_8 | (eq bv8 (add bv8 (var bv8 z) (var bv8 w)) (var bv8 v)) <> (eq bv64 (sub bv64 (add bv64 (var bv64 x) (var bv64 y)) (var bv64 y)) (var bv64 x))
```

stderr of the run (verbatim):

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
     Running `target/debug/holes`
cap.sh: group=3481467 rc=0 sampled_group_peak_rss_kb=4004 max_process_vmhwm_kb=4376
```

## Findings, read off the table

1. **Both fixture identities close in one expansion by both policies.** `add_comm_8` and
   `sub_add_64` rows `budget 1` show `expanded=1 complete=true holes=0 ... checker_accept=true`.
   With budget 0 both show a single hole of complexity 7 and one failed premise (the other
   fixture's proposition, refused by width).

2. **Reachable congruence/symmetry goals need exactly two expansions**:
   `congr_add_comm_8`, `congr_sub_add_64` and `sym_sub_add_64` are complete at budget 2 with
   `checker_accept=true`; at budget 1 each has one hole of complexity 7 and one failure pair.
   These are real multi-step derivations (a `congr` or `sym` node over a `bitblast` leaf) and
   the converted certificates are accepted by `native::check`.

3. **The two policies coincide on every goal reachable within this premise set** (asserted by
   `policies_coincide_on_reachable_goals`). Each frontier there has one hole, so selection
   order cannot matter.

4. **The policies diverge on an unreachable frontier probe.** For `probe_frontier_8 =
   y + x = (z + w) + v` (semantically false, so no complete derivation exists here):

   | budget | GoalSize `(holes, complexity)` | Residual `(holes, complexity)` |
   |---:|---|---|
   | 4 | (3, 23) | (1, 9) |
   | 8 | (5, 33) | (3, 19) |
   | 16 | (7, 35) | (5, 25) |

   After `sym` and one `trans`, the frontier holds the closable 8-bit premise proposition next
   to a larger open goal. `GoalSize` keeps expanding the larger goal; `Residual` spends the
   same expansion on the premise and closes it. `checker_accept` is `false` in every one of
   these rows: neither policy turns the probe into a proof.

5. **`holes` is not monotone in the budget.** Expanding a hole by `trans` replaces it with two
   holes. For `probe_x_eq_y_bv8` under `GoalSize` the hole count is 1 (budget 1), 2
   (budget 2), 3 (budget 8), 2 (budget 16). Completeness *is* monotone (asserted by
   `completeness_is_monotone_in_budget`); the residual's hole count is not. This is a finding,
   not a defect, and it is asserted as such in `hole_count_is_not_monotone_in_budget`.

6. **The search can stop early without a complete derivation.** `probe_x_eq_y_bv8` stops at
   `expanded=11` for both policies at budget 16 (`stuck`): no remaining hole admits a rule
   application that does not reproduce an ancestor. The table prints the same expanded count
   for both policies there; the equal-expansion claim is tested on `probe_frontier_8` at
   budgets 2, 4, 8 and 16, where both policies spend the whole budget.

7. **The honesty path is exercised positively and negatively.** Every complete row is
   `checker_accept=true` through `native::check`. The test
   `checker_rejects_a_complete_derivation_with_a_substituted_premise` builds a structurally
   complete derivation whose premise attaches the 8-bit commutativity CNF to `x = y`; the
   search completes, `Certificate::new` accepts the structure, and `native::check` refuses it
   with `R-N51` (`CnfMismatch`). No partial derivation ever yields a certificate.

## What is measured, and what is a proxy

**Measured** (deterministic read-outs of the produced artefacts): `expanded`, `complete`,
`holes`, `hole_type_complexity`, `size`, the pair count, and `checker_accept` (the literal
answer of `native::check`, plus the accepted proposition in the tests).

**Proxy or heuristic:**

- `hole_type_complexity` is a *size* of the hole goals, not a difficulty measure. Two holes of
  equal constructor count can differ wildly in how hard they are to close.
- `failure_pairs` is a *unification diagnostic*, not an elaborator's type error. Variables are
  metavariables, so a pair can be a trivial width clash (several rows above pair a `bv8` goal
  with the `bv64` premise). It is not a measure of "how close" a premise was.
- The two policies are hand-written heuristics over a two-premise set. `GoalSize` and
  `Residual` are not learned, not trained, and not tuned on a held-out set.
- The budget is a count of node expansions, not wall-clock time, tokens, or kernel calls. It
  is comparable across the two policies because both are counted the same way.
- The premise set is the two committed fixtures. No CNF/LRAT was generated in this session and
  no solver was run, so the reachable fragment is exactly the congruence closure of those two
  equations.

## What this does NOT establish

- **It is a pilot on small identities in the native calculus, not s2n-bignum tasks.** The
  goals are two committed fixture propositions, three congruence/symmetry variants of them, and
  two constructed probes. Nothing here measures a machine-code verification task, and no
  s2n-bignum statement was attempted.
- **No model is involved.** There is no policy network, no token budget, no rollout. This is
  **not** the F4 arm and must not be reported as one. A `GoalSize` loss on the probe is a
  statement about two hand-written heuristics on a false goal; it is **not** evidence about
  model-guided search, and it is not evidence that a learned residual would help.
- **The two policies are heuristics, not a learned residual.** `Residual` is a fixed ordering
  over `(holes, hole_type_complexity)` with a deterministic tie-break.
- **A complete derivation is not a proof until the checker says so.** The instrument reports
  `checker_accept`; the test with the substituted premise shows a structurally complete
  derivation that the checker refuses. Nothing here changes the trusted base, and
  `src/native/**` was not modified.
- **The premise set is fixed by the committed fixtures.** The pilot cannot close a goal whose
  canonical CNF/LRAT is not already present. A goal that needs a *new* bitblast premise, or a
  chain that needs `trans` through a middle term not in the subterm closure, is simply
  unreachable here — that is a limit of the premise set, not a claim that the goal is false or
  hard.
- **The residual is not a difficulty metric.** No correlation with proof effort, kernel calls,
  or human effort is measured. R10's separation of numeric and typed residuals is respected:
  nothing here is subtracted or summed into a reward.
- **No claim about N1 being complete.** N1's comparison leg exists for these goals at this
  budget; extending it to real tasks, learned policies, or a model budget is separate work.

## Reproduction notes

- The table is deterministic: `search_is_deterministic` compares the full row and the `PTerm`
  for every goal, policy and budget used here.
- The two fixture `.cert` files are `include_str!`-ed into the binary and tests; nothing is
  read from `.bench/` or from the environment at run time.
- `.bench/n1-*.log` holds the raw run logs from this session; `.bench/` is git-ignored and no
  benchmark artefact is committed.

---

# R7: the proof-term channel

- **Date:** 2026-11-30
- **Branch / HEAD:** `staging` at `c98dea7` (no commits were made for this extension)
- **Changed files:** `src/tools/holes.rs`, `src/bin/holes.rs`, `tests/holes.rs`, this receipt
- **Not touched:** `src/native/**`, existing tests, `Cargo.*`, `TODO.md`, Lean files

The same pilot search now exposes a proof-term channel, without changing the search
semantics or the N1 table.

## What was added

`ChannelSample` is one read-out of a partial derivation (`PTerm::channel(&premises)`):

| field | definition |
|---|---|
| `holes` | number of `hole` nodes, pre-order; equal to `Residual::holes` |
| `hole_types` | hole count per required sort. Keys use the existing renderings: `Bool` from `Sort::name()`, and `bv{w}` for `Sort::BitVec(w)` — the term grammar's own spelling of that sort in `Term::render`. In this fragment every rule conclusion is Boolean, so the map is `{"Bool": holes}`; the width-carrying spelling is kept so a future non-Boolean hole is not silently flattened to `BitVec` |
| `proof_term_size` | number of `PTerm` nodes, holes included; equal to `Residual::size` |
| `certificate_progress` | `(closed_conclusions, closed_conclusions + holes)`, where a *closed conclusion* is a node that carries a rule (a conclusion the search has committed to). Complete ⇒ `(size, size)`; partial ⇒ first component strictly smaller |
| `progress` | `closed_conclusions / (closed_conclusions + holes)`, derived from `certificate_progress`. Exactly `1.0` for a complete derivation, strictly below `1.0` for a partial one. **It is a progress proxy, not a probability**: no ensemble, no calibration, no claim that `0.5` means "half likely" |
| `failure_pairs` | length of `Residual::failure_pairs`, i.e. the number of `(hole goal, premise)` unification failures |

`Search` is the same run as the free `search` function (`search` is now
`Search::new(..).run()`), with two additions:

- `Search::record_channels(true)` sets the series toggle. The default is off.
- `Search::channel_series()` returns the samples of the last run. Convention: with the
toggle on, the length is **`expanded + 1`** — sample 0 is the initial root hole, sample
`k` is the state after `k` expansions. With the toggle off the slice is empty.

A `trans` expansion replaces one hole with one rule node and two holes, so
`proof_term_size` grows by exactly 2 and `holes` by 1; a `sym`/`congr` expansion grows the
term by 1; a `refl`/`bitblast` expansion leaves the size unchanged (and removes a hole).
This is asserted by `channel_proof_term_size_grows_by_the_trans_split`.

## Default output is unchanged

Captured before the change and again after it, stdout only:

```
$ tools/cap.sh 12G -- cargo run --offline --quiet --bin holes > .bench/r7-default-before.txt   # before the change
$ tools/cap.sh 12G -- cargo run --offline --quiet --bin holes > .bench/r7-default-after.txt
$ diff -u .bench/r7-default-before.txt .bench/r7-default-after.txt
$ sha256sum .bench/r7-default-before.txt .bench/r7-default-after.txt
14f76f218d64515c94222ce84a0f59878cccf30f32395744cb9a4cc1c3750752  .bench/r7-default-before.txt
14f76f218d64515c94222ce84a0f59878cccf30f32395744cb9a4cc1c3750752  .bench/r7-default-after.txt
```

The diff is empty and the digests match: the default 121-line table is byte-identical.
`channel_recording_does_not_change_the_search` also asserts, for every goal, policy and
budget, that recording produces the identical `SearchOutcome`.

## Verbatim `--channel` output

Command (stdout only; `--quiet` suppresses cargo's status lines, and stderr held only
`cap.sh: group=3516949 rc=0 sampled_group_peak_rss_kb=4500 max_process_vmhwm_kb=4560`):

```
$ tools/cap.sh 12G -- cargo run --offline --quiet --bin holes -- --channel
```

The default 121-line block is printed first and is unchanged; the appended block is:

```
# R7 proof-term channel: goal probe_frontier_8, budget 16
# step 0 is the root hole; step k is the state after k expansions
# policy GoalSize expanded=16 complete=false stuck=false
step holes types size progress failures
0 1 Bool:1 1 0.0000 1
1 1 Bool:1 2 0.5000 1
2 2 Bool:2 4 0.5000 2
3 2 Bool:2 5 0.6000 2
4 3 Bool:3 7 0.5714 4
5 3 Bool:3 8 0.6250 4
6 4 Bool:4 10 0.6000 5
7 4 Bool:4 11 0.6364 5
8 5 Bool:5 13 0.6154 6
9 5 Bool:5 14 0.6429 6
10 6 Bool:6 16 0.6250 8
11 6 Bool:6 17 0.6471 7
12 5 Bool:5 17 0.7059 7
13 5 Bool:5 18 0.7222 7
14 6 Bool:6 20 0.7000 8
15 6 Bool:6 21 0.7143 8
16 7 Bool:7 23 0.6957 10
# policy Residual expanded=16 complete=false stuck=false
step holes types size progress failures
0 1 Bool:1 1 0.0000 1
1 1 Bool:1 2 0.5000 1
2 2 Bool:2 4 0.5000 2
3 1 Bool:1 4 0.7500 1
4 1 Bool:1 5 0.8000 1
5 2 Bool:2 7 0.7143 3
6 2 Bool:2 8 0.7500 3
7 2 Bool:2 9 0.7778 3
8 3 Bool:3 11 0.7273 4
9 3 Bool:3 12 0.7500 4
10 3 Bool:3 13 0.7692 4
11 4 Bool:4 15 0.7333 5
12 4 Bool:4 16 0.7500 5
13 4 Bool:4 17 0.7647 5
14 5 Bool:5 19 0.7368 7
15 5 Bool:5 20 0.7500 7
16 5 Bool:5 21 0.7619 7
```

The goal is `probe_frontier_8`, the unreachable probe where N1 already showed the policy
divergence, at the largest declared budget. The block is informative exactly there:

- Both policies spend all 16 expansions and neither completes.
- `Residual` performs its first leaf closure at step 3: holes fall 2 → 1 while the term
  size is unchanged (a `refl`/`bitblast` rule replaces a hole). Under the N1 mechanism this
  is the closable premise hole left next to a larger open goal by the `trans` split.
  `GoalSize` does not close anything until step 12 (holes 6 → 5, size unchanged) — nine
  expansions later — and ends with 7 holes against `Residual`'s 5, the same divergence the
  N1 table reports at budget 16.
- `progress` is **not monotone**. A `trans` split adds two holes for one rule node, so
  `GoalSize` goes `0.6000` (step 4) → `0.6250` (5) → `0.6000` (6). The channel reports this;
  it does not define a reward and nothing sums or differences these values.
- `types` is `Bool:n` throughout: in this fragment every rule conclusion is a Boolean
  proposition, so the sort channel cannot distinguish hole types beyond `Bool`.

## Tests added (18 total in `tests/holes.rs`)

- `channel_hole_types_sum_to_holes` — the type counts sum to `holes`; `proof_term_size`,
  `failure_pairs` and `certificate_progress` agree with `Residual`/`size` for every goal,
  policy and budget; an empty derivation has an empty type map.
- `channel_proof_term_size_grows_by_the_trans_split` — on `probe_x_eq_y_bv8` the `sym`
  expansion grows the term by 1, and the `trans` split grows it by exactly 2 while the hole
  count rises by 1.
- `certificate_progress_is_one_only_for_a_complete_derivation` — exactly `1.0` (and
  `(size, size)`) for every complete row, strictly below `1.0` (and first component
  strictly smaller) for every partial row, with a non-vacuous count of complete rows.
- `channel_series_length_is_expansions_plus_one` — the documented convention holds for every
  goal, policy and budget; the last sample equals the final term's channel; the toggle-off
  series is empty and its outcome is identical.
- `channel_recording_does_not_change_the_search` — recording and not recording produce the
  identical `SearchOutcome` on every row.

## Honest boundary

- **This is a channel over a pilot search.** The goals are the two committed native
  fixtures, three congruence/symmetry variants, and two constructed probes; the premise set
  is those two fixtures. No s2n-bignum task is involved.
- **It is not fed to a model.** No policy reads `ChannelSample`; there is no training, no
  rollout, no reward. This is R7's *channel*, not an F4 arm, and nothing here measures a
  model's use of it.
- **`progress` is a proxy, not a probability.** It is the fraction of derivation nodes that
  carry a rule rather than a hole; it can fall when a `trans` split adds holes, and it is
  not calibrated against anything.
- **`hole_types` is degenerate in this fragment.** Every hole goal is Boolean, so the map is
  `{"Bool": n}`. The channel records sort names, not proposition shapes; a richer hole-type
  channel would key on the goal terms and is future work.
- **`failure_pairs` is a count.** The pairs themselves are in `Residual`; the channel keeps
  only the size so a per-step series stays cheap. As in N1, the unification is a diagnostic,
  not a closure test.
- **No verification claim is added.** The channel never touches `native::check`; acceptance
  still comes only from the existing `verify` path.
