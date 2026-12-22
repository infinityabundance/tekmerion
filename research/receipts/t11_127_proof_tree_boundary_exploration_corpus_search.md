# T11.127.2–.6 proof-tree metrics, construction boundary, theory exploration, generated corpus and measurable-progress search

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `fb92f43400b7b21acb5bf7ec7c6dded0397e0824`.
- **Date:** 2026-12-22.
- **Scope:** native Rust implementations, one CLI, schemas, decision record, tests and deterministic measured outputs for T11.127.2, T11.127.3, T11.127.4, T11.127.5 and T11.127.6. Everything here is **not on the verdict path**. No HOL Light or OCaml build/proof was run. Protected paths were not opened; `tools/bridge_fwd_mont.ml` and the active OCaml root-elimination WIP were not read or edited. No `.py` file was created, edited, renamed or deleted. No dependency was added (`Cargo.toml`/`Cargo.lock` unchanged). Worktree edits await orchestrator verification/publication; checkboxes in `TODO.md` remain open.
- **Limitations first:** all arithmetic is exact `BigInt`/rational arithmetic and exact symbolic linear algebra; these are concrete/symbolic native checks, not HOL Light kernel theorems. The proof-tree report reads committed failure-run diagnostics (run_rc=5, verdict_checked=False) and does not claim a closed proof. The search prototype runs on synthetic weighted-carry tasks and transfers to a synthetic unseen `sub_borrow_conservation` fixture only; transfer to sealed closures was not probed (exact blocker recorded). Corpus programs are synthetic limb-pipeline programs in the native grammar, not emitted machine code. Certificate/memory byte counts are canonical-JSON structural accounting, not RSS or kernel allocations.

## 1. Changed and added files

Tracked modifications:

- `src/tools/mod.rs` — declares the five new tool modules.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated after adding five additive schemas (81 schemas total).
- `TODO.md` — progress notes only; all T11.127 boxes remain open.

Added:

- `src/tools/proof_tree_metrics.rs`, `src/tools/construction_boundary.rs`, `src/tools/theory_exploration.rs`, `src/tools/instruction_corpus.rs`, `src/tools/progress_search.rs`.
- `src/bin/t11_127.rs` — native CLI with subcommands `proof-tree-metrics`, `construction-boundary`, `theory-exploration`, `instruction-corpus`, `progress-search`.
- `schemas/tekmerion.proof-tree-metrics.v1.json`, `schemas/tekmerion.construction-boundary.v1.json`, `schemas/tekmerion.theory-learning.v1.json`, `schemas/tekmerion.instruction-corpus.v1.json`, `schemas/tekmerion.progress-search.v1.json`.
- `research/decisions/0038-construction-boundary-and-discovered-level.md`.
- `research/construction-boundary.json` — committed machine-readable boundary declaration.
- `tests/t11_127_proof_tree.rs`, `tests/t11_127_construction_boundary.rs`, `tests/t11_127_theory_exploration.rs`, `tests/t11_127_instruction_corpus.rs`, `tests/t11_127_progress_search.rs`.
- `research/receipts/t11_127_proof_tree_boundary_exploration_corpus_search.md` (this receipt).
- `research/receipts/t11_127_measurements/` — raw outputs (`free_before_build.txt`, `build.txt`, `tests_new.txt`, `tests_touched_schema_parity.txt`, `proof_tree_metrics_measurements.json`, `proof_tree_metrics_measurements.md`, `construction_boundary_declaration.json`, `theory_exploration_measurements.json`, `instruction_corpus_sample.json`, `progress_search_measurements.json`, `schema_baseline_write.txt`, `schema_conformance.json`, `schema_conformance.txt`, `oracle_parity.txt`, `port_parity.txt`, `git_status.txt`, `git_status_py.txt`, `proof_consultations_check.txt`, `receipt_lint.txt`).

All evidence blobs in this change are far below 8,388,608 bytes (largest raw file is `tests_new.txt` at 64,396 bytes).

## 2. T11.127.2 — proof-tree metrics tracker

Implemented in `src/tools/proof_tree_metrics.rs` with schema `tekmerion.proof-tree-metrics/1`. It parses actual committed logs under `research/receipts/t11_135_1-measurements/` (both diagnostic `tree_counters=...` lines, capture-marker summaries including the `bad_nonempty_histogram` maximum key, and marker streams `bridge:entry`, `bridge:done`, `bridge:split:node`, `bridge:solve_residual:bad_nonempty:N`). It records:

- `outer_branches` (`bridge:entry` count / `entries=` / `outer_branches=`),
- `branch_completions` (`bridge:done` count / `dones=` / `branch_completions=`),
- `split_nodes` (`bridge:split:node` count / `split_nodes=`),
- `max_binary_atoms_per_branch` (maximum recorded residual binary atom count / histogram key).

Fail-closed refusals verified by `tests/t11_127_proof_tree.rs`: malformed/missing/duplicate/negative counters, completions exceeding entries, `bridge:done` without an open entry, malformed marker suffixes, unknown `bridge:` labels, conflicting summary-vs-marker counters and missing files are refused. `compare_runs` reports exact integer deltas and `atoms_reduced_percent_x100`; a candidate is `progress` only when `max_binary_atoms_per_branch` strictly falls and no tree metric rises. Any rise is reported as `tree_rising` and never as progress.

Actual extracted numbers from committed logs (`proof_tree_metrics_measurements.json`/`.md`):

| run | outer_branches | branch_completions | split_nodes | max_binary_atoms_per_branch |
|---|---:|---:|---:|---:|
| `branch33_fix_dev_run.out` | 33 | 32 | 41 | 34 |
| `branch33_dev_run.out` | 33 | 32 | 40 | 34 |
| `dev_run.out` | 33 | 32 | 40 | 34 |
| `dev_run_marker_summary.txt` | 33 | 32 | 40 | 34 |

The three committed comparisons (`dev_run.out`, `branch33_dev_run.out`, `dev_run_marker_summary.txt` -> `branch33_fix_dev_run.out`) all record `verdict=tree_rising`, `atoms_reduced=0`, `split_nodes_delta=1`, `outer_branches_delta=0`. The tracker therefore does **not** present the committed fix run as progress. Synthetic marker fixtures in the tests verify the positive case: baseline `(2,2,1,12)` -> candidate `(2,2,0,4)` gives `verdict=progress`, `atoms_reduced=8`, `split_nodes_delta=-1`, `atoms_reduced_percent_x100=6666`; a rising tree with lower atoms gives `tree_rising`/`progress=false`.

`doctrine_progress` outputs and its existing parity fixture were deliberately left unchanged so existing tests/fixtures stay green; the new tracker is additive.

## 3. T11.127.3 — declared construction boundary

- Decision record: `research/decisions/0038-construction-boundary-and-discovered-level.md`.
- Declaration: `research/construction-boundary.json` (schema `tekmerion.construction-boundary/1`).
- Native checker: `src/tools/construction_boundary.rs` (`t11_127 construction-boundary [--json|--check] [--file PATH]`).
- Tests: `tests/t11_127_construction_boundary.rs`.

The frozen primitive set has 11 entries: `kernel`, `instruction_semantics`, `primitive_inference_rules`, `exact_arithmetic`, `exact_linear_algebra`, `linear_programming`, `integer_rounding`, `unification`, `anti_unification`, `induction_schema`, `search`. A declaration must list exactly this set with matching written-once category, `written_once=true` and `domain_content=false`. Capabilities beyond it must have `construction_level="discovered"` and a discovery log with source certificates, anti-unification pattern, conjecture, induction base/step, checker, committed receipt evidence, `human_proof_leakage=false` and ordered construction steps referencing only frozen primitives or earlier discovered capabilities. Unknown/undeclared primitives, removed frozen primitives, domain-specific ids/tokens, disallowed categories, missing logs, bad evidence paths, human-proof leakage, unknown/cyclic steps, missing construction levels and planless/unrecorded violations are refused.

The forward-Montgomery bridge hand-written lines and telescoping advice (`tools/bridge_fwd_mont.ml`, including `FWD_WC_TEL_2`/`FWD_WC_TEL_3` named in `TODO.md`) are recorded as two `recorded_wrong_side_of_boundary` violations with a removal plan for T11.127.1/T11.127.7; the OCaml WIP was not edited. The first declared discovered capability is `weighted_carry_telescope` with discovery log `discovery-0001-weighted-carry-telescope`, constructed only from `anti_unification`, `exact_linear_algebra`, `induction_schema` and `exact_arithmetic`.

Verbatim checker line:

```text
construction_boundary: OK primitives=11 frozen=11 discovered_capabilities=1 recorded_violations=2
```

## 4. T11.127.4 — theory exploration and library learning

Implemented in `src/tools/theory_exploration.rs` with schema `tekmerion.theory-learning/1`. It collects 16 verified self-generated weighted-carry certificates from the existing generic fixture constructor: widths 2..9 for `add_carry_conservation` (coefficient 1) and `cmul_weighted_scalar` (coefficient 3), base 10. Each instance is independently checked by the existing concrete weighted-carry telescope and symbolic exact linear certificate checkers.

Anti-unification: least general generalisation (`lgg`) of the per-instance row and target term shapes matches all 16 instances (`matched_instances=16`, `shared_row_term_count=5`, `all_weights_are_powers=true`, `all_intermediate_carries_cancelled=true`, `all_boundary_carries_two=true`; row pattern variables=1 / nodes=12, target pattern variables=2 / nodes=11).

Generic induction check: exact symbolic linear algebra over formal `B`, `c` and symbolic width parameter `n` verifies the base case (`n=1`, local row equals aggregate target) and the step case (`target(n+1) = target(n) + B^n * row(n)` with exact cancellation of intermediate carry `k_n`). Recorded flags: `base_verified=true`, `step_verified=true`, `symbolic_n=true`, `intermediate_carry_cancelled=true`, `target_terms_base=5`, `target_terms_step=8`, `concrete_widths_verified=9` (widths 1..9 re-checked against exact integer symbolic certificates). Honest label in the report: symbolic-exact native linear algebra, not a HOL Light kernel theorem.

The lemma `weighted_carry_telescope` is filed with `discovery-0001-weighted-carry-telescope`, `human_proof_leakage=false`, 16 source certificates and four construction steps; the library JSON round-trips and tampering with the statement invalidates the digest. Measured reuse of this library lemma across the 16 instances (`theory_exploration_measurements.json`):

- `lemma_reuses=16`;
- steps without library = 104 (`width+1` per instance), steps with library = 16, `steps_reduced=88`;
- certificate bytes without library = 20,543, with library = 3,312, `certificate_bytes_reduced=17,231`;
- every application verified (`all_verified=true`).

Verified literature comparison (`literature_comparison` in the report; metadata fetched from `http://export.arxiv.org/api/query` on 2026-12-22; no failed fetch, irrelevant query hits discarded, full PDFs not read):

- QuickSpec — Moa Johansson, Nicholas Smallbone, "Conjectures, Tests and Proofs: An Overview of Theory Exploration", 2021, `arXiv:2109.03721`, https://arxiv.org/abs/2109.03721 (query `all:QuickSpec`).
- Hipster — Moa Johansson, Dan Rosen, Nicholas Smallbone, Koen Claessen, "Hipster: Integrating Theory Exploration in a Proof Assistant", 2014, `arXiv:1405.3426`, https://arxiv.org/abs/1405.3426 (query `all:Hipster+theory+exploration`; unrelated hits discarded).
- DreamCoder — Kevin Ellis et al., "DreamCoder: Growing generalizable, interpretable knowledge with wake-sleep Bayesian program learning", 2020, `arXiv:2006.08381`, https://arxiv.org/abs/2006.08381 (query `all:DreamCoder`).
- LEGO-Prover — Haiming Wang et al., "LEGO-Prover: Neural Theorem Proving with Growing Libraries", 2023, `arXiv:2310.00656`, https://arxiv.org/abs/2310.00656 (query `all:LEGO-Prover`).
- Cautionary LEGO-Prover case study — Ian Berlot-Attwell, Frank Rudzicz, Xujie Si, "LLM Library Learning Fails: A LEGO-Prover Case Study", 2025, `arXiv:2504.03048`, https://arxiv.org/abs/2504.03048.
- Cautionary library-reuse study — Ian Berlot-Attwell, Frank Rudzicz, Xujie Si, "Library Learning Doesn't: The Curious Case of the Single-Use \"Library\"", 2024, `arXiv:2410.20274`, https://arxiv.org/abs/2410.20274.

Comparison notes in the report are scoped honestly: this prototype performs deterministic symbolic anti-unification/induction on its own certificate family, whereas QuickSpec uses term enumeration/random testing, Hipster explores Isabelle/HOL theories, DreamCoder uses wake-sleep neural library learning, and LEGO-Prover grows an LLM-proposed Lean lemma library; the two cautionary studies motivate counting exact reuse rather than assuming it.

## 5. T11.127.5 — system-generated instruction corpus

Implemented in `src/tools/instruction_corpus.rs` with schema `tekmerion.instruction-corpus/1` and a seeded SplitMix64 PRNG (no external dependency). Grammar operations: carry-chained add, borrow-chained sub, mask, shift-left, shift-right, select, and multi-stage compositions. Each program's specification is produced by the exact arithmetic oracle: `BigInt` carry/borrow arithmetic and exact 64-bit word mask/shift/select equations, with each equation independently re-checked (`ExactEquation::holds`).

Deterministic sample report (`instruction_corpus_sample.json`), seed `83139490129903617` (`0x01275eed00000001`):

- 5 generated entries (one per difficulty 1..5) and 1 synthetic private-labelled fixture; no private/protected corpus path is opened;
- oracle cases = 11, exact equations checked = 60, `all_equations_hold=true`;
- separation passed: generated count 5, private count 1, prefixes `gen-`/`private-` valid, ids disjoint, sources valid;
- provenance ledger records generator version `tekmerion-instruction-corpus/1`, PRNG `SplitMix64`, seed, per-level configs, six item digest triples and `ledger_digest=178db6d90fa8012c4eb42c1e8beba2baebbd21b730459a5917a46460fc67c0b1`;
- difficulty ladder nondecreasing: levels 1..5 have max widths [2,3,4,5,8], max stages [1,2,2,3,4], allowed-op counts [2,3,5,6,6]; capability score mapping 0/9->1, 10/24->2, 25/49->3, 50/99->4, 100/200->5;
- sample programs: `gen-d1-s2654435768-i0` width 2 stages 1 `add_carry`; `gen-d2-s1013904243-i0` width 3 stages 1 `sub_borrow`; `gen-d3-s3668340010-i0` width 2 stages 2 `mask,shl`; `gen-d4-s2027808485-i0` width 3 stages 2 `shr,sub_borrow`; `gen-d5-s387276956-i0` width 4 stages 3.

Tests verify determinism from seed/config, exact-oracle correctness and tampered-equation rejection, generated/private separation refusals, capability-scaled difficulty and CLI reproducibility.

## 6. T11.127.6 — measurable-progress proof search

Implemented in `src/tools/progress_search.rs` with schema `tekmerion.progress-search/1`. Primitives: `simulate`, `linearise`, `eliminate`, `round`, `split`, `apply_library_lemma`, `induct`. Each step records before/after guidance (free binary atoms, rank deficiency, obstruction support, residual degree, canonical memory bytes, score). Linear obstructions from `find_obstruction` are turned into subgoals; binary splits close both exact branches and verify the certificate replay.

Measured scenario totals (`progress_search_measurements.json`), synthetic tasks only:

- library growth: 0 lemmas before exploration -> 1 lemma `weighted_carry_telescope` after; `reuses_in_search=7`, `reuse_measured=true`;
- training tasks (9 scenarios: 6 telescope tasks, 1 binary-obstruction task, 1 scaled/round task, 1 induction task):
  - library disabled: closed 9/9, total steps 29 (declared 29, discovered 0), discovered fraction 0, certificate bytes 2,472, subgoals 3 created / 3 resolved, peak guidance memory 512 bytes;
  - library enabled: closed 9/9, total steps 23 (declared 17, discovered 6), discovered fraction `26.08%` (`2608` basis-100), certificate bytes 2,019, library reuses 6, subgoals 3 / 3;
- synthetic unseen `sub_borrow_conservation` transfer (width 7 base 16 and width 5 binary task):
  - library disabled: closed 2/2, total steps 9, discovered fraction 0, certificate bytes 856, subgoals 3 / 3;
  - library enabled: closed 2/2, total steps 8 (declared 7, discovered 1), discovered fraction `12.50%` (`1250`), certificate bytes 642, library reuses 1, subgoals 3 / 3;
- across all scenarios: certificate bytes disabled = 3,328, enabled = 2,661; peak guidance memory = 891 bytes; every step exercised all seven primitives.

Exact blocker recorded in the report: transfer to sealed closures on unseen families is **not** measured because protected target probing is forbidden and no sealed closure was opened; the search prototype is not wired into the OCaml/HOL Light verdict path or the active T11.135.1 bridge WIP. Tests verify schema validity, determinism, obstruction-to-subgoal resolution, guidance trace presence, discovered-fraction arithmetic, library growth/reuse and synthetic unseen transfer.

## 7. Commands and verbatim outputs

### 7.1 `free -g` before build

```text
               total        used        free      shared  buff/cache   available
Mem:             125          27          97           0           1          97
Swap:            125          62          62
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   45G  97% /mnt/1tb_kingston
```

Available memory 97 GiB >= 3 x 8 GiB cap. Raw file: `research/receipts/t11_127_measurements/free_before_build.txt`.

### 7.2 Build and new tests under `tools/cap.sh 8G`

Commands (environment `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0`, `-j1`):

```sh
tools/cap.sh 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --no-run --test t11_127_proof_tree --test t11_127_construction_boundary --test t11_127_theory_exploration --test t11_127_instruction_corpus --test t11_127_progress_search
tools/cap.sh 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --no-fail-fast --test t11_127_proof_tree --test t11_127_construction_boundary --test t11_127_theory_exploration --test t11_127_instruction_corpus --test t11_127_progress_search
tools/cap.sh 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --no-fail-fast --test t11_134_8_hardening_schema_lifecycle --test t11_131_9_port_parity
```

Verbatim decisive lines (raw files `build.txt`, `tests_new.txt`, `tests_touched_schema_parity.txt`):

```text
    Finished `test` profile [unoptimized] target(s) in 0.03s
cap.sh: group=1463878 rc=0 sampled_group_peak_rss_kb=29592 max_process_vmhwm_kb=34148 elapsed_s=0.062
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
cap.sh: group=1433099 rc=0 sampled_group_peak_rss_kb=3528748 max_process_vmhwm_kb=3617776 elapsed_s=121.597
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.80s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.70s
cap.sh: group=1461561 rc=0 sampled_group_peak_rss_kb=526152 max_process_vmhwm_kb=359104 elapsed_s=24.038
```

### 7.3 Schema baseline, conformance and required gates

```sh
./target/debug/schema_conformance --write-baseline tests/t11_134_8_support/schema_baseline.json
./target/debug/schema_conformance --root . --json
./target/debug/schema_conformance --root .
./target/debug/receipt_lint research/receipts
./target/debug/oracle_parity --verify-freeze --root .
./target/debug/port_parity --root . --check
git status --porcelain -- '*.py'
wc -l research/axis-a/proof-consultations.jsonl
```

Verbatim outputs (`schema_baseline_write.txt`, `schema_conformance.txt`, `schema_conformance.json`, `oracle_parity.txt`, `port_parity.txt`, `git_status_py.txt`, `proof_consultations_check.txt`, `receipt_lint.txt`):

```text
schema_conformance: wrote baseline tests/t11_134_8_support/schema_baseline.json (81 schema(s))
schema_conformance: ok (81 schema(s), breaking=0, additive=0)
```

From `schema_conformance.json`: `"additive_changes":0,"breaking_changes":0,"errors":[],"evolution":[],"ok":true,"schema_count":81`.

```text
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
0 research/axis-a/proof-consultations.jsonl
```

`git status --porcelain -- '*.py'` produced no lines (0 lines in `git_status_py.txt`). All 29 `ORACLE_FREEZE_OK` lines are in `oracle_parity.txt`.

Receipt lint final line (`receipt_lint.txt`):

```text
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

### 7.4 Measurement CLI runs

```sh
./target/debug/t11_127 proof-tree-metrics --root . --json > research/receipts/t11_127_measurements/proof_tree_metrics_measurements.json
./target/debug/t11_127 proof-tree-metrics --root . --markdown > research/receipts/t11_127_measurements/proof_tree_metrics_measurements.md
./target/debug/t11_127 construction-boundary --check
./target/debug/t11_127 construction-boundary --json > research/receipts/t11_127_measurements/construction_boundary_declaration.json
./target/debug/t11_127 theory-exploration --json > research/receipts/t11_127_measurements/theory_exploration_measurements.json
./target/debug/t11_127 instruction-corpus --json > research/receipts/t11_127_measurements/instruction_corpus_sample.json
./target/debug/t11_127 progress-search --json > research/receipts/t11_127_measurements/progress_search_measurements.json
```

Verbatim checker output:

```text
construction_boundary: OK primitives=11 frozen=11 discovered_capabilities=1 recorded_violations=2
```

## 8. What is deliberately not claimed

- No HOL Light kernel theorem, new axiom, trusted-base change or authoritative verdict-path change.
- No OCaml/HOL proof build and no edit to `tools/bridge_fwd_mont.ml` or the active root-elimination WIP; the forward-Montgomery bridge finding is a declaration and planned removal only.
- No claim that T11.127 boxes are complete: `TODO.md` progress notes only; boxes remain open pending orchestrator verification/publication.
- No transfer measurement to sealed closures (protected paths were not probed); the recorded blocker is exact.
- No claim that the search prototype is production-wired, that the instruction corpus is real emitted machine code, or that canonical-JSON byte counts are process RSS/kernel allocation sizes.
- No unverified citations: literature metadata was fetched through the arXiv API on 2026-12-22 and full PDFs were not read.
