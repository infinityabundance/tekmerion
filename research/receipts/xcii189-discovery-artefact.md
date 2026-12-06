# XCII.189 — the discovery artefact `tekmerion-discovery-001/` and the sealing protocol (T11.40.9.6, T11.40.9.2)

**Status: the inspectable artefact and the sealed-pilot protocol are written, and
the Rust-only reproduction passes. Nothing is committed or pushed. No HOL capture
was run in this task; the sealed capture cited is XCII.185's, extracted from its
console, not re-measured here.**

Branch `staging` (already checked out). Files created: `tekmerion-discovery-001/**`
(new, 20 files) and this receipt. No source, test, `TODO.md`, `coverage.csv`,
existing receipt, or HOL file is touched. No branch is created.

## 1. Resources (`AGENTS.md` §7a)

Before any work (`free -g`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          92           0          15         106
Swap:            125          22         103
```

Before any work (`cat /proc/pressure/memory`):

```
some avg10=0.00 avg60=0.00 avg300=0.25 total=1053215052
full avg10=0.00 avg60=0.00 avg300=0.23 total=1044591388
```

After the runs (`free -g`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          18          75           0          32         107
Swap:            125          23         102
```

After the runs (`cat /proc/pressure/memory`):

```
some avg10=0.00 avg60=0.00 avg300=0.12 total=1055162977
full avg10=0.00 avg60=0.00 avg300=0.12 total=1046538923
```

Disk after the runs: `/dev/nvme1n1p1 1.3T 1.1T 158G 88% /mnt/1tb_kingston`
(158 GB free, above the 3 GB floor). Every heavy command ran through
`tools/cap.sh`, one process at a time. No cap fired. Cap lines, verbatim:

```
cap.sh: group=913746 rc=0 sampled_group_peak_rss_kb=176652 max_process_vmhwm_kb=191012   # reproduce.sh --skip-hol (5 probe binaries, 12G)
cap.sh: group=913856 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0             # xcii183 solver report (--nocapture, 12G)
cap.sh: group=913893 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0             # xcii184 derivation record (--nocapture, 12G)
cap.sh: group=914711 rc=0 sampled_group_peak_rss_kb=176688 max_process_vmhwm_kb=191024   # reproduce.sh --skip-hol (second run, re-runnability)
```

A second `--skip-hol` run reproduced the same summary (`binaries_run=5
ok_blocks=5 failed_blocks=0 cargo_rc=0`, `reproduce: OK`), so the script is
re-runnable. The group peak on the second run is the test-execution phase;
the compile phase was already warm.

**No sealed capture was run in this task.** The 3 G capture is at most one per
task and the decisive capture already exists (XCII.185); re-running it would spend
the budget without changing a value. `reproduce.sh --hol` is provided and was not
executed here.

## 2. What was generated

```
tekmerion-discovery-001/
  PROTOCOL.md          # sealed pilot (T11.40.9.2): freeze, withholding, audited access, egress off, sealing order
  CLAIMS.md            # explicit claims and non-claims, with file:line pointers
  SOUNDNESS.md         # stamped kernel, axiom mask, zero hyps, prelude provenance, no mk_thm
  manifest.json        # generated: 19 artefacts {path, sha256, bytes} + sealed artifact/snapshot
  inputs/inputs.json   # task id, arch, object/query paths + SHA-256 (binaries not copied)
  semantic-certificates/{derivation-record,domain-partition,solver-report}.txt + README.md
  discovery/{initial-invariant,residual-history,discovered-refinement,final-proof}.md
  baselines/{ablation,static-symbolic}.md
  results/{capture.json,coverage.md}
  reproduce.sh         # POSIX sh, executable
  build_manifest.py    # generates and verifies manifest.json
  README.md
```

`results/capture.json` was extracted programmatically from
`.bench/xcii185/final/capture.log` (the `CAPTURE_OUTCOME=` line), not typed.

## 3. Reproduction output (`sh tekmerion-discovery-001/reproduce.sh --skip-hol`)

```
== reproduce tekmerion-discovery-001 (mode=skip-hol) ==
== resources ==
               total        used        free      shared  buff/cache   available
Mem:             125          18          75           0          32         107
Swap:            125          23         102
some avg10=0.00 avg60=0.00 avg300=0.15 total=1055162067
full avg10=0.00 avg60=0.00 avg300=0.15 total=1046538014

== pre-flight memory guard (class=test) ==
mem_guard: available_gb=107 full_avg10=0.00 class=test class_cap_gb=12 recommended_gb=32 chosen_gb=12 verdict=allow reason=ok

== Rust-only probes (tools/cap.sh 12G) ==
    Finished `test` profile [optimized + debuginfo] target(s) in 0.02s
     Running tests/xcii179_monomials_w.rs (target/debug/deps/xcii179_monomials_w-ccfa76ea282724cd)

running 6 tests
test a_pivot_substitution_inside_a_monomial_is_exact ... ok
test the_discovered_generator_is_named_by_the_residual_monomials ... ok
test the_exponential_ghost_records_initial_value_and_contribution ... ok
test the_exponential_ghost_steps_by_b_when_the_index_steps_by_one ... ok
test the_frame_is_a_difference_and_has_no_remainder_atom ... ok
test the_madd_discovery_returns_a_candidate_with_the_discovery_branch ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/xcii181_exit_transport.rs (target/debug/deps/xcii181_exit_transport-41f211cc1a858c06)

running 3 tests
test all_four_obligations_are_still_real_subgoals ... ok
test the_exactness_obligation_derives_the_bound_from_the_word_bounds ... ok
test the_exit_conservation_is_discharged_from_the_transported_invariant ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.72s

     Running tests/xcii183_solver_completeness.rs (target/debug/deps/xcii183_solver_completeness-3f3e46b6e024433b)

running 6 tests
test a_heuristic_failure_is_not_reported_as_inconsistency ... ok
test a_separating_functional_proves_inconsistency ... ok
test budget_exhaustion_is_its_own_outcome ... ok
test the_greedy_path_fails_but_the_complete_solver_finds_the_integer_solution ... ok
test the_path_is_recorded_for_each_outcome ... ok
test the_solver_is_deterministic ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/xcii184_representation.rs (target/debug/deps/xcii184_representation-dd95e34d3055c962)

running 8 tests
test a_frozen_value_needs_provenance ... ok
test a_relabelling_is_checked_and_a_wrong_one_is_recorded ... ok
test a_transition_potential_replays_its_step ... ok
test the_domain_partition_concludes_the_whole_array_difference ... ok
test the_four_constructors_have_distinct_admissible_rules ... ok
test the_real_madd_relations_carry_a_checked_derivation ... ok
test the_remainder_ghost_records_its_construction ... ok
test without_non_overlap_the_partition_is_unsupported ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/xcii187_ablation.rs (target/debug/deps/xcii187_ablation-ee99095fbb112f8c)

running 6 tests
test degree_one_admits_no_degree_two_monomial ... ok
test one_ghost_per_memory_index_expression ... ok
test the_ablation_has_four_arms_at_equal_budget ... ok
test the_default_behaviour_is_unchanged ... ok
test the_full_configuration_finds_the_candidate ... ok
test without_the_ghost_the_remainder_probe_obstructs ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=913746 rc=0 sampled_group_peak_rss_kb=176652 max_process_vmhwm_kb=191012

== summary ==
binaries_run=5 ok_blocks=5 failed_blocks=0 cargo_rc=0

reproduce: OK
```

## 4. Manifest generation and verification

```
$ python3 tekmerion-discovery-001/build_manifest.py
manifest: wrote manifest.json (19 artefacts, sealed subgoals=5, snapshot=c2865cfa407c)
inputs: object=efbcd67b4041 query=a5c73a3d1528
$ python3 tekmerion-discovery-001/build_manifest.py --verify
sealed artefact OK: .bench/xcii185/final/emitted.tactic 45a33956ffce6a220da161b5e19c5a1ec16d02728c6f1d1091bd6bb90782daac 400537
snapshot recorded: c2865cfa407c5d19df440cbe1f47694f4641961fad6e0a0133592eb9b6afc042 25975 (no standalone file)
manifest verify: OK (19 artefacts)
```

The verifier was also checked against a deliberate mismatch on a throwaway copy:
appending one line to a copy of `README.md` produced
`MISMATCH README.md: expected …/4257 got …/4266`, `manifest verify: FAILED`, and
exit 1. The project copy was not modified.

The sealed values in the manifest are extracted from
`.bench/xcii185/final/capture.log`, not typed: artifact `45a33956…` (400537 B) is
re-hashed from `.bench/xcii185/final/emitted.tactic`, and the snapshot
`c2865cfa…` (25975 B) is read from the `CAPTURE_OUTCOME` JSON. The two input
hashes are computed from the object and query files.

## 5. What is in the artefact (the honest state)

- `CLAIMS.md` states explicitly: coverage stays **253/898**; the `madd` theorem is
  **not proved**; the capture is `Residual` at **5** subgoals; the discovered
  `W*C` equals Harrison's line-128 term, so `madd` is engineering, not blind
  discovery; and **no advantage over prior art is established**.
- `SOUNDNESS.md` records the stamped kernel `.bench/hol-light-stamp3`, the axiom
  mask `{ETA_AX=1, SELECT_AX=2, INFINITY_AX=3}`, the zero-hypothesis replay of the
  253 accepted rows, the prelude `.bench/xcii34/gen` (with hashes and the
  `.bench/xcii34/gen_x54.py` provenance), and the textual absence of `mk_thm` /
  `new_axiom` / `FAIL_TAC` on the capture path. It also names what could not be
  verified.
- `PROTOCOL.md` defines the sealed pilot and the rule that the pilot is sealed
  **before** anyone reads a non-`madd` family's human proof. It is a protocol, not
  a claim that a pilot ran.
- `baselines/static-symbolic.md` says `not run` and states what a real run would
  require; it fabricates no experiment.
- `baselines/ablation.md` transcribes the XCII.187 2×2 table with the receipt
  cited; it does not re-measure it.
- `discovery/final-proof.md` records the four kernel-accepted exit obligations and
  the five inner goals that remain open.

## 6. What was verified and what was not

**Verified:** the five Rust probe binaries pass (25 tests, 5 `test result: ok`
blocks, `cargo_rc=0`); the manifest rebuilds and verifies on a second pass; the
verifier fails on a deliberate mismatch; the artifact hash `45a33956…` and size
400537 B match the real `.bench/xcii185/final/emitted.tactic`; the input hashes
are computed from the files; `git status` shows only the new artefact directory
and this receipt.

**Not verified (and stated in the artefact):** the `madd` final theorem (it does
not exist); the 253/253 axiom-mask replay (read from
`research/receipts/xcii25-dependency-closed-replay.json`, not re-run); the
snapshot bytes as a standalone file (only the hash and length are recorded); the
kernel binary's reproducibility (the "no rebuild" rule prevents it); the
`253/253` and `121/121` distinction is quoted from the receipt. No sealed pilot
was run.

## 7. git status

```
$ git --no-optional-locks status --short
?? research/receipts/xcii189-discovery-artefact.md
?? tekmerion-discovery-001/
$ git --no-pager diff --stat
(no tracked file modified)
```

No commit, no push, no branch created. `TODO.md`, `coverage.csv`, source, tests
and HOL files are untouched.
