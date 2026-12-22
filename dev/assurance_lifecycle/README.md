# `dev/assurance_lifecycle` — dependency-aware continuous assurance (development only)

This directory is **exploration-plane tooling**. It is not production code.

- It is **not imported** by the Tekmerion library, checker, compiler, emitter or
  any public API. Nothing under `src/**` references it.
- It adds **nothing** to `Cargo.toml`, the crate include list, or any build
  input. It is not compiled by `cargo` and is not part of a release.
- Its Python prototypes (`demo.py`, `lifecycle.py`, `test_lifecycle.py`) are
  retired in `research/rust-port-deletions.json`; the native Rust port is
  `src/tools/dev_assurance_lifecycle_demo.rs` + `src/tools/dev_assurance_lifecycle_lifecycle.rs`
  and the binary `dev_assurance_lifecycle_demo`. It needs no HOL, no network, no
  solver and no `.bench` artefact.
- It does **not check a proof**, run a kernel, invoke a checker, or promote a
  claim to `checked` on its own authority. It records and enforces the *state*
  of evidence that other tools produce.

The module is deliberately separate so that an experimental lifecycle engine
cannot change production behaviour, dependencies, or a published claim.

## Lifecycle boundary — not a second admission authority (T11.90.9)

`dev/assurance_lifecycle` is a **development model** of the lifecycle the
production path needs. It is **not** a second admission authority.

- Production admission remains **the native `evidence_dimensions` tool and the
  checker verdict**. That is the only admission authority. (The retired Python
  prototype `tools/evidence_dimensions.py` is recorded in
  `research/rust-port-deletions.json`.)
- This model must **not** be connected as a competing source of assurance
  truth: no production tool, checker, emitter, compiler, scheduler or release
  process may read its state to decide whether a claim is admitted.
- It records and enforces the *state* of evidence that other tools produce. It
  never advances a claim to `admitted` on its own authority and never substitutes
  for the production admission path.
- A future integration may only **consume** the production verdict; it may not
  become an alternative origin of one. If the two ever disagree, the production
  admission path is authoritative and the model is wrong.

This boundary is a design constraint, not a claim about the model's
capabilities: even a fully working lifecycle model does not become an admission
authority by being correct.

## What it does

The lifecycle answers four questions, deterministically and offline:

1. **What evidence exists, and what does it bind?** Every submission is an
   immutable, content-addressed `EvidenceRecord`.
2. **What is its state?** The effective state is `constructed`, `checked`,
   `admitted`, `superseded`, `revoked` or `invalidated`, derived by replaying
   an append-only event log. Records are never edited or deleted.
3. **What breaks when something changes?** A dependency graph plus the
   transitive reverse cone invalidates exactly the affected evidence and
   preserves the rest. The minimal re-verification plan is returned before any
   state is changed.
4. **Was assurance restored, and by what?** Assurance is restored only by
   *newly* checked-and-admitted evidence whose binding differs from the
   invalidated evidence. Stale evidence is never reported as current.

## Architecture

```
  EvidenceRecord (immutable, content-addressed)
        |
        |  register / check / admit / invalidate / revoke / supersede / restore
        v
  Event log (append-only, content-addressed, deterministic seq)
        |
        |  replay(events, upto=seq)
        v
  Snapshot ── per-record state, supersession pointers, reasons, restorations
        |
        +── DependencyGraph ── topological order, dependents, prerequisites
        +── assurance(obligation) ── assured / dirty / restored
```

### `EvidenceRecord`

The record body is canonical JSON; its id is `sha256(canonical_bytes(body))`.
The body has no `id` field: the address *is* the identity.

| field | meaning |
|---|---|
| `statement_digest` | SHA-256 of the statement/specification identity |
| `object_digest` | SHA-256 of the object/artefact (machine code, bytes) |
| `certificate_digest` | SHA-256 of the certificate/verification payload |
| `semantics` | semantics/model version string |
| `checker` | checker version string |
| `assumptions` | sorted, duplicate-free assumption ids |
| `defeaters` | sorted, duplicate-free defeater ids |
| `dependencies` | sorted, duplicate-free evidence-record ids |
| `declared_status` | the submitter's claim (`constructed`/`checked`/`admitted`) |
| `supersedes` | replacement pointer: the record id this one intends to replace |
| `artifact` | optional logical artefact name for concurrent-change detection |
| `created_at` | caller-supplied timestamp (no wall clock is read) |
| `note` | free text |

`declared_status` is a **claim**, not authority. Every record starts
`constructed`, even when it declares `admitted`. Only a supplied verdict can
advance it.

### `Event`

An event is also canonical JSON and content-addressed. Kinds:

`register`, `check`, `admit`, `invalidate`, `revoke`, `supersede`, `restore`,
`refusal`, `change`, `observe`.

A `register` event embeds the full record body, so the event sequence alone is
enough to reconstruct the state at any point. Invalidation, revocation,
supersession, restoration and every refusal are events; no record is rewritten
to record them.

## State machine

```
constructed --check(verdict)--> checked --admit(admission)--> admitted
      \                          \                              /
       \                          \                            /
        +-------- supersede / revoke / invalidate -------------+
```

| from | operation | to | typed refusal if illegal |
|---|---|---|---|
| `constructed` | `check` with a matching verdict | `checked` | `illegal-transition` |
| `checked` | `admit` with a matching admission | `admitted` | `illegal-transition` |
| any active | `invalidate` | `invalidated` | — |
| any non-revoked | `revoke` | `revoked` | `illegal-transition` |
| any active | `supersede` | `superseded` | `illegal-transition` |

`superseded`, `revoked` and `invalidated` are terminal. A revoked record can
never be silently restored; a superseded record remains fully inspectable.

### Admission rule

Admission requires **all** of:

1. the record is currently `checked`;
2. the admission identity matches the record on statement, object, certificate,
   semantics and checker;
3. the admission identity matches the verdict that performed the check;
4. every dependency is currently `admitted`;
5. if the logical artefact is tracked, the observed artefact digest equals the
   evidence's `object_digest`.

A failed admission is a structured `refusal` event with a cause class and a
typed `LifecycleError`.

## Invalidation and the local cone

`invalidate_change(kind, value, ...)` matches records by a change kind and
invalidates:

- the **direct matches** with the specific cause class, and
- every **transitive dependent** with `transitive-invalidation`.

Change kinds and default causes:

| kind | default cause |
|---|---|
| `artifact` | `modified-bytes` |
| `statement` | `changed-specification` |
| `certificate` | `revoked-certificate` |
| `semantics` | `changed-semantics` |
| `checker` | `incompatible-checker` |
| `assumption` | `invalidated-assumption` |
| `dependency` | `changed-dependency` |
| `record` | `transitive-invalidation` |

`plan_reverification(kind, value)` returns the minimal affected records and
obligations *without* mutating state. The unaffected set is explicit. A local
change (for example one object digest) dirties only its local cone.

The dependency graph includes assumption nodes (`assumption:<id>`), so an
assumption change can be reasoned about as a graph change too. Topological
order is deterministic: a prerequisite is always before its dependents and
ties are broken lexicographically.

## Restoration

Assurance is tracked per **obligation** (the statement digest).

- `assured`: an admitted, currently-active record exists.
- `dirty`: a previously admitted record was invalidated/revoked/superseded and
  no admitted replacement exists.
- `restored`: assurance is present, and it comes from evidence admitted *after*
  the invalidating/revoking event.

An admission that restores a dirtied obligation appends a `restore` event with
the newly admitted record and the lost records it replaces. Restoration is
refused when:

- the record is the old invalidated/revoked record (terminal states never
  transition back);
- the new record's **evidence fingerprint** is identical to an invalidated or
  revoked record. The fingerprint is
  `(statement, object, certificate, semantics, checker, assumptions, defeaters,
  dependencies)`. Re-submitting byte-identical evidence under a new timestamp is
  stale, not restoration;
- a dependency of the new record is not currently admitted. Restoration is
  therefore performed in dependency order.

`created_at` is excluded from the fingerprint on purpose: changing a timestamp
does not change what was verified.

## Failure integration

A refusal is a `refusal` event; an invalidation is an `invalidate` event. Both
carry a cause class. The implemented cause classes are:

`modified-bytes`, `changed-specification`, `changed-dependency`,
`invalidated-assumption`, `revoked-certificate`, `changed-semantics`,
`stale-evidence`, `incompatible-checker`, `substitution`, `interruption`,
`concurrent-modification`, `transitive-invalidation`.

`LifecycleError` carries both a fine-grained `code` (for example
`illegal-transition`, `substitution`, `dependency-not-admitted`) and the
coarse `cause` class.

## Audit reconstruction

`replay(events, upto=seq)` reconstructs the state at any sequence point. It
also validates the sequence: a register event whose body does not hash to its
record id is refused, and an illegal transition in a supplied sequence is
refused rather than silently applied. `life.why(record_id)` returns the
recorded reasons for invalidation/revocation/supersession.

Stale evidence is never reported as currently valid: `valid_records()` contains
only records whose effective state is `admitted` *now*.

## Content identity is not authenticity

SHA-256 provides **content identity**, not authenticity. There is no signature,
no key and no secret. Anyone can recompute a digest. The lifecycle refuses a
substituted record because its *content* differs from the record the verdict or
dependency names; it does not and cannot establish who produced the bytes.

## Determinism

- canonical JSON: `sort_keys=True`, compact separators, UTF-8;
- ids are SHA-256 of exactly those bytes;
- every timestamp is supplied by the caller (`created_at`/`at`);
- no wall clock, randomness, hash iteration order or environment is read;
- topological order and all result lists are sorted.

The same record bodies and the same call sequence with the same timestamps
produce the same record ids, event ids, topological order and audit output.

## API overview

```python
import lifecycle as lc

life = lc.Lifecycle()
body = lc.make_record(
    statement_digest=lc.digest_text("spec"),
    object_digest=lc.digest_text("machine-code"),
    certificate_digest=lc.digest_text("certificate"),
    semantics="isa-v1",
    checker="checker-1",
    assumptions=("assumption-a",),
    created_at="2026-12-11T00:00:01Z",
)
rid = life.register(body)
life.check(rid, lc.verdict_for(body), "2026-12-11T00:00:02Z")
life.admit(rid, lc.admission_for(body), "2026-12-11T00:00:03Z")

life.invalidate_change("artifact", body["object_digest"], "2026-12-11T00:00:04Z")
life.plan_reverification("artifact", body["object_digest"])
life.dirty_obligations()
life.assurance(body["statement_digest"])
life.restored_obligations()
life.replay(upto=10)
life.audit_rows()
```

## How this stays out of production

| boundary | state |
|---|---|
| `Cargo.toml` | unchanged; no dependency added |
| `src/**` | unchanged; nothing imports this module |
| crate include list | unchanged |
| library/checker/compiler/emitter/API | unchanged |
| network / solver / kernel | never used |
| third-party packages | none |

The package is a sibling of `dev/failure_store` and follows the same
exploration-plane rules.

## Commands

```sh
# End-to-end demonstration; exits non-zero if an invariant is violated.
target/debug/dev_assurance_lifecycle_demo

# Native test suite (includes the 12 adversarial scenarios and positive tests).
cargo test --offline --test t11_131_8e_python_test_batch assurance_lifecycle
cargo test --offline --test t11_131_7e_boundary_access_dev_prototypes assurance_lifecycle
```

The Python prototype files were retired in T11.131.8; the native port lives in
`src/tools/dev_assurance_lifecycle_lifecycle.rs`, `src/tools/dev_assurance_lifecycle_demo.rs`
and `src/bin/dev_assurance_lifecycle_demo.rs`.

## Adversarial scenarios mapped to tests

| scenario | test |
|---|---|
| modified machine-code bytes | `test_01_modified_machine_code_bytes` |
| changed specifications | `test_02_changed_specifications` |
| altered dependencies | `test_03_altered_dependencies` |
| invalidated assumptions | `test_04_invalidated_assumptions` |
| revoked certificates | `test_05_revoked_certificates` |
| changed semantic models | `test_06_changed_semantic_models` |
| stale evidence | `test_07_stale_evidence_is_never_restored` |
| incompatible checker versions | `test_08_incompatible_checker_versions` |
| malicious evidence substitution | `test_09_malicious_evidence_substitution_is_refused` |
| interrupted verification workflows | `test_10_interrupted_verification_workflow` |
| concurrent artefact modifications | `test_11_concurrent_artefact_modification` |
| transitive dependency invalidation | `test_12_transitive_dependency_invalidation` |

Every adversarial test asserts that affected assurance is invalidated,
unaffected assurance is preserved, stale evidence is not reported valid, and
restoration happens only through newly admitted evidence. The substitution test
includes the negative control that a different digest is refused.

## What this does not claim

- No proof is checked, constructed or promoted. The lifecycle stores states.
- No kernel, HOL Light, solver, checker or emitter is run.
- No cryptographic signature exists; identity is not authenticity.
- The tool is not wired into CI, scheduling, the library or any public API.
- It is not a substitute for the strict admission path in the production
  repository; it is a development model of the lifecycle that path needs.
