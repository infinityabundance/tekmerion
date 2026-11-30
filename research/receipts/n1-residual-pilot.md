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
