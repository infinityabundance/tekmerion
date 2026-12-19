# XCII.762 — T11.117.9 engine result prediction and calibration

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.117.9 (P0)
- Related: `AGENTS.md` §4/§7a/§7b/§8/§9,
  `research/decisions/0022-engine-result-prediction-and-calibration.md`,
  `research/decisions/0018-confidence-intervals-and-sequential-stopping-rule.md`,
  `research/decisions/0019-kernel-attempt-budget-and-information-logging.md`
- supersedes: []
- superseded_by: null

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=9f82dfbc8702367cbd8c143c643fe30d716cb5fb branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Result in one line

Added a deterministic stdlib-only engine-result prediction tool
`tools/engine_prediction.py` and JSON schema
`schemas/tekmerion.engine-prediction.v1.json` with an append-only hash-chained
log, timestamped prospective/retrospective prediction records, evidence-bound
outcome records, deterministic calibration reports using
`tools/rate_stats.py` Wilson intervals and explicit n=0 handling, and 14
focused tests. Recorded and scored two real prospective read-only plan-only
gate checks on the committed reserve3 public tomont query under
`tools/cap.sh 512M`, audited committed receipts for historical ex-ante
predictions, and kept dashboard, marginal-cost, current-evidence and
receipt-lint checks green. No coverage, admission, reserve, soundness or
frozen-engine outcome is claimed or changed; proof exposure remains 0 lines.

## 2. Files added or modified

| path | role | bytes | sha256 |
|---|---|---:|---|
| `tools/engine_prediction.py` | deterministic prediction log, validation, scoring and calibration CLI | 60912 | `352846c6021baa3b4117d7e8fdb27f9b9aa7d4d11d4346b16e59aec7d7e69bb6` |
| `schemas/tekmerion.engine-prediction.v1.json` | JSON Schema 2020-12 schema for the append-only prediction log | 7667 | `3ccff2d99e36bb730267aca92bfd5449996ec9efb4386768b7730999cc5fb231` |
| `tests/test_engine_prediction.py` | validation, refusal, scoring, determinism, CLI and tamper regression tests | 35132 | `4f8cfa363c35660d091bc377315a8f65492a6f1808e9facc5eab0ba2cd38f044` |
| `research/axis-a/engine-predictions.json` | append-only hash-chained prediction/outcome log (4 records) | 4863 | `d63afe6fce2b5a4779c25d673da5ec43072f46d2617508477606f0784b61f4ae` |
| `research/axis-a/engine-prediction-calibration.json` | deterministic generated calibration report | 13266 | `1ac25e7a7f2ce671c217dab1f98cbd568ed7a155e352bd32cc4177c1a4fd5b70` |
| `research/axis-a/engine-prediction-calibration.md` | deterministic generated human-readable calibration report | 2956 | `c3fc27db1b37baaae5bd92a8b06ec038d52331ccc994912cae25628a900dd412` |
| `research/experiments/xcii762/plan-only-reserve3-tomont.txt` | verbatim output of the prospective plan-only gate check (evidence) | 665 | `7ff1935a60e8d711640cd69196a1059c6d4dbe2c5e9052e4804e2a0ede46d66b` |
| `research/experiments/xcii762/unknown-op-refusal.txt` | verbatim output of the prospective unknown-op refusal check (evidence) | 461 | `e1e54c05f5f658ced59f42c8386cdfddc922b148f847627926cce1fb0a851839` |
| `research/experiments/xcii762/memory-preflight.txt` | memory and disk preflight before the prospective checks | 358 | `c3a75ae825bf80f4b4174164239b1b063eb7b9dd0426f5d7220b7355c57f903f` |
| `research/experiments/xcii762/historical-prediction-audit.json` | audited historical ex-ante prediction search with exact source paths/lines | 5367 | `ed068f30b818284ad88874ef027955ea9f2c5f9b6d0e61505da90f373d35eaf2` |
| `research/decisions/0022-engine-result-prediction-and-calibration.md` | decision record for the prediction log and calibration policy | 6890 | `7540161f10e34b1000cba079cbd3fcbae50160b290cb25864a2dcf648ac28929` |
| `research/receipts/xcii762-engine-result-prediction-and-calibration.md` | this receipt | — | — |

No coverage/evidence ledger, reserve count/ledger, anchored/OTS file,
frozen-engine file, `TODO.md` or existing receipt was modified. The
orchestrator handles git staging, commit and push; the working-tree status is
quoted below.

## 3. Method and results

### 3.1 Prediction log, schema and refusals

`tools/engine_prediction.py` implements the schema
`tekmerion.engine-prediction-log.v1` with four commands: `predict`, `outcome`,
`validate` and `report` (alias `score`) with `--write`/`--check`. Canonical
JSON, SHA-256 and ISO-8601 UTC timestamps are validated without network or
third-party dependencies. Each record carries `prev_sha256` and
`record_sha256`, and the log root carries `record_count` and `head_sha256`;
editing, reordering, deleting or appending to a tampered log is refused.
Refusals include duplicate prediction ids, duplicate outcomes, outcome before
prediction in log order, prospective outcome timestamp not strictly after the
prediction, timestamp without timezone or non-UTC, malformed/out-of-range
probabilities, retrospective predictions without `backfill_source`,
prospective predictions with a `backfill_source`, missing/unreadable/absolute/
traversal/forbidden-proof-path evidence, evidence digest or byte mismatch,
forbidden proof-path fragments and secret-like material. Retrospective records
are labelled and excluded from primary calibration.

### 3.2 Scoring and calibration arithmetic

`build_report` scores only complete prediction/outcome pairs. Binomial rates
use `tools/rate_stats.py::wilson_interval`; n=0 returns the tool's explicit
undefined Wilson object (`defined=false`, `reason=no_trials`, null estimate and
bounds). Exact failing-step and goal match rates use the subset of scored
predictions with a non-null expected string. Probability calibration defines
the forecast probability as the probability that the normalised expected
outcome class is observed, computes Brier score and log loss with explicit
`1e-15` clipping, and emits five fixed reliability bins; when no probabilities
are present it reports `defined=false` and `reason=no_probabilistic_predictions`.

Scores derived from the generated calibration JSON (actual command output):

```text
$ python3 - <<'EOF'
import json
r=json.load(open('research/axis-a/engine-prediction-calibration.json'))
p=r['primary_prospective']; pc=p['probability_calibration']
print('COUNTS', json.dumps(r['counts'], sort_keys=True))
for k in ('outcome_accuracy','close_refusal_accuracy','exact_failing_step_match_rate','exact_goal_match_rate'):
    e=p[k]; w=e['wilson']
    print(k, f"k={e['k']} n={e['n']} defined={w['defined']} estimate={w['estimate']} low={w['low']} high={w['high']}")
print('probability', json.dumps({k:pc[k] for k in ('defined','n','count_correct','mean_probability','observed_frequency','brier','log_loss','log_loss_epsilon')}, sort_keys=True))
print('retrospective_excluded_n', r['retrospective_excluded']['summary']['n'])
EOF
COUNTS {"outcomes_total": 2, "predictions_total": 2, "prospective_predictions": 2, "prospective_with_probability": 2, "records": 4, "retrospective_predictions": 0, "scored_prospective": 2, "scored_retrospective": 0, "unscored_predictions": 0}
outcome_accuracy k=2 n=2 defined=True estimate=1.0 low=0.342380227507 high=1.0
close_refusal_accuracy k=2 n=2 defined=True estimate=1.0 low=0.342380227507 high=1.0
exact_failing_step_match_rate k=1 n=1 defined=True estimate=1.0 low=0.206549314377 high=1.0
exact_goal_match_rate k=1 n=1 defined=True estimate=1.0 low=0.206549314377 high=1.0
probability {"brier": 0.0005, "count_correct": 2, "defined": true, "log_loss": 0.020254772, "log_loss_epsilon": 1e-15, "mean_probability": 0.98, "n": 2, "observed_frequency": 1.0}
retrospective_excluded_n 0
```

### 3.3 Prospective experiment (read-only plan-only gate)

Memory preflight before the checks (`research/experiments/xcii762/memory-preflight.txt`):

```text
$ free -m
               total        used        free      shared  buff/cache   available
Mem:          128480      126000        1631          81        2141        2479
Swap:         128479      128474           5
$ df -h /mnt/1tb_kingston/Tekmerion
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  100G  93% /mnt/1tb_kingston
```

Available memory 2479 MB exceeds 3 × the 512 MiB cap (1536 MiB), so
`tools/cap.sh 512M` was used; both runs report `verdict=allow`. Predictions
were appended before either command ran: `xcii762-reserve3-tomont-plan-only`
created at `2026-12-19T03:10:50.769252Z` (expected close, goal
`PLAN_GATE_ALL_OK count=1`, probability 0.97, identity pins for commit
`9f82dfbc8702367cbd8c143c643fe30d716cb5fb`, emitter
`target/release/emit` sha256 `3c644e6b...` and
`research/sealed/frozen.json` sha256 `38d6a008...`), and
`xcii762-reserve3-tomont-unknown-op-refusal` created at
`2026-12-19T03:10:52.341918Z` (expected refuse, failing step
`no-preregistered-route-for-op: unknown`, probability 0.99). Outcomes were
bound to the captured evidence bytes at `2026-12-19T03:11:14Z`.

The plan-only command and verbatim output (saved as evidence):

```text
$ { tools/cap.sh --timeout 120 512M -- python3 tools/sealed_spend_gate.py --preregistration research/sealed/reserve3/preregistration.json; echo "command_rc=$?"; } > research/experiments/xcii762/plan-only-reserve3-tomont.txt 2>&1
cap.sh: preflight memory available_gb=2 requested_cap_kb=524288 required_available_kb=1572864 safety_factor=3 verdict=allow override=0
  ROUTE_SELECTION basis=conclusion class=forward-mont
  ROUTE_REASON reason=forward-mont limbs=6 last=201
  PLAN_ONLY arch=arm task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT op=tomont out=unwritten
PLAN_GATE OK task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arch=arm op=tomont expected_route=forward-mont observed_route=forward-mont rc=0 answer_written=no workdir_entries=0
PLAN_GATE_ALL_OK count=1
cap.sh: group=3065680 rc=0 sampled_group_peak_rss_kb=24844 max_process_vmhwm_kb=27096 elapsed_s=0.240
command_rc=0
```

The negative-control refusal command and verbatim output (saved as evidence):

```text
$ { tools/cap.sh --timeout 60 512M -- python3 tools/sealed_spend_gate.py --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op unknown --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o --query research/sealed/reserve3/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt; echo "command_rc=$?"; } > research/experiments/xcii762/unknown-op-refusal.txt 2>&1
cap.sh: preflight memory available_gb=2 requested_cap_kb=524288 required_available_kb=1572864 safety_factor=3 verdict=allow override=0
PLAN_GATE REFUSED task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arch=arm op=unknown reason=no-preregistered-route-for-op: unknown
PLAN_GATE REFUSED count=1 reason=no-preregistered-route-for-op: unknown
cap.sh: group=3065885 rc=1 sampled_group_peak_rss_kb=24096 max_process_vmhwm_kb=24848 elapsed_s=0.041
command_rc=1
```

Neither check reads a proof tree, writes an answer, changes reserve state or
starts a kernel capture; the first only runs the frozen emitter in its
non-writing plan mode inside the jail.

### 3.4 Audited historical search

`research/experiments/xcii762/historical-prediction-audit.json` records the
search over committed receipts/results. Genuine pre-registered ex-ante
predictions were found for the prior sealed pilot, recorded as one bundle with
two committed artifacts (not inserted into the prospective log, because they
have no per-prediction timestamped evidence binding and backfilling them would
be fabrication):

- `research/sealed/strata.json` lines 44, 45, 49, 55, 61, 67, 72, 82, 319,
  405, 480, 518, 1198, 1268, 1409, 1540, 1615, 1650, 2822
  (`preregistration_date` 2026-12-06; note says the `expected_outcome` values
  are pre-registered predictions for the pilot; 10 Residual and 2 Refuse
  targets, 0 Close) and `research/receipts/xcii227-strata.md` lines 4, 5, 92.
- `research/sealed/endpoint.json` lines 3, 4, 20, 21, 34, 40, 46, 52, 58, 64,
  70, 76, 82, 88, 94, 100 (`expected_proved: 0`, `expected_total: 12`, all
  per-target `expected_full: refused`) and
  `research/receipts/xcii250-pilot-endpoint.md` lines 3, 4, 6, 7, 32, 33, 84,
  85.
- Observed comparison: `research/receipts/xcii481-sealed-pilot.md` lines 91,
  92, 124, 178 report the sealed pilot observed 0 proved and 12 refused. This
  matches the 0/12 fully-proved headline; the per-target strata labels
  Residual/Refuse are not identical to the harness outcome class refused and
  were not retroactively rescored. Eight further grep hits (harness
  `expected_outcome=proved` result columns, development-capture predictions and
  synthetic/schoolbook expectations) are listed as excluded in the audit JSON.

## 4. Verification commands and actual outputs

Focused permanent tests:

```text
$ python3 -m pytest tests/test_engine_prediction.py -q
..............                                                                 [100%]
14 passed, 14 subtests passed in 0.38s
```

Prediction log validation and calibration report:

```text
$ python3 tools/engine_prediction.py validate --log research/axis-a/engine-predictions.json
engine_prediction: OK records=4 predictions=2 outcomes=2 head_sha256=09469f9ce91925521ac406f2819ce4ccfb1cab57ffde7f8ab84ca56d0c531879
$ python3 tools/engine_prediction.py report --log research/axis-a/engine-predictions.json --write
engine_prediction: wrote research/axis-a/engine-prediction-calibration.json (13266 bytes) and research/axis-a/engine-prediction-calibration.md (2956 bytes) prospective_scored=2 retrospective_scored=0 outcome_correct=2/2
$ python3 tools/engine_prediction.py report --log research/axis-a/engine-predictions.json --check
engine_prediction: OK prospective_scored=2 retrospective_scored=0 outcome_correct=2/2 json=research/axis-a/engine-prediction-calibration.json md=research/axis-a/engine-prediction-calibration.md
```

Repository checks:

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=62 measured_kernel_sessions=2748 measured_elapsed_s=105504.033 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/current_evidence.py --check
BASE_ROWS 279
EVENTS_APPLIED 165
REJECTIONS 0
ACCEPTED_TASKS 279
RESOLVED_IDENTITIES 279
MISSING 0
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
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

Blob-size check over all touched deliverable files (the receipt itself is
added after this check; its size is also below the limit):

```text
$ python3 - <<'EOF'
from pathlib import Path
paths = [...]
sizes = {p: Path(p).stat().st_size for p in paths}
limit = 8388608
print('paths', len(paths), 'max_bytes', max(sizes.values()), 'limit', limit, 'all_under_limit', all(v < limit for v in sizes.values()))
EOF
paths 11 max_bytes 60912 limit 8388608 all_under_limit True
```

Working-tree status at receipt capture time:

```text
$ git --no-optional-locks status --short
?? research/axis-a/engine-prediction-calibration.json
?? research/axis-a/engine-prediction-calibration.md
?? research/axis-a/engine-predictions.json
?? research/decisions/0022-engine-result-prediction-and-calibration.md
?? research/experiments/xcii762/
?? research/receipts/xcii762-engine-result-prediction-and-calibration.md
?? schemas/tekmerion.engine-prediction.v1.json
?? tests/test_engine_prediction.py
?? tools/engine_prediction.py
```

## 5. Limits and claims

- No coverage, admission, reserve, kernel, soundness or engine-freeze outcome
  is claimed or changed; official coverage remains 279/898 accepted and 619
  unsupported.
- The two scored prospective checks are read-only plan-only routing checks
  (n=2) under `tools/cap.sh 512M`; they are not sealed spends, not kernel
  captures and not evidence that any theorem closes. Small-sample calibration
  (2/2 outcome accuracy, Wilson 95% CI 0.342380..1.000000; Brier 0.000500;
  log loss 0.020255) is descriptive, not a statistical guarantee.
- Retrospective/backfilled predictions are excluded from primary calibration;
  the current log contains none. The historical sealed-pilot pre-registration
  is reported in the audit JSON only and was not backfilled into the log.
- No OTS-anchored file, reserve ledger, sealed manifest/freeze attestation,
  coverage/evidence ledger, `TODO.md` or frozen-engine binary was modified; no
  engine refreeze was performed.
- No repository `.bench` proof tree, `.bench/ml_files` or `.bench/toplevel-thms`
  path was read, listed, chmodded or written; the proof exposure log remains 0
  lines and `content_read` is false.
- The log hash chain detects unrecomputed edits and the timestamp/log-order
  rules refuse naive backfill; a deliberate author who recomputes the entire
  chain can still create a consistent false history unless the published log is
  anchored externally. No OTS anchor was added by this task.
