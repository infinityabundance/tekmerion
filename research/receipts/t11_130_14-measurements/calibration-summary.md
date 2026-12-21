# T11.130.14 held-out calibration summary

Derived only from the two raw `tekmerion stats --json` outputs in this
directory; no value was retyped from another document.

## Commands

```text
cp research/receipts/t11_134_11-measurements/fixture-profiles-committed-evidence.json /tmp/tekmerion-t11-130-14-cal-fixture/profiles.json
target/debug/tekmerion stats --state-dir /tmp/tekmerion-t11-130-14-cal-fixture --json > heldout-calibration-committed-evidence.json

cp research/receipts/t11_134_11-measurements/real-run-profiles.json /tmp/tekmerion-t11-130-14-cal-real/profiles.json
target/debug/tekmerion stats --state-dir /tmp/tekmerion-t11-130-14-cal-real --json > heldout-calibration-real-runs.json
```

## 1. Committed-evidence fixture (`heldout-calibration-committed-evidence.json`)

- Schema: `tekmerion.stats/1`, calibration schema `tekmerion.calibration-eval/1`.
- total / train / holdout samples: 14 / 10 / 4.
- holdout outcomes: success 1, failure 1, interrupted 1, resource_exhausted 1.
- deterministic split: `wall_clock_used=false`, `randomness_used=false`,
  every-third holdout (`index % 3 == 2`, plus the last sample of a two-sample profile).
- duration: evaluated 4, MAE 124.0477 ms, mean abs relative error 1.915,
  interval evaluated 4, interval coverage 0.25.
  - success: MAE 0.064 ms, coverage 1.
  - failure: MAE 3.771 ms, coverage 0.
  - interrupted: MAE 346.18 ms, coverage 0.
  - resource_exhausted: MAE 146.176 ms, coverage 0.
- peak memory: evaluated 4, MAE 2551808 bytes, mean abs relative error 0.3861,
  interval coverage 0.5.
  - success: MAE 864256 bytes, coverage 1.
  - failure: MAE 1253376 bytes, coverage 1.
  - interrupted: MAE 4100096 bytes, coverage 0.
  - resource_exhausted: MAE 3989504 bytes, coverage 0.
- resource exhaustion: evaluated 4, actual resource_exhausted 1, Brier score 0.21,
  mean predicted probability 0.4 per outcome.
  - success / failure / interrupted: Brier 0.16.
  - resource_exhausted: Brier 0.36.
- limitation: `held-out sample count is 4 (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty`.

## 2. Real CLI runs (`heldout-calibration-real-runs.json`)

- Schema: `tekmerion.stats/1`, calibration schema `tekmerion.calibration-eval/1`.
- total / train / holdout samples: 9 / 6 / 3.
- holdout outcomes: success 1, failure 0, interrupted 1, resource_exhausted 1.
- duration: evaluated 3, MAE 134.1557 ms, mean abs relative error 0.894,
  interval evaluated 3, interval coverage 0.
  - success: MAE 3.381 ms, coverage 0.
  - interrupted: MAE 349.538 ms, coverage 0.
  - resource_exhausted: MAE 49.548 ms, coverage 0.
- peak memory: evaluated 3, MAE 118784 bytes, mean abs relative error 0.0036,
  interval coverage 0.3333.
  - success: MAE 172032 bytes, coverage 0.
  - interrupted: MAE 159744 bytes, coverage 0.
  - resource_exhausted: MAE 24576 bytes, coverage 1.
- resource exhaustion: evaluated 3, actual resource_exhausted 1, Brier score 0.25.
  - success / interrupted: Brier 0.0278, mean predicted probability 0.1667.
  - resource_exhausted: Brier 0.6944, mean predicted probability 0.1667.
- limitation: `held-out sample count is 3 (<10); metrics are measured on a small deterministic holdout and are not a claim of calibrated certainty`.

Both holdouts are small and deterministic; they demonstrate that the
calibration path accounts for interrupted and resource-exhausted outcomes
without claiming calibrated certainty.
