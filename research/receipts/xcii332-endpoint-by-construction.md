# XCII.332 — the strict endpoint now reports the construction column

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `5fc448a`
- **Ticket:** T11.54.2.1 (the reviewer's item: split the strict endpoint by construction).
- **Scope:** `tools/strict_endpoint.py` only. No build, no capture, no sealed target. The committed
  XCII.323 ledgers are read as data.

## 1. The defect

`strict_endpoint.py` printed one number, `STRICT_CERTIFIED_INVARIANTS`. The XCII.323 ledger's six
records were all `certified-template` or `templated`; none was `discovered`. The one-number output
would therefore be read as "six strictly certified invariants" and, by extension, as discovery
evidence. It is not: it is one strictly wrapped full proof with six annotated records (and the
`forward-fold` label itself is under correction, T11.54.1.1).

## 2. The change (additive; the pre-registered total is unchanged)

`evaluate()` now also returns `by_construction`: the `provenance` of every `strict-closed` record,
counted. The text output prints `BY_CONSTRUCTION …`, the JSON carries the object, and when
`discovered` is zero the tool prints to stderr:

```
NO_DISCOVERED_INVARIANT: every strict-closed record is a template, so this target carries no
engine-discovery evidence
```

It still exits 0 when the control fires; the breakdown is evidence, not a new gate. The
pre-registered `strict_certified_invariant_count` definition is untouched.

Self-test grew from 10 to 14 cases (breakdown total, breakdown by construction, `strict-failed`
excluded, empty breakdown).

## 3. Verbatim result on the committed XCII.323 ledgers

```console
$ python3 tools/strict_endpoint.py --self-test
self-test ok: 14 cases
rc=0

$ python3 tools/strict_endpoint.py \
    --target x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
    --ledger research/sealed/dryrun/x86.bignum_muladd10.strict.observed.json \
    --control-ledger research/sealed/dryrun/x86.bignum_muladd10.noop.observed.json
TARGET x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT
STRICT_CERTIFIED_INVARIANTS 6
BY_CONSTRUCTION certified-template=2 templated=4
CONTROL_FIRES yes
NO_DISCOVERED_INVARIANT: every strict-closed record is a template, so this target carries no
engine-discovery evidence
rc=0
```

The JSON form:

```json
{"by_construction": {"certified-template": 2, "templated": 4}, "control_fires": true,
 "control_records": 6, "records": 6, "strict_certified_invariant_count": 6, "target": "…"}
```

So the honest statement for the XCII.323 dry run is: **one strictly wrapped full proof, six
labelled records, zero discovered invariants, control fires**. The loop-discovery column across
the two accepted loops remains one (madd's P3), and the XCII.289 ablation showed even that was not
causally necessary for that close.

## 4. What this does not fix

- The `forward-fold` record still carries the `MULADD_FOLD_N` certificate label even though XCII.320
  records that the fold is **not** used by the successful closure. That is a provenance correction
  in `src/tools/certificate.rs` and needs a rebuild + ledger rebinding (T11.54.1.1, memory-gated).
- The six records still share one whole-answer adjudication. Obligation-local transcripts and local
  controls are T11.54.2.2/.3, not done here.
