# XCII.617 (T11.103.7) — bound target manifests for transformed variant implementations

## 0. Reviewer point and scope

The reviewer asked:

> **Variant admission:** introduce properly bound target manifests for the
> transformed implementations rather than weakening the existing admission checks.

The transformed implementations ("variants") of x86 `bignum_madd` from the
register/schedule/substitution mutation experiments need target identities for
their own object, statement/query and checked verdict. This receipt records the
new bound target manifests and the validator that accepts matching records and
refuses mismatch, missing or malformed identities. No admission check in
`src/tools/verdict.rs` was changed or weakened, and no historical variant
manifest value was edited.

## 1. Resource record

Offline, standard-library Python only. No HOL Light, no cargo build, no network.
Existing experiment manifests and receipts are read-only inputs. The new
artefacts are the tool, its tests, two generated JSON manifests and this
receipt.

## 2. What is bound, and how it is derived

The existing strict-admission identity in `src/tools/verdict.rs` binds
`ExpectedTheorem { name, conclusion_sha256, object_sha256, source }` and refuses
`TheoremMismatch`, `ConclusionMismatch` (expected/found conclusion hash),
`ObjectMismatch` (expected/found object digest) and `MissingIdentity`. That code
is unchanged.

The new manifests use `schema: tekmerion.variant-target-manifest/1` and are
written as separate files under the two experiment directories, leaving the
existing `variant-manifest.json` files untouched and backward compatible.

For each variant the bound target record carries:

- `id`, `experiment`, `operator`, `index`, `theorem`;
- `object_path` and `object_sha256`, recomputed from the object bytes and
  refused if the bytes disagree with the committed variant manifest;
- `statement_path`/`statement_sha256` and `query_path`/`query_sha256` (the
  statement identity is the generated query: both paths/digests are equal in
  every record), recomputed from the query bytes and refused on disagreement;
- `kernel_status` and `conclusion_sha256`, derived from the variant's own
  checked kernel verdict (`===VERDICT===` line with `status=checked`, `hyp=0`,
  `frees=0`, `axiom_mask=1,2,3` and `object_sha256` equal to the variant object);
  when no checked verdict exists the conclusion is `null` — never invented;
- `verdict_path`, `verdict_sha256` and `verdict_object_sha256` as the verdict
  provenance, plus `conclusion_source` (`verdict-transcript`, null, or
  `committed-manifest-fallback` only when a transcript is absent and the
  committed authority records a checked conclusion);
- `object_origin` / `statement_origin` / `query_origin` (`bytes` or
  `committed-manifest-fallback`).

Authority handling:

- **XCII.464.** The historical `variant-manifest.json` records `checked` with a
  conclusion for all rows, but `variant-manifest-errata.md` and the fixed
  generator's `variant-manifest-reconciled.json` record that the schedule rows
  without a per-variant transcript were transferred from the shared standard
  answer and are `emitted-unchecked`. The bound target manifest derives
  conclusions from transcripts, cross-checks the reconciled authority, and
  records `conclusion_sha256: null` for those rows with
  `source_conclusion_superseded: true`. The historical manifest is not edited.
- **XCII.533.** Conclusions are re-derived from the sealed per-variant
  `verdict.transcript`; schedule rows whose transcript has no verdict line
  (kernel tactic failure) have `kernel_status: not-checked` and
  `conclusion_sha256: null`.

## 3. Tool and validator

`tools/variant_target_manifest.py` generates both manifests by default and has
`--check` / `--validate` validation modes (with `--experiment`, `--path` and
`--root` selectors). Validation recomputes object/query/verdict bytes, checks
verdict binding (object, theorem, conclusion, checked counts), rejects
duplicates/missing variants, and refuses mismatches by named kind:
`ObjectDigestMismatch`, `StatementDigestMismatch`, `QueryDigestMismatch`,
`ConclusionMismatch`, `VerdictDigestMismatch`, `VerdictObjectMismatch`,
`VerdictTheoremMismatch`, `VerdictNotChecked`, `ConclusionForUnchecked`,
`KernelStatusMismatch`, `MissingIdentity`, `MalformedIdentity`,
`StatementQueryMismatch`, `MissingVerdict`, `IdentityMismatch`, `MissingVariant`,
`DuplicateRecord`, `UnknownRecord`, and `MalformedManifest`.

When variant object/query/transcript files are absent, generation and
validation fall back to the committed manifest digests where available, mark the
origin `committed-manifest-fallback`, report every identity not recomputed from
bytes in `byte_recomputation.fallbacks` / the validator report, and never
fabricate a conclusion.

## 4. Verbatim commands and outputs

### 4.1 Generator

```
$ python3 tools/variant_target_manifest.py
xcii464: 150 bound target(s) from research/experiments/xcii464/variant-manifest.json
operator                  total checked not-checked concl-bound concl-null object-bytes statement-bytes verdict-bytes superseded
register_permutation         50      50           0          50          0           50              50            50          0
schedule_reordering          50      23          27          23         27           50              50            23         27
instruction_substitution     50      50           0          50          0           50              50            50          0
all                         150     123          27         123         27          150             150           123         27
  theorem=BIGNUM_MADD_CORRECT object_recomputed=150/150 statement_recomputed=150/150 verdict_recomputed=123/123 fallbacks=0
  wrote research/experiments/xcii464/variant-target-manifests.json
xcii533: 150 bound target(s) from research/experiments/xcii533/variant-manifest.json
operator                  total checked not-checked concl-bound concl-null object-bytes statement-bytes verdict-bytes superseded
register_permutation         50      50           0          50          0           50              50            50          0
schedule_reordering          50      25          25          25         25           50              50            25          0
instruction_substitution     50      50           0          50          0           50              50            50          0
all                         150     125          25         125         25          150             150           125          0
  theorem=BIGNUM_MADD_CORRECT object_recomputed=150/150 statement_recomputed=150/150 verdict_recomputed=125/125 fallbacks=0
  wrote research/experiments/xcii533/variant-target-manifests.json
```

### 4.2 Determinism (second run byte-identical)

```
$ sha256sum research/experiments/xcii464/variant-target-manifests.json research/experiments/xcii533/variant-target-manifests.json
7be161313640b367c0574ed12b957801c10a2f5ab00015e7dfb8f38b401ea126  research/experiments/xcii464/variant-target-manifests.json
4bd098acb90ba00f3d682445208fd27ef2f69e71a3c66a6bbee622b706bf8556  research/experiments/xcii533/variant-target-manifests.json
$ python3 tools/variant_target_manifest.py > /tmp/xcii617_gen2.txt 2>&1
$ sha256sum research/experiments/xcii464/variant-target-manifests.json research/experiments/xcii533/variant-target-manifests.json
7be161313640b367c0574ed12b957801c10a2f5ab00015e7dfb8f38b401ea126  research/experiments/xcii464/variant-target-manifests.json
4bd098acb90ba00f3d682445208fd27ef2f69e71a3c66a6bbee622b706bf8556  research/experiments/xcii533/variant-target-manifests.json
```

### 4.3 Validator `--check`

```
$ python3 tools/variant_target_manifest.py --check; echo "check_rc=$?"
xcii464: accepted 150/150 bound target(s) (checked=123, not-checked=27; object-bytes=150/150, statement-bytes=150/150, query-bytes=150/150, verdict-bytes=123/123; fallbacks=0)
xcii533: accepted 150/150 bound target(s) (checked=125, not-checked=25; object-bytes=150/150, statement-bytes=150/150, query-bytes=150/150, verdict-bytes=125/125; fallbacks=0)
check_rc=0
```

### 4.4 New Python tests

```
$ python3 -m unittest tools/test_variant_target_manifest.py -v
test_committed_conclusion_bound_matches_source_authority (tools.test_variant_target_manifest.CommittedManifestTests.test_committed_conclusion_bound_matches_source_authority) ... ok
test_committed_manifests_validate_against_bytes_and_verdicts (tools.test_variant_target_manifest.CommittedManifestTests.test_committed_manifests_validate_against_bytes_and_verdicts) ... ok
test_generator_reproduces_committed_manifest (tools.test_variant_target_manifest.CommittedManifestTests.test_generator_reproduces_committed_manifest) ... ok
test_flipped_conclusion_digest_is_refused (tools.test_variant_target_manifest.DigestFlipRefusalTests.test_flipped_conclusion_digest_is_refused) ... ok
test_flipped_object_digest_is_refused (tools.test_variant_target_manifest.DigestFlipRefusalTests.test_flipped_object_digest_is_refused) ... ok
test_flipped_query_digest_is_refused (tools.test_variant_target_manifest.DigestFlipRefusalTests.test_flipped_query_digest_is_refused) ... ok
test_flipped_statement_digest_is_refused (tools.test_variant_target_manifest.DigestFlipRefusalTests.test_flipped_statement_digest_is_refused) ... ok
test_flipped_verdict_sha_is_refused (tools.test_variant_target_manifest.DigestFlipRefusalTests.test_flipped_verdict_sha_is_refused) ... ok
test_fallback_still_refuses_digest_disagreement (tools.test_variant_target_manifest.FallbackTests.test_fallback_still_refuses_digest_disagreement) ... ok
test_generator_falls_back_when_bench_is_absent (tools.test_variant_target_manifest.FallbackTests.test_generator_falls_back_when_bench_is_absent) ... ok
test_validator_falls_back_when_variant_files_are_absent (tools.test_variant_target_manifest.FallbackTests.test_validator_falls_back_when_variant_files_are_absent) ... ok
test_checked_record_with_null_conclusion_is_refused (tools.test_variant_target_manifest.IdentityShapeRefusalTests.test_checked_record_with_null_conclusion_is_refused) ... ok
test_malformed_bound_identity_is_refused (tools.test_variant_target_manifest.IdentityShapeRefusalTests.test_malformed_bound_identity_is_refused) ... ok
test_missing_bound_identity_is_refused (tools.test_variant_target_manifest.IdentityShapeRefusalTests.test_missing_bound_identity_is_refused) ... ok
test_not_checked_record_with_checked_verdict_is_refused (tools.test_variant_target_manifest.IdentityShapeRefusalTests.test_not_checked_record_with_checked_verdict_is_refused) ... ok
test_not_checked_record_with_non_null_conclusion_is_refused (tools.test_variant_target_manifest.IdentityShapeRefusalTests.test_not_checked_record_with_non_null_conclusion_is_refused) ... ok
test_duplicate_record_is_refused (tools.test_variant_target_manifest.ManifestShapeRefusalTests.test_duplicate_record_is_refused) ... ok
test_missing_variant_is_refused (tools.test_variant_target_manifest.ManifestShapeRefusalTests.test_missing_variant_is_refused) ... ok
test_wrong_schema_is_refused (tools.test_variant_target_manifest.ManifestShapeRefusalTests.test_wrong_schema_is_refused) ... ok
test_checked_record_is_accepted (tools.test_variant_target_manifest.SyntheticAcceptanceTests.test_checked_record_is_accepted) ... ok
test_not_checked_record_with_null_conclusion_is_accepted (tools.test_variant_target_manifest.SyntheticAcceptanceTests.test_not_checked_record_with_null_conclusion_is_accepted) ... ok
test_verdict_bound_to_other_object_is_refused (tools.test_variant_target_manifest.VerdictBindingRefusalTests.test_verdict_bound_to_other_object_is_refused) ... ok
test_verdict_with_different_conclusion_is_refused (tools.test_variant_target_manifest.VerdictBindingRefusalTests.test_verdict_with_different_conclusion_is_refused) ... ok
test_verdict_with_other_theorem_or_weaker_counts_is_refused (tools.test_variant_target_manifest.VerdictBindingRefusalTests.test_verdict_with_other_theorem_or_weaker_counts_is_refused) ... ok

----------------------------------------------------------------------
Ran 24 tests in 0.547s

OK
```

### 4.5 Existing variant-manifest tests (regression)

```
$ python3 -m unittest tools/test_variant_manifest.py -v 2>&1 | tail -8
test_no_answer_is_not_emitted (tools.test_variant_manifest.TransferredStatusIsRefused.test_no_answer_is_not_emitted) ... ok
test_validate_verdict_raises_on_object_mismatch (tools.test_variant_manifest.WrongObjectVerdictIsRefused.test_validate_verdict_raises_on_object_mismatch) ... ok
test_verdict_bound_to_another_object_raises (tools.test_variant_manifest.WrongObjectVerdictIsRefused.test_verdict_bound_to_another_object_raises) ... ok

----------------------------------------------------------------------
Ran 10 tests in 0.001s

OK
```

### 4.6 Receipt lint

```
$ python3 tools/receipt_lint.py 2>&1 | tail -5
corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

### 4.7 Working tree

```
$ git --no-optional-locks status --short
?? research/experiments/xcii464/variant-target-manifests.json
?? research/experiments/xcii533/variant-target-manifests.json
?? research/receipts/xcii617-variant-target-manifests.md
?? tools/test_variant_target_manifest.py
?? tools/variant_target_manifest.py
```

```
$ git --no-pager diff --stat
```

(The diff stat is empty because no tracked file was modified; the status shows
only the five new files above.)

## 5. What the tests cover

The new test file covers acceptance of valid checked and not-checked synthetic
records, acceptance of all committed records in both manifests, deterministic
regeneration, refusal of flipped object/statement/query/conclusion/verdict
digests by kind and record id, refusal of missing/malformed identity fields,
refusal of a null conclusion on a checked record and a non-null conclusion on a
not-checked record, refusal when a not-checked record points at a checked
verdict, refusal of a verdict bound to another object or another theorem or
with weaker counts, refusal of duplicate/missing variants and a wrong schema,
and both validator and generator fallback when `.bench` bytes are absent (the
fallback test runs in a temporary directory with only the committed manifests).

## 6. Composition note

Admission of a variant is against **its own bound target manifest**: the
variant's object identity, its own statement/query identity, and its conclusion
identity only where a checked per-variant kernel verdict exists. This is not a
relaxed original-target check, and no admission check in `src/tools/verdict.rs`
is weakened or bypassed. A variant whose object or statement differs from its
bound record, or whose conclusion differs from its bound checked verdict, is
refused by the validator. No variant is admitted into the coverage ledger or
`research/axis-a/**` by this change; those files were not touched.

## 7. Files changed

New files (left in the working tree; no commit, branch or push was made):

- `tools/variant_target_manifest.py`
- `tools/test_variant_target_manifest.py`
- `research/experiments/xcii464/variant-target-manifests.json`
- `research/experiments/xcii533/variant-target-manifests.json`
- `research/receipts/xcii617-variant-target-manifests.md`

No existing file was modified; in particular `tools/variant_manifest.py`, both
existing `variant-manifest.json` files, `src/tools/verdict.rs` and
`research/axis-a/**` are untouched.

## 8. Unverified / limits

- No HOL Light kernel check was re-run; conclusions are those recorded in the
  committed per-variant verdict transcripts, re-parsed from bytes, not freshly
  proved.
- No `cargo` build/test was run (no Rust file was touched).
- The bound target manifests are identity/validation records only; they do not
  add an admission path to the Rust adjudicator or admit any variant.
- Statement identity is the SHA-256 of the variant's generated query bytes; the
  manifests do not establish semantic equivalence between a variant query and
  the original statement beyond this digest binding.
- Fallback behaviour (absent `.bench` bytes) was exercised on temporary copies
  of the committed manifests, not on a separate checkout without `.bench`.
- The historical XCII.464 conclusion values for schedule rows without a
  per-variant verdict transcript are superseded by the reconciled manifest; the
  historical manifest itself was not rewritten or re-verified.
