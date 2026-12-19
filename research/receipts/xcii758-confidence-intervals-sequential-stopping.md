# XCII.758 — T11.117.11 confidence intervals and sequential stopping rule

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.117.11 (P0)
- Related: `AGENTS.md` §4/§7b/§8,
  `research/decisions/0018-confidence-intervals-and-sequential-stopping-rule.md`,
  `research/decisions/0004-two-protected-evaluation-populations.md`,
  `research/decisions/0016-self-containment-admission-condition.md`
- supersedes: []
- superseded_by: null

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=d438457f621c30ae54a3ce4ceedf6858c644e678 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

Added `tools/rate_stats.py` (exact Wilson score interval with 95% default,
explicit `n=0` undefined handling, input validation; fail-closed sequential
stopping-rule plan validation/evaluator with `continue`,
`stop-success-with-preregistered-evidence`, `stop-refusal` and `stop-exhausted`
states; checkpoint Wilson helper; deterministic CLI), permanent tests
(`60 + 6 = 66` tests passing), the reproducible committed rate report
`research/axis-a/rate-confidence-intervals.{json,md}` covering **28** binomial
rates from committed evidence with source path + field/line references and
explicit `not_converted` entries, and the future-only protocol
`research/sealed/sequential-stopping-rule.json` plus decision 0018; proof
exposure log remains **0** lines and no coverage/admission/reserve outcome is
claimed.

## 2. Files added

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/rate_stats.py` | Wilson score interval, sequential stopping-rule validation/evaluator, checkpoint interval helper, protocol validator/instantiator, deterministic CLI | 40383 | `ff685ec43e36b081b6d3134de64dcf84e28116cdea25a451620a73aa27c9960a` |
| `tools/rate_confidence_report.py` | deterministic report generator and `--check`/`--write` verifier over committed evidence | 41959 | `ba7dd9da2320c15dfd4c9df59b49d876d05e9ba4d15bfa3cd29e25a6b0f53417` |
| `tests/test_rate_stats.py` | 60 tests: published-reference Wilson values, symmetry/clamping, edge cases, invalid inputs, every stopping decision path and adversarial extension/reorder/overspend/stop paths, protocol and CLI determinism | 28004 | `b91bd7430982357080402e7a61a30169838194e0773a7025eb943aab7a877c34` |
| `tests/test_rate_confidence_report.py` | 6 tests: `--check`, canonical JSON, interval/source verification, required named rates, scope kinds, Markdown coverage | 5860 | `c211c9538cf9d91cb6ca884edac4725824994aa880162f3fbe532e9d397a482f` |
| `research/axis-a/rate-confidence-intervals.json` | machine-readable 28-rate report with 95% Wilson CIs, scope/kind labels, sources and not-converted list | 29810 | `d30d0155865622daf6fc9a46f24e88954f1ce2955d776490e93e5ef7949e7371` |
| `research/axis-a/rate-confidence-intervals.md` | human-readable companion report | 24801 | `921978dc7ec3411e5fd116eaf7f413b29ea55fb62e3027e1063a92de0afe7808` |
| `research/sealed/sequential-stopping-rule.json` | machine-readable sequential stopping-rule protocol for future reserve-spend preregistrations | 2272 | `9f9777d16a4082f849e6ec36172d9bfebfa444794652e7ae2e4ad1394b750d8d` |
| `research/decisions/0018-confidence-intervals-and-sequential-stopping-rule.md` | decision record with formula, protocol, limits and rule SHA-256 | 7254 | `2469026f6553a13197f20197e33d82e305e1f5d38d44691bfdc0408b6a80f815` |
| `research/receipts/xcii758-confidence-intervals-sequential-stopping.md` | this receipt | — | — |

No `src/**`, frozen artifact, coverage table, evidence ledger, reserved
registry, anchored reserve3 preregistration/run-result/void record, or existing
receipt was modified.

## 3. Wilson interval, sequential rule and rate report

`tools/rate_stats.py::wilson_interval(k, n, confidence=0.95)` computes the
Wilson score interval from the documented formula (Wilson 1927, JASA
22(158):209-212; Newcombe 1998, Statistical Science 13(2):101-133) using only
the Python standard library (`statistics.NormalDist().inv_cdf`).  It refuses
`n<0`, `k<0`, `k>n`, non-integer/bool counts, non-finite/negative `z`, and
`confidence` outside `(0,1)`; `n=0` returns `defined: false`, `reason:
"no_trials"`, `estimate/low/high: null`; `k=0` and `k=n` produce non-degenerate
intervals (`0/10 -> [0, 0.277532799863]`, `10/10 -> [0.722467200137, 1]`).

The sequential evaluator validates a plan's fixed ordered target list (or fixed
target budget with fixed ordered pool), per-target attempt budget,
preregistered checkpoints and explicit stopping policy (extension, reordering,
post-hoc checkpoints, post-result selection and continuation after trigger all
false).  It deterministically returns `continue`,
`stop-success-with-preregistered-evidence`, `stop-refusal` or `stop-exhausted`
with the completed-target and triggered-checkpoint 95% Wilson interval attached.
It raises `StoppingRuleViolation` fail-closed on plan extension, target
reordering, post-result/unknown target selection, exceeding per-target attempts,
out-of-order attempts, attempts on completed targets, continuing after a
deterministic stop, unpreregistered checkpoints, and malformed records.
`checkpoint_wilson` returns an interval only for a preregistered checkpoint.

`research/sealed/sequential-stopping-rule.json` governs future reserve-spend
preregistrations (from the commit adding it onward), does not retroactively
change reserve3 attempt 1 or attempt 2, fixes `max_targets_per_sequence=3` and
`per_target_attempt_budget=1`, checkpoints after targets 2 and 3 (stop success
at 2 successes, stop refusal at 2 failures, first trigger stops), and requires
every reported rate to carry its 95% Wilson interval from `tools/rate_stats.py`.
Its SHA-256 is
`9f9777d16a4082f849e6ec36172d9bfebfa444794652e7ae2e4ad1394b750d8d`.

The committed rate report derives 28 rates with file path + field/line
references, including the requested examples: mutation fast kills `91/100`
and recorded survivors `9/100`, kernel subset `5/5`, statement refusal `2/2`,
paired performance wins `11/11`, private witness checks `3/3` and `2/2`,
self-containment `246/279`, evidence completeness `246/279`, replay overall
`246/279` and replay subset `8/11`, coverage `279/898` (and ARM `128/463`,
x86 `151/435`), protected reserve1 `0/4` proved and reserve2 `3/3` emitted,
v4 reserve contracts `5/33`, ARM registry `300/463`, sealed diagnostic census
`18/18`, sealed pilot `0/12` and population2 `0/35` single-attempt success,
dependency sweep `109/109` judged OK, disclosure-overlap `0/35`, `8/35`,
`22/35`, refusal-site mutation `16/16`, lifecycle mutation `5/5`, parser
mutation `16/16`.  Performance ambitions, lifecycle performance receipt,
marginal cost, historical route census and OTS-anchored reserve3 records are
listed explicitly as `not_converted`.

## 4. Verification commands and actual outputs

Targeted tests:

```text
$ python3 -m pytest tests/test_rate_stats.py -q
............................................................                                 [100%]
60 passed in 0.26s
```

```text
$ python3 -m pytest tests/test_rate_confidence_report.py -q
......                                                                                       [100%]
6 passed in 0.05s
```

Report generation and byte-identical check:

```text
$ python3 tools/rate_confidence_report.py --write
rate_confidence_report: wrote rates=28 not_converted=9 json=research/axis-a/rate-confidence-intervals.json md=research/axis-a/rate-confidence-intervals.md
$ python3 tools/rate_confidence_report.py --check
rate_confidence_report: check=ok rates=28 not_converted=9 json=research/axis-a/rate-confidence-intervals.json md=research/axis-a/rate-confidence-intervals.md
```

Protocol validation CLI (deterministic canonical output):

```text
$ python3 tools/rate_stats.py validate-protocol --protocol research/sealed/sequential-stopping-rule.json
{"checkpoints":[{"after_targets":2,"stop_refusal_if_failures_at_least":2,"stop_success_if_successes_at_least":2},{"after_targets":3,"stop_refusal_if_failures_at_least":2,"stop_success_if_successes_at_least":2}],"confidence_level":0.95,"max_targets_per_sequence":3,"ok":true,"per_target_attempt_budget":1,"rule_id":"reserve-spend-sequential-v1","schema":"tekmerion.sequential-stopping-rule-protocol/v1"}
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

Receipt lint:

```text
$ python3 tools/receipt_lint.py --self-test
receipt_lint self-test ok: 19 cases
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Digests:

```text
$ sha256sum research/sealed/sequential-stopping-rule.json tools/rate_stats.py tools/rate_confidence_report.py research/axis-a/rate-confidence-intervals.json research/axis-a/rate-confidence-intervals.md
9f9777d16a4082f849e6ec36172d9bfebfa444794652e7ae2e4ad1394b750d8d  research/sealed/sequential-stopping-rule.json
ff685ec43e36b081b6d3134de64dcf84e28116cdea25a451620a73aa27c9960a  tools/rate_stats.py
ba7dd9da2320c15dfd4c9df59b49d876d05e9ba4d15bfa3cd29e25a6b0f53417  tools/rate_confidence_report.py
d30d0155865622daf6fc9a46f24e88954f1ce2955d776490e93e5ef7949e7371  research/axis-a/rate-confidence-intervals.json
921978dc7ec3411e5fd116eaf7f413b29ea55fb62e3027e1063a92de0afe7808  research/axis-a/rate-confidence-intervals.md
```

## 5. Working-tree files and blob sizes

`git --no-optional-locks status --short` before this receipt was added showed
the eight new files listed in section 2 excluding this receipt (no modified
tracked files).  Blob sizes of the new evidence/tool/test files (excluding this
receipt, added after this check), all below the 8,388,608-byte limit; a final
check over all nine new paths reported `paths 9 max_bytes 41959 limit 8388608
all_under_limit True`:

```text
41959 tools/rate_confidence_report.py
40383 tools/rate_stats.py
29810 research/axis-a/rate-confidence-intervals.json
28004 tests/test_rate_stats.py
24801 research/axis-a/rate-confidence-intervals.md
7254 research/decisions/0018-confidence-intervals-and-sequential-stopping-rule.md
5860 tests/test_rate_confidence_report.py
2272 research/sealed/sequential-stopping-rule.json
max_bytes 41959 limit 8388608 all_under_limit True
```

No OTS-anchored file (`*.ots`, reserve3 preregistration/run-result/void
records) was opened, and no human proof path under `.bench/` was read or
modified.

## 6. Limits and claims

- Wilson intervals report binomial-model uncertainty for the recorded k/n;
  they do not convert a census or deterministic subset into a random sample,
  and do not establish representativeness of small deterministic subsets.
- No coverage, reserve, admission, kernel, soundness or performance outcome is
  changed or claimed by this task; no coverage/reserve count is updated here.
- Decision 0018 and `sequential-stopping-rule.json` govern future reserve-spend
  preregistrations only and do not retroactively change reserve3 attempt 1 or
  attempt 2.
- The sequential evaluator is a deterministic standalone validator; it does
  not itself execute a reserve spend or kernel check.
- `research/axis-a/rate-confidence-intervals.{json,md}` are new derived reports
  and no existing derived report was edited; the orchestrator may refresh
  derived reports if required.
