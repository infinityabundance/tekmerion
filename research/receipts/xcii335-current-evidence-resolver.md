# XCII.335 — canonical current-evidence resolver

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at `34afbab`
- **Ticket:** T11.54.2.5 (the reviewer's item: fold validated identity-rebinding events, reject
  conflicting/stale/missing evidence, rather than merely taking the latest record).
- **Scope:** `tools/current_evidence.py` (new). No build, no capture, no sealed target. It reads the
  committed replay ledger and coverage table.

## 1. The defect

`research/receipts/xcii25-dependency-closed-replay.json` is append-only: top-level `rows` hold the
base evidence, and `xcii314_extension` / `xcii321_extension` hold replacement rows for artefacts
whose bytes changed. A consumer that reads only `rows` gets the historical identity (the XCII.328
finding). A consumer that blindly takes the latest row can accept a stale or conflicting
replacement. The generator needs one deterministic fold that **refuses** rather than guesses.

## 2. What the resolver does

`resolve(replay)` folds every extension row over the base in JSON declaration order and returns
`(current, events, rejections)`. It rejects:

| reason | meaning |
| --- | --- |
| `unknown-task` | a replacement names a task that is not in the base evidence |
| `conflict` | two replacements for one task occur in the same extension |
| `stale-previous` | `previous_answer_sha256` is not the identity being replaced at that point |
| `invalid-hash` | a missing or malformed (not 64 lowercase hex) hash |
| `rebinding-row-mismatch` | the structured `identity_rebinding.tasks` list disagrees with the folded row |

The base rows are never rewritten. `audit(current, accepted)` emits one canonical
`{task, arch, answer_sha256}` per `official_accepted` row and reports any accepted task with no
evidence as `missing`. The output uses the same schema as
`research/receipts/xcii329-accepted-identity-audit.json`, so `--out` can regenerate that file.

## 3. Verbatim results

```console
$ python3 tools/current_evidence.py --self-test
self-test ok clean fold applies replacement
self-test ok clean fold keeps untouched row
self-test ok clean fold records one event
self-test ok clean fold has no rejection
self-test ok stale previous refused
self-test ok unknown task refused
self-test ok duplicate in one extension refused
self-test ok malformed hash refused
self-test ok rebinding-row mismatch refused
self-test ok missing accepted task reported
self-test ok: 10 cases
self-test rc=0

$ python3 tools/current_evidence.py --check
BASE_ROWS 256
EVENTS_APPLIED 142
REJECTIONS 0
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0
check rc=0
```

The 142 events are the 141 XCII.314 replacements plus the XCII.321 `muladd10` row. The fold
reproduces the committed accepted-identity audit exactly:

```
resolver tasks 255 committed audit 255
identical task->hash True
differences 0
```

## 4. Consequence

The evidence table's `currently_reproducible` now has a single validated source: the resolver's
fold (`--out research/receipts/xcii329-accepted-identity-audit.json`), not an ad-hoc script. The
XCII.330 counts (211 generated yes / 37 transplanted no / 7 unknown) follow from that fold.

## 5. What this does not fix

- The generator still reads the folded audit as a file; it does not invoke the resolver at
  generation time. Wiring that (and a `--resolver` mode) is a follow-up, not needed for the current
  identity set.
- The 7 transplanted `montmul`/`montsqr` `_alt` rows still have no current emission (T11.53.12.3).
- `statement_bound` for `x86.bignum_muladd10` is still unknown (T11.54.2.6).
