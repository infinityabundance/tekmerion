# XCII.606 — the shared bridge, second hardening pass (goal-directed transfer)

Task **T11.102.13**. Repository `/mnt/1tb_kingston/Tekmerion`, branch
`staging`, starting HEAD `cb87623` (observed with `git --no-pager log -1
--oneline`). No commit, push, branch switch or tag was made. No subagent was
spawned.

The reviewer's five production improvements for
`research/dev-corpus/shared/x25_bridge.ml`:

1. goal-directed semantic dependency analysis instead of the grammar-only
   filter;
2. incremental resource-bounded parsing (`max_monomials` checked during the
   parse, not after it);
3. stable mathematical fact identities instead of candidate indices;
4. an explicit distinction between irrelevant and unsupported hypotheses;
5. per-fact certified contribution to the target closure (contributing versus
   unused).

## 0. Resource record

Before the runs:

```text
$ free -g
total        used        free      shared  buff/cache   available
Mem:             125          30          22           0          73          94
Swap:            125           0         124
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme0n1p1  1.3T  1.2T   76G  95% /mnt/1tb_kingston
```

The OCaml compile/link/self-check and the Rust suite all ran through
`tools/cap.sh`:

| run | purpose | cap | `sampled_group_peak_rss_kb` | `max_process_vmhwm_kb` |
|---|---|---|---|---|
| `x25_bridge_selfcheck` | build + run of the 44 assertions | 3G / 900 s | 306404 | 306532 |
| `cargo test --offline` (required run) | Rust suite | 12G | 225604 | 146040 |
| `cargo test --offline` (saved-log rerun) | full-log inspection | 12G | 225328 | 146048 |

No cap fired. No HOL Light proof build or s2n-bignum `make` was run.

## 1. Files changed

| path | change |
|---|---|
| `research/dev-corpus/shared/x25_bridge.ml` | all five improvements; backwards-compatible API retained |
| `tools/x25_bridge_selfcheck.ml` | 22 new assertions (44 total), new marker checks |
| `research/receipts/xcii606-bridge-v2.md` | this receipt |

No `src/` or `tests/` file needed a change: the existing marker fields keep their
names and order and all new fields/lines are additive. `grep` over `src/`,
`tests/` and `tools/` found the only Rust consumer is the call to
`DEV_TRANSFER_ALL_REPORT` in `src/tools/emit.rs`; nothing parses
`DEV_TRANSFER_BRIDGE`. `research/dev-corpus/mod/dev_moduli_mod.ml` was not
touched and was not regenerated (the bridge API it opens is preserved; the
generator was not changed).

Digests observed after editing:

```text
678fda9cd6478c1d06c561c0c4fee62a2b7b986f63f45ad022e8b445cb27adf2  research/dev-corpus/shared/x25_bridge.ml
481b6efeff3b83a7b49924573906ee72601746f70d942a5ff0584426afb54a37  tools/x25_bridge_selfcheck.ml
```

## 2. What changed in `x25_bridge.ml`

### 2.1 Goal-directed dependency closure (review point 1)

New definitions:

* `dev_atoms : term -> term list` — normalises the semantic atoms to the
  underlying `val _` / `bitval _` applications, so `&(val w)` in a real
  hypothesis matches `val w` in a num target; numerals are not atoms.
* `type dev_closure = { dev_closure_target_atoms; dev_closure_indices;
  dev_closure_ths; dev_closure_atoms; dev_closure_truncated }`.
* `dev_dependency_closure ?(budget = 100000) target ths : dev_closure` — starts
  from the target's atoms, repeatedly selects a hypothesis that mentions an
  atom in the current set and adds its other atoms, stopping at a fixpoint or
  at the selection budget.
* `dev_transfer_audit ?budget ?max_monomials ?name ?target ths` — the `?target`
  argument is optional; without it the historical grammar-only selection is
  unchanged. With `~target:concl`, the closure selects the transferred subset.
* `dev_lhs_atom` and `dev_rhs_atoms` expose the defined/consumed atoms used by
  the contribution record.

`DEV_TRANSFER_ALL` and `DEV_TRANSFER_ALL_REPORT` now pass `~target:concl`
(the tactic receives `(asms, concl)`), so the live tactics use the
goal-directed path. The old grammar predicate `dev_candidate` and
`dev_linear_shape` remain separate and unchanged.

### 2.2 Incremental resource bounds (review point 2)

`dev_lin` is now `dev_lin ?(max_monomials = max_int) tm`. The parser charges
each emitted monomial immediately and raises `Dev_budget_exceeded
max_monomials` as soon as the bound would be crossed; the previous post-parse
`List.length pos + List.length neg > max_monomials` check in `dev_transfer_th`
was removed. The failure constructor and its `dev_failure_label` /
`dev_failure_detail` rendering are unchanged. `dev_parse_numeq` was factored
out of `dev_transfer_th` so the audit can obtain the typed parse failure for an
unsupported shape without proving anything.

### 2.3 Stable fact identities (review point 3)

`dev_fact_id : term -> string` hashes a canonical rendering of the conclusion
term (`string_of_term`) into a compact `f<hex>` identity. Failure and
unsupported-failure records now use `name ^ ":" ^ dev_fact_id (concl th)` as
their tag instead of `name ^ "#" ^ index`; `dev_outcome_id` uses the same
content-derived identity. The tag is invariant under reordering the assumption
list.

### 2.4 Irrelevant versus unsupported (review point 4)

New record `type dev_outcome` with per-input-hypothesis fields:

```text
dev_outcome_id
dev_outcome_status              (* "transferred" | "irrelevant" | "unsupported" | "failed" *)
dev_outcome_supported           (* grammar-valid *)
dev_outcome_in_closure
dev_outcome_contribution        (* string list *)
dev_outcome_failure_label
dev_outcome_failure_detail
```

New `dev_audit` fields (historical fields kept unchanged):

```text
dev_total; dev_irrelevant; dev_unsupported; dev_contributing; dev_unused;
dev_target_atoms; dev_has_target; dev_closure_truncated;
dev_outcomes; dev_unsupported_failures
```

Classification rules:

* outside the target closure (when a target is supplied) or a different-domain
  shape (`num` equation, word equation, non-equation) — `irrelevant`, not a
  failure;
* a real-arithmetic equation whose shape is outside the grammar — `unsupported`,
  with the typed exception (`Dev_non_integral_atom` / `Dev_shape_unsupported` /
  `Dev_not_an_equation`) retained in `dev_unsupported_failures` and in the
  outcome's label/detail;
* a grammar candidate that was attempted and failed (e.g. `BudgetExceeded`,
  `ProofFailed`) — `failed`, still in `dev_failures` exactly as before;
* a successful transfer — `transferred`.

The marker output is additive. `DEV_TRANSFER_BRIDGE` keeps its existing field
names and order through `failures=[…]`, then appends `irrelevant=`,
`unsupported=`, `contributing=`, `unused=`. Two new lines were added:
`DEV_TRANSFER_UNSUPPORTED count=… failures=[…]` and
`DEV_TRANSFER_CONTRIBUTION target=[…] contributing=… unused=…
transferred=[id:contribution;…]`.

### 2.5 Certified contribution to closure (review point 5)

For every transferred fact, `dev_outcome_contribution` records:

* `target:<atom>` when the fact's defined left-hand atom is in the target's
  atoms;
* `eq:<fact-id><atom>` when its defined atom appears in the right-hand atoms of
  another transferred fact;
* `unused` when neither applies (a closure member that feeds nothing), or
  `untargeted` when no target was supplied;
* `outside-closure`, `not-candidate`, or `unsupported` for the non-transferred
  statuses.

`dev_contributing` and `dev_unused` count the transferred facts with a
non-`unused` contribution versus those marked `unused`; the contribution line
lists the transferred facts.

## 3. Self-check (`tools/x25_bridge_selfcheck.ml`)

New assertions added (all 22 historical assertions remain):

```text
closure_selects_minimal_subset
closure_target_atoms_match
goal_audit_transfers_closure
goal_audit_irrelevant_outside_closure
grammar_valid_outside_closure_is_irrelevant
goal_audit_contributing
contribution_record_present
contribution_target_feed
unused_contribution_reported
incremental_budget_stops_before_later_shape_error
incremental_transfer_budget_is_budget
stable_fact_ids_distinct
stable_fact_ids_reorder_invariant
fact_ids_not_candidate_indices
irrelevant_unsupported_distinguished
unsupported_keeps_typed_label
unsupported_failure_record
irrelevant_status
marker_existing_fields_ordered
marker_additive_fields
marker_contribution_line
marker_unsupported_line
```

The incremental-budget assertion parses
`&(val ai) + &(val bi) + (ri:real)` with `max_monomials:1` and requires
`Dev_budget_exceeded 1` before the later unsupported `ri` is visited (the old
post-parse implementation would have reported `ShapeUnsupported` first).
The stable-identity assertion compares failure tags for `[hA; hProd]` versus
`[hProd; hA]` and checks that no `#` index appears. The closure assertions use
the synthetic chain `hG1: &(val wg) = &(val ag) + &1`, `hG2: &(val ag) =
&(val bg) + &1`, `hG3: &(val qg) = &(val pg) + &1` and target
`val wg = val bg + 2`; closure selects `{hG1, hG2}` and marks `hG3` irrelevant.

### 3.1 Build and run commands (verbatim)

The stamped x86 prelude from `.bench/xcii34/gen` and `hol_lib.cmxa` from
`.bench/hol-light-stamp3` were used in the git-ignored workdir
`.bench/xcii606/gen`. The exact commands executed were:

```text
cp research/dev-corpus/shared/x25_bridge.ml .bench/xcii606/gen/x25_bridge.ml
cp tools/x25_bridge_selfcheck.ml .bench/xcii606/gen/x25_bridge_selfcheck.ml
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen -I +unix -c x25_bridge.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlopt.byte -pp 'camlp5r pa_lexer.cmo pa_extend.cmo q_MLast.cmo -I "/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3" pa_j.cmo' -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen -I +unix -c x25_bridge_selfcheck.ml -w -a
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin/ocamlfind ocamlopt -package zarith,unix -linkpkg /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/hol_lib.cmxa -I /mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 -I /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_prelude_x86.cmx x25_bridge.cmx x25_bridge_selfcheck.cmx -o x25_bridge_selfcheck.exe
env PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/bin:/usr/bin:/bin CAML_LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs LD_LIBRARY_PATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib/stublibs:/usr/lib/x86_64-linux-gnu OCAMLPATH=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3/_opam/lib HOLLIGHT_DIR=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3 /mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 900 3G -- /mnt/1tb_kingston/Tekmerion/.bench/xcii606/gen/x25_bridge_selfcheck.exe > /mnt/1tb_kingston/Tekmerion/.bench/xcii606/selfcheck.log 2>&1
```

The assertion lines from `.bench/xcii606/selfcheck.log` (verbatim, filtering
the HOL Light proof-search chatter):

```text
OK   shape_lemmas_loaded
OK   candidate_accepts_shape
OK   candidate_accepts_product
OK   candidate_skips_num
OK   candidate_skips_bound
OK   candidate_skips_word
     mixed: count=2 considered=2 skipped=3 failed=0
OK   mixed_transferred_two
OK   mixed_considered_two
OK   mixed_skipped_three
OK   mixed_no_failures
OK   shape_A_transfers
OK   shape_A_conclusion
OK   product_transfers
OK   product_conclusion
OK   pow_is_shape_unsupported
OK   nospace_neg_rejected
OK   nospace_neg_is_shape_unsupported
OK   raw_lhs_is_non_integral
OK   bound_is_not_equation
OK   budget_fires
OK   audit_records_typed_failure
OK   closure_selects_minimal_subset
OK   closure_target_atoms_match
OK   goal_audit_transfers_closure
OK   goal_audit_irrelevant_outside_closure
OK   grammar_valid_outside_closure_is_irrelevant
OK   goal_audit_contributing
OK   contribution_record_present
OK   contribution_target_feed
OK   unused_contribution_reported
OK   incremental_budget_stops_before_later_shape_error
OK   incremental_transfer_budget_is_budget
OK   stable_fact_ids_distinct
OK   stable_fact_ids_reorder_invariant
OK   fact_ids_not_candidate_indices
OK   irrelevant_unsupported_distinguished
OK   unsupported_keeps_typed_label
OK   unsupported_failure_record
OK   irrelevant_status
     marker: DEV_TRANSFER_COUNT=2 DEV_TRANSFER_BRIDGE count=2 considered=2 skipped=3 failed=0 failures=[] irrelevant=3 unsupported=0 contributing=0 unused=0 DEV_TRANSFER_UNSUPPORTED count=0 failures=[] DEV_TRANSFER_CONTRIBUTION target=[] contributing=0 unused=0 transferred=[f5f3bfa45ebd94feb:untargeted;f67391518265b2912:untargeted]
OK   marker_has_count
OK   marker_existing_fields_ordered
OK   marker_additive_fields
OK   marker_contribution_line
OK   marker_unsupported_line
X25_BRIDGE_SELFCHECK checks=44 fail=0
cap.sh: group=503103 rc=0 sampled_group_peak_rss_kb=306404 max_process_vmhwm_kb=306532
```

Exit status 0.

## 4. Rust suite (required command, verbatim tail)

Command:

```text
tools/cap.sh 12G -- cargo test --offline 2>&1 | tail -30
```

Output:

```text
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=271 no=1 unknown=0
evidence_key: available=0 unavailable=272
proof_key: available=0 unavailable=272
construction_key: available=0 unavailable=272
observation_key: available=0 unavailable=272
collection_key: unknown reason=unavailable-observation-key n=272 type=ordered-log
evidence_key_admitted 0 refused 272
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 46 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=0 unavailable=0 current_artifact_superseded=0
freeze_authenticity: no
bindings: statement=272/272 executable=272/272 certificate=226/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=0/272 engine=0/272 configuration=0/272 ledger=272/272 observation=272/272 transcript=0/272 verdict=272/272
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=775b747d06c0a110eaa534ce5c25486cb33a94a39edb00fbc5ab283f1e806536
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=5055a5ee000d5363d759205caab88c0de28e3435aea9b083a4eda345c0bb9243
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=504110 rc=101 sampled_group_peak_rss_kb=225604 max_process_vmhwm_kb=146040
```

The saved full-log rerun (`.bench/xcii606/cargo-test.log`) shows every other
target `test result: ok`, including `tests/bridge_failure_taxonomy.rs`
(`1 passed; 0 failed`); the only failure is the known pre-existing
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`.

## 5. Receipt lint, git status and diff stat

Command:

```text
python3 tools/receipt_lint.py 2>&1 | tail -12
```

Output:

```text
334: [no-commit-claim] tactics plus `p256_alt.answer` / `madd.answer`, and the test log. No commit or push.
REFUSED receipts/xcii589-montmul-core.md
  361: [no-commit-claim] `residual-n4*.txt`, and `arm-manifest.json`. No commit or push.
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 5 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The five offenders named by `python3 tools/receipt_lint.py 2>&1 | grep REFUSED`
are the pre-existing ones (`xcii572`, `xcii576`, `xcii582`, `xcii583`,
`xcii589`); this receipt is not an offender.

Commands:

```text
git --no-optional-locks status --short
git --no-pager diff --stat
```

Output:

```text
 M research/dev-corpus/shared/x25_bridge.ml
 M tools/x25_bridge_selfcheck.ml
?? research/receipts/xcii606-bridge-v2.md
 research/dev-corpus/shared/x25_bridge.ml | 444 ++++++++++++++++++++++++++++++++++++++++++++-------
 tools/x25_bridge_selfcheck.ml            | 148 ++++++++++++++++++++++-
 2 files changed, 535 insertions(+), 57 deletions(-)
```

## 6. What was not run or verified

* **No live mod / Montgomery / madd capture or probe was rerun.** The new
  `~target` path is exercised by the self-check on synthetic hypotheses, not
  by re-capturing the varlen-mod answer or the ARM probes. The previously
  recorded 18/16/100 transfer counts (XCII.602) are not claimed to be unchanged
  under the goal-directed filter, because they were not re-measured here.
* **No HOL Light proof build and no `make` in an s2n-bignum tree** was run.
* **`dev_moduli_mod.ml` was not regenerated.** `tools/dev_corpus_mod.py` was not
  changed and no byte-identity check was run; the bridge API it uses is
  retained.
* **No `src/` or `tests/` change** was made or needed; the additive marker
  format was checked against the grep hits and the Rust suite.
* **No sealed capture, census refresh, clippy run, or `receipt_state.sh`
  invocation** was performed (only the explicitly requested commands were
  run).
* The self-check was compiled with the existing stamped x86 prelude in
  `.bench/xcii34/gen`; the ARM prelude was not rebuilt or exercised.
