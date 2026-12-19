# XCII.759 — T11.117.10 kernel attempt budget and failure-information logging

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.117.10 (P0)
- Related: `AGENTS.md` §4/§7b/§8,
  `research/decisions/0019-kernel-attempt-budget-and-information-logging.md`,
  `research/sealed/attempt-budget-protocol.json`,
  `research/decisions/0018-confidence-intervals-and-sequential-stopping-rule.md`,
  `research/receipts/xcii752-kernel-attempt-ledger.md`,
  `research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md`
- supersedes: []
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=ef8c2a8f14807bb9ee2e02378c3ff7b2cff41241 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

Added the future-only machine-readable per-target attempt-budget protocol
`research/sealed/attempt-budget-protocol.json` (schema
`tekmerion.kernel-attempt-budget-protocol/v1`, default budget 1, unlimited
attempts forbidden), decision 0019, the generic validator/reporting helper
`tools/attempt_budget.py`, additive failure-information and budget accounting in
`tools/attempt_ledger.py`, an opt-in budget hook in
`tools/sealed_spend_gate.py`, permanent tests (`9 + 6 = 15` focused tests
passing), and the reproducible committed attempt table
`research/axis-a/kernel-attempt-budget-table.{json,md}` derived from committed
evidence (`11` rows, `10` recorded attempts, `5` closes, `5` refused rows,
`1` capped row, `7` rows where attempts exceed closes). The proof exposure log
remains `0` lines, no anchored reserve record was opened or edited, and no
coverage/admission/reserve outcome is claimed.

## 2. Files added or modified

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/attempt_ledger.py` | additive bounded `failure_information` accounting, optional ledger `attempt_budget`, `exhausted` outcome, backward-compatible validation/summary | 47749 | `58eead3c388d2856fbc948875693c70c465dd56295bddd0515416cce373d880b` |
| `tools/attempt_budget.py` | protocol validation, preregistration/ledger budget enforcement, bounded failure-information validation, deterministic attempt table generator/`--check` | 49141 | `f7a41df76bb334be314918a96929580b03be08dbb0bec75d7dcf6228d440b44d` |
| `tools/sealed_spend_gate.py` | opt-in generic `require_attempt_budget`/`--require-attempt-budget` hook validating preregistered budget before target evaluation | 19893 | `24853e4d2888866a4db64af8c0cfd74ca128002a9f8e485e430ac6d950346887` |
| `tests/test_attempt_budget.py` | 9 tests: allow at limit, overspend/exhaustion refusal, unlimited/zero/negative/missing/conflicting budget refusal, retry/manual-switch counting, adversarial budget increase, failure-information hash/bounds/class/raw-field refusal, CLI, protocol, spend-gate hook integration, deterministic canonical table | 36288 | `cc86677bfe94a2e6cc1e1ae1ea80360c5464cc2786583c19538150fa4d2c2e46` |
| `research/sealed/attempt-budget-protocol.json` | future-only attempt-budget and bounded failure-information protocol | 4062 | `62b868c00ce28724e2fc14b743480e9b0397d348864d62f6c9dddac6e306b898` |
| `research/decisions/0019-kernel-attempt-budget-and-information-logging.md` | decision record with protocol, validator, table and limits | 6934 | `74deb91a86861b8c22a4233b7e6b6aaedd37dc2116686181f40513f85199af2c` |
| `research/axis-a/kernel-attempt-budget-table.json` | machine-readable recorded attempt table with sources and totals | 17614 | `58c540ac646cc859a49e653792a3474b229e19ae281d5bc13e6d912c6310d5c0` |
| `research/axis-a/kernel-attempt-budget-table.md` | human-readable companion attempt table | 14122 | `0773c77df6eee5b55096541f74bb6e2611aa7ab2e11089622e5a05379c9309bc` |
| `research/receipts/xcii759-kernel-attempt-budget-and-logging.md` | this receipt | — | — |

No `src/**`, frozen engine artifact, coverage table, evidence ledger, reserved
registry, anchored reserve3 preregistration/run-result/void record, `*.ots`
file, `TODO.md`, or existing receipt was modified. New and modified blob sizes
are all below the `8,388,608`-byte limit.

## 3. Protocol and tooling

`research/sealed/attempt-budget-protocol.json` governs future sealed and
preregistered kernel runs from the commit adding it onward (`retroactive:
false`). Every future preregistration must record an explicit positive-integer
per-target `attempt_budget` before runs (default 1); unlimited, zero, negative,
boolean, null and conflicting budgets are refused. Default, `automatic_retry`
and `manual_switch` attempts all count against the target budget; when the
budget is exhausted the recorded outcome is `exhausted` (or the precise
refusal/cap) and the run stops. No ad-hoc increase after results is allowed; a
recorded ledger budget that differs from or exceeds the preregistered budget is
refused. The protocol documents that
`research/sealed/reserve3/attempt2/preregistration.json` already records
`attempt.attempt_budget = 1` and `attempt_budget.max_attempts = 1` and stopped
after its single capped attempt, so it is already compliant and is not edited
or reinterpreted.

`tools/attempt_ledger.py` additively records a bounded `failure_information`
object on failed attempts with `failure_class`
(`structural_signature`, `tactic_exception`, `adjudicator_rejection`,
`process_failure`, `other`), `message_sha256`, `message_bytes`, `message_lines`
and `message_truncated`, derived from a deterministic bounded excerpt (maximum
`4,096` bytes / `64` lines); no raw transcript is copied into the ledger, and
the existing transcript path/SHA-256/bytes/retention fields remain. Existing v1
ledgers without budget or failure information still validate by default;
`tools/attempt_budget.py` requires `failure_information` for failed attempts
when validating a budgeted ledger, and `record_attempt`/`finalize_attempt`
produce it automatically. Optional `--attempt-budget N` records the ledger
budget and refuses a second attempt beyond it or any budget change after
results.

`tools/attempt_budget.py` provides:

- `validate-protocol --protocol FILE`: checks schema, positive default budget,
  forbidden unlimited/increase flags, switch counting, failure classes and
  bounded limits;
- `validate-preregistration --preregistration FILE [--target TASK]`: extracts
  a required positive budget from generic target/top-level/attempt fields and
  refuses missing/invalid/conflicting budgets;
- `check-ledger --ledger FILE (--budget N | --preregistration FILE)`: validates
  the base ledger, explicit budget, overspend, attempts after exhaustion,
  recorded-budget mismatch/increase, target and bounded failure information,
  returning structured canonical JSON;
- `table --write` / `table --check`: builds the recorded attempt table
  deterministically from committed evidence as byte-identical canonical JSON
  and Markdown.

`tools/sealed_spend_gate.py` adds the opt-in generic hook
`require_attempt_budget=True` (CLI `--require-attempt-budget`) that validates
the preregistration's attempt budget before any target is evaluated; existing
callers and historical anchored preregistrations are unchanged. Capture drivers
can pass the ledger budget via `tools/attempt_ledger.py record --attempt-budget
N`; the exact integration commands are recorded in the protocol's `integration`
block. No task-specific target name appears in the new tooling.

## 4. Recorded attempt table

`tools/attempt_budget.py table --write` then `--check` derived all rows from
committed evidence: the five private dev-corpus construction records, the five
XCII.747 mutation kernel-result JSON records (M013, M043, M050, M052, M059, all
refused at kernel/adjudicator), and the non-anchored reserve3 attempt-2
metadata/receipt evidence (`attempt_budget` 1 in
`research/sealed/reserve3/attempt2/build_preregistration.py`; capped outcome and
attempt counters in
`research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md`). Historical
records without an explicit budget field are labelled `budget_not_recorded`
(never given an invented budget); the two historical ARM construction records
without `attempt_accounting` are shown as `attempts_recorded: false`. Totals
report closes vs attempts (`5 closes / 10 attempts`), refusal vs attempt
(`5 refused / 10 attempts`), and the seven rows where attempts exceed closes
(the two-attempt historical x86 tomont record, reserve3 attempt 2, and the five
XCII.747 kernel results). Every row carries path + field + line source
references, and the tests verify each referenced path exists and line is in
range.

## 5. Verification commands and actual outputs

Targeted tests:

```text
$ python3 -m pytest tests/test_attempt_budget.py -q
.........                                                                                    [100%]
9 passed in 0.39s
$ python3 -m pytest tests/test_t11_118_7_attempt_ledger.py -q
......                                                                                       [100%]
6 passed in 0.08s
```

Table generation/check and protocol validation:

```text
$ python3 tools/attempt_budget.py table --write
attempt_budget_table: wrote rows=11 attempts=10 closes=5 json=research/axis-a/kernel-attempt-budget-table.json md=research/axis-a/kernel-attempt-budget-table.md
$ python3 tools/attempt_budget.py table --check
attempt_budget_table: check=ok rows=11 attempts=10 closes=5 json=research/axis-a/kernel-attempt-budget-table.json md=research/axis-a/kernel-attempt-budget-table.md
$ python3 tools/attempt_budget.py validate-protocol --protocol research/sealed/attempt-budget-protocol.json
{"default_attempt_budget":1,"failure_classes":["structural_signature","tactic_exception","adjudicator_rejection","process_failure","other"],"max_message_bytes":4096,"max_message_lines":64,"ok":true,"problems":[],"protocol_id":"kernel-attempt-budget-v1","schema":"tekmerion.kernel-attempt-budget-protocol/v1"}
```

Proof exposure status and log:

```text
$ python3 tools/proof_access.py status | grep -E '"locked"|"content_read"'
"content_read": false,
  "locked": true,
      "locked": true,
      "locked": true,
      "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Working-tree status at capture time:

```text
$ git --no-optional-locks status --short
 M tools/attempt_ledger.py
 M tools/sealed_spend_gate.py
?? research/axis-a/kernel-attempt-budget-table.json
?? research/axis-a/kernel-attempt-budget-table.md
?? research/decisions/0019-kernel-attempt-budget-and-information-logging.md
?? research/sealed/attempt-budget-protocol.json
?? tests/test_attempt_budget.py
?? tools/attempt_budget.py
```

Blob-size check over all new/modified deliverable files (excluding this receipt,
added after the check):

```text
49141 tools/attempt_budget.py
47749 tools/attempt_ledger.py
36288 tests/test_attempt_budget.py
19893 tools/sealed_spend_gate.py
17614 research/axis-a/kernel-attempt-budget-table.json
14122 research/axis-a/kernel-attempt-budget-table.md
6934 research/decisions/0019-kernel-attempt-budget-and-information-logging.md
4062 research/sealed/attempt-budget-protocol.json
paths 8 max_bytes 49141 limit 8388608 all_under_limit True
```

Receipt lint:

```text
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
$ python3 tools/receipt_lint.py --self-test
receipt_lint self-test ok: 19 cases
```

Digests:

```text
$ sha256sum tools/attempt_ledger.py tools/attempt_budget.py tools/sealed_spend_gate.py tests/test_attempt_budget.py research/sealed/attempt-budget-protocol.json research/decisions/0019-kernel-attempt-budget-and-information-logging.md research/axis-a/kernel-attempt-budget-table.json research/axis-a/kernel-attempt-budget-table.md
58eead3c388d2856fbc948875693c70c465dd56295bddd0515416cce373d880b  tools/attempt_ledger.py
f7a41df76bb334be314918a96929580b03be08dbb0bec75d7dcf6228d440b44d  tools/attempt_budget.py
24853e4d2888866a4db64af8c0cfd74ca128002a9f8e485e430ac6d950346887  tools/sealed_spend_gate.py
cc86677bfe94a2e6cc1e1ae1ea80360c5464cc2786583c19538150fa4d2c2e46  tests/test_attempt_budget.py
62b868c00ce28724e2fc14b743480e9b0397d348864d62f6c9dddac6e306b898  research/sealed/attempt-budget-protocol.json
74deb91a86861b8c22a4233b7e6b6aaedd37dc2116686181f40513f85199af2c  research/decisions/0019-kernel-attempt-budget-and-information-logging.md
58c540ac646cc859a49e653792a3474b229e19ae281d5bc13e6d912c6310d5c0  research/axis-a/kernel-attempt-budget-table.json
0773c77df6eee5b55096541f74bb6e2611aa7ab2e11089622e5a05379c9309bc  research/axis-a/kernel-attempt-budget-table.md
```

## 6. Scope, limits and claims

- The protocol is future-only and does not retroactively change anchored
  reserve3 attempt 1 or attempt 2; no anchored file (`*.ots` or reserve3
  preregistration/run-result/void record) was opened or edited.
- No coverage, admission, reserve, kernel, soundness or performance outcome is
  changed or claimed; no coverage/reserve count is updated, no engine refreeze
  is performed, and no reserve retry is made.
- Historical records without an explicit budget field are labelled
  `budget_not_recorded`, and the two historical ARM construction records without
  `attempt_accounting` are reported as `attempts_recorded: false` rather than
  inferring an attempt count.
- Failure-information messages are bounded digests/metadata over deterministic
  failure-signature lines; they are not a substitute for the retained transcript
  digest/retention model, and bounded excerpts can omit context outside the
  selected lines.
- No human proof path under `.bench/` was read, listed or modified; the proof
  exposure log remains `0` lines.
