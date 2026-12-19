# 0022 — Engine result prediction log and calibration reporting (T11.117.9)

- **Status:** Accepted (measurement/calibration protocol and fail-closed
  prediction log; no coverage, reserve, admission, kernel, soundness or
  frozen-engine outcome is claimed or changed)
- **Date:** 2026-12-19
- **Author:** Riaan de Beer `<rdebeer.infinityabundance@gmail.com>` (decision
  drafted with agent assistance on 2026-12-19; no session identifier or model
  name is recorded in the repository for that drafting session)
- **Decision record:** `research/decisions/0022-engine-result-prediction-and-calibration.md`
- **Related artifacts:**
  `schemas/tekmerion.engine-prediction.v1.json`,
  `tools/engine_prediction.py`,
  `tests/test_engine_prediction.py`,
  `research/axis-a/engine-predictions.json`,
  `research/axis-a/engine-prediction-calibration.json`,
  `research/axis-a/engine-prediction-calibration.md`,
  `research/experiments/xcii762/historical-prediction-audit.json`,
  `research/receipts/xcii762-engine-result-prediction-and-calibration.md`
- **Related decisions:** `research/decisions/0018-confidence-intervals-and-sequential-stopping-rule.md`,
  `research/decisions/0019-kernel-attempt-budget-and-information-logging.md`,
  `research/decisions/0020-coverage-frontier-levels-2-4-and-noninterference.md`

## Context

Before a sealed or held-out run, an honest measure of coverage understanding is
a timestamped forecast of the expected result: close or a specific failing
step/goal.  Without a prior prediction there is no way to distinguish genuine
understanding of coverage from post-hoc interpretation of whatever the run
printed.  Historical receipts contain a pre-registered sealed-pilot strata
prediction bundle (XCII.227/XCII.250), but there was no append-only prediction
log, evidence-bound outcome records, or calibration report over time.

## Decision

1. **Every sealed or held-out run is preceded by a timestamped prediction record.**
   The prediction log is `research/axis-a/engine-predictions.json`, schema
   `tekmerion.engine-prediction-log.v1`, validated by
   `tools/engine_prediction.py` against
   `schemas/tekmerion.engine-prediction.v1.json`.  A prediction records a unique
   `prediction_id`, public-safe `target` and `scope`, an ISO-8601 UTC timestamp
   with an explicit timezone, `mode` (`prospective` or `retrospective`),
   structured `expected_outcome`
   (`accepted|refused|exhausted|false-with-counterexample|close|refuse|capped`),
   the derived boolean `expected_close`, optional `expected_failing_step` and
   `expected_goal`, an optional calibrated `probability` in `[0, 1]`, a
   rationale, author/model provenance, and optional engine/image/freeze
   identity pins (path + SHA-256).  Naive or non-UTC timestamps, malformed
   probabilities, duplicate prediction ids, forbidden proof-path fragments and
   secret-like material are refused.

2. **The log is append-only and hash-chained.**
   Each record carries `prev_sha256` (the previous record's digest, or null for
   the first) and `record_sha256` (SHA-256 of the canonical JSON of the record
   without `record_sha256`).  The log root carries `record_count` and
   `head_sha256`.  Mutating, reordering or deleting a record, rewriting a
   timestamp, or appending to a tampered log is refused by `validate` and by
   every append command.  `tools/engine_prediction.py` only appends; it never
   edits an existing record.

3. **Outcomes bind actual results to committed evidence bytes.**
   An outcome record (`kind: outcome`) links a prior `prediction_id` to the
   actual outcome class, actual failing step/goal, an ISO-8601 UTC observation
   timestamp, and the repository-relative evidence path with its SHA-256 and
   byte count.  Evidence is re-read and re-hashed on every validation; missing,
   unreadable, escaping, forbidden-path or digest/byte-mismatched evidence is
   refused.  An outcome must follow its prediction in the log and cannot be
   duplicated.  A prospective outcome timestamp must be strictly after the
   prediction timestamp.  Retrospective/backfilled predictions must be labelled
   `retrospective` with a non-empty `backfill_source` and are excluded from
   primary calibration; relabelling or moving a timestamp after the fact is
   refused.

4. **Calibration is reported deterministically and honestly.**
   `tools/engine_prediction.py report --write` (alias `score --write`) writes
   `research/axis-a/engine-prediction-calibration.json` and `.md`;
   `--check` recomputes and requires byte-identical output.  Primary metrics
   cover only scored prospective predictions and report: exact normalised
   outcome-class accuracy, close/refusal accuracy with confusion counts, exact
   failing-step match rate, exact goal match rate, and probability calibration
   (Brier score, log loss with explicit `1e-15` clipping, and fixed reliability
   bins) only when probabilities are present.  Every binomial rate carries a
   95% Wilson score interval from `tools/rate_stats.py`; `n = 0` is explicitly
   undefined (`defined: false`, `reason: "no_trials"`, null estimate/bounds).
   Retrospective predictions are reported separately and labelled excluded.

5. **Historical predictions are audited, never fabricated.**
   `research/experiments/xcii762/historical-prediction-audit.json` records the
   audited search over committed receipts/results.  It finds one genuine
   pre-registered ex-ante bundle for the prior sealed pilot
   (`research/sealed/strata.json`, `research/sealed/endpoint.json`,
   XCII.227/XCII.250) and compares it only descriptively with the observed
   pilot result in XCII.481.  It is not inserted into the prospective log
   because that would be a backfilled entry without a per-prediction
   timestamp/evidence binding.  Harness `expected_outcome` result columns and
   development-capture forecasts are explicitly excluded from the count.

## Limits

- A prediction log measures forecasting accuracy; it is not a coverage,
  admission, reserve, kernel or soundness claim.  Official coverage remains
  279/898 accepted and 619 unsupported.
- Calibration on a small sample is descriptive, not a statistical guarantee;
  Wilson intervals describe binomial sampling uncertainty under the stated
  model and do not make a deterministic sequence representative.
- The first scored prospective experiment is a read-only plan-only routing
  gate check under `tools/cap.sh 512M` (`n=2`), not a sealed spend and not a
  kernel capture; no reserve state, anchored/OTS file or frozen-engine binary
  is changed and no refreeze is performed.
- A deliberate attacker who recomputes the entire hash chain can still author a
  consistent false-history log; the chain detects unrecomputed edits and the
  timestamp/log-order rules refuse naive backfill, while trust in a published
  log rests on its commit/OTS history.  No OTS anchor is added by this task.
