# Kernel attempt budget and recorded attempt table (T11.117.10)

Generated deterministically by `tools/attempt_budget.py table` from committed evidence. Every count, outcome, attempts-taken value and budget below is derived from the cited committed files; historical records without an explicit budget are labelled `budget_not_recorded` rather than given an invented budget.

- Protocol: `research/sealed/attempt-budget-protocol.json` (schema `tekmerion.kernel-attempt-budget-protocol/v1`).
- Reproduce/check: `python3 tools/attempt_budget.py table --check`.
- Unlimited per-target trial-and-error is forbidden; every default, automatic retry and manual-switch kernel attempt counts against the preregistered budget.

## Totals

- Rows: 20 (18 with recorded attempts, 2 without recorded attempts).
- Attempts taken: 19; closes: 5; refused rows: 14; capped rows: 1.
- Closes vs attempts: 5 closes / 19 attempts.
- Refusal vs attempt: 14 refused / 19 attempts.
- Rows where attempts exceed closes: 16 (`construction:x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT`, `reserve3:attempt2`, `xcii747:kernel/M013`, `xcii747:kernel/M043`, `xcii747:kernel/M050`, `xcii747:kernel/M052`, `xcii747:kernel/M059`, `xcii771:kernel/M011`, `xcii771:kernel/M039`, `xcii771:kernel/M041`, `xcii771:kernel/M053`, `xcii771:kernel/M080`, `xcii771:kernel/M081`, `xcii771:kernel/M083`, `xcii771:kernel/M086`, `xcii771:kernel/M100`).

## Recorded rows

| id | kind | task | outcome | closes | attempts | attempt_budget | budget_status | failure_classes | attempts>closes |
|---|---|---|---|---:|---:|---:|---|---|---|
| `construction:arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` | `construction-record` | `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` | `checked` | 1 | — | — | `budget_not_recorded` | — | — |
| `construction:arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT` | `construction-record` | `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT` | `checked` | 1 | — | — | `budget_not_recorded` | — | — |
| `construction:x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT` | `construction-record` | `x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT` | `checked` | 1 | 1 | — | `budget_not_recorded` | — | false |
| `construction:x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT` | `construction-record` | `x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT` | `checked` | 1 | 1 | — | `budget_not_recorded` | — | false |
| `construction:x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT` | `construction-record` | `x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT` | `checked` | 1 | 2 | — | `budget_not_recorded` | structural_signature | true |
| `reserve3:attempt2` | `protected-reserve-attempt` | `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | `capped` | 0 | 1 | 1 | `recorded` | process_failure | true |
| `xcii747:kernel/M013` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | — | `budget_not_recorded` | tactic_exception | true |
| `xcii747:kernel/M043` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | — | `budget_not_recorded` | tactic_exception | true |
| `xcii747:kernel/M050` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | — | `budget_not_recorded` | tactic_exception | true |
| `xcii747:kernel/M052` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | — | `budget_not_recorded` | tactic_exception | true |
| `xcii747:kernel/M059` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | — | `budget_not_recorded` | tactic_exception | true |
| `xcii771:kernel/M011` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |
| `xcii771:kernel/M039` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |
| `xcii771:kernel/M041` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |
| `xcii771:kernel/M053` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |
| `xcii771:kernel/M080` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |
| `xcii771:kernel/M081` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |
| `xcii771:kernel/M083` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |
| `xcii771:kernel/M086` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |
| `xcii771:kernel/M100` | `mutation-kernel-result` | `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT` | `refused` | 0 | 1 | 1 | `recorded` | tactic_exception | true |

## Row details and sources

### `construction:arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT`

- Task: `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT`; kind: `construction-record`; outcome: `checked`; closes: 1; attempts taken: —; attempt budget: — (`budget_not_recorded`); failure classes: —; attempts>closes: —.
- Notes: Derived from committed construction record; historical budget field is absent and labelled budget_not_recorded rather than invented.
- Sources:
  - `research/dev-corpus/tomont-real/construction-records/arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT.construction.json` field `task` line 3
  - `research/dev-corpus/tomont-real/construction-records/arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT.construction.json` field `sealed_verdict.status` line 23

### `construction:arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT`

- Task: `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT`; kind: `construction-record`; outcome: `checked`; closes: 1; attempts taken: —; attempt budget: — (`budget_not_recorded`); failure classes: —; attempts>closes: —.
- Notes: Derived from committed construction record; historical budget field is absent and labelled budget_not_recorded rather than invented.
- Sources:
  - `research/dev-corpus/tomont-real/construction-records/arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT.construction.json` field `task` line 3
  - `research/dev-corpus/tomont-real/construction-records/arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT.construction.json` field `sealed_verdict.status` line 23

### `construction:x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT`

- Task: `x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT`; kind: `construction-record`; outcome: `checked`; closes: 1; attempts taken: 1; attempt budget: — (`budget_not_recorded`); failure classes: —; attempts>closes: false.
- Notes: Derived from committed construction record; historical budget field is absent and labelled budget_not_recorded rather than invented.
- Sources:
  - `research/dev-corpus/cmul-real/construction-records/x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT.construction.json` field `task` line 3
  - `research/dev-corpus/cmul-real/construction-records/x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT.construction.json` field `sealed_verdict.status` line 23
  - `research/dev-corpus/cmul-real/construction-records/x86.bignum_cmul_real_x86_p384.P_CMUL_REAL_X86_P384_CORRECT.construction.json` field `attempt_accounting.attempts` line 100

### `construction:x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT`

- Task: `x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT`; kind: `construction-record`; outcome: `checked`; closes: 1; attempts taken: 1; attempt budget: — (`budget_not_recorded`); failure classes: —; attempts>closes: false.
- Notes: Derived from committed construction record; historical budget field is absent and labelled budget_not_recorded rather than invented.
- Sources:
  - `research/dev-corpus/cmul-real/construction-records/x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT.construction.json` field `task` line 3
  - `research/dev-corpus/cmul-real/construction-records/x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT.construction.json` field `sealed_verdict.status` line 23
  - `research/dev-corpus/cmul-real/construction-records/x86.bignum_cmul_real_x86_p521.P_CMUL_REAL_X86_P521_CORRECT.construction.json` field `attempt_accounting.attempts` line 100

### `construction:x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT`

- Task: `x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT`; kind: `construction-record`; outcome: `checked`; closes: 1; attempts taken: 2; attempt budget: — (`budget_not_recorded`); failure classes: structural_signature; attempts>closes: true.
- Notes: Derived from committed construction record; historical budget field is absent and labelled budget_not_recorded rather than invented.
- Sources:
  - `research/dev-corpus/tomont-real/construction-records/x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT.construction.json` field `task` line 3
  - `research/dev-corpus/tomont-real/construction-records/x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT.construction.json` field `sealed_verdict.status` line 23
  - `research/dev-corpus/tomont-real/construction-records/x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT.construction.json` field `attempt_accounting.attempts` line 100
  - `research/dev-corpus/tomont-real/construction-records/x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT.construction.json` field `attempt_accounting.attempts[0].reason` line 118

### `reserve3:attempt2`

- Task: `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`; kind: `protected-reserve-attempt`; outcome: `capped`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: process_failure; attempts>closes: true.
- Notes: Non-anchored committed metadata/receipt evidence only; budget=1 was preregistered, emission_attempts=1, kernel_replays_started=1, outcome=capped; no retry after the capped attempt.
- Sources:
  - `research/sealed/reserve3/attempt2/targets.json` field `targets[0].task` line 30
  - `research/sealed/reserve3/attempt2/build_preregistration.py` field `attempt.attempt_budget` line 171
  - `research/sealed/reserve3/attempt2/build_preregistration.py` field `attempt_budget.max_attempts` line 274
  - `research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md` field `recorded outcome / attempt budget exhausted` line 293
  - `research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md` field `attempt budget is exhausted` line 295
  - `research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md` field `emission_attempts / kernel_replays_started` line 316

### `xcii747:kernel/M013`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: — (`budget_not_recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; historical budget not recorded. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii747/kernel/M013.json` field `task` line 53
  - `research/experiments/xcii747/kernel/M013.json` field `kernel.status` line 24
  - `research/experiments/xcii747/kernel/M013.json` field `kernel.adjudicator_rejected` line 13
  - `research/experiments/xcii747/kernel/M013.json` field `kernel.tactic_exception` line 27
  - `research/experiments/xcii747/kernel/M013.json` field `kernel.stdout_tail` line 26

### `xcii747:kernel/M043`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: — (`budget_not_recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:===EXEC CTOR=== retried=R -> attempts=1+R; historical budget not recorded. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii747/kernel/M043.json` field `task` line 53
  - `research/experiments/xcii747/kernel/M043.json` field `kernel.status` line 24
  - `research/experiments/xcii747/kernel/M043.json` field `kernel.adjudicator_rejected` line 13
  - `research/experiments/xcii747/kernel/M043.json` field `kernel.tactic_exception` line 27
  - `research/experiments/xcii747/kernel/M043.json` field `kernel.stdout_tail` line 26

### `xcii747:kernel/M050`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: — (`budget_not_recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:===EXEC CTOR=== retried=R -> attempts=1+R; historical budget not recorded. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii747/kernel/M050.json` field `task` line 53
  - `research/experiments/xcii747/kernel/M050.json` field `kernel.status` line 24
  - `research/experiments/xcii747/kernel/M050.json` field `kernel.adjudicator_rejected` line 13
  - `research/experiments/xcii747/kernel/M050.json` field `kernel.tactic_exception` line 27
  - `research/experiments/xcii747/kernel/M050.json` field `kernel.stdout_tail` line 26

### `xcii747:kernel/M052`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: — (`budget_not_recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; historical budget not recorded. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii747/kernel/M052.json` field `task` line 53
  - `research/experiments/xcii747/kernel/M052.json` field `kernel.status` line 24
  - `research/experiments/xcii747/kernel/M052.json` field `kernel.adjudicator_rejected` line 13
  - `research/experiments/xcii747/kernel/M052.json` field `kernel.tactic_exception` line 27
  - `research/experiments/xcii747/kernel/M052.json` field `kernel.stdout_tail` line 26

### `xcii747:kernel/M059`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: — (`budget_not_recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; historical budget not recorded. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii747/kernel/M059.json` field `task` line 53
  - `research/experiments/xcii747/kernel/M059.json` field `kernel.status` line 24
  - `research/experiments/xcii747/kernel/M059.json` field `kernel.adjudicator_rejected` line 13
  - `research/experiments/xcii747/kernel/M059.json` field `kernel.tactic_exception` line 27
  - `research/experiments/xcii747/kernel/M059.json` field `kernel.stdout_tail` line 26

### `xcii771:kernel/M011`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M011.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M011.json` field `task` line 55
  - `research/experiments/xcii771/kernel/M011.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M011.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M011.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M011.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M011.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M011.json` field `attempt_budget` line 3

### `xcii771:kernel/M039`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M039.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M039.json` field `task` line 55
  - `research/experiments/xcii771/kernel/M039.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M039.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M039.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M039.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M039.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M039.json` field `attempt_budget` line 3

### `xcii771:kernel/M041`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M041.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M041.json` field `task` line 55
  - `research/experiments/xcii771/kernel/M041.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M041.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M041.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M041.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M041.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M041.json` field `attempt_budget` line 3

### `xcii771:kernel/M053`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M053.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M053.json` field `task` line 55
  - `research/experiments/xcii771/kernel/M053.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M053.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M053.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M053.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M053.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M053.json` field `attempt_budget` line 3

### `xcii771:kernel/M080`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M080.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M080.json` field `task` line 55
  - `research/experiments/xcii771/kernel/M080.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M080.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M080.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M080.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M080.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M080.json` field `attempt_budget` line 3

### `xcii771:kernel/M081`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M081.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M081.json` field `task` line 55
  - `research/experiments/xcii771/kernel/M081.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M081.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M081.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M081.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M081.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M081.json` field `attempt_budget` line 3

### `xcii771:kernel/M083`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M083.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M083.json` field `task` line 55
  - `research/experiments/xcii771/kernel/M083.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M083.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M083.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M083.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M083.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M083.json` field `attempt_budget` line 3

### `xcii771:kernel/M086`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M086.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M086.json` field `task` line 57
  - `research/experiments/xcii771/kernel/M086.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M086.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M086.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M086.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M086.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M086.json` field `attempt_budget` line 3

### `xcii771:kernel/M100`

- Task: `arm.bignum_cmul_dev_n6.P_CMUL_DEV_N6_CORRECT`; kind: `mutation-kernel-result`; outcome: `refused`; closes: 0; attempts taken: 1; attempt budget: 1 (`recorded`); failure classes: tactic_exception; attempts>closes: true.
- Notes: Attempts derived from kernel.stdout_tail:attempts=N; preregistered attempt_budget=1 recorded; attempt ledger copy research/experiments/xcii771/attempt-ledgers/M100.json. failure_class derived from committed kernel flags/reason.
- Sources:
  - `research/experiments/xcii771/kernel/M100.json` field `task` line 57
  - `research/experiments/xcii771/kernel/M100.json` field `kernel.status` line 26
  - `research/experiments/xcii771/kernel/M100.json` field `kernel.adjudicator_rejected` line 15
  - `research/experiments/xcii771/kernel/M100.json` field `kernel.tactic_exception` line 29
  - `research/experiments/xcii771/kernel/M100.json` field `kernel.stdout_tail` line 28
  - `research/experiments/xcii771/kernel/M100.json` field `attempt_budget` line 11
  - `research/experiments/xcii771/attempt-ledgers/M100.json` field `attempt_budget` line 3
