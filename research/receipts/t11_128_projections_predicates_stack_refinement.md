# T11.128.3/.4/.6/.8 — Canonical evidence projections, in-toto predicate namespace, extended assurance stack and executable checker refinement boundary

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base `e691fd1bde210c0d46e1ccd1a119f0a5a56fa271`.
- **Date:** 2026-12-22.
- **Scope:** native Rust implementations, schemas, CLI subcommands, tests and
  deterministic measured outputs for T11.128.3, T11.128.4, T11.128.6 and
  T11.128.8. Nothing here is on the verdict path. No HOL Light or OCaml
  build/proof was run. Protected paths were not opened, listed, modified or
  cited; no protected target probing or reserve spend occurred.
  `tools/bridge_fwd_mont.ml` and the OCaml root-elimination WIP were not
  touched. No `.py` file was created, edited, renamed or deleted; no dependency
  was added (`Cargo.toml`/`Cargo.lock` unchanged). `TODO.md` received progress
  notes only and every T11.128 checkbox remains open.
- **Limitations first:** these are executable native adapters, validators,
  policy checks and finite obligation matrices, **not** mechanised Lean/HOL
  proofs or external-service attestations. DSSE/PKI/transparency/TUF/RFC3161
  signatures are real HMAC-SHA-256 over declared test-fixture keys; external
  PKI, Sigstore, live SLSA builders, transparency logs, TUF repositories and
  RFC3161 TSAs are absent and fail closed with exact blocker codes. The
  refinement harness is executable evidence for
  `RustAccept(b) => exists c, Decode(b)=c and Valid(c)`; the formal Lean/HOL
  refinement proof remains an open blocker recorded below.

## 1. Files changed or added

Modified tracked files:

- `src/tools/mod.rs` — declares `assurance_stack`, `checker_refinement`,
  `evidence_projection`, `in_toto_predicates`.
- `src/bin/t11_128.rs` — adds `evidence-projections`, `in-toto-predicates`,
  `assurance-stack`, `checker-refinement` subcommands; existing subcommands
  preserved.
- `tests/t11_134_8_support/schema_baseline.json` — regenerated after 18 additive
  schemas (108 schemas total).
- `TODO.md` — progress notes only (all T11.128 boxes remain open).

Added files:

- `src/tools/evidence_projection.rs` — canonical evidence model and DSSE /
  in-toto v1 / SARIF 2.1.0 projections plus inverse projection.
- `src/tools/in_toto_predicates.rs` — fixed predicate namespace and nine v1
  predicate types with strict validation.
- `src/tools/assurance_stack.rs` — ten policy-participating assurance
  mechanisms, local checks, Merkle proofs and external blockers.
- `src/tools/checker_refinement.rs` — refinement obligation harness and
  deterministic verdict serialization/parsing.
- `schemas/tekmerion.canonical-evidence.v1.json`,
  `schemas/tekmerion.dsse-envelope.v1.json`,
  `schemas/tekmerion.in-toto-statement.v1.json`,
  `schemas/tekmerion.sarif-log.v1.json`,
  `schemas/tekmerion.evidence-projections.v1.json`.
- Nine predicate schemas
  `schemas/tekmerion.predicate-{formal-proof,checker-soundness,assumption-closure,defeater-status,semantic-equivalence,resource-bound,evidence-applicability,assurance-closure,evidence-invalidation}.v1.json`,
  plus `schemas/tekmerion.in-toto-predicates.v1.json`.
- `schemas/tekmerion.assurance-stack.v1.json`.
- `schemas/tekmerion.checker-refinement.v1.json`,
  `schemas/tekmerion.checker-refinement-verdict.v1.json`.
- `tests/t11_128_projections.rs`, `tests/t11_128_predicates.rs`,
  `tests/t11_128_assurance_stack.rs`, `tests/t11_128_refinement.rs`.
- `research/receipts/t11_128_projections_predicates_stack_refinement.md` (this
  receipt) and raw outputs under
  `research/receipts/t11_128_measurements/part_b/`.

All evidence files under `research/receipts/t11_128_measurements/part_b/` are
far below 8,388,608 bytes (largest saved output is about 65 KB).

## 2. T11.128.3 — DSSE, in-toto and SARIF as projections of one canonical evidence model

Implementation `src/tools/evidence_projection.rs`; CLI
`target/debug/t11_128 evidence-projections --json`; schemas
`tekmerion.canonical-evidence/1`, `tekmerion.dsse-envelope/1`,
`tekmerion.in-toto-statement/1`, `tekmerion.sarif-log/1`,
`tekmerion.evidence-projections/1`.

The canonical typed model carries theorem, proof, certificate, checker,
assumption, defeater, dependency, resource and policy facts, canonicalized as
strict JSON (sorted keys, lowercase 64-hex digests, canonical ascending arrays)
with SHA-256 digest. All three projections embed that exact canonical model and
its digest, and inverse projection re-derives the full projection and refuses
any mismatch, unknown field, malformed base64url, wrong type/version or
unsigned/invalid signature.

- DSSE uses `payloadType` `application/vnd.in-toto+json`, canonical unpadded
  base64url payload carrying exact canonical in-toto statement bytes, and real
  HMAC-SHA-256 over the DSSE pre-authentication encoding (PAE) with a declared
  fixture key. Tampered payload/signature, unsigned/empty signatures, unknown
  key, wrong payloadType and malformed base64url are refused.
- in-toto v1 Statement uses `_type`
  `https://in-toto.io/Statement/v1`, one subject with name and `sha256` digest
  map, predicateType
  `https://tekmerion.dev/predicates/assurance-closure/v1`, and the canonical
  predicate.
- SARIF 2.1.0 log uses `version` `2.1.0`, `$schema`
  `https://json.schemastore.org/sarif-2.1.0.json`, one run with
  tool/driver/rules and results carrying `ruleId`, `level`, `message`,
  `locations` and `properties`.

Measured report (`part_b/evidence_projections_report.json`):

```
"roundtrip_checks":{"canonical_model_reencoded_identical":true,"canonical_model_roundtrip":true,"dsse_deterministic":true,"dsse_roundtrip":true,"in_toto_deterministic":true,"in_toto_roundtrip":true,"sarif_deterministic":true,"sarif_roundtrip":true}
"roundtrip_summary":{"all_lossless_deterministic":true,"projection_count":3}
"refusal_summary":{"all_refused":true,"cases":21,"refused":21}
"canonical_model":{"canonical_digest":"b758952498f0ccdb56af29be6a7cbc3a765579746099a4b07d91fb11c8848823","canonical_json_bytes":2240,"fact_counts":{"assumptions":2,"defeaters":2,"dependencies":2,"policies":2,"resources":2,"total":15},"schema":"tekmerion.canonical-evidence/1","theorem_id":"fixture.add_comm_8"}
"projections":{"dsse":{"pae_bytes":4898,"pae_sha256":"a389dd78ad2f88477c98ac7c5c62bc9039ceb2168816af9fb73f756e89b8a94e","payload_bytes":4854,"payload_type":"application/vnd.in-toto+json","signature_entry":{"keyid":"fixture-dsse-key-1","sig":"Df7p8vp2VqEuLfKQyoQ8mhDzNJO5mnlzJ99JP_K1_cM"}},"in_toto":{"predicate_namespace_base":"https://tekmerion.dev/predicates/","predicate_type":"https://tekmerion.dev/predicates/assurance-closure/v1","statement_bytes":4854,"statement_type":"https://in-toto.io/Statement/v1"},"sarif":{"log_bytes":7798,"result_count":10,"rule_count":9,"schema_uri":"https://json.schemastore.org/sarif-2.1.0.json","version":"2.1.0"}}
"signing":{"algorithm":"HMAC-SHA-256","declared_fixture_only":true,"external_pki":false,"fixture_key_id":"fixture-dsse-key-1","unsigned_envelope_refused":true}
```

## 3. T11.128.4 — Tekmerion in-toto predicate namespace

Implementation `src/tools/in_toto_predicates.rs`; CLI
`target/debug/t11_128 in-toto-predicates --json`; fixed namespace base
`https://tekmerion.dev/predicates/`. Nine predicate types are defined and
validated with exact required digest fields:

- `formal-proof/v1`: theorem, certificate, semantics, checker.
- `checker-soundness/v1`: checker, semantics, certificate.
- `assumption-closure/v1`: theorem, assumption, dependency.
- `defeater-status/v1`: theorem, defeater, dependency.
- `semantic-equivalence/v1`: theorem, semantics, certificate.
- `resource-bound/v1`: theorem, certificate, checker, dependency.
- `evidence-applicability/v1`: theorem, certificate, semantics, assumption,
  dependency.
- `assurance-closure/v1`: theorem, certificate, semantics, checker,
  assumption, defeater, dependency, SARIF.
- `evidence-invalidation/v1`: theorem, certificate, dependency, SARIF.

Each type has a canonical JSON Schema under `schemas/`; unknown namespace/wrong
scheme/foreign host/unknown local name/wrong version, missing or malformed
digest fields and unknown document/predicate fields are refused fail-closed.

Measured report (`part_b/in_toto_predicates_report.json`):

```
"predicate_type_count":9
"all_digest_fields":["theorem_digest","certificate_digest","semantics_digest","checker_digest","assumption_digest","defeater_digest","dependency_digest","sarif_digest"]
"validation_summary":{"all_valid":true,"namespace_and_field_consistency":true,"valid_documents":9}
"refusal_summary":{"all_refused_as_expected":true,"cases":14,"refused_as_expected":14}
```

## 4. T11.128.6 — Extended assurance stack with distinct failure modes

Implementation `src/tools/assurance_stack.rs`; CLI
`target/debug/t11_128 assurance-stack --json`; schema
`tekmerion.assurance-stack/1`.

Ten mechanisms participate in one policy evaluation, five P0 and five P1, with
54 distinct failure/blocker codes (uniqueness check `all_distinct=true`):

- P0: `slsa_build_provenance`, `sigstore_private_pki_identity`,
  `reproducible_builds`, `merkle_evidence_dag`, `independent_proof_replay`.
- P1: `sacm`, `spdx_cyclonedx_inventories`, `transparency_logs`, `tuf`,
  `rfc3161_timestamps`.

Local checks are real where feasible: SHA-256 subject/imprint recomputation,
HMAC-SHA-256 fixture signature verification, domain-separated Merkle leaf/node
hashing with inclusion-proof verification, evidence DAG dependency/cycle and
content-bound node digest checks, native `Certificate::parse` plus
authoritative `native::check` replay under a declared budget, SACM
claim/evidence/support validation, inventory component/dependency/digest
validation, TUF expiry/rollback/threshold/signature/target checks and timestamp
age/skew policy.

Measured report (`part_b/assurance_stack_report.json`):

```
"mechanism_count":10
"p0_count":5
"p1_count":5
"failure_code_uniqueness":{"all_distinct":true,"duplicate_codes":[],"total_codes":54}
"valid_stack_accepted":true
"adversarial_summary":{"all_refused_as_expected":true,"cases":49,"refused_as_expected":49}
"external_blocker_count":5
```

Live-external mode fails closed with exact blockers (`external_mode_refused=true`,
`external_blockers` in report):

- `ExternalSlsaBuilderUnavailable` — no live SLSA build platform/builder.
- `ExternalSigstoreUnavailable` — no Sigstore/Fulcio/Rekor or private PKI root.
- `ExternalTransparencyLogUnavailable` — no live transparency log/Rekor endpoint.
- `ExternalTufRepositoryUnavailable` — no live TUF repository/root-update server.
- `ExternalRfc3161TsaUnavailable` — no live RFC3161 TSA or CMS trust chain.

## 5. T11.128.8 — Executable checker refinement boundary extended

Implementation `src/tools/checker_refinement.rs`; CLI
`target/debug/t11_128 checker-refinement --json`; schemas
`tekmerion.checker-refinement/1`,
`tekmerion.checker-refinement-verdict/1`.

Statement: `RustAccept(b) => exists c, Decode(b)=c and Valid(c)`, where
`Decode` is `native::Certificate::parse` and `Valid` is the authoritative
`native::check`. Acceptance is produced only after `native::check` returns a
theorem on the decoded certificate and is cross-checked against a direct
`native::check` call; non-accepted paths never carry theorem evidence. Budgets
are enforced by `native::bounded::Budget` before checking; acceptance never
replaces kernel acceptance and no TCB member was added.

Measured report (`part_b/checker_refinement_report.json`):

```
"obligation_count":29
"categories":[{"cases":10,"category":"dependency_validation"},{"cases":9,"category":"integer_promotion"},{"cases":6,"category":"malformed_input"},{"cases":4,"category":"resource_exhaustion"}]
"summary":{"accept_cases":4,"accept_paths_validated_by_native_checker":4,"all_passed":true,"deterministic_verdicts":true,"reject_cases":25,"reject_paths_never_accepted":25}
"verdict_serialization":{"case_count":11,"passed_count":11,"all_passed":true}
"refinement_boundary":{"decode":"native::Certificate::parse (strict canonical certificate parser)","resource_envelope":"native::bounded::Budget enforced before native::check","tcb_expanded":false,"unverified_native_computation_replaces_kernel":false,"valid":"native::check (authoritative pure verdict path)"}
"formal_proof_blocker":{"status":"open","formal_proof_produced":false}
```

**Formal proof blocker:** no mechanised theorem connects the Rust
implementation (`native::Certificate::parse` + `native::check`) to the Lean
model in `verification/tnps/Ale04.lean`; `verification/tnps/README.md` records
G2/G3 as open. A Lean/HOL refinement proof requires a formal semantics or
checked extraction of the Rust parser/checker (including number parsing,
integer widths and allocation bounds) and a checked correspondence theorem.
This task produced the executable obligation matrix and verdict harness only.

## 6. Commands, builds, tests and verification outputs

### 6.1 Memory before build

Exact `free -g` output observed before the first build
(`part_b/free_before_build.txt`):

```
total        used        free      shared  buff/cache   available
Mem:             125          24          95           0           6         101
Swap:            125          54          71
```

Exact `free -g` output before final checks
(`part_b/free_before_final_checks.txt`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          26          96           0           4          99
Swap:            125          56          68
```

All builds/tests ran with `tools/cap.sh --timeout 900 8G -- env
CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo ... -j1`. The 8G cap with default
incremental was hit by LLVM allocator memory on the full crate build; retrying
under the same 8G cap with `CARGO_INCREMENTAL=0` succeeded (peak sampled RSS
about 5.0 GB). No proof build was run.

Final build output tail (`part_b/build_t11_128_final.txt`):

```
warning: `tekmerion` (lib) generated 249 warnings (run `cargo fix --lib -p tekmerion` to apply 127 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 0.01s
cap.sh: group=2584452 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.027
```

### 6.2 New tests

Exact result lines from `part_b/tests_new.txt` (all suites passed):

```
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

### 6.3 Parity and schema tests

`part_b/tests_parity.txt` (`cargo test` for oracle and port parity suites):

```
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.26s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
```

`part_b/tests_parity_schema.txt` (targeted schema conformance lifecycle tests):

```
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.09s
```

### 6.4 Required verification commands

Baseline regeneration output (`part_b/schema_baseline_write.txt`):

```
schema_conformance: wrote baseline tests/t11_134_8_support/schema_baseline.json (108 schema(s))
```

`./target/debug/schema_conformance --root . --json` was saved as
`part_b/schema_conformance.json`; its text summary
(`part_b/schema_conformance.txt`) is:

```
schema_conformance: ok (108 schema(s), breaking=0, additive=0)
```

The JSON fields include `"ok":true`, `"schema_count":108`,
`"breaking_changes":0`, `"additive_changes":0`.

`./target/debug/oracle_parity --verify-freeze --root .` was saved as
`part_b/oracle_parity.txt`; final summary line:

```
ORACLE_PARITY_FREEZE_OK manifest=research/rust-oracle-manifest.json manifest_sha256=791e53d6478944f5b5b0bc26e28e458b128b1cbec781bc131b9eccb6b1e43afe manifest_bytes=25306 oracles=29 bytes=1687612
```

`./target/debug/port_parity --root . --check` (`part_b/port_parity.txt`):

```
PORT_PARITY_CHECK_OK rows=322 byte_identical=58 json_bytes=1025844 markdown_bytes=70569
```

`git status --porcelain -- '*.py'` was saved as `part_b/git_status_py.txt` and
is 0 bytes (no Python file changed). `wc -l
research/axis-a/proof-consultations.jsonl` (`part_b/proof_consultations_check.txt`):

```
0 research/axis-a/proof-consultations.jsonl
```

### 6.5 Receipt lint

`./target/debug/receipt_lint research/receipts` exited 0; raw output is stored in
`part_b/receipt_lint.txt`. Its final line is:

```
receipt_lint: 0 offender(s), 36 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

## 7. Honest blockers and non-claims

- **Formal proof absent:** T11.128.8 is an executable obligation matrix, not a
  mechanised Lean/HOL refinement proof of the Rust parser/checker; the exact
  blocker is recorded in section 5 and in the report.
- **External PKI/services absent:** DSSE, PKI, transparency, TUF and RFC3161
  signatures are real HMAC-SHA-256 over declared test-fixture keys. No
  public-key identity, Sigstore, live SLSA builder, transparency log, TUF
  repository, CMS/RFC3161 TSA or external attestation service is claimed; live
  mode fails closed with exact blocker codes.
- **Local projection scope:** SARIF and in-toto projections are deterministic
  Tekmerion representations with canonical payload embedding, not arbitrary
  third-party SARIF rule sets or external predicate authorities.
- **Reproducible builds scope:** the check compares declared output bytes and
  metadata digests; it is not an independent full project rebuild.
- **Canonical facts are identities:** theorem validity remains the native
  checker's authority; digest bindings do not establish truth.
- Protected target, answer text, proof directory and OCaml WIP content were
  not opened, listed, modified or cited; no protected path appears in the
  worktree diff. No network, no new dependency and no verdict-path change was
  made.
