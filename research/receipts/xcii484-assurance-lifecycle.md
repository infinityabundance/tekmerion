# XCII.484 — dependency-aware continuous formal-assurance lifecycle (development tooling)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, HEAD `0864062b3e5b3b687e3bb069d25be55b67bbca11` (no commit, no push).
- `supersedes: []`
- `superseded_by: null`
- Queue items: **T11.86.7.1–T11.86.7.4** / P1.3.
- Status: **development-only tooling implemented and tested.** No production
  file, no Cargo dependency, no library/checker/compiler/API path changed.
- Repository state at receipt time: `base=0864062b3e5b3b687e3bb069d25be55b67bbca11 branch=staging remote=0864062b3e5b3b687e3bb069d25be55b67bbca11 worktree=dirty`.

## 1. Boundary

The deliverable is an **exploration-plane** package under
`dev/assurance_lifecycle/`. It is not imported by the Tekmerion library, the
checker, the compiler, the emitter or any public API. It adds nothing to
`Cargo.toml`, `src/**` or the crate include list. It uses only the Python 3
standard library, needs no network, and runs no cargo/HOL/solver/kernel.

It is a lifecycle model, not a verifier. It stores evidence state; it never
checks a proof and never promotes a record to `checked` without a supplied
verdict record.

New files:

| Path | Purpose |
|---|---|
| `dev/assurance_lifecycle/lifecycle.py` | implementation (standard library only) |
| `dev/assurance_lifecycle/test_lifecycle.py` | 12 adversarial scenarios + 10 positive tests |
| `dev/assurance_lifecycle/demo.py` | runnable end-to-end demonstration; non-zero on invariant violation |
| `dev/assurance_lifecycle/README.md` | architecture, invariants, separation and boundaries |
| `research/receipts/xcii484-assurance-lifecycle.md` | this receipt |

No production file was edited. The two `M research/assessments/...` entries in
the working tree were present at intake and were not touched by this task.

## 2. What was implemented

### 2.1 Content-addressed evidence records

`make_record` builds a canonical JSON body binding:

`statement_digest`, `object_digest`, `certificate_digest`, `semantics`,
`checker`, `assumptions`, `defeaters`, `dependencies`, `declared_status`
(the admission-status claim), `supersedes` (the supersession pointer),
`artifact` (optional), `created_at` (caller timestamp) and `note`.

The record id is `sha256(canonical_bytes(body))`. The body has no `id` field.
`declared_status` is a claim only: every record starts `constructed`, and only a
supplied verdict can advance it.

### 2.2 Content-addressed, append-only events and replay

Every action is an event: `register`, `check`, `admit`, `invalidate`,
`revoke`, `supersede`, `restore`, `refusal`, `change`, `observe`. Each event is
canonical JSON, SHA-256 addressed, and carries a deterministic sequence number.
A `register` event embeds its record body, so a sequence of events alone
reconstructs the state at any point. `replay(events, upto=seq)` validates the
sequence and refuses a register event whose body no longer hashes to its record
id.

### 2.3 Dependency graph and deterministic topological order

`DependencyGraph` covers evidence records, their dependency edges and
`assumption:<id>` nodes. `topological_order()` places every prerequisite before
its dependents and breaks ties lexicographically. Cycles are refused.
`dependents()` computes the transitive reverse cone used by invalidation.

### 2.4 State machine

`constructed -> checked -> admitted`, with `superseded`, `revoked` and
`invalidated` as terminal states. `checked` and `admitted` are distinct.

Admission requires: the record is `checked`; the admission identity matches the
record on statement/object/certificate/semantics/checker; it matches the
recorded verdict; every dependency is currently `admitted`; and, where an
artefact is tracked, the observed digest matches the evidence. An illegal
transition is refused with a typed `LifecycleError` (`code` + `cause`), and the
refusal is appended as a structured `refusal` event.

### 2.5 Invalidation of exactly the local cone

`invalidate_change(kind, value, ...)` selects direct matches by
artifact/statement/certificate/semantics/checker/assumption/dependency/record,
invalidates them with the specific cause class, and invalidates their
transitive dependents with `transitive-invalidation`. `preserved` names every
unaffected record. Invalidation is an event; the record remains inspectable.
`plan_reverification(kind, value)` returns the minimal affected records and
obligations before any state changes and names the unaffected set.

### 2.6 Revocation and supersession

`revoke` is an explicit event with a reason and the `revoked-certificate`
cause; a revoked record can never be silently restored, and its dependents are
invalidated. `supersede(old, new, reason)` is an explicit event; the
replacement must carry a `supersedes` pointer to the old record, must not
depend on it, and the old record remains inspectable as `superseded`.

### 2.7 Restoration only by newly admitted evidence

A `restore` event is appended when a newly admitted record restores a dirty
obligation. Restoration is refused when:

- the record is the old terminal record (terminal states never transition back);
- the new record's **evidence fingerprint** is identical to an invalidated or
  revoked record. The fingerprint covers statement, object, certificate,
  semantics, checker, assumptions, defeaters and dependencies; the timestamp is
  excluded. A byte-identical resubmission under a new timestamp is stale;
- a dependency of the new record is not currently admitted, so restoration is
  performed in dependency order.

### 2.8 Audit reconstruction

`replay(upto=seq)` reconstructs any historical point. `why(record_id)` reports
the event sequence, cause and reason for invalidation/revocation/supersession.
`valid_records()` contains only records whose effective state is `admitted`
now, so stale evidence is never reported as current.

### 2.9 First-class failure integration

Refusals and invalidations are structured events with a cause class. All twelve
directive classes are implemented:

`modified-bytes`, `changed-specification`, `changed-dependency`,
`invalidated-assumption`, `revoked-certificate`, `changed-semantics`,
`stale-evidence`, `incompatible-checker`, `substitution`, `interruption`,
`concurrent-modification`, `transitive-invalidation`.

## 3. Identity is not authenticity

SHA-256 is used for content addressing only. There is no signature, key or
secret. The lifecycle refuses substituted content because it does not match the
record the verdict or dependency names; it does not establish who produced the
bytes. This is stated in the module docstring and the README.

## 4. Determinism

Canonical JSON (`sort_keys=True`, compact separators, UTF-8), SHA-256 ids, and
caller-supplied timestamps. No wall clock, randomness, environment or hash
iteration order is read. The same record bodies and call sequence reproduce the
same record ids, event ids, topological order and audit output. A test builds
two identical lifecycles and asserts identical event ids.

## 5. Commands and verbatim output

### 5.1 Tests — 22 tests, all passing

```
$ cd dev/assurance_lifecycle && python3 -m unittest -v test_lifecycle 2>&1 | tail -40
test_01_modified_machine_code_bytes (test_lifecycle.LifecycleTestCase.test_01_modified_machine_code_bytes) ... ok
test_02_changed_specifications (test_lifecycle.LifecycleTestCase.test_02_changed_specifications) ... ok
test_03_altered_dependencies (test_lifecycle.LifecycleTestCase.test_03_altered_dependencies) ... ok
test_04_invalidated_assumptions (test_lifecycle.LifecycleTestCase.test_04_invalidated_assumptions) ... ok
test_05_revoked_certificates (test_lifecycle.LifecycleTestCase.test_05_revoked_certificates) ... ok
test_06_changed_semantic_models (test_lifecycle.LifecycleTestCase.test_06_changed_semantic_models) ... ok
test_07_stale_evidence_is_never_restored (test_lifecycle.LifecycleTestCase.test_07_stale_evidence_is_never_restored) ... ok
test_08_incompatible_checker_versions (test_lifecycle.LifecycleTestCase.test_08_incompatible_checker_versions) ... ok
test_09_malicious_evidence_substitution_is_refused (test_lifecycle.LifecycleTestCase.test_09_malicious_evidence_substitution_is_refused) ... ok
test_10_interrupted_verification_workflow (test_lifecycle.LifecycleTestCase.test_10_interrupted_verification_workflow) ... ok
test_11_concurrent_artefact_modification (test_lifecycle.LifecycleTestCase.test_11_concurrent_artefact_modification) ... ok
test_12_transitive_dependency_invalidation (test_lifecycle.LifecycleTestCase.test_12_transitive_dependency_invalidation) ... ok
test_audit_reconstruction_at_any_point (test_lifecycle.LifecycleTestCase.test_audit_reconstruction_at_any_point) ... ok
test_content_addressing_is_deterministic_and_excludes_no_evidence (test_lifecycle.LifecycleTestCase.test_content_addressing_is_deterministic_and_excludes_no_evidence) ... ok
test_declared_status_does_not_confer_state (test_lifecycle.LifecycleTestCase.test_declared_status_does_not_confer_state) ... ok
test_identical_event_sequences_produce_identical_addresses (test_lifecycle.LifecycleTestCase.test_identical_event_sequences_produce_identical_addresses) ... ok
test_illegal_transitions_are_refused_with_a_typed_error (test_lifecycle.LifecycleTestCase.test_illegal_transitions_are_refused_with_a_typed_error) ... ok
test_incremental_plan_excludes_unaffected_records (test_lifecycle.LifecycleTestCase.test_incremental_plan_excludes_unaffected_records) ... ok
test_revocation_is_permanent_and_the_record_stays_inspectable (test_lifecycle.LifecycleTestCase.test_revocation_is_permanent_and_the_record_stays_inspectable) ... ok
test_superseded_record_is_not_valid_and_cannot_be_admitted (test_lifecycle.LifecycleTestCase.test_superseded_record_is_not_valid_and_cannot_be_admitted) ... ok
test_tampered_register_event_is_refused_on_replay (test_lifecycle.LifecycleTestCase.test_tampered_register_event_is_refused_on_replay) ... ok
test_topological_order_is_deterministic_and_dependencies_first (test_lifecycle.LifecycleTestCase.test_topological_order_is_deterministic_and_dependencies_first) ... ok

----------------------------------------------------------------------
Ran 22 tests in 0.010s

OK
```

The twelve adversarial tests each assert the four required properties:
affected assurance invalidated, unaffected assurance preserved, stale evidence
not reported valid, and restoration only via newly admitted evidence. The
substitution test includes the negative control that a different digest is
refused.

### 5.2 Demo — exits 0 only when every invariant holds

```
$ python3 dev/assurance_lifecycle/demo.py 2>&1 | tail -40
d108617a2099 seq=12 kind=invalidate cause=transitive-invalidation reason='depends on c901cc6b98ec3036bc2cd559f5e8b61899a54f238dc122c065b14579a819c731: root machine-code bytes modified'
  old evidence re-admission refused: stale-evidence (stale-evidence)

=== restored the root obligation with newly admitted evidence ===
  new root record: c06f855e0d5b  old root: c901cc6b98ec state=invalidated
  restored obligations: ['5776f7ae75aa']
  still dirty:          ['6d4476b276e0']

=== restored the composed obligation with newly admitted evidence ===
  new composed record: e376de303d21  old composed: d108617a2099 state=invalidated
  valid set: ['b8dbccbd48f7', 'c06f855e0d5b', 'e376de303d21']
  dirty obligations: []

=== audit reconstruction ===
  at seq 9: root=admitted composed=admitted control=admitted
  now:          root=invalidated composed=invalidated control=admitted
  event trail:
    seq= 1 kind=register   record=c901cc6b98ec cause=None
    seq= 2 kind=check      record=c901cc6b98ec cause=None
    seq= 3 kind=admit      record=c901cc6b98ec cause=None
    seq= 4 kind=register   record=d108617a2099 cause=None
    seq= 5 kind=check      record=d108617a2099 cause=None
    seq= 6 kind=admit      record=d108617a2099 cause=None
    seq= 7 kind=register   record=b8dbccbd48f7 cause=None
    seq= 8 kind=check      record=b8dbccbd48f7 cause=None
    seq= 9 kind=admit      record=b8dbccbd48f7 cause=None
    seq=10 kind=change     record=- cause=None                     root machine-code bytes modified
    seq=11 kind=invalidate record=c901cc6b98ec cause=modified-bytes           root machine-code bytes modified
    seq=12 kind=invalidate record=d108617a2099 cause=transitive-invalidation  depends on c901cc6b98ec3036bc2cd559f5e8b61899a54f238dc122c065...
    seq=13 kind=refusal    record=c901cc6b98ec cause=stale-evidence           cannot admit a invalidated record; stale evidence is not rest...
    seq=14 kind=register   record=c06f855e0d5b cause=None
    seq=15 kind=check      record=c06f855e0d5b cause=None
    seq=16 kind=admit      record=c06f855e0d5b cause=None
    seq=17 kind=restore    record=c06f855e0d5b cause=None                     newly admitted evidence restores obligation 5776f7ae75aa47041...
    seq=18 kind=register   record=e376de303d21 cause=None
    seq=19 kind=check      record=e376de303d21 cause=None
    seq=20 kind=admit      record=e376de303d21 cause=None
    seq=21 kind=restore    record=e376de303d21 cause=None                     newly admitted evidence restores obligation 6d4476b276e001da0...

DEMO OK
```

`tail -40` omits the opening `=== admitted evidence ===` block; the full run
(exit 0) begins with the three admitted records and their topological order.
The demo's invariant checks cover the invalidation cone, preservation of the
independent control, refusal of stale re-admission, per-obligation restoration,
dependency-order restoration, and historical reconstruction.

### 5.3 Syntax check

```
$ python3 -m py_compile dev/assurance_lifecycle/*.py; echo "py_compile exit=$?"
py_compile exit=0
```

### 5.4 Working tree

```
$ git status --short
 M research/assessments/xcii472-research-scheduler.md
 M research/assessments/xcii472-schedule.json
?? dev/assurance_lifecycle/
```

`git diff --stat -- Cargo.toml src` is empty (exit 0). The two `M` files were
already modified at intake and were not touched.

Final working tree after this receipt was written:

```
$ git status --short
 M research/assessments/xcii472-research-scheduler.md
 M research/assessments/xcii472-schedule.json
?? dev/assurance_lifecycle/
?? research/receipts/xcii484-assurance-lifecycle.md
```

## 6. Honest boundary

- **This tool does not itself check proofs.** It stores and enforces evidence
  state. Every `checked` entry in a test or demo is a *synthetic* supplied
  verdict; no kernel, HOL Light, solver or checker was run.
- It does not establish that a statement reflects intent, that a checker is
  sound, or that bytes are authentic. SHA-256 gives identity, not authenticity.
- The lifecycle is not wired into the production admission path, CI,
  scheduling or any public API. It is a development model of the lifecycle that
  path needs.
- The tests use synthetic digests and timestamps. No real repository artefact,
  benchmark output, proof or sealed manifest is read.
- The restoration policy is deliberately conservative: a resubmission with an
  identical evidence fingerprint is stale. A future production policy might
  distinguish a fresh check of identical evidence; this development tool
  refuses it rather than weaken the assertion.
- The two pre-existing modified assessment files and everything outside
  `dev/assurance_lifecycle/` and this receipt are untouched.

## 7. Files changed

New:

- `dev/assurance_lifecycle/lifecycle.py`
- `dev/assurance_lifecycle/test_lifecycle.py`
- `dev/assurance_lifecycle/demo.py`
- `dev/assurance_lifecycle/README.md`
- `research/receipts/xcii484-assurance-lifecycle.md`

Modified: none.
