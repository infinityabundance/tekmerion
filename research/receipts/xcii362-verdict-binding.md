# XCII.362 — bind each verdict to statement, executable, proof artefact, kernel environment and replay transcript

Task: **T11.57.1.3**. The composite evidence key already bound three per-row
things (`artifact` = the compiled executable object, `statement` = the expected
statement digest, `certificate` = the emitted proof/answer artefact) plus
`semantics` and `dependencies`. Two bindings were missing: the **kernel
environment** and the **replay transcript**. This change adds them so a verdict
that cannot be tied to the exact kernel environment and the exact replay
transcript is refused by the key, not merely assumed.

No commit, no push, no branch. Changes are left in the working tree.

## What changed

### `tools/evidence_dimensions.py`

- `EVIDENCE_KEY_COMPONENTS` is now
  `["artifact", "statement", "certificate", "semantics", "dependencies",
  "transcript", "kernel"]`.
- `transcript` = the SHA-256 of the replay-ledger bytes actually parsed. This is
  the **same `replay_digest`** obtained once by
  `load_json_with_digest(REPLAY)` (the XCII.358 TOCTOU fix); the ledger is not
  re-opened or re-hashed.
- `kernel` = the `manifest_sha256` read from the frozen engine descriptor
  (`research/sealed/frozen.json`), via the new `--frozen PATH` option (default
  `research/sealed/frozen.json`).
- Both components are global and identical for every row. `evidence_components`
  gained `transcript` and `kernel` parameters; `compute_evidence_key` already
  folds every entry of `EVIDENCE_KEY_COMPONENTS`, so the key changes
  deterministically once the two names are in that list.
- `load_kernel_manifest(path)` fails closed: a missing/unreadable/malformed
  descriptor, an absent `manifest_sha256`, or a value that is not a 64-hex
  digest raises and the production run exits 2 **before reading or writing
  anything**.
- Production freshness (Deliverable B): in the resolver path the audit's
  `engine_manifest_sha256` must equal the frozen manifest, exactly as
  `replay_sha256` must equal the replay digest. Missing, malformed, or stale is
  a refusal (exit 2) and nothing is written.
- `--check-admission` fallback: when an observation table carries no explicit
  `evidence_key`, the key is now derived from the canonical components the row
  actually carries. The production path always supplies an explicit
  seven-component key, so this fallback never narrows a production key; it keeps
  legacy five-component observation tables (e.g. the `tests/evidence_key.rs`
  fixtures) meaningful instead of turning them all into name-only refusals.
- New per-run census line, derived from the rows actually written:
  `bindings: statement=254/255 executable=255/255 certificate=211/255 kernel=255/255 transcript=255/255`.

### `tools/current_evidence.py`

- New `FROZEN` constant and `--frozen PATH` option.
- `engine_manifest_from_doc(doc)` returns the descriptor's `manifest_sha256` when
  it is a 64-hex digest, else `None`.
- `load_engine_manifest(path)` reads the descriptor and raises `ResolveError`
  when it cannot name the kernel environment.
- `audit_engine_matches(doc, expected)` is the freshness predicate used by
  `evidence_dimensions.py`: missing, malformed, or mismatched is a refusal.
- `audit(...)` now records `engine_manifest_sha256` alongside the unchanged
  `replay_sha256`. `--out` loads the frozen manifest (from `--frozen` or the
  default) and exits 2 if it is unusable.
- `--self-test` grew from **16 to 24 cases** (8 new): engine manifest recorded;
  matching accepted; missing refused; malformed refused; stale refused; frozen
  descriptor without `manifest_sha256` rejected; frozen descriptor with malformed
  `manifest_sha256` rejected; loader refuses a descriptor with no
  `manifest_sha256`.

### Regenerated production outputs

- `research/axis-a/evidence-keys.csv` — header now
  `task,artifact,statement,certificate,semantics,dependencies,transcript,kernel,evidence_key,evidence_key_reason`;
  255 rows, sorted, newline-terminated. All 210 available `evidence_key` values
  recompute exactly from their seven components; `transcript` and `kernel` each
  take one unique value across all rows (global bindings).
- `research/axis-a/evidence-dimensions.csv` — recomputed keys, same per-row
  dimensions/reasons.
- `research/receipts/xcii329-accepted-identity-audit.json` — one added field,
  `engine_manifest_sha256`.

## Verbatim command outputs

### 1. `python3 tools/current_evidence.py --self-test`

```
self-test ok clean fold applies replacement
self-test ok clean fold keeps untouched row
self-test ok clean fold records one event
self-test ok clean fold has no rejection
self-test ok stale previous refused
self-test ok missing predecessor refused
self-test ok invalid evidence refused
self-test ok invalid base evidence refused
self-test ok clean doc admitted
self-test ok rejection not admitted
self-test ok missing task not admitted
self-test ok unknown task refused
self-test ok duplicate in one extension refused
self-test ok malformed hash refused
self-test ok rebinding-row mismatch refused
self-test ok missing accepted task reported
self-test ok engine manifest recorded
self-test ok matching engine manifest accepted
self-test ok missing engine manifest refused
self-test ok malformed engine manifest refused
self-test ok stale engine manifest refused
self-test ok frozen descriptor without manifest_sha256 rejected
self-test ok frozen descriptor with malformed manifest_sha256 rejected
self-test ok loader refuses descriptor with no manifest_sha256
self-test ok: 24 cases
rc=0
```

### 2. `python3 tools/current_evidence.py --check`

```
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0
rc=0
```

142 events, 0 rejections, 255 identities, rc 0.

### 3. `python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json`

```
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0
rc=0
replay_sha256: 149980ff92b0321126350ee4f6d35a9e7ecd8c3e67263542e7f7924c9d3a51e3
engine_manifest_sha256: 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
```

### 4. `python3 tools/evidence_dimensions.py --audit research/receipts/xcii329-accepted-identity-audit.json`

```
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 255
current_emission_rows 248
historically_accepted: yes=255 no=0 unknown=0
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=211
statement_bound: yes=254 no=0 unknown=1
revoked: yes=0 no=255 unknown=0
currently_admissible: yes=254 no=0 unknown=1
evidence_key: available=210 unavailable=45
evidence_key_admitted 210 refused 45
bindings: statement=254/255 executable=255/255 certificate=211/255 kernel=255/255 transcript=255/255
rc=0
```

Per-row admissibility is unchanged: `currently_reproducible yes=211 no=37
unknown=7`, `dependency_closed yes=255`, `evidence_key available=210
unavailable=45`, `evidence_key_admitted 210 refused 45`. Adding the two global
bindings does not rescue an unavailable key: the 45 unavailable keys are caused
by pre-existing per-row gaps (`certificate` present for 211 rows, `statement` for
254), not by the new components (`kernel` and `transcript` are present for all
255). The census counts are derived from the written rows, not typed in.

### 5. Bad engine manifest (`--frozen /tmp/bad_frozen.json`, no `manifest_sha256`)

`/tmp/bad_frozen.json` contains `{"schema":"sealed-engine-freeze/v1"}`.

```
refusing: frozen descriptor /tmp/bad_frozen.json has no manifest_sha256
rc=2
research/axis-a/evidence-keys.csv: OK
research/axis-a/evidence-dimensions.csv: OK
```

(`sha256sum -c` of hashes captured immediately before the run: both production
tables unchanged. Exit 2, no production write.)

### 6. Historical refusal

`python3 tools/evidence_dimensions.py --audit research/receipts/xcii22-provenance-audit.json --historical-audit`

```
refusing: historical mode cannot write the production evidence files; pass explicit --out and --evidence-keys-out
rc=2
```

### 7. `git --no-optional-locks status --short`

```
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/evidence-keys.csv
 M research/receipts/xcii329-accepted-identity-audit.json
 M tools/current_evidence.py
 M tools/evidence_dimensions.py
```

Plus this new receipt (`research/receipts/xcii362-verdict-binding.md`).

## Internal consistency check (extra, not a required command)

```
consistent_keys 210 bad 0
transcript_unique 1 kernel_unique 1
```

The 210 available keys recompute exactly from the seven CSV components, and the
two new bindings are single-valued across all rows, i.e. genuinely global.

## What is still not bound

- **The transcript binding is ledger-level, not per-verdict.** `transcript` is
  one digest of the entire replay ledger whose bytes were parsed. Every row
  shares it. It proves a verdict is consistent with *this* ledger, and the
  per-row replay evidence (axiom mask, `nhyps`, `nfrees`) is still bound
  separately by the `dependencies` component; it is **not** a per-proof
  transcript of the individual kernel run behind each verdict.
- **The kernel binding is the descriptor's declared manifest, not a re-hash.**
  `kernel` is `frozen.json`'s `manifest_sha256`. The generator does not re-hash
  each engine binary, HOL library object, or kernel script at generation time;
  it trusts the freeze descriptor produced by `tools/freeze_sealed_engine.py`.
  A drift between the descriptor and the on-disk bytes is the sealer's control,
  not this generator's. `egress` remains `unverified`.
- **45 accepted rows still have no available key**, because a per-row component
  is genuinely absent (`certificate` for 44 rows, `statement` for 1). Those rows
  are refused by the key; they are not coerced to a partial binding. This is the
  pre-existing state, unchanged by this task.
- **Key-material domain prefix is still `evidence-key/v1`.** The component set
  grew from five to seven, so every key changes deterministically; the prefix
  string was left unchanged to keep this change minimal. If an explicit format
  version is wanted, bump the prefix to `v2` as a separate decision.
- `--check-admission` now derives a fallback key from the components a table
  actually carries. Production always passes an explicit seven-component key, so
  this cannot narrow a production key; it only lets legacy five-component
  observation tables remain meaningful.
