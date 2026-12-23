# Tekmerion schema compatibility and evolution policy (T11.134.9)

This document is the public contract for the committed JSON Schemas under
`schemas/*.json` and the versioned documents emitted by the `tekmerion` CLI and
reference API. It is enforced permanently by
`src/tools/schema_conformance.rs`, the `schema_conformance` binary, and the
integration suite in `tests/t11_134_8_hardening_schema_lifecycle.rs`.

## 1. Schema identity and version identifiers

- Every committed schema file is named `tekmerion.<name>.v<N>.json` and has a
  top-level `"$id"` string, `"$schema":
  "https://json-schema.org/draft/2020-12/schema"`, `"type": "object"`, and either
  `"additionalProperties": true` (extensible output) or `false` with every
  emitted property declared.
- Canonical `$id` form: `tekmerion.<name>/<N>`. The version `<N>` must equal the
  filename suffix `.v<N>` (for example `schemas/tekmerion.run-status.v1.json`
  has `$id` `tekmerion.run-status/1`).
- The schema `$id` is the public contract identifier. `tekmerion schema
  <id-or-filename>` resolves both forms, and `tekmerion capabilities --json`
  lists every contract, its path, presence, canonical match, and role.
- One legacy identifier is grandfathered because existing fixtures and the
  read-only Python test assert it: `schemas/tekmerion.engine-prediction.v1.json`
  uses `$id` `tekmerion.engine-prediction.v1`. No new legacy `.vN` identifiers
  are allowed; the conformance checker fails on any un-allowlisted legacy form.
- A major version is a new file and a new `$id` (`.v2.json` /
  `tekmerion.<name>/2`). Changing a schema's meaning or deleting a property is
  never done in place as a "minor" edit.

## 2. Additive minor changes (allowed in place)

The following are backward-compatible and may be made to an existing `/1`
contract, provided the conformance baseline and tests are updated in the same
change:

- Adding an optional property (not listed in `required`), for example the
  additive `journal_status`/`event_id`/`next_sequence` fields added by
  T11.134.8.
- Adding a new event kind, diagnostic code, outcome class or enum value to an
  output enum when consumers are documented to ignore unknown values.
- Adding an optional nested object/array field with an explicit null/unavailable
  representation.
- Relaxing a constraint (for example widening a type from `string` to
  `["string", "null"]`) only when existing valid documents remain valid and the
  change is recorded in the baseline as compatible.
- Adding a new schema file is additive; it must be listed in
  `schemas` capability metadata when it is a public output and added to the
  baseline manifest.

Additive changes still require: schema update, capability/schema-list
consistency, conformance baseline update (`schema_conformance --write-baseline
...`), and tests asserting both the old and new documents validate.

Recorded additive changes:

- **T11.136.13 (2026-12-23):** `tekmerion.construction-boundary.v1.json` adds
  optional `bridge_tokens` and optional `resolution` (`summary`,
  `resolved_tokens`, `evidence`) fields on recorded boundary violations. The
  semantic checker requires resolution fields when `status` is `resolved`; the
  JSON Schema itself adds only optional properties, so old documents remain
  valid.
- **T11.136.14 (2026-12-23):** new schema file
  `tekmerion.decision-0036-module-audit.v1.json` (`$id`
  `tekmerion.decision-0036-module-audit/1`) for the checked T11.118–T11.128
  module audit ledger; added to the baseline manifest as a new `/1` contract.

## 3. Breaking major changes (new `/N+1` file required)

The conformance checker treats any of the following as breaking and fails until
a new major schema file/version and explicit release decision exist:

- Removing or renaming a property declared in the baseline.
- Removing a property from `required`, or adding a new property to `required`.
- Removing an enum value from a baseline enum.
- Changing a property's `type` or removing a type constraint.
- Removing a schema file or changing its `$id` in place.
- Changing a `const` value, required discriminator, or the meaning/units of an
  existing field (a semantic breaking change even if JSON Schema keywords look
  additive; record it in this document and bump the major version).
- Tightening `additionalProperties` from `true` to `false` without declaring
  every previously emitted key.

Breaking changes require: a new `schemas/tekmerion.<name>.v<N+1>.json` with a
new `$id`, a new baseline entry, a compatibility note here, migration notes for
consumers, and tests that the old `/N` consumer path still behaves as expected
for its declared version.

## 4. Required vs optional fields and `null`

- `required` means the key is always present in an emitted document. A value may
  still be `null` when the schema allows `["<type>", "null"]`; `null` is the
  honest unavailable value and must carry a reason in `unavailable`,
  `field_notes`, or a documented `note` field.
- Optional fields are absent only for legacy documents or omitted optional
  sections; consumers must tolerate absence of optional additive fields.
- Unknown/extra fields: output schemas that declare
  `"additionalProperties": true` reserve the right to add fields; consumers
  must ignore unknown fields. Schemas with `"additionalProperties": false` are
  closed contracts and require a major version for a new field.
- `"null"` is never used to mean "verified". Verdict-bearing fields are
  `verdict` plus `outcome_class`; observational events never establish a
  verdict.

## 5. Enum evolution

- Removing a baseline enum value is breaking (detected by the conformance
  checker).
- Adding a value is additive minor and is reported as an `additive` evolution
  finding; it is allowed for extensible output enums such as event kinds,
  diagnostic codes and outcome classes.
- For closed input enums, adding a value is treated as a major change because
  old validators may reject it; record the decision in this document and bump
  the major version.
- `const` discriminators (`"schema": "tekmerion.<name>/1"`) are never widened;
  a new version uses a new `const`.

## 6. Deprecation and removal

1. Mark a field/enum value deprecated in this document and in the schema
   `description` while keeping it emitted/valid.
2. Keep the field accepted for at least the remainder of the current major
   version; consumers may rely on it for the lifetime of `/N`.
3. Removal happens only in the next major schema file, with the old `/N` file
   kept committed for existing documents and consumers.
4. Removing a schema file is breaking and is rejected by the conformance
   checker against the committed baseline.

## 7. Baseline manifest and conformance checker

- The committed baseline is
  `tests/t11_134_8_support/schema_baseline.json` with
  `"schema": "tekmerion.schema-baseline/1"`. It records for every committed
  schema file: filename, `$id`, version, legacy flag, sha256 and the
  compatibility constraints (`required`, `enums`, `properties`, `types`) at
  every JSON pointer.
- `target/debug/schema_conformance --root . --json` (or the module
  `schema_conformance::run_conformance`) checks:
  1. every `schemas/*.json` parses with the strict JSON reader (duplicate keys,
     malformed or missing `$id`, missing `$schema`, non-object root, filename/
     version mismatch, duplicate `$id`, duplicate/undeclared `required` entries
     all fail);
  2. every schema id/path referenced by `tekmerion capabilities --json` is
     present, canonical and loaded; every schema id in
     `capabilities.interface.versions.*` (and a top-level `versions` map if
     present) resolves to a committed schema;
  3. `tekmerion schema --json` lists every committed schema file and reports
     `valid_json=true` with matching ids;
  4. the current schemas match the committed baseline with zero breaking
     changes. Additive changes are listed but do not fail. New unbaselined
     schema files fail until the baseline is updated.
- `--write-baseline <path>` is an explicit maintenance action; it must be run
  only for a reviewed schema change and the diff of the baseline reviewed.

### Pre-existing duplicate-key finding (resolved honestly)

`schemas/tekmerion.engine-prediction.v1.json` previously contained two
`$defs` keys named `outcome` (the string enum and the outcome record object),
which the strict JSON reader rejected with `duplicate object key "outcome"`.
T11.134.9 fixes this safely by renaming the enum definition to
`$defs.outcome_value` and updating the two enum references
(`expected_outcome`, `actual_outcome`); the record definition keeps the
`$defs.outcome` name required by the existing read-only test
`tests/test_engine_prediction.py`, and the legacy `$id`
`tekmerion.engine-prediction.v1` is retained with an explicit allowlist entry.
No duplicate key or parse suppression remains.

## 8. Compatibility tests

`tests/t11_134_8_hardening_schema_lifecycle.rs` permanently tests:

- all committed schemas pass strict parsing, invariants, capabilities/schema
  list consistency and baseline comparison;
- missing/duplicate/malformed ids, version mismatch, duplicate allowed keys and
  missing required capability schemas fail closed;
- fixture-based evolution: an added optional field is allowed; enum-value
  removal, required-property removal, new required property, property removal
  and type change are detected as breaking.

The policy applies to every schema listed in `tekmerion capabilities --json`
under `schemas`, including `tekmerion.execution-event/1`,
`tekmerion.completion-report/1`, `tekmerion.run-status/1`,
`tekmerion.run-wait/1`, `tekmerion.run-events/1`, `tekmerion.run-explain/1`,
`tekmerion.run-prune/1`, `tekmerion.critical-path/1`,
`tekmerion.execution-reuse/1`, `tekmerion.request-fingerprint/1`,
`tekmerion.outcome-taxonomy/1`, the machine-readable output schemas
`tekmerion.help/1`, `tekmerion.search/1`, `tekmerion.status/1`,
`tekmerion.inspect/1`, `tekmerion.schema-list/1` and the reference API result
schemas.
