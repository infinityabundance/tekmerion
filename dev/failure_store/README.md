# `dev/failure_store` — content-addressed failure evidence (development only)

This directory is an **exploration-plane** tool. It is not production code.

- It is **not imported** by the library, the checker, the compiler, the emitter,
  the adjudicator, or any public API. Nothing under `src/**` references it.
- It is **not wired into scheduling**. The negative-knowledge view is a report,
  not a control loop.
- Nothing here is a theorem, a certificate, a kernel verdict or a claim about a
  published target. It records what an attempt did and refuses to inflate that
  into more than it is.
- The Python prototype `store.py` is retired in
  `research/rust-port-deletions.json`; the native implementation is
  `src/tools/failure_store.rs` + `src/bin/failure_store.rs`. It needs no HOL, no
  network, and no `.bench` artifact to run.

The vocabulary mirrors `src/tools/failure.rs` conceptually (typed outcomes,
failure kinds, edge kinds, diagnoses, negative-knowledge authority). This tool
does **not** import that Rust module and does not change it.

## Layout

```
research/failures/
  events/<id>.json       immutable failure observations
  diagnoses/<id>.json    appended readings of an observation
  links/<id>.json        causal/structural edges between observations
  negative/<id>.json     negative-knowledge entries
  index.json             deterministic derived view (safe to rebuild)
```

The four record directories are append-only. `index.json` is derived and is
never an input to an address.

## Content addressing

A record *body* is a JSON object. Its canonical serialisation is:

```python
json.dumps(body, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
```

encoded as UTF-8. The record **id** is the SHA-256 of exactly those bytes. The
file is `<id>.json` and contains exactly those bytes — there is no `id` field
inside the file. Therefore:

```python
sha256(path.read_bytes()) == path.stem
```

holds for every record. Loading a record adds the derived `id` key in memory.
`verify` rechecks the address and the canonical form of every file, and
recomputes every `provenance` digest from the working tree.

## Append-only rule

- A new record is written with `O_EXCL`; an existing path is never rewritten.
- Re-adding identical bytes returns `(id, added=False)` and changes nothing.
- A differing file at an existing address is an error, and a tampered record is
  reported by `verify` rather than silently accepted.
- There is no delete or mutate operation.
- A later reading is a new **diagnosis** record that names the observation; the
  observation itself is never edited.

## Event schema

Required fields (all validated before a write):

| field | meaning |
|---|---|
| `schema` | `tekmerion-failure-event/v1` |
| `record_class` | `observation` |
| `recorded_at` | date the event was recorded in this store |
| `attempt` | the attempt identity (`task/phase`) |
| `parent` | parent event id, or `null` |
| `obligation` | the obligation the attempt was trying to discharge |
| `context` | semantic context (architecture, target, arithmetic form) |
| `backend` | the backend or tool that failed |
| `before` | the proof/tool state at entry (`{"state": ...}`) |
| `outcome` | one of the eight typed outcomes below |
| `operation` | `{"name", "detail"}` |
| `dependencies` | list of `{"obligation", "description"}` the attempt relied on |
| `cost` | `wall_millis`, `memory_bytes`, `steps` (each `null` or non-negative) |
| `provenance` | list of `{"role", "path", "sha256"}`; digests are recomputed |
| `retention` | `{"tier": occurrence/structured/diagnostic/replayable, "artifact"}` |
| `replay` | how to reproduce the observation, or why it cannot be replayed |
| `observation` | the raw immutable fact (status, exit code, route lines, ...) |
| `epistemic` | derived category and an explicit `logical_invalidity` flag |

`id` is the content address and appears in listings, `show`, and the index.

### Typed outcomes and epistemic categories

The classifier never asserts more than the record carries. In particular it
does not turn a timeout, a missing artifact, a backend exception or a policy
refusal into a refuted proposition.

| outcome | failure kind | epistemic category | `logical_invalidity` |
|---|---|---|---|
| `residual` | `mathematical_residual` | `typed-residual` | false |
| `missing_premise` | `missing_premise` | `insufficient-evidence` | false |
| `counterexample` (validated by a named checker in a named domain) | `verified_counterexample` | `validated-refutation` | true |
| `counterexample` (unvalidated/rejected) | `missing_witness` | `insufficient-evidence` | false |
| `representation_mismatch` | `representation_mismatch` | `typed-residual` | false |
| `unsupported_semantics` | `semantic_gap` | `unsupported-functionality` | false |
| `resource_exhausted` | `resource_exhaustion` | `exhausted-resources` | false |
| `backend_exception` | `implementation_defect` | `implementation-fault` | false |
| `policy_refusal` | `assurance_refusal` | `policy-refusal` | false |

A write is refused if `epistemic.category` disagrees with the typed
classification, or if `logical_invalidity` is true for anything other than a
validated counterexample. The committed store contains zero validated
counterexamples and zero logical refutations.

### Replay context

`replay.status` is one of:

- `replayed` — the command was run and the observation reproduced;
- `command-recorded-not-run` — an exact command and artifact digests are
  recorded, but this item did not re-run it;
- `artifact-retained` — the observation artifact itself is retained (for
  example a refusal JSON);
- `not-recorded` — there is no runnable reproduction; `reason` is mandatory.

No committed record uses `replayed`. Commands and `.bench` digests are parsed
from the committed receipts; they were not re-typed and were not executed.

## Diagnoses

A diagnosis is a separate content-addressed record:

```json
{
  "schema": "tekmerion-failure-diagnosis/v1",
  "record_class": "diagnosis",
  "of": "<event id>",
  "kind": "<one of the thirteen failure kinds>",
  "confidence": "low | medium | high",
  "relation": "confirms | corrects | supersedes",
  "supersedes": "<diagnosis id, only for supersedes>",
  "evidence": [{"source": "...", "detail": "..."}],
  "rationale": "..."
}
```

`of` must name a stored event. A `supersedes` diagnosis must name an existing
diagnosis of the same event; an orphan correction is refused. The observation
it is about is never modified.

## Links and edge direction

Every link is `(from, kind, to)` and is read with `from` as the subject:

| kind | reading |
|---|---|
| `depends_on` | from depends on to |
| `caused_by` | from was caused by to |
| `refines` | from is refined to to (to is the smaller residual/record) |
| `contradicts` | from contradicts to |
| `resolved_by` | from is resolved by to |
| `generalizes` | from generalizes to |
| `recurs_in` | from recurs in to |
| `supersedes` | from supersedes to |
| `invalidated_by` | from is invalidated by to |

`status` is `hypothesis` or `established`. An established link requires
non-empty evidence. A hypothesis is preserved as such; the store never promotes
it implicitly. Both endpoints must exist, self-loops are refused, and a second
record for the same `(from, kind, to)` is refused.

## Negative knowledge

Two authorities, and only one may exclude:

- `CertifiedImpossibility` — may exclude candidates in its **exact** domain,
  and only when it carries evidence plus a refutation that points at a stored
  counterexample validated by a named checker in a named domain.
- `EmpiricalStrategyFailure` — may **only** contribute `scheduling_weight`. It
  never excludes.

The committed store contains **zero** certified impossibilities: no real
refutation exists in the ingested material. All three entries are empirical and
report `may_exclude=false`.

## Commands

```sh
# Verify addresses, canonical form, provenance digests and cross-references.
target/debug/failure_store verify

# Ingest the real committed failures (idempotent).
target/debug/failure_store seed-real

# Rebuild the derived index.
target/debug/failure_store index

# Views.
target/debug/failure_store list
target/debug/failure_store show <id-or-unique-prefix>
target/debug/failure_store graph
target/debug/failure_store negative
```

Tests:

```sh
cargo test --offline --test t11_131_8e_python_test_batch failure_store
```

Tests cover canonical determinism, duplicate ingestion, append-only refusal,
all eight typed outcomes and their classifications, all nine edge kinds and the
hypothesis/established discipline, diagnosis supersession, negative-knowledge
authority, and ingestion of the eight real events with recomputed source
digests. They use only the standard library.

## What this does not claim

- No theorem is proved, refuted, or re-verified. No kernel, HOL Light, solver,
  checker or emitter was run for this item.
- The replay commands are recorded from receipts but were not executed here; the
  `.bench` artifacts they name are not tracked.
- The successful ARM `bignum_madd` observation is a checked control, not a
  failure, and is not ingested as one.
- The store is not used by production code and does not alter any coverage,
  claim, proof, evidence or frozen file.
