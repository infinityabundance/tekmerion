# Engine result prediction calibration (T11.117.9)

Deterministic generated report from `tools/engine_prediction.py`.

- Source log: `log.json`
- Source log SHA-256: `c832643f88a72a7f89e0a135e526b2937ea6cae92f52439b8ba649dc360c878c`
- Source log head SHA-256: `6765df92abe9e2e25d00c71267a397b4168bbee00e1e95dbd86ddf8e8234a265`
- Primary calibration excludes retrospective/backfilled predictions.

## Counts

| metric | count |
|---|---:|
| `records` | 7 |
| `predictions_total` | 4 |
| `outcomes_total` | 3 |
| `prospective_predictions` | 3 |
| `retrospective_predictions` | 1 |
| `scored_prospective` | 2 |
| `scored_retrospective` | 1 |
| `unscored_predictions` | 1 |
| `prospective_with_probability` | 2 |

## Primary calibration (prospective only)

- Outcome accuracy: 1/2 = 0.500000 (Wilson 95% CI 0.094531..0.905469)
- Close/refusal accuracy: 1/2 = 0.500000 (Wilson 95% CI 0.094531..0.905469)
- Exact failing-step match rate: 1/1 = 1.000000 (Wilson 95% CI 0.206549..1.000000)
- Exact goal match rate: 1/1 = 1.000000 (Wilson 95% CI 0.206549..1.000000)

### Probability calibration

- Definition: probability is the forecast probability that the actual outcome class equals the predicted expected_outcome class (aliases normalised: accepted->close, refused->refuse)
- n=2, mean_probability=0.550000, observed_frequency=0.500000
- Brier=0.025000, log_loss=0.164252 (clipped to epsilon=1e-15)

| bin | count | mean probability | empirical accuracy | gap |
|---|---:|---:|---:|---:|
| [0.0, 0.2) | 0 | null | null | null |
| [0.2, 0.4) | 1 | 0.200000 | 0.000000 | -0.200000 |
| [0.4, 0.6) | 0 | null | null | null |
| [0.6, 0.8) | 0 | null | null | null |
| [0.8, 1.0] | 1 | 0.900000 | 1.000000 | 0.100000 |

## Retrospective/backfilled predictions (excluded from primary)

- n=1
- Outcome accuracy: 0/1 = 0.000000 (Wilson 95% CI 0.000000..0.793451)
- Close/refusal accuracy: 0/1 = 0.000000 (Wilson 95% CI 0.000000..0.793451)
- Exact failing-step match rate: undefined (n=0, reason=no_trials)
- Exact goal match rate: undefined (n=0, reason=no_trials)

## Predictions

| prediction_id | mode | target | expected | actual | outcome match | step match | probability | scored |
|---|---|---|---|---|---|---|---:|---|
| `p1` | prospective | `exp-test` | close | close | yes | - | 0.9 | yes |
| `p2` | prospective | `exp-test` | refused | close | no | yes | 0.2 | yes |
| `p3` | prospective | `exp-test` | close | - | - | - | 0.6 | no |
| `p4` | retrospective | `exp-test` | refuse | close | no | - | 0.4 | yes |

## Notes and limits

- Official coverage/admission/reserve/soundness outcomes are not claimed or changed.
- Primary calibration covers only prospective predictions scored against bound evidence.
- Retrospective/backfilled predictions are labelled and excluded from primary calibration.
- Wilson intervals come from tools/rate_stats.py; n=0 is undefined (no_trials).
- Brier/log loss/reliability bins are computed only when scored prospective predictions carry probabilities; log loss clips to [epsilon, 1-epsilon].
- Small samples are not a statistical guarantee.
