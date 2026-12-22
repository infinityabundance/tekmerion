# T11.129 — AI consumer capabilities and service-contract extensions

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Base HEAD:** `eb692b75348f91f81f57d9a9344b8a1c314eaee6`
- **Deliverable:** native Rust subsystem, CLI, versioned schemas, tests and measured receipt for T11.129.1–.9.
- **Prepared for orchestrator verification and publication.**

## 1. Files added and changed

Added:

- `src/tools/ai_consumer.rs` — common native library: JSON/term helpers, protected-path fence, native certificate evidence verifier and content-addressed `EvidenceCache`, compact response helper, six-operation dispatch.
- `src/tools/ai_consumer/` — capability modules:
  - `proof_answer.rs` (T11.129.1)
  - `counterfactual.rs` (T11.129.2)
  - `checkpoint.rs` (T11.129.3)
  - `context.rs` (T11.129.4)
  - `strongest.rs` (T11.129.5)
  - `ambiguity.rs` (T11.129.6)
  - `voi.rs` (T11.129.7)
  - `reconciliation.rs` (T11.129.8)
  - `contract.rs` (T11.129.9 contract and measured benchmark)
- `src/bin/ai_consumer.rs` — native CLI with `reason`, `check`, `discover`, `generalize`, `retrieve`, `inspect`, `benchmark`, `contract`; JSON output; exit codes 0 ok, 1 fail-closed refusal/invalid evidence, 2 usage/JSON/request error.
- `tests/t11_129_ai_consumer.rs` — 9 integration tests covering all nine acceptance capabilities plus negative/fail-closed cases, CLI determinism/exit codes and schema validation.
- 12 versioned schemas under `schemas/`:
  - `tekmerion.ai-consumer-ambiguity.v1.json`
  - `tekmerion.ai-consumer-benchmark.v1.json`
  - `tekmerion.ai-consumer-checkpoint.v1.json`
  - `tekmerion.ai-consumer-context-checkpoint.v1.json`
  - `tekmerion.ai-consumer-context-retrieval.v1.json`
  - `tekmerion.ai-consumer-contract.v1.json`
  - `tekmerion.ai-consumer-counterfactual.v1.json`
  - `tekmerion.ai-consumer-fact-retrieval.v1.json`
  - `tekmerion.ai-consumer-proof-answer.v1.json`
  - `tekmerion.ai-consumer-reconciliation.v1.json`
  - `tekmerion.ai-consumer-strongest.v1.json`
  - `tekmerion.ai-consumer-voi.v1.json`
- `research/receipts/t11_129_measurements/` — raw small text/JSON measurements (< 60 KB per file, all < 8 MiB).
- `research/receipts/t11_129_ai_consumer.md` — this receipt.

Changed:

- `src/tools/mod.rs` — added `pub mod ai_consumer;`.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated with the committed `schema_conformance --write-baseline`; baseline schema count changed from 52 to 64 (the 12 additive schemas). `schema_conformance` reports 0 breaking changes.

No `.py` file was created, edited, renamed or deleted. No protected path was opened, listed or modified. `research/axis-a/proof-consultations.jsonl` remains 0 lines. `Cargo.toml` and `Cargo.lock` are unchanged; dependencies remain `std`, `sha2`, `libc`.

## 2. Design per acceptance item

### T11.129.1 Proof-carrying answers (`proof_answer.rs`)

- Each claim has a canonical native proposition, evidence references and a bound answer span (`start`, `end`, expected SHA-256/text).
- Only `native::check` on a parsed `Certificate` can establish a claim, and only if the accepted theorem proposition equals the claim's canonical proposition **and** the span binding is valid. Missing evidence stays `unresolved`; declared conditional/empirical evidence stays `conditional`/`empirical`.
- Assurance manifest counts `established`, `conditional`, `empirical`, `unresolved`. Evidence references are compact and resolvable (`locator#sha256=...`, `theorem_digest`, `certificate_sha256`).
- Editing the span changes the observed digest and marks the binding `valid: false`; the claim is not established and the document fails closed (`ok: false`). Forged, malformed, digest-mismatched or proposition-mismatched certificates are refused/mismatched and never counted established (`invalid_established_count` remains 0).

### T11.129.2 Certified counterfactual reasoning (`counterfactual.rs`)

- Worlds are content-addressed immutable snapshots over assumptions, parameters and a relationship catalogue.
- Queries support `remove_assumption`, `change_parameter`, `falsify_relationship`, and `opposite` (conditions are declared assumption sets of relationships whose proposition is the syntactic negation of the query proposition).
- Unchanged verified relationships are inherited and reported `reused_verified` without re-running `native::check`; assumption/parameter/falsification/dependency edges determine unavailable/invalidated statuses.
- Measured reuse demo (`research/receipts/t11_129_measurements/counterfactual.json`):
  - `relationships_total`: 3
  - `reused_verified_relationships`: 6
  - `avoided_native_rechecks`: 6
  - `native_certificate_verifications`: 3
  - `snapshot_reuse_hits`: 1

### T11.129.3 Verifiable reasoning checkpoints (`checkpoint.rs`)

- Accepts derivations with explicit `hole` steps; classifies each step as `sound`, `hole`, `depends_on_hole` or `invalid`, with blocking hole IDs.
- Emits minimal repair obligations: direct `hole_goal` and `implication` obligations rendered `Γ ⊢ P2 ⇒ P3`, marked `minimal: true`, `proved: false`.
- Reuses `holes::term_size`, `holes::PTerm::hole`, `holes::Premise::from_certificate`, `holes::search` and `holes::Policy::Residual` when premise certificates are supplied.
- residual-directed discovery (DSFB) proposals are explicitly untrusted (`dsfb.trusted: false`, each proposal `trusted: false`, `claimed_proved: false`), even when an independent native search reports `native_check_accepted: true`.
- Dependency-aware batch checking evaluates each branch and propagates only declared `depends_on` edges; independent branch B remains `usable: true` while branch A has holes and branch C depending on A is `blocked_by_dependency: ["A"]`.
- Complete derivations are reconstructed into a `Certificate` and accepted by `native::check`.

### T11.129.4 Mathematical context compression (`context.rs`)

- Compresses a declared mathematical state (`verified_theorem_refs`, `dependency_frontier`, `open_obligations`, `assumptions`) into a checkpoint; full context text is excluded.
- `decompress_context` verifies the checkpoint schema and canonical declared-state digest; the round trip is checked at creation (`lossless: true`) and retrieval recovers the exact canonical state (`digest_matches: true`, `lossless: true`).
- Knowledge policy modes align with the repository math-state snapshot policy modes (`development`, `production`, `sealed`) and are referenced against `math_state_snapshot::POLICY_REL`. Permissions require `read`; cross-conversation/model/agent retrieval is gated by explicit policy fields and allowlists; prohibited knowledge refuses at packaging time; tampered checkpoints refuse with `checkpoint-integrity-failed`.
- Measured compression/retrieval demo (`context_compress.json`, `context_retrieve.json`):
  - baseline bytes `4223`, baseline tokens estimate `1056`
  - checkpoint core bytes `1228`, checkpoint tokens estimate `307`
  - `bytes_saved: 2995`, `tokens_saved_estimate: 749`
  - `lossless: true`; retrieval `ok: true`, `digest_matches: true`, `lossless: true`, `policy_allowed: true`, `avoided_recomputation.verified_theorem_refs: 1`, `reconstruction_required: false`.
  - Token counts use the explicitly heuristic estimator `ceil(utf8_bytes/4)`.

### T11.129.5 Strongest certified answer (`strongest.rs`)

- Searches only verified declared candidates. Direct goal candidates produce `established_direct`.
- Otherwise provides ranked conditional `Γ∧A'⊢P` candidates (assumption count ascending, relevance descending, id tiebreak), flags minimal assumption sets over the finite declared set, and ranked declared weaker conclusions `Γ⊢P'`.
- Invalid/unverified candidate certificates are rejected and never ranked. `optimality.scope` is `finite_declared_candidate_set`, `globally_optimal_claimed: false`, and the statement explicitly says optimality is bounded and not a claim of global optimality.
- Entailment under extra assumptions and weaker-conclusion links are labelled declared metadata; the native certificate checks each candidate proposition itself.

### T11.129.6 Semantic ambiguity resolution (`ambiguity.rs`)

- Declared candidate interpretations or the built-in `integer_division` preset; deterministic evaluator for integer division/modulo rounding modes and declared tables.
- Finds concrete discriminating inputs over a finite declared domain and greedily selects the smallest question set; does not silently select semantics when candidates disagree.
- Worked example `-7 / 3` (`ambiguity.json`): `truncation = -2`, `floor = -3`, `resolved: false`, `selected_semantics: null`, `questions_needed: 1`, question text asks:
  `The requirement is underspecified. For input (-7, 3), which interpretation is intended: truncation toward zero = -2 or floor = -3?`
- One candidate needs no question (`resolved: true`, `questions_needed: 0`). No discriminator in the declared domain is reported honestly without claiming global equivalence.

### T11.129.7 Mathematical value-of-information planning (`voi.rs`)

- Deterministic formula `V(q)=sum_i w_i * Pr(q unlocks O_i) / ExpectedCost(q)` over declared weights, probabilities and costs.
- Zero-cost handling emits no non-finite JSON: positive numerator ranks first with `score: null`, `infinite_value: true`, `score_kind: infinite_positive`; zero numerator gives `score: 0`, `score_kind: zero_cost_zero_value_defined_as_zero`.
- Negative cost or probability outside `[0,1]` is refused. Ties break by query id.
- Predicted unlocks are marked `basis: declared_heuristic_probability`, `certified: false`; declared certified dependency implications are in a separate `certified_implications` list with `certified: true`; tests assert the separation.

### T11.129.8 Multi-agent mathematical reconciliation (`reconciliation.rs`)

- Validates each derivation's certificate with `native::check` and compares canonical native terms.
- Reports syntactic equality, certified identity equivalence, double-negation-normalised equality, assumption differences, combinability, contradictions and unresolved obligations.
- `syntactic_only_unverified` is reported when conclusions match syntactically but certificates are not both verified. Different certified propositions are reported `different_certified_propositions` with an `equivalence_not_established` obligation.
- Important soundness note: because `native::check` is sound, two accepted certificates cannot prove syntactically negated propositions. `genuine_certified_contradiction` is kept as a defensive inconsistency detector; a syntactic-negation claim with an unverified/invalid side is reported honestly as `contradiction_claim_unverified_derivation` with a `contradiction_not_certified` unresolved obligation, never as a genuine certified contradiction.
- Worked reconciliation (`reconciliation.json`): `certified_count: 2`, `genuine_contradictions: 0`, `combinable: false`, `combinability_status: unverified_present`, obligations include `unverified_derivation` (evidence-proposition-mismatch), `assumption_difference` (`only_right: ["h2"]`), and `contradiction_not_certified` for pairs `[a1,a3]` and `[a2,a3]`.
- Test also covers certified identity equivalence + assumption differences with `combinable: true` on a consistent valid set.

### T11.129.9 Six-operation contract and measured targets (`contract.rs`)

- Contract maps all nine capabilities onto `reason`/`check`/`discover`/`generalize`/`retrieve`/`inspect`, lists schemas, latency targets and the exact integration point.
- Existing `tekmerion`/`tekmerion_api` command tables and snapshots were not modified (`existing_command_tables_modified: false`). Additive integration point: `src/bin/ai_consumer.rs` and `tekmerion::tools::ai_consumer::{dispatch, contract::contract_document, contract::run_benchmark}`. Existing schema/CLI tests remain green.
- Benchmark actual measurements (`benchmark.json`, all targets met):

| target | measured | target | met |
|---|---|---|---|
| retrieve known fact | 0.016 ms | <50 ms | true |
| cached evidence applicability | 0.002 ms | <50 ms | true |
| simple exact arithmetic verification | 0.001 ms | <100 ms | true |
| small derivation | 0.17 ms | <500 ms | true |
| common counterexample | 0.062 ms | <1 s | true |
| context checkpoint retrieval | 0.069 ms | <100 ms | true |
| default compact response | 76 tokens estimate (302 bytes) | <500 tokens | true |
| zero invalid proof acceptance | 0 invalid accepted / 5 invalid cases | 0 | true |

  The control case establishes 1 valid claim; invalid cases cover malformed refl, digest mismatch, proposition mismatch, protected-path refusal and unsupported prose. Timings are single-run debug/test-profile host observations, not performance guarantees. Simple exact arithmetic uses native `Term::eval`, not a certificate-backed proof object.

## 3. Exact commands and actual outputs

Raw outputs are stored under `research/receipts/t11_129_measurements/`.

### 1. `free -g` before build

Command: `free -g`

Actual output (`free_before.txt`):

```text
              total        used        free      shared  buff/cache   available
Mem:            125          30          91           0           4          94
Swap:            125          56          68
```

Available memory 94 GiB was ≥ 3 × 8 GiB cap.

### 2. Build

Command:

```text
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 cargo build --offline -j1 --bin ai_consumer
```

Actual output tail (`build.txt`):

```text
warning: `tekmerion` (lib) generated 229 warnings (run `cargo fix --lib -p tekmerion` to apply 115 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 35.90s
cap.sh: group=2608977 rc=0 sampled_group_peak_rss_kb=3263152 max_process_vmhwm_kb=3397228 elapsed_s=35.953
```

### 3. T11.129 test suite

Command:

```text
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --test t11_129_ai_consumer
```

Actual output tail (`test_t11_129.txt`):

```text
running 9 tests
test t11_129_7_voi_formula_zero_cost_and_certified_separation ... ok
test t11_129_3_checkpoints_holes_repair_batch_and_bridges ... ok
test t11_129_5_strongest_certified_answer_and_bounded_optimality_wording ... ok
test t11_129_6_ambiguity_minus7_div_3_and_smallest_question ... ok
test t11_129_8_reconciliation_equivalence_contradiction_assumptions_combinability ... ok
test t11_129_4_context_compression_lossless_policy_and_refusals ... ok
test t11_129_2_counterfactual_worlds_reuse_and_opposite ... ok
test t11_129_1_proof_carrying_answers_manifest_bindings_and_fail_closed ... ok
test t11_129_9_contract_benchmark_and_cli_exit_codes ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=2611354 rc=0 sampled_group_peak_rss_kb=560744 max_process_vmhwm_kb=428400 elapsed_s=50.712
```

### 4. Actual benchmark and capability demos

Commands:

```text
./target/debug/ai_consumer benchmark --output research/receipts/t11_129_measurements/benchmark.json
./target/debug/ai_consumer contract --output research/receipts/t11_129_measurements/contract.json
./target/debug/ai_consumer check --request research/receipts/t11_129_measurements/requests/proof-answer.json --output research/receipts/t11_129_measurements/proof_answer.json
./target/debug/ai_consumer reason --task counterfactual --request research/receipts/t11_129_measurements/requests/counterfactual.json --output research/receipts/t11_129_measurements/counterfactual.json
./target/debug/ai_consumer discover --task ambiguity --request research/receipts/t11_129_measurements/requests/ambiguity.json --output research/receipts/t11_129_measurements/ambiguity.json
./target/debug/ai_consumer check --task reconciliation --request research/receipts/t11_129_measurements/requests/reconciliation.json --output research/receipts/t11_129_measurements/reconciliation.json
./target/debug/ai_consumer generalize --task context_compress --request research/receipts/t11_129_measurements/requests/context-compress.json --output research/receipts/t11_129_measurements/context_compress.json
./target/debug/ai_consumer retrieve --task context_retrieve --request research/receipts/t11_129_measurements/requests/context-retrieve.json --output research/receipts/t11_129_measurements/context_retrieve.json
```

Actual benchmark measurements (`benchmark.json`, `all_targets_met: true`):

```json
{
  "cached_evidence_applicability_hit": true,
  "cached_evidence_applicability_ms": 0.002,
  "common_counterexample_found": true,
  "common_counterexample_ms": 0.062,
  "context_bytes_saved": 16422,
  "context_checkpoint_compress_ms": 0.082,
  "context_checkpoint_retrieval_lossless": true,
  "context_checkpoint_retrieval_ms": 0.069,
  "context_checkpoint_retrieval_ok": true,
  "default_compact_response_bytes": 302,
  "default_compact_response_tokens_estimate": 76,
  "retrieve_known_fact_found": true,
  "retrieve_known_fact_ms": 0.016,
  "simple_exact_arithmetic_result": true,
  "simple_exact_arithmetic_verification_ms": 0.001,
  "small_derivation_ms": 0.17,
  "small_derivation_usable": true,
  "valid_control_established_claims": 1,
  "zero_invalid_proof_acceptance_accepted": 0,
  "zero_invalid_proof_acceptance_cases": 5
}
```

Raw capability demo outputs:

- `proof_answer.json`: `bindings_valid: true`, `manifest.established: 1`, resolvable evidence locator with `certificate_sha256` and `theorem_digest`.
- `counterfactual.json`: `relationships_total: 3`, `reused_verified_relationships: 6`, `avoided_native_rechecks: 6`, `native_certificate_verifications: 3`, `snapshot_reuse_hits: 1`.
- `ambiguity.json`: `resolved: false`, `selected_semantics: null`, `questions_needed: 1`, `outputs: {"floor": -3, "truncation": -2}`.
- `context_compress.json`: baseline 4223 bytes / 1056 tokens estimate; core 1228 bytes / 307 tokens estimate; bytes saved 2995; tokens saved estimate 749; `lossless: true`.
- `context_retrieve.json`: `ok: true`, `lossless: true`, `digest_matches: true`, `retrieval_accuracy.canonical_digest_equality: true`, `exact_declared_state_recovered: true`, `policy_decision.allowed: true`, avoided recomputation: verified theorem refs 1, dependency frontier 1, open obligations 1, assumptions 1, reconstruction not required.
- `reconciliation.json`: `ok: false` (invalid evidence fail-closed), `certified_count: 2`, `genuine_contradictions: 0`, `combinable: false`, `combinability_status: unverified_present`, unresolved obligations include `unverified_derivation`, `assumption_difference`, `contradiction_not_certified`.

### 5. Schema conformance

Command: `./target/debug/schema_conformance --root . --json`

Actual output: valid JSON in `schema_conformance.json` with:

```json
{
  "ok": true,
  "schema_count": 64,
  "breaking_changes": 0,
  "additive_changes": 0
}
```

Non-JSON summary output:

```text
schema_conformance: ok (64 schema(s), breaking=0, additive=0)
```

Baseline regeneration command used: `./target/debug/schema_conformance --root . --write-baseline tests/t11_134_8_support/schema_baseline.json` (wrote 64 schemas; additive 12).

### 6. Existing schema/CLI regression tests and protected checks

Command:

```text
tools/cap.sh --timeout 900 8G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --test t11_133_1_cli_discovery --test t11_134_8_hardening_schema_lifecycle
```

Actual output summary (`existing_tests.txt`):

```text
t11_133_1_cli_discovery: test result: ok. 8 passed; 0 failed; 0 ignored
t11_134_8_hardening_schema_lifecycle: test result: ok. 7 passed; 0 failed; 0 ignored
```

Additional checks:

```text
git status --porcelain -- '*.py'        -> (empty output)
wc -l research/axis-a/proof-consultations.jsonl -> 0 research/axis-a/proof-consultations.jsonl
git diff --name-only Cargo.toml Cargo.lock -> (empty output)
```

Worktree status (`git_status.txt`) contains only the intended `src/tools/mod.rs`, `tests/t11_134_8_support/schema_baseline.json`, the new `src/tools/ai_consumer*`, `src/bin/ai_consumer.rs`, `schemas/tekmerion.ai-consumer-*.v1.json`, `tests/t11_129_ai_consumer.rs`, and `research/receipts/t11_129*` paths.

## 4. Literature / prior art

Sources were fetched with the `fetch` tool on 2026-12-22 and verified from the fetched pages (a first URL for `LCF (software)` returned HTTP 404 and was replaced by the verified LCF page listed below).

1. **Proof-carrying code** — Wikipedia, <https://en.wikipedia.org/wiki/Proof-carrying_code> (Necula & Lee 1996/1997 references on page). Informs T11.129.1: attach checkable evidence to claims, let a small checker validate it, and refuse tampered code/proofs.
2. **Certifying algorithm** — Wikipedia, <https://en.wikipedia.org/wiki/Certifying_algorithm>. Informs producer/checker separation, compact checkable evidence and the zero-invalid-acceptance test.
3. **Logic for Computable Functions (LCF)** — Wikipedia, <https://en.wikipedia.org/wiki/LCF_theorem_prover> (redirects to *Logic for Computable Functions*). Informs the kernel/abstract-theorem discipline: only the checker's rules create established results.
4. **Proof assistant** — Wikipedia, <https://en.wikipedia.org/wiki/Proof_assistant>. Describes automated proof checking and the de Bruijn criterion (small checkable kernel); informs the native-verdict-only boundary and assurance manifest categories.
5. **LLMLingua: Compressing Prompts for Accelerated Inference of Large Language Models** — Jiang et al., arXiv:2310.05736, <https://arxiv.org/abs/2310.05736>. Informs compact context checkpointing/token accounting; our checkpoint is deliberately lossless for declared mathematical state rather than lossy prompt compression, and token counts are labelled heuristic estimates.
6. **Value of information** — Wikipedia, <https://en.wikipedia.org/wiki/Value_of_information>. Informs the expected-value/cost VOI query ranking and its assumptions/limitations; our planner keeps declared probabilities strictly separate from certified implications.
7. **Belief revision** — Wikipedia, <https://en.wikipedia.org/wiki/Belief_revision>. Informs counterfactual worlds (contraction/removal, update/revision, assumption changes), dependency-sensitive reuse, and reconciliation/combinability with explicit assumption differences.
8. **Ambiguity** — Wikipedia, <https://en.wikipedia.org/wiki/Ambiguity>. Informs candidate interpretation generation, semantic/syntactic ambiguity, and mathematical-notation ambiguity such as division semantics; motivates asking the smallest discriminating question.
9. **Active learning (machine learning)** — Wikipedia, <https://en.wikipedia.org/wiki/Active_learning_(machine_learning)>. Informs query selection/uncertainty sampling and minimal-query planning for ambiguity resolution and value-of-information queries.

## 5. Honest limitations and blockers

- Native `established` claims use only `native::check` on a parsed certificate whose theorem proposition equals the claim proposition. Conditional assumptions, empirical observations, declared weakenings, DSFB bridges, VOI probabilities and ambiguity presets are labelled declared/heuristic and are not certified mathematics.
- Because `native::check` is sound, two accepted certificates cannot prove syntactically negated propositions. The reconciliation module keeps `genuine_certified_contradiction` as a defensive inconsistency detector and reports syntactic-negation claims with an unverified/invalid side honestly as `contradiction_claim_unverified_derivation` with an unresolved obligation; no genuine certified contradiction was fabricated.
- Counterfactual reuse is measured bookkeeping over inherited content-addressed snapshots and verified relationship records; it does not discover new relationships.
- Context checkpoint losslessness is with respect to the declared mathematical state; declared theorem refs are not re-proved during compression/retrieval. Retrieval verifies checkpoint integrity and policy, not an external authentication service.
- Token counts are deterministic `ceil(utf8_bytes/4)` estimates, not model tokenizer measurements.
- Latency figures are single-run debug/test-profile host observations; simple exact arithmetic verification measures native `Term::eval` and is not a certificate-backed proof claim.
- No network or Python is used by the subsystem; the literature fetch was performed only for this receipt.

## 6. Summary

All nine T11.129 capabilities are implemented natively with CLI, schemas, deterministic tests, raw measurements and schema conformance (64 schemas, 0 breaking). New tests: 9 passed. Existing regression tests: 8 + 7 passed. No `.py`, protected path, dependency or unrelated test was modified. **Prepared for orchestrator verification and publication.**

## 7. Archive closure for T11.129.1–.9

T11.129.1 through T11.129.9 were archived to
`research/todo-archive/T11.129.md` with the standard archive header,
original acceptance text marked done, factual `Done` summaries and per-item
archive-record lines pointing to this receipt. The T11.129 section was removed
from `TODO.md`. The pre-existing acronym-definition edit in §2
(`residual-directed discovery (DSFB)`) was preserved. No `.py` file was
modified and no protected path was opened. Raw outputs for this closure are
stored in `research/receipts/t11_129_archive_measurements/`.

### Derived-report regeneration

```text
$ ./target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2125312 B) and research/todo-index.md (1271352 B); total=3612 open=2048 done=1564 active=93 open_backlog=1955 archive=1564

$ ./target/debug/research_dashboard --root .
research_dashboard: wrote research/DASHBOARD.md (30448 bytes), research/dashboard.json (55778 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619

$ ./target/debug/lifecycle_perf_receipt --root .
lifecycle_perf_receipt: wrote json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md runs=3 stages=10

$ ./target/debug/performance_ambitions_report --root .
performance_ambitions_report: wrote research/axis-a/performance-ambitions.json (98738 bytes)
performance_ambitions_report: wrote research/axis-a/performance-ambitions.md (45402 bytes)

$ ./target/debug/memory_ledger build --measurement research/receipts/t11_123_1-measurements/dev_real_p384.json --measurement research/receipts/t11_123_1-measurements/dev_real_p384_memprof.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_full.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_4g.json --measurement research/receipts/t11_123_1-measurements/tomont_p384_trace_23g.json --out-json research/axis-a/mathematical-memory-ledger.json --out-md research/axis-a/mathematical-memory-ledger.md --root .
memory_ledger: build=ok workloads=5 inputs=5 bytes=7932725 sha256=8ac58e7b75ea5afa90f9c3a433c6b88ba69c07ea7f3543808abce7e90ee437b3
```

### Fixture refresh for T11.131.3 snapshots

```text
$ ./target/debug/lifecycle_perf_receipt --root . --out-json tests/fixtures/t11_131_3/lifecycle_perf_receipt/out.json --out-md tests/fixtures/t11_131_3/lifecycle_perf_receipt/out.md
lifecycle_perf_receipt: wrote json=tests/fixtures/t11_131_3/lifecycle_perf_receipt/out.json md=tests/fixtures/t11_131_3/lifecycle_perf_receipt/out.md runs=3 stages=10

$ ./target/debug/performance_ambitions_report --root . --out-json tests/fixtures/t11_131_3/performance_ambitions_report/out.json --out-md tests/fixtures/t11_131_3/performance_ambitions_report/out.md
performance_ambitions_report: wrote tests/fixtures/t11_131_3/performance_ambitions_report/out.json (98738 bytes)
performance_ambitions_report: wrote tests/fixtures/t11_131_3/performance_ambitions_report/out.md (45402 bytes)

$ ./target/debug/memory_ledger build --measurement tests/fixtures/t11_131_3/memory_ledger/measurement_a.json --measurement tests/fixtures/t11_131_3/memory_ledger/measurement_b.json --out-json tests/fixtures/t11_131_3/memory_ledger/ledger.expected.json --out-md tests/fixtures/t11_131_3/memory_ledger/ledger.expected.md --root .
memory_ledger: build=ok workloads=2 inputs=2 bytes=58290 sha256=2d62867db9c8c27aff7c849c3f6eed1c49106200a3d5346c50fae13f4eeb3f81

$ ./target/debug/memory_ledger adjudicate --ledger tests/fixtures/t11_131_3/memory_ledger/ledger.expected.json --root .
memory_ledger: adjudicate=ok ledger_sha256=2d62867db9c8c27aff7c849c3f6eed1c49106200a3d5346c50fae13f4eeb3f81 workloads=2

$ ./target/debug/memory_ledger check --ledger tests/fixtures/t11_131_3/memory_ledger/ledger.expected.json --measurement tests/fixtures/t11_131_3/memory_ledger/measurement_a.json --measurement tests/fixtures/t11_131_3/memory_ledger/measurement_b.json --root .
memory_ledger: check=ok sha256=2d62867db9c8c27aff7c849c3f6eed1c49106200a3d5346c50fae13f4eeb3f81 bytes=58290
```

### Bounded fixture test and final checks

```text
$ free -g
total        used        free      shared  buff/cache   available
Mem:            125          33          89           0           3          91
Swap:            125          53          72

$ tools/cap.sh --timeout 900 4G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16 CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test --offline -j1 --test t11_131_3_measurement_tools
running 13 tests
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 27.91s
cap.sh: group=2645855 rc=0 sampled_group_peak_rss_kb=2858512 max_process_vmhwm_kb=2909508 elapsed_s=88.449

$ ./target/debug/todo_index --root . --check
todo_index: OK

$ ./target/debug/todo_lint --root .
todo_lint: OK TODO.md=76932 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open

$ ./target/debug/research_dashboard --root . --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)

$ ./target/debug/receipt_lint research/receipts
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts

$ ./target/debug/schema_conformance --root . --json
{"ok":true,"schema_count":64,"breaking_changes":0,"additive_changes":0}

$ git status --porcelain -- '*.py'
(empty output)
```

Derived checks also passed: `marginal_cost --root . --check`,
`coverage_frontier --root . --check`, `coverage_frontier_metamorphic --root . --check`,
`ots_status --root . --check`, `doctrine_progress --root . --check`,
`lifecycle_perf_receipt --root . --check`, `lifecycle_perf_receipt --root . --validate research/axis-a/lifecycle-perf-receipt.json`,
and `performance_ambitions_report --root . --check`. Full schema JSON is in
`research/receipts/t11_129_archive_measurements/schema_conformance.json`.
The measured latency values remain those in §2 and `benchmark.json`; this
closure section records only archive and regeneration evidence.
