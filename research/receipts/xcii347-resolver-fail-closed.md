# XCII.347 — the current-evidence resolver is fail-closed

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `12dbfc4`
- **Ticket:** T11.55.1.1/.2/.3 (the XCII.335 review's resolver defects).
- **Scope:** `tools/current_evidence.py` only. No build, no capture, no sealed target.

## 1. The defect

XCII.335 wrote the resolved audit before checking for rejections, and only `--check` returned
non-zero:

```python
if args.out:
    args.out.write_text(...)
if args.check and (rejections or doc["missing"]):
    return 1
return 0
```

So a fold containing rejected records could still produce an output audit, and without `--check`
the command returned success. For an admission validator that is fail-open.

## 2. The fix

1. **Fail closed, before writing.** `if not admitted(doc, rejections): return 1` runs first.
   `admitted` is `not rejections and not doc["missing"]`.
2. **Atomic write after admission.** The audit is written to `<name>.tmp` and `os.replace`d into
   place; a rejected or partial resolution writes nothing.
3. **Validate the replay evidence.** Every row that becomes current must be `status == "PASS"`,
   `axiom_mask_ids == [1,2,3]`, `nhyps == 0`, `nfrees == 0`; otherwise `invalid-evidence`. Base rows
   are validated too (`base-invalid-evidence`).
4. **Require a predecessor for every actual change.** If the new hash differs from the identity it
   replaces, `previous_answer_sha256` must be present (`missing-previous`), well formed
   (`invalid-previous`) and equal to the replaced hash (`stale-previous`). A no-op re-record (same
   hash) needs no predecessor — this is the XCII.321 `muladd10` case.
5. **Cross-check both digests against the declared rebinding event.** The new hash must equal the
   folded identity, and a declared `previous_answer_sha256` must equal the event's predecessor
   (`rebinding-row-mismatch`).

## 3. Verbatim results

```console
$ python3 tools/current_evidence.py --self-test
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
self-test ok: 16 cases
rc=0

$ python3 tools/current_evidence.py --check
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0
rc=0
```

Fail-closed control (a replay with `nhyps=1` on a base row):

```console
$ python3 tools/current_evidence.py --replay /tmp/bad_replay.json --out /tmp/bad_audit.json
  REJECTED base-invalid-evidence:arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT
  ...
REJECTIONS 3
rc=1
$ test -e /tmp/bad_audit.json || echo "no output"
no output
```

The clean fold still writes the canonical audit (`--out /tmp/good_audit.json`, rc=0).

## 4. What this does not fix

- The generator still consumes the audit as a file; wiring the resolver into
  `evidence_dimensions.py` (T11.55.1.4) is the remaining integration step.
- Obligation-local certificate adjudication (T11.55.1.5) is separate.
- `statement_bound` for `x86.bignum_muladd10` remains unknown (T11.55.1.6).
