# XCII.485 — certificate-backed failure authority (T11.89.7)

- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging`.
- **Scope:** development checker-side types only. No proof and no kernel verdict.
- **Outcome:** a `CertifiedExclusion` can no longer be minted from a bare digest pair.

## 1. What changed

`src/tools/failure.rs`:

- `CheckedVerdictRecord` — the raw checked-verdict record (status, axiom mask, `hyp`,
  `frees`, certificate/proposition/semantics/artifact digests).
- `CheckedEvidence::from_record` — the only mint; refuses unless `status=checked`,
  axiom mask `[1,2,3]`, `hyp=0`, `frees=0`, and all four digests are 64-hex.
- `CheckedRefutation::from_record` — wraps `CheckedEvidence`.
- `certify_refutation(&CheckedRefutation, &ExclusionScope, &SemanticContext)` — binds the
  scope and semantic context; refuses empty scopes, malformed context digests, a proposition
  digest that disagrees with the record, and a class key that does not bind the refuted
  proposition.
- `CertifiedExclusion` — the only token `Evidence::certified_exclusion` accepts.
- `validate_refutation(...)` is retained only as an *observation* path and can never yield a
  certified exclusion. `Evidence::validated` and `with_validated_authority` are removed;
  `Evidence::validated_by(&CheckedEvidence, …)` is the replacement.
- `CandidateClass` carries `membership_evidence`; `ExclusionScope::covers` requires the class
  key to match and valid membership evidence.

`tests/failure_ir.rs`: new tests `forged_hex_pair_cannot_certify_a_refutation`,
`a_refused_verdict_cannot_certify`, `a_checked_verdict_with_wrong_mask_is_refused`,
`digest_mismatch_between_record_fields_is_refused`, `same_domain_different_class_is_not_excluded`,
`class_membership_is_required`; existing tests updated to the token path.

## 2. Verbatim results

```
$ tools/cap.sh 8G -- cargo test --offline --test failure_ir
running 19 tests
...
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo test --offline --lib
test result: ok. 873 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 8G -- cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.06s
```

## 3. Boundary

This is an in-process authority discipline, not a cryptographic boundary: the record type and the
verification function are in the same crate, so a caller can still construct a `CheckedVerdictRecord`
with consistent-looking fields. What it now enforces is that a *forged digest pair* is not enough,
that a refused/timeout/capped verdict is not authority, and that the exclusion is bound to the exact
proposition, certificate, semantics and class membership. The failure module is not on the
production proof-search or verdict path.
