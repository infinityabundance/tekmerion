# Engine result prediction calibration (T11.117.9)

Deterministic generated report from `tools/engine_prediction.py`.

- Source log: `research/axis-a/engine-predictions.json`
- Source log SHA-256: `d63afe6fce2b5a4779c25d673da5ec43072f46d2617508477606f0784b61f4ae`
- Source log head SHA-256: `09469f9ce91925521ac406f2819ce4ccfb1cab57ffde7f8ab84ca56d0c531879`
- Primary calibration excludes retrospective/backfilled predictions.

## Counts

| metric | count |
|---|---:|
| `records` | 4 |
| `predictions_total` | 2 |
| `outcomes_total` | 2 |
| `prospective_predictions` | 2 |
| `retrospective_predictions` | 0 |
| `scored_prospective` | 2 |
| `scored_retrospective` | 0 |
| `unscored_predictions` | 0 |
| `prospective_with_probability` | 2 |

## Primary calibration (prospective only)

- Outcome accuracy: 2/2 = 1.000000 (Wilson 95% CI 0.342380..1.000000)
- Close/refusal accuracy: 2/2 = 1.000000 (Wilson 95% CI 0.342380..1.000000)
- Exact failing-step match rate: 1/1 = 1.000000 (Wilson 95% CI 0.206549..1.000000)
- Exact goal match rate: 1/1 = 1.000000 (Wilson 95% CI 0.206549..1.000000)

### Probability calibration

- Definition: probability is the forecast probability that the actual outcome class equals the predicted expected_outcome class (aliases normalised: accepted->close, refused->refuse)
- n=2, mean_probability=0.980000, observed_frequency=1.000000
- Brier=0.000500, log_loss=0.020255 (clipped to epsilon=1e-15)

| bin | count | mean probability | empirical accuracy | gap |
|---|---:|---:|---:|---:|
| [0.0, 0.2) | 0 | null | null | null |
| [0.2, 0.4) | 0 | null | null | null |
| [0.4, 0.6) | 0 | null | null | null |
| [0.6, 0.8) | 0 | null | null | null |
| [0.8, 1.0] | 2 | 0.980000 | 1.000000 | 0.020000 |

## Retrospective/backfilled predictions (excluded from primary)

No scored retrospective predictions.

## Predictions

| prediction_id | mode | target | expected | actual | outcome match | step match | probability | scored |
|---|---|---|---|---|---|---|---:|---|
| `xcii762-reserve3-tomont-plan-only` | prospective | `research/sealed/reserve3/preregistration.json#arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | close | close | yes | - | 0.97 | yes |
| `xcii762-reserve3-tomont-unknown-op-refusal` | prospective | `research/sealed/reserve3/preregistration.json#arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | refuse | refuse | yes | yes | 0.99 | yes |

## Notes and limits

- Official coverage/admission/reserve/soundness outcomes are not claimed or changed.
- Primary calibration covers only prospective predictions scored against bound evidence.
- Retrospective/backfilled predictions are labelled and excluded from primary calibration.
- Wilson intervals come from tools/rate_stats.py; n=0 is undefined (no_trials).
- Brier/log loss/reliability bins are computed only when scored prospective predictions carry probabilities; log loss clips to [epsilon, 1-epsilon].
- Small samples are not a statistical guarantee.
