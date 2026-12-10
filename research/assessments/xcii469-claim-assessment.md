# XCII.469 — typed claims, assessments and the evidence residual (T11.83.7 / T11.83.8)

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **HEAD before this task:** `0afc1b7081644fefe15b12c9a1c59d9722456da7`
  (`T11.84: reconcile the tracker after the directive audits`)
- **Date:** 2026-12-10
- **Status of this document:** development-tool notes for `tools/claim_assessment.py`.
  It is **not** a production library, checker, compiler or public-API change. The
  tool reads committed evidence and reports what is validated; it does not create
  a new proof, a new admission, or a new trusted base.

> **Method.** Python 3 standard library only. The tool validates the claimed
> evidence bytes itself and delegates the three clean authority checks to the
> shipped `tools/evidence_dimensions.py`:
> `--check-construction-record`, `--check-bundle` and `--admit-observation`.
> It runs no network call, no `cargo`, and no HOL proof. Every digest in the
> example claims is copied from a `sha256sum` command printed below.

---

## 1. Boundary

Only these files were added:

- `tools/claim_assessment.py`
- `dev/test_claim_assessment.py`
- `research/assessments/claims/x86-bignum-madd-checked.claim.json`
- `research/assessments/claims/variant-a-generalises.claim.json`
- `research/assessments/xcii469-claim-assessment.md` (this file)

No `src/**`, `Cargo.toml`, `TODO.md`, top-level `README.md`, `CLAIMS.md`, proof,
evidence, frozen or receipt file was edited. The task does not commit, push or
tag; that is the orchestrator's decision.

---

## 2. Typed claim schema (`tekmerion.claim/1`)

A claim is a JSON object. The `statement` is **descriptive prose and never
authority**; the tool prints `"statement_is_authority": false` beside every
assessment.

| field | type | meaning |
| --- | --- | --- |
| `schema` | string | must be `tekmerion.claim/1` |
| `id` | string | stable claim identifier |
| `statement` | string | one prose sentence; not evidence |
| `target` | string or object | theorem/candidate: `name`, `task`, optional `kind` |
| `transition` | enum | `checked`, `admitted`, `generalises`, `refuted`, `stale` |
| `chain` | list of role names (optional) | declared order; **informational only** |
| `required` | list of roles | the evidence the claim needs |

Each required role:

| field | required | meaning |
| --- | --- | --- |
| `role` | yes | unique name within the claim |
| `kind` | yes | `checked_verdict`, `admission_record`, `construction_record`, `evidence_bundle`, `dependency_closure`, `refusal`, `sibling_transfer` |
| `path` | yes | file path, relative to the repository root (or absolute) |
| `sha256` | yes | the expected SHA-256 of that file's bytes |
| `target` | no | the theorem/task the record must name |
| `transition` | no | the transition the role is expected to support |
| `capability` | no | a capability the role requires; an unimplemented name is `MissingCapability` |
| `bundle_root` | no | for `evidence_bundle`: the directory passed to `--check-bundle` |
| `variant_object_sha256` | no | for `checked_verdict`/`sibling_transfer`: the variant object digest |
| `answer_marker` | no | for `sibling_transfer`: the emitted `.answer` path fragment |
| `object_sha256`, `answer_sha256`, `conclusion_sha256` | no | extra anchors a verdict must match |

A bad schema, duplicate role, unknown kind, malformed digest, undeclared chain
role, unreadable claim or invalid JSON is **exit 2**; it is never a silent
assessment.

---

## 3. Statuses and decision rules

| status | rule |
| --- | --- |
| `ESTABLISHED` | at least one required role; every role validated; the claim transition is supported by a validated record; the residual is empty |
| `UNRESOLVED` | a required role is absent, unreadable or structurally invalid, or the evidence exists but does not support the transition |
| `REFUTED` | a validated `refusal` record names the target |
| `STALE` | the file exists but its bytes no longer hash to the recorded `sha256` |

Priority when conditions overlap: `STALE` (stale bytes invalidate every
conclusion) then `REFUTED` then `ESTABLISHED` if clean, else `UNRESOLVED`.

A transition mismatch is specifically **UNRESOLVED**: a record that supports
`checked` cannot support `admitted` or `generalises`.

---

## 4. Evidence residual calculus

```text
R = E_required \ E_validated
```

| residual class | when |
| --- | --- |
| `MissingEvidence` | a required role is absent, unreadable, hash-mismatched, or present but structurally invalid (the reason names the defect, e.g. `no-checked-verdict`) |
| `MissingMechanism` | evidence exists but no validated record supports the claim's transition |
| `MissingCapability` | the role declares a `capability` that is not implemented |

The tool derives the residual from the actual files. A claim may declare a
`chain`, but `chain` only records order; `chain_status` is `complete` or
`incomplete`, and the residual is unchanged by it.

`MissingMechanism` is suppressed when the outcome is already `STALE` or
`REFUTED`, so the residual names the decisive defect rather than a consequence.

---

## 5. Authority reuse

| kind | authority call |
| --- | --- |
| `construction_record` | `python3 tools/evidence_dimensions.py --check-construction-record PATH` |
| `evidence_bundle` | `python3 tools/evidence_dimensions.py --check-bundle DIR MANIFEST` |
| `admission_record` | `python3 tools/evidence_dimensions.py --admit-observation PATH` |
| `checked_verdict` | local `CheckedVerdict` / `===VERDICT=== status=checked` parse |
| `dependency_closure` | local JSON `status`/`verdict` parse |
| `refusal` | local JSON refusal parse |
| `sibling_transfer` | local receipt scan for the variant answer emission and a sealed kernel verdict for the same object digest |

The three delegated checks are the existing authority; their rules are not
reimplemented here.

---

## 6. Real fixtures

### 6.1 `x86-bignum-madd-checked.claim.json` → `ESTABLISHED`

Two required roles:

1. `construction_record` —
   `research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json`,
   sha256 `dc6b2684…`. The authority call returns `admitted 1` (rc 0) and the
   record's `sealed_verdict.status` is `CHECKED`, so the role supports `checked`.
2. `evidence_bundle` —
   `research/evidence/x86.bignum_madd/MANIFEST.json`,
   sha256 `c5b9db4c…`, root `research/evidence/x86.bignum_madd`. The authority
   call returns `admitted 1` (rc 0); the manifest `verdict.status` is `checked`
   and `verdict.admitted` is `false`, so the role supports `checked` only.

The claim transition is `checked`; both roles validate; residual is empty.

### 6.2 `variant-a-generalises.claim.json` → `UNRESOLVED`

Two required roles, both pointing at the real
`research/receipts/xcii460-sibling-transfer.md`
(sha256 `2ddbba34…`):

1. `variant_a_transfer` (`sibling_transfer`, variant object
   `5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820`,
   answer marker `bignum_madd_variant.answer`). The receipt records the variant
   answer emission (`wrote …/bignum_madd_variant.answer … bytes=169177`), so the
   role validates — but it supports only `transferred`, not `generalises`.
2. `variant_a_kernel_verdict` (`checked_verdict`, same variant object). The
   receipt contains no `===VERDICT=== status=checked` line for that object; the
   only checked verdict is variant B's (`object_sha256=0d0f2e9d…`), and variant
   A's sealed runs end in `===TACTIC EXCEPTION===` or were withheld. The role is
   therefore invalid with reason `no-checked-verdict`.

Residual:

- `MissingEvidence` for `variant_a_kernel_verdict`, reason `no-checked-verdict`.
- `MissingMechanism` for transition `generalises`; the only validated transition
  is `transferred`.

**Variant A is not kernel-checked by this document or by the receipt.** The
result is `UNRESOLVED`, and the missing sealed-kernel evidence is named.

---

## 7. Exact commands and verbatim output

All commands are run from `/mnt/1tb_kingston/Tekmerion`.

### 7.1 `python3 -m py_compile tools/claim_assessment.py`

```text
$ python3 -m py_compile tools/claim_assessment.py && echo "py_compile ok"
py_compile ok
```

(No compiler output; exit status 0.)

### 7.2 Unit tests

```text
$ python3 -m unittest dev/test_claim_assessment.py -v
test_cli_self_test (dev.test_claim_assessment.ClaimAssessmentTest.test_cli_self_test) ... ok
test_digest_mismatch_is_stale (dev.test_claim_assessment.ClaimAssessmentTest.test_digest_mismatch_is_stale) ... ok
test_established_x86_bundle_and_record (dev.test_claim_assessment.ClaimAssessmentTest.test_established_x86_bundle_and_record) ... ok
test_missing_capability_is_typed (dev.test_claim_assessment.ClaimAssessmentTest.test_missing_capability_is_typed) ... ok
test_missing_object_is_unresolved_with_missing_evidence (dev.test_claim_assessment.ClaimAssessmentTest.test_missing_object_is_unresolved_with_missing_evidence) ... ok
test_prose_only_is_unresolved (dev.test_claim_assessment.ClaimAssessmentTest.test_prose_only_is_unresolved) ... ok
test_refusal_record_refutes (dev.test_claim_assessment.ClaimAssessmentTest.test_refusal_record_refutes) ... ok
test_transition_mismatch_is_unresolved (dev.test_claim_assessment.ClaimAssessmentTest.test_transition_mismatch_is_unresolved) ... ok
test_usage_and_schema_errors_are_exit_2 (dev.test_claim_assessment.ClaimAssessmentTest.test_usage_and_schema_errors_are_exit_2) ... ok
test_variant_a_generalisation_missing_kernel (dev.test_claim_assessment.ClaimAssessmentTest.test_variant_a_generalisation_missing_kernel) ... ok

----------------------------------------------------------------------
Ran 10 tests in 0.655s

OK
```

### 7.3 Established claim (`--json`)

```text
$ python3 tools/claim_assessment.py --claim research/assessments/claims/x86-bignum-madd-checked.claim.json --json; echo "CLAIM_RC=$?"
{
  "chain": [
    "construction_record",
    "evidence_bundle"
  ],
  "chain_status": "complete",
  "id": "x86-bignum-madd-checked",
  "mechanism": {
    "supported": true,
    "supported_transitions": [
      "checked"
    ],
    "transition": "checked"
  },
  "refutation": null,
  "required": [
    {
      "capability": "",
      "declared_transition": "checked",
      "detail": "construction record validated (sealed status checked)",
      "expected_sha256": "dc6b2684f6f88e8199454eb84338062672d57752c7660fdb8c23101c785a1c25",
      "extra": {
        "sealed_status": "checked"
      },
      "kind": "construction_record",
      "observed_sha256": "dc6b2684f6f88e8199454eb84338062672d57752c7660fdb8c23101c785a1c25",
      "path": "research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json",
      "refutes": false,
      "role": "construction_record",
      "state": "validated",
      "supported_transitions": [
        "checked"
      ]
    },
    {
      "capability": "",
      "declared_transition": "checked",
      "detail": "evidence bundle validated (verdict status checked)",
      "expected_sha256": "c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3",
      "extra": {
        "verdict": {
          "admitted": false,
          "status": "checked"
        }
      },
      "kind": "evidence_bundle",
      "observed_sha256": "c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3",
      "path": "research/evidence/x86.bignum_madd/MANIFEST.json",
      "refutes": false,
      "role": "evidence_bundle",
      "state": "validated",
      "supported_transitions": [
        "checked"
      ]
    }
  ],
  "residual": [],
  "schema": "tekmerion.claim-assessment/1",
  "statement": "The x86 BIGNUM_MADD_CORRECT candidate is checked by the sealed kernel.",
  "statement_is_authority": false,
  "status": "ESTABLISHED",
  "target": {
    "kind": "theorem",
    "name": "BIGNUM_MADD_CORRECT",
    "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"
  },
  "transition": "checked",
  "validated_roles": [
    "construction_record",
    "evidence_bundle"
  ]
}
CLAIM_RC=0
```

### 7.4 Variant-A generalisation claim (`--json`)

```text
$ python3 tools/claim_assessment.py --claim research/assessments/claims/variant-a-generalises.claim.json --json; echo "CLAIM_RC=$?"
{
  "chain": [
    "variant_a_transfer",
    "variant_a_kernel_verdict"
  ],
  "chain_status": "incomplete",
  "id": "variant-a-generalises",
  "mechanism": {
    "supported": false,
    "supported_transitions": [
      "transferred"
    ],
    "transition": "generalises"
  },
  "refutation": null,
  "required": [
    {
      "capability": "",
      "declared_transition": "generalises",
      "detail": "variant answer emitted; no sealed-kernel verdict for object 5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820",
      "expected_sha256": "2ddbba34f4a7094a961ca4efa1f9e0be51f283c9084177f68afd5aa5626c33a9",
      "extra": {
        "kernel_verdict": null
      },
      "kind": "sibling_transfer",
      "observed_sha256": "2ddbba34f4a7094a961ca4efa1f9e0be51f283c9084177f68afd5aa5626c33a9",
      "path": "research/receipts/xcii460-sibling-transfer.md",
      "refutes": false,
      "role": "variant_a_transfer",
      "state": "validated",
      "supported_transitions": [
        "transferred"
      ]
    },
    {
      "capability": "",
      "declared_transition": "generalises",
      "detail": "no-checked-verdict: object_sha256=5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820",
      "expected_sha256": "2ddbba34f4a7094a961ca4efa1f9e0be51f283c9084177f68afd5aa5626c33a9",
      "extra": {},
      "kind": "checked_verdict",
      "observed_sha256": "2ddbba34f4a7094a961ca4efa1f9e0be51f283c9084177f68afd5aa5626c33a9",
      "path": "research/receipts/xcii460-sibling-transfer.md",
      "refutes": false,
      "role": "variant_a_kernel_verdict",
      "state": "invalid",
      "supported_transitions": []
    }
  ],
  "residual": [
    {
      "capability": "",
      "class": "MissingEvidence",
      "detail": "no-checked-verdict: object_sha256=5270f8bd55a5234b6d26ce337e840c876dbe6bf381e49a7cb7dc11ebcde2a820",
      "kind": "checked_verdict",
      "path": "research/receipts/xcii460-sibling-transfer.md",
      "reason": "no-checked-verdict",
      "role": "variant_a_kernel_verdict",
      "transition": ""
    },
    {
      "capability": "",
      "class": "MissingMechanism",
      "detail": "roles declaring this transition: variant_a_transfer, variant_a_kernel_verdict; validated transitions: transferred",
      "kind": "",
      "path": "",
      "reason": "",
      "role": "",
      "transition": "generalises"
    }
  ],
  "schema": "tekmerion.claim-assessment/1",
  "statement": "The x86 madd close generalises to variant A (all eight internal roles renamed).",
  "statement_is_authority": false,
  "status": "UNRESOLVED",
  "target": {
    "kind": "theorem",
    "name": "BIGNUM_MADD_CORRECT",
    "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"
  },
  "transition": "generalises",
  "validated_roles": [
    "variant_a_transfer"
  ]
}
CLAIM_RC=1
```

### 7.5 `python3 tools/receipt_lint.py`

```text
$ python3 tools/receipt_lint.py; echo "RECEIPT_LINT_RC=$?"
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
RECEIPT_LINT_RC=0
```

### 7.6 `git status --short`

```text
$ git --no-optional-locks status --short; echo "STATUS_RC=$?"
?? dev/test_claim_assessment.py
?? research/assessments/claims/
?? research/assessments/xcii469-claim-assessment.md
?? tools/claim_assessment.py
STATUS_RC=0
```

---

## 8. Honest limits

1. **Checked, not admitted.** The established fixture asserts the `checked`
   state. The evidence bundle records `verdict.admitted = false`, and neither
   example claims admission. The established claim does not assert
   `currently_reproducible` either; the construction-record authority reports
   `currently_reproducible no` for this record, and the claim does not depend on
   that dimension.
2. **Variant A is not kernel-checked.** The receipt records an emitted variant-A
   answer but no sealed kernel verdict for its object digest; the kernel runs
   recorded there end in a tactic exception or were withheld by the resource
   gate. The variant-A fixture returns `UNRESOLVED` and names
   `variant_a_kernel_verdict` / `no-checked-verdict`. It does not promote the
   emission to a generalisation.
3. **`sibling_transfer` is a textual evidence scan.** It checks the committed
   receipt for a variant answer emission and for a checked verdict bound to the
   same variant object digest. It does not re-run the kernel. A receipt that
   *typed* a verdict without a sealed run would be caught only by the digest and
   object-binding checks, not by re-execution.
4. **The three delegated checks are authoritative for their kinds.** This tool
   adds the typed status and residual; it does not duplicate the construction
   record, bundle or observation rules.
5. **Digest staleness is local to the claim.** A `STALE` result means the file's
   bytes no longer match the claim's recorded digest. It does not by itself prove
   the evidence is obsolete, only that the claim's recorded bytes are not the
   bytes on disk.
6. **No production effect.** Nothing under `src/**`, the checker, the compiler or
   the public API changed. The tool is development instrumentation.
7. **No network, no cargo, no HOL.** All numbers above are reproduced by the
   commands in §7 or by the `sha256sum` values embedded in the claim files.
