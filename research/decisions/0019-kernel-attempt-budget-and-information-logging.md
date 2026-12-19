# 0019 — Kernel attempt budget and information logging (T11.117.10)

- **Status:** Accepted (future-only protocol and fail-closed validation/reporting;
  no coverage, reserve, admission, kernel or per-target outcome is claimed or
  changed; anchored reserve3 attempt 1 and attempt 2 are not changed)
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (decision
  drafted with agent assistance on 2026-12-19; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0019-kernel-attempt-budget-and-information-logging.md`
- **Machine-readable protocol:** `research/sealed/attempt-budget-protocol.json`
  (schema `tekmerion.kernel-attempt-budget-protocol/v1`, protocol id
  `kernel-attempt-budget-v1`)
- **Related artifacts:**
  `tools/attempt_budget.py`,
  `tools/attempt_ledger.py`,
  `tools/sealed_spend_gate.py`,
  `tests/test_attempt_budget.py`,
  `research/axis-a/kernel-attempt-budget-table.json`,
  `research/axis-a/kernel-attempt-budget-table.md`,
  `research/receipts/xcii759-kernel-attempt-budget-and-logging.md`
- **Related decisions:** `research/decisions/0018-confidence-intervals-and-sequential-stopping-rule.md`,
  `research/decisions/0010-raised-memory-cap-16gb.md`,
  `research/decisions/0004-two-protected-evaluation-populations.md`

## Context

Kernel attempts can fail structurally (for example an execution-constructor
mismatch), at a tactic exception, or at the adjudicator. Without a preregistered
attempt budget, an operator could keep retrying with different constructors or
routing choices after seeing each failure — unlimited trial-and-error fitting.
T11.118.7 (`tools/attempt_ledger.py`) already records every attempt, its
constructor switch class, exit codes, reason and transcript digest, and
`research/sealed/reserve3/attempt2/preregistration.json` already recorded
`attempt.attempt_budget = 1` and `attempt_budget.max_attempts = 1` and stopped
after its single capped attempt. T11.117.10 requires a generic protocol and
tooling that makes a per-target budget mandatory before future runs, logs how
much information each failure message returned without dumping unbounded
transcripts, and reports closes alongside attempts taken.

## Decision

1. **Preregistered per-target attempt budget is mandatory and finite.**
   `research/sealed/attempt-budget-protocol.json` governs future sealed and
   preregistered kernel runs from the commit adding it onward and is explicitly
   non-retroactive: it does not edit or reinterpret anchored reserve3 attempt 1
   or attempt 2. Every future preregistration must record a positive-integer
   per-target `attempt_budget` before any run (default value 1). Unlimited
   budgets (strings such as `unlimited`, nulls, booleans, zero or negative
   integers) are refused by `tools/attempt_budget.py`. Every kernel attempt —
   `default`, `automatic_retry` and `manual_switch` — counts against the target
   budget. When the budget is exhausted the run records the precise outcome
   (`exhausted`, or the recorded refusal/cap) and stops; no ad-hoc budget
   increase or retry after seeing results is permitted. Any recorded ledger
   budget that differs from or exceeds the preregistered budget is refused.

2. **Bounded failure-information accounting per failed attempt.**
   A failed attempt carries an optional-in-old-ledgers, required-for-newly
   validated failed attempts `failure_information` object with exactly:
   `failure_class` (one of `structural_signature`, `tactic_exception`,
   `adjudicator_rejection`, `process_failure`, `other`), `message_sha256`,
   `message_bytes`, `message_lines` and `message_truncated`. The message digest
   is over a deterministic bounded failure-message excerpt (failure-signature
   lines, capped at **4,096** bytes and **64** lines) derived from the
   transcript; no raw or unbounded transcript text is stored in the ledger or
   report, and unknown/unbounded fields and unknown failure classes are refused.
   The existing transcript path / SHA-256 / bytes / retention model is
   unchanged, and when the transcript is retained the validator recomputes and
   verifies the message hash/bytes/lines/truncation flag. Existing v1 ledgers
   without `failure_information` keep validating in `attempt_ledger.py`; the
   budget validator requires it for failed attempts and `record_attempt` emits
   it automatically.

3. **Fail-closed validation and safe spend-gate integration.**
   `tools/attempt_budget.py` validates the protocol, validates a preregistration
   budget (missing/invalid/conflicting budgets refused), validates a ledger
   against an explicit budget (overspend, attempt after exhaustion, missing
   failure information, invalid base ledger and adversarial budget increase all
   refused with structured JSON problems), and generates the committed attempt
   table with `--write`/`--check` (byte-identical canonical JSON and Markdown).
   `tools/sealed_spend_gate.py` exposes an opt-in generic hook
   `require_attempt_budget=True` (CLI `--require-attempt-budget`) that validates
   the preregistration's attempt budget before any target is evaluated; existing
   callers and anchored historical preregistrations are unchanged. Capture
   scripts accept the optional ledger budget field through
   `tools/attempt_ledger.py record --attempt-budget N`; the protocol documents
   the precise integration commands. No frozen engine source or `src/**` file is
   touched.

4. **Recorded attempt table and honest historical labels.**
   `research/axis-a/kernel-attempt-budget-table.json` and `.md` are generated by
   `tools/attempt_budget.py table` from committed construction records,
   XCII.747 kernel-result records and the non-anchored reserve3 attempt-2
   metadata/receipt evidence. Every row reports outcome/closes, attempts taken
   (where recorded), attempt budget (where recorded), generic failure classes
   and path+field+line sources. Historical records without a budget field are
   labelled `budget_not_recorded`, never assigned an invented budget. Totals
   report closes vs attempts, refusal vs attempt, and rows where attempts
   exceed closes.

## Limits

- This decision and protocol do not retroactively change reserve3 attempt 1 or
  attempt 2 and do not open or edit any OTS-anchored file; reserve3 attempt 2 is
  recorded as already compliant because its prerequisite carries
  `attempt_budget = 1` and stopped after one capped attempt.
- No coverage, admission, reserve, kernel, soundness or performance outcome is
  claimed or changed; no engine refreeze or reserve retry is performed.
- The historical arm construction records without `attempt_accounting` have no
  recorded attempt count and are shown as `attempts_recorded: false` rather than
  inferred.
- The table is a derived report over committed evidence; it is not itself new
  experimental evidence.
