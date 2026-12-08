# XCII.355 — canonical evidence admission is mandatory; the audit is freshness-bound

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `eb3bb81`
- **Tickets:** T11.56.1.1–.3 (the XCII.348/352 reviews' evidence-admission defects).
- **Scope:** `tools/current_evidence.py`, `tools/evidence_dimensions.py`, the accepted-identity
  audit. No build, no capture, no sealed target.

## 1. The defects

The XCII.349 integration left three fail-open paths:

1. `--require-resolver` defaulted to **false**, so ordinary generation could consume an inconsistent
   audit.
2. If an accepted task was missing from both the audit and the resolver, `want == got == None`
   passed the comparison.
3. The audit had no binding to the replay document, so an older audit could be treated as current;
   and a malformed coverage header could yield an empty accepted set rather than a schema refusal.

## 2. The fix

- **Canonical resolution is the default.** `evidence_dimensions.py` folds the resolver and checks
  the audit on every production run. `--historical-audit` is the explicit opt-out for historical
  analysis only; it cannot publish current assurance claims.
- **Freshness binding.** `current_evidence.py --out` now writes `replay_sha256` (the SHA-256 of the
  replay ledger it folded) into the audit. Production generation refuses an audit with no
  `replay_sha256` or a digest that differs from the current replay file.
- **No `None == None` pass.** An accepted task must have a non-`None` audit identity and a
  non-`None` resolver identity, and they must match.
- **Coverage schema validation.** Both the resolver and the generator require the `task`/`status`
  (and `arch` for the generator) columns; a malformed header is a refusal, not an empty set.

## 3. Verbatim results

```console
$ python3 tools/current_evidence.py --self-test
self-test ok: 16 cases
rc=0

$ python3 tools/current_evidence.py --out research/receipts/xcii329-accepted-identity-audit.json
rc=0
$ python3 -c "… print replay_sha256, len(tasks)"
replay_sha256 149980ff92b03211 tasks 255

$ python3 tools/evidence_dimensions.py \
    --audit research/receipts/xcii329-accepted-identity-audit.json
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
statement_bound: yes=254 no=0 unknown=1
currently_admissible: yes=254 no=0 unknown=1
evidence_key: available=210 unavailable=45
rc=0
```

Negative controls:

```console
$ python3 tools/evidence_dimensions.py --audit research/receipts/xcii22-provenance-audit.json
refusing: the audit records no replay_sha256; regenerate it with tools/current_evidence.py --out
rc=2

$ python3 tools/evidence_dimensions.py --audit /tmp/missing_audit.json   # one task removed
refusing: audit identity for arm.bignum_add.BIGNUM_ADD_CORRECT does not match the resolver
  (audit=None, resolver=8daa51554c10…)
rc=2

$ python3 tools/current_evidence.py --coverage /tmp/badcov.csv
RESOLVE_ERROR /tmp/badcov.csv: coverage schema missing ['status']
rc=2
```

The explicit historical mode still runs (rc=0) with the XCII.22 audit and reports its historical
counts (evidence key available 69, not 210); it is a different mode, not a production path.

## 4. What this does not fix

- The recorded verdict is still bound to fields, not to the exact statement/executable/proof
  artefact/kernel environment/transcript (T11.56.1.4).
- The constructor/checker/admission boundaries are not yet Rust types (T11.56.1.5).
- Obligation-local certificate adjudication remains open (T11.55.1.5).
