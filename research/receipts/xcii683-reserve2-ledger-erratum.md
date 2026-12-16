# XCII.683 — reserve2 session-ledger erratum for XCII.680 (T11.110.3)

- **Date:** 2026-12-16
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base commit `32490c0`
- **Historical receipt left untouched:** `research/receipts/xcii680-reserve2-kernel-check.md`

## 1. The error

The footer block in `xcii680-reserve2-kernel-check.md` reads:

```
verify_ledger kernel_sessions=4 elapsed_s=179.147 max_session_s=61.217 nonzero_rc=4
```

That footer was **hand-computed**, not produced by `tools/session_budget.py`.
The actual ledger is `/mnt/1tb_kingston/Tekmerion/.bench/xcii678/verify_sessions.jsonl`
(15 JSONL records, one per `tools/cap.sh` invocation).

## 2. Actual ledger accounting

Verbatim output of `python3 tools/session_budget.py --ledger /mnt/1tb_kingston/Tekmerion/.bench/xcii678/verify_sessions.jsonl`:

```
kernel_sessions=15 elapsed_s=356.592 max_session_s=61.217 nonzero_rc=6
```

Breakdown by exit code:

| rc | sessions | elapsed_s sum | max_session_s | meaning |
|---:|---:|---:|---:|---|
| 0 | 9 | 177.983 | 60.447 | inner sessions (compile module, compile main, link/kernel) |
| 4 | 3 | 0.155 | 0.056 | refused sealed-binding attempts before any kernel run |
| 5 | 3 | 178.454 | 61.217 | outer `sealed_capture.sh` wrappers (adjudicator residual refusal, kernel rc=0) |

Totals: 9 + 3 + 3 = 15 sessions; 177.983 + 0.155 + 178.454 = 356.592 s;
`nonzero_rc=6` (3 × rc=4 plus 3 × rc=5).

### Per-group accounting

The 15 capped sessions group naturally as 3 refused binding attempts followed
by 3 kernel captures × 4 nested harness sessions each:

| phase | group ids (in ledger order) | elapsed_s | rc | capture sum |
|---|---|---|---:|---:|---:|
| refused binding attempts (3) | 2980074, 2980142, 2980206 | 0.056, 0.050, 0.049 | 4, 4, 4 | 0.155 |
| capture 00 (4 nested) | 2980356, 2980399, 2980494, 2980285 | 0.341, 0.294, 56.311, 57.112 | 0, 0, 0, 5 | 114.058 |
| capture 01 (4 nested) | 2983720, 2983763, 2983872, 2983649 | 0.400, 0.222, 59.350, 60.125 | 0, 0, 0, 5 | 120.097 |
| capture 02 (4 nested) | 2987267, 2987313, 2987411, 2987196 | 0.394, 0.224, 60.447, 61.217 | 0, 0, 0, 5 | 122.282 |

Within each capture the four nested sessions are compile module (short, rc=0),
compile main (short, rc=0), link/kernel (long inner kernel session, rc=0) and
the outer `sealed_capture.sh` wrapper (longest, rc=5 because the adjudicator
rejected the residual capture while the inner kernel exited rc=0). This matches
XCII.680 §3, which reported wrapper rc=5, kernel rc=0, adjudicator rc=1 and
capture durations 57.112, 60.125, 61.217 s.

The footer's `kernel_sessions=4` counted only one capture's nested sessions (or
a partial hand tally), `elapsed_s=179.147` matches no aggregation of the
15-record ledger, and `nonzero_rc=4` omitted the three rc=4 binding refusals
and/or miscounted the rc=5 wrappers. The historical receipt keeps its text;
this erratum supersedes the footer numbers only.

## 3. Prevention

Future receipt footers must be produced verbatim by `tools/session_budget.py`:

```
python3 tools/session_budget.py --ledger <ledger.jsonl> --receipt <receipt.md>
python3 tools/session_budget.py --check --ledger <ledger.jsonl> --receipt <receipt.md>
```

The summary line is `kernel_sessions=<n> elapsed_s=<sum to 3dp> max_session_s=<n> nonzero_rc=<n>`;
no hand-typed counts and no extra prefix such as `verify_ledger ` should be
added. `--check` exits non-zero if the receipt block and ledger disagree.
