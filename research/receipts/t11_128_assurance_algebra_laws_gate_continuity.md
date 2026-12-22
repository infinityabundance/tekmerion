# T11.128.1/.2/.5/.7 — Formal assurance algebra, timeless laws and capabilities, assurance acceptance gate and continuous cryptographic assurance

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base
  `176ebe90c638820b7cbb99cc7578d7bdad175b0d`.
- **Date:** 2026-12-22.
- **Scope:** native Rust implementations, schemas, CLI subcommands, tests,
  specification/decision records, checklist/baseline checker and deterministic
  measured outputs for T11.128.1, T11.128.2, T11.128.5 and T11.128.7. Nothing
  here is on the verdict path. No HOL Light or OCaml build/proof was run.
  Protected paths were not modified and no protected content is cited or used;
  no protected target probing occurred. `tools/bridge_fwd_mont.ml`
  and the active OCaml root-elimination WIP were not touched. No `.py` file was
  created, edited, renamed or deleted; no dependency was added
  (`Cargo.toml`/`Cargo.lock` unchanged). `TODO.md` received progress notes only
  and every T11.128 checkbox remains open.
- **Limitations first:** all four deliverables are executable native checks,
  finite models and declared-fixture prototypes, **not** mechanised universal
  proofs and **not** HOL Light/OCaml kernel results. T11.128.1 checks a declared
  propositional fragment and uses replicated copies for recovery, not erasure
  coding or a proof of universal soundness. T11.128.2 is a structural
  declaration/checklist checker; it proves declarations are present and well
  formed, not that the declared objective is actually advanced. T11.128.5 uses
  real HMAC-SHA-256 verified against RFC 4231 test vectors over **declared test
  fixture keys**; external PKI is absent, unsigned claims are always refused,
  and the exhaustive model covers the nine-condition boolean predicate and
  single-condition transitions, not every Rust parser/crypto path. T11.128.7 is
  a prototype simulation on a small declared claim graph reusing
  `certificate_ir::dependent_closure`; its signatures are HMAC test fixtures,
  not public-key signatures or a production proof service.

## 1. Files changed or added

Modified tracked files:

- `src/tools/mod.rs` — declares `assurance_algebra`, `assurance_continuity`,
  `assurance_gate`, `doctrine_laws`.
- `TODO.md` — progress notes only (all T11.128 boxes remain open).
- `research/DOCTRINE.md` — additive section 8 (six laws, seven capabilities,
  queue-addition rule); earlier sections preserved.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated after four
  additive schemas (90 schemas total).

Added files:

- `src/tools/assurance_algebra.rs`, `src/tools/doctrine_laws.rs`,
  `src/tools/assurance_gate.rs`, `src/tools/assurance_continuity.rs`.
- `src/bin/t11_128.rs` — subcommands `assurance-algebra`, `doctrine-laws`,
  `assurance-gate`, `assurance-continuity`.
- `schemas/tekmerion.assurance-algebra.v1.json`,
  `schemas/tekmerion.doctrine-laws-check.v1.json`,
  `schemas/tekmerion.assurance-gate.v1.json`,
  `schemas/tekmerion.assurance-continuity.v1.json`.
- `research/decisions/0039-timeless-architectural-laws-and-foundational-capabilities.md`
  (references existing decisions 0030/0031/0038; history preserved).
- `research/decisions/0040-formal-algebra-of-mathematical-assurance.md`.
- `research/doctrine-laws-checklist.json`,
  `research/doctrine-laws-todo-baseline.json`.
- `tests/t11_128_assurance_algebra.rs`, `tests/t11_128_doctrine_laws.rs`,
  `tests/t11_128_assurance_gate.rs`, `tests/t11_128_assurance_continuity.rs`.
- `research/receipts/t11_128_assurance_algebra_laws_gate_continuity.md` (this
  receipt) and raw outputs under
  `research/receipts/t11_128_measurements/part_a/`.

Every evidence blob under `research/receipts/t11_128_measurements/part_a/` is
far below 8,388,608 bytes (the reports are 3,245–17,367 bytes; the largest build
log is about 65 KB).

## 2. T11.128.1 — Formal algebra of mathematical assurance

Implementation `src/tools/assurance_algebra.rs`; written formal specification
and invariant contract in
`research/decisions/0040-formal-algebra-of-mathematical-assurance.md`; schema
`tekmerion.assurance-algebra/1`; CLI
`target/debug/t11_128 assurance-algebra --json`.

An evidence object contains a canonical statement (theorem id, sorted
assumptions, conclusion), a foundation (`natural_deduction` or bounded
`finite_valuation`), a proof payload, typed dependency bindings and lineage.
Validity is computed by `check_evidence`: proof replay under the declared
foundation, plus exhaustive finite-valuation entailment when the statement has
at most 12 atoms. A caller-supplied validity flag does not exist; syntactic
agreement without semantic entailment fails with `counterexample`.

Operations implemented: `reuse`, `compose_mp` (modus ponens with merged
bindings and lineage), lossless LZSS `compress`/`decompress`, typed
`applicability_after_change` (semantic/subject/attestation, base-digest
mismatch refused), `migrate` between foundations with independent target replay
and explicit reverse translation requirement, replicated
`recover_evidence` with digest/canonical/check verification, sound
`weaken_assumptions` (unused/discharged only; finite-valuation counterexample
refused), and `independently_reconstruct` requiring the expected statement
digest and witness replay.

Measured report (`assurance_algebra_report.json`):

- Invariant checks: 9 of 9 passed (`all_passed=true`); invalid evidence cases
  refused by all six validating transformations and `invalid_promoted_to_valid`
  is 0.
- Compression fixture: 128 proof steps, canonical evidence 7,125 bytes
  compressed to 630 bytes (`reduction_ppm=911578`), roundtrip digests identical;
  corrupted compressed payload refused with `corruption-detect`.
- Migration: natural deduction to finite valuation preserves statement digest;
  migrated certificate has 4 valuation rows; reverse migration with translation
  succeeds; missing translation refused `migration-translation-required`;
  invalid translation refused `target-foundation-rejected`.
- Recovery: three copies with one corrupted copy recovers identical expected
  digest (2 valid copies, 1 corrupted, `corruption_detected=true`); all-corrupt
  and wrong-expected-digest cases refused `recovery-failed`.
- Weakening: unused assumption removal succeeds; used assumption refused
  `assumption-used`; finite-valuation counterexample refused `counterexample`.
- Reconstruction: expected statement digest preserved; mismatch refused
  `statement-digest-mismatch`; invalid witness refused `invalid-proof`.
- Exhaustive finite model over two atoms and 16 formulas: 4 assignments,
  5,120 rule soundness checks with 0 unsound; 1,104 small natural-deduction
  proofs enumerated (1,072 accepted and all semantically valid; 32 rejected;
  0 unsound accepted); 256 statements checked against brute-force semantics and
  certificates with 0 disagreements and 348 certificate rows checked.

Fenced verification snapshot from the report:

```
"compression":{"compressed_digest":"ef65e54342347f777d7910734fdc3b28630c19c5f8c09140c839c4599281a78f","compressed_len":630,"compression":"lzss_v1","corrupted_payload_refusal_code":"corruption-detect","original_len":7125,"proof_steps":128,"reduction_ppm":911578,"roundtrip_identical":true}
"recovery":{"all_corrupt_refusal_code":"recovery-failed","corrupted_copies":1,"corruption_detected":true,"recovered_digest_matches":true,"valid_copies":2}
"rule_soundness":{"all_sound":true,"assignments":4,"formula_count":16,"rule_checks":5120,"unsound_checks":0}
"truth_table_agreement":{"all_certificates_valid":true,"certificate_rows_checked":348,"disagreements":0,"semantically_invalid":154,"semantically_valid":102,"statements_checked":256}
```

## 3. T11.128.2 — Six laws, seven capabilities, checklist and TODO checker

Decision 0039 adopts the six laws (mathematics must outlive implementation;
trust must be reconstructable; knowledge must be cumulative; nothing
unverified may silently acquire verified status; complexity must justify its
existence; assurance machinery must itself be subject to assurance) and seven
capabilities (`soundness`, `semantic_correspondence`,
`canonical_mathematical_knowledge`, `formal_evidence_lifecycle`,
`recoverable_foundations`, `resource_efficient_reasoning`,
`explicit_epistemic_boundaries`), and requires every future TODO addition to
advance one objective without expanding the TCB. `research/DOCTRINE.md` gains
additive section 8; existing decision history (0030/0031/0038) is preserved.

Implementation `src/tools/doctrine_laws.rs` validates the checklist document,
the adoption baseline, the decision/doctrine statements and TODO declarations.
Existing items at adoption time are grandfathered by identifier; any later item
must carry a valid inline `Doctrine: objective=<capability>; tbc_impact=...`
declaration or a matching checklist entry. Missing/undeclared/multiple
objectives, invalid TBC impacts, unapproved TCB expansion, unknown checklist
`todo_id`, duplicate ids, missing laws/capabilities and missing adopted
statements are refused fail-closed. Schema
`tekmerion.doctrine-laws-check/1`.

Exact checker output (`doctrine_laws_check.txt`):

```
doctrine_laws: OK laws=6 capabilities=7 checklist_entries=4 todo_items=93 grandfathered=93 new_declared=0 problems=0
```

Baseline generation output (`doctrine_baseline_write.txt`):

```
doctrine_laws: wrote baseline research/doctrine-laws-todo-baseline.json (item_count=93)
```

The JSON report (`doctrine_laws_report.json`) records `check.ok=true`,
`problems=[]`, `todo_item_count=93`, `grandfathered_count=93`,
`new_declared_count=0`, `checklist_entry_count=4`; all five checked artifacts
are present.

## 4. T11.128.5 — Formalised assurance acceptance gate

Implementation `src/tools/assurance_gate.rs`; schema
`tekmerion.assurance-gate/1`; CLI `target/debug/t11_128 assurance-gate --json`.

The gate evaluates all nine conditions and refuses unless all hold:
cryptographic authenticity/authorised signer, artifact digest integrity,
independent proof replay (`assurance_algebra::check_evidence`), semantic
correspondence to the actual artifact bytes, assumption closure, defeater
closure, dependency applicability, policy compliance (id/version/digest/status),
and freshness/non-revocation (issued/expires age plus revoked evidence, artifact,
signer, checker and policy lists). It accumulates failure codes rather than
short-circuiting.

Signature verification is real HMAC-SHA-256 (RFC 2104 construction over the
existing `sha2` crate), checked against published RFC 4231 test vectors in the
test suite. Accepting signatures requires an explicitly declared test-fixture
policy (`attestation_mode=declared_test_fixture`, `declared_test_only=true`,
`not_external_pki=true`) with each fixture key digest recomputed from its key
bytes. Unsigned claims are always refused (`Unsigned`); an
`external_pki_required` policy refuses even a valid fixture MAC
(`ExternalPkiUnavailable`); a wrong key digest makes the policy invalid
fail-closed. There is no implicit acceptance.

Measured report (`assurance_gate_report.json`):

- Valid fixture claim verdict `assured` with `unconditional_assurance=true` and
  all nine conditions true.
- 19 adversarial cases all refused as expected, every case with
  `unconditional_assurance=false`; refusal codes cover `Unsigned`,
  `InvalidSignature`, `UnknownSigner`, `UnauthorizedSigner`, `ExternalPkiUnavailable`,
  `InvalidPolicy`, `ArtifactDigest`, `ProofReplay`, `SemanticCorrespondence`,
  `AssumptionClosure`, `DefeaterClosure`, `DependencyApplicability`,
  `PolicyVersion`, `PolicyCompliance`, `Expired`, `NotYetValid`, `Stale`,
  `Revoked`, and `RevokedSigner`.
- Exhaustive finite-state model: 9 conditions, 512 states enumerated, 1 assured
  state, 9,216 single-condition transitions checked, 0 violations,
  `all_invariants_hold=true`.

Fenced snapshots from the report:

```
"adversarial_summary":{"all_refused_as_expected":true,"cases":19,"refused_as_expected":19}
"exhaustive_finite_state_model":{"all_invariants_hold":true,"assured_states":1,"condition_count":9,"scope":"exhaustive enumeration of the nine-condition acceptance predicate and all single-condition transitions; executable checks, not a mechanised proof of the Rust parser or HMAC implementation","states_enumerated":512,"transitions_checked":9216,"violations":0}
```

The scope is explicitly executable enumeration of the condition predicate and
transitions; it is not a mechanised proof of the Rust parsing, JSON, or HMAC
implementations, and semantic correspondence is checked against the declared
small propositional artifact model.

## 5. T11.128.7 — Continuous cryptographic mathematical assurance

Implementation `src/tools/assurance_continuity.rs`; schema
`tekmerion.assurance-continuity/1`; CLI
`target/debug/t11_128 assurance-continuity --json`.

On a dependency change the simulation computes affected downstream claims using
the existing `certificate_ir::dependent_closure` over the claim graph, issues an
authenticated digest-chained invalidation record (HMAC-SHA-256 over the
canonical record digest with the previous record digest in the body), preserves
unaffected claims' evidence and attestation digests, and after successful
reverification (independent algebra replay over updated bindings) issues signed
replacement attestations linked to the invalidation record and previous
attestation. A policy gate verifies signer authenticity/authorisation/revocation,
policy id/version/digest/status, claim reverification state, evidence replay,
digest bindings, dependency currency, freshness chain and non-revocation.

Measured simulation (`assurance_continuity_report.json`):

- 6 claims; first change (`dep_a`) affected 3 downstream claims (`claim_b`,
  `claim_c`, `claim_f`) and preserved 3 unaffected claims; second change
  (`dep_e`) affected 2 claims (`claim_d`, `claim_e`) and preserved 4 unaffected
  claims; 7 unaffected-preservation checks all passed.
- 2 invalidation records in one verified digest chain; record 2's previous
  digest matches record 1; both records verified authenticated.
- 5 replacement attestations issued and all 5 accepted by the policy gate.
- 9 tamper/refusal cases all refused with expected codes:
  `RecordDigestMismatch`, `InvalidSignature`, `ChainMismatch`,
  `AttestationDigestMismatch`, `InvalidSignature`, `StaleAttestation`,
  `NotReverified`, `RevokedSigner`, `UnauthorizedSigner`.
- Failed reverification of an invalid proof issued no replacement attestation
  (`replacement_issued=false`, `error_code=ProofReplay`).
- All invariants true (`dependency_closure_matches_expected_first/second`,
  `unaffected_proofs_preserved_first/second`, `all_replacements_gated`,
  `failed_reverification_issued_no_attestation`, `all_tamper_cases_refused`).

Fenced snapshots from the report:

```
"counts":{"claims":6,"first_change_affected":3,"first_change_unaffected":3,"invalidation_records":2,"policy_gate_accepted":5,"replacement_attestations":5,"second_change_affected":2,"second_change_unaffected":4,"tamper_cases_refused":9,"unaffected_preserved_checks":7}
"chain":{"both_records_verified":true,"genesis_digest":"88f750b93b66663875758db53635517c996945f86db5746a4170d8341e546cfc","record1_digest":"9d5dfb81b5c265d78126ad0e87d645ee200f39959b2430e86855ef132b72b29e","record2_digest":"fb1700bd5f815770023e3a3e5ed8c1c04fcd301e800834656f018b8d861d115b","record2_previous_matches_record1":true,"record_count":2}
```

## 6. Commands, builds, tests and verification outputs

### 6.1 Memory before build

Exact `free -g` output saved as `part_a/free_before_build.txt`:

```
total        used        free      shared  buff/cache   available
Mem:             125          35          87           0           3          89
Swap:            125          57          68
```

All builds and tests ran with `tools/cap.sh --timeout ... 8G -- env
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo ... -j1`.

### 6.2 New tests

Exact test result lines from `part_a/tests_new.txt` (all suites passed):

```
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.18s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

The HMAC-SHA-256 tests match RFC 4231 test cases 1, 2, 3 and 6 (vectors are
asserted in `tests/t11_128_assurance_gate.rs`). Doctrine tests include
fail-closed temporary-root cases for undeclared TODO additions, multiple/unknown
objectives, unapproved TBC expansion, missing checklist laws/capabilities,
missing objectives, unknown `todo_id`, baseline mismatch and missing adopted
doctrine statements.

### 6.3 Parity and schema tests

`part_a/tests_parity.txt` (`cargo test` for the oracle and port parity suites):

```
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.12s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
```

`part_a/tests_parity_schema.txt` (targeted schema conformance lifecycle tests):

```
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.07s
```

### 6.4 Required verification commands

Baseline regeneration output (`part_a/schema_baseline_write.txt`):

```
schema_conformance: wrote baseline tests/t11_134_8_support/schema_baseline.json (90 schema(s))
```

`./target/debug/schema_conformance --root . --json` was saved as
`part_a/schema_conformance.json`; its text summary
(`part_a/schema_conformance.txt`) is:

```
schema_conformance: ok (90 schema(s), breaking=0, additive=0)
```

The JSON fields include `"ok":true`, `"schema_count":90`,
`"breaking_changes":0`, `"additive_changes":0`.

`./target/debug/oracle_parity --verify-freeze --root .` was saved as
`part_a/oracle_parity.txt`; final summary line:

```
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
```

(All 29 individual lines are `ORACLE_FREEZE_OK`.)

`./target/debug/port_parity --root . --check` (`part_a/port_parity.txt`):

```
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
```

`git status --porcelain -- '*.py'` (`part_a/git_status_py.txt`) produced no
output (0 bytes), so no Python file changed. `wc -l
research/axis-a/proof-consultations.jsonl` (`part_a/proof_consultations_check.txt`):

```
0 research/axis-a/proof-consultations.jsonl
```

`./target/debug/receipt_lint research/receipts` exited 0 after this receipt was
written; the raw output is stored in `part_a/receipt_lint.txt`. Its final line is:

```
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 7. Honest blockers and non-claims

- **Formal proof vs executable check:** no theorem in this task is mechanised in
  HOL Light or the OCaml checker. T11.128.1 and T11.128.5 provide executable
  finite-model checks and proof sketches for a declared small fragment; the
  universal soundness statement remains a specification/obligation, not a
  kernel-checked theorem.
- **External PKI absent:** signatures are real HMAC-SHA-256 over explicitly
  declared test-fixture keys; unsigned claims are refused and external PKI mode
  refuses fixture MACs. No public-key identity, Sigstore or TUF integration is
  claimed.
- **Production integration:** T11.128.7 is a prototype simulation on a small
  declared graph. It reuses `certificate_ir::dependent_closure` and
  `assurance_algebra::check_evidence` but is not wired into a production proof
  service, sealed capture or emitter.
- **Doctrine checker scope:** it enforces declarations and structure fail-closed
  but cannot prove that a declared objective is substantively advanced; existing
  TODO items are grandfathered by identifier.
- **Recovery scope:** replication with digest/canonical/replay verification is
  not an erasure-coded or adversarially stored archive.
- Protected target, answer text, proof directory and OCaml WIP content were
  not modified, used or cited; no protected path appears in the worktree diff.
  No network, no new dependency and no verdict-path change was made.
