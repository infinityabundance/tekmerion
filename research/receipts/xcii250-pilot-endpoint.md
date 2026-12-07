# XCII.250 — the sealed pilot's primary endpoint, pre-registered

**Pre-registered: 2026-12-06, before any sealed run. This is a pre-registration,
not a result. No sealed run has been executed.**

The difficulty strata (`research/sealed/STRATA.md`, `strata.json`) predict
`S1 = 0, S2 = 3, S3 = 7, S4 = 2` and **zero `Close` outcomes**. The reviewer
(T11.44.5 / T11.45 stop) observed that if every target returns `Refused` or
`Residual`, a 0/12 pilot cannot distinguish a working engine from a broken one.
This receipt records the response: a primary endpoint that can show success
**short of closure**, fixed before the run and measured against a no-engine
baseline at equal budget.

The **target set is unchanged.** No file in `research/sealed/` was edited except
the new `endpoint.json`; `targets.json`, `strata.json`, `frozen.json` and
`queries.json` are untouched, and the manifest digest still is
`4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`.

## What was pre-registered

`research/sealed/endpoint.json`, schema `tekmerion.sealed.endpoint/1`:

- `pre_registration: true`, `preregistration_date: "2026-12-06"`.
- `manifest_path` / `manifest_sha256` copied verbatim from `strata.json`.
- **Primary endpoint** — `metric: "strict_certified_invariant_count"`,
  `unit: "per_target"`. It counts, per target, the invariant subproofs that pass
  under the strict flags `TEKMERION_STRICT_P3`, `TEKMERION_STRICT_ACC` and
  `TEKMERION_STRICT_ZT` with a positive control that FIRES
  (`TacticFailed` / `Failure("NO_TAC")`), summed over the 12 targets.
- **Success criterion:** *at least one target yields a strictly certified
  invariant that its baseline arm does not.*
- **Secondary endpoint** — `metric: "full_target_proved"`, `expected_proved: 0`,
  `expected_total: 12` (the STRATA prediction).
- `stratum_counts: { S1: 0, S2: 3, S3: 7, S4: 2 }`, equal to `strata.json`.
- `per_target`: 12 entries in `targets.json` order, each with the stratum from
  `strata.json`, `expected_primary ∈ {observe, baseline-refuses}`, and
  `expected_full: "refused"`.

`PROTOCOL.md` gained §5a ("Primary endpoint (pre-registered 2026-12-06)") and one
sentence in §6 requiring a pilot result to report the primary endpoint alongside
the `proved` / `refused` / `crashed` outcome. Existing text was not deleted or
reworded.

## The endpoint and the success criterion

A 0/12 result is the pre-registered baseline, so it carries no information about
whether the mechanism ran. The primary endpoint makes the pilot informative
below closure: an invariant subproof the kernel accepts under the strict flags,
and that the no-engine baseline does not certify, is evidence the engine worked
even when no target closes. If no target clears that bar, the pilot has found no
evidence the mechanism works and must say so; the target set is not changed to
manufacture a success.

## Honest baseline scope note

The baseline arm sets `TEKMERION_DSFB_BASELINE` and runs at the primary budget
(`budget_equals_primary: true`). That flag currently gates **only the shift
discovery path** (`src/tools/emit.rs`, around line 10611 — the sole place the
flag is read). Where a target invokes no discovery path, the baseline arm is the
same capture with the certificate withheld. Its primary count must be reported
per target and must not be fabricated as a discovery-path zero. This limitation
is recorded in `endpoint.json` and in `PROTOCOL.md` §5a rather than papered over.

## Strata the endpoint is anchored to

From `research/sealed/strata.json` (per-target `stratum`):

| task | stratum | expected_primary |
|---|---|---|
| `arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT` | S3 | observe |
| `arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT` | S2 | observe |
| `arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT` | S2 | observe |
| `arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT` | S4 | baseline-refuses |
| `arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT` | S3 | observe |
| `arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT` | S2 | observe |
| `x86.bignum_cdiv.BIGNUM_CDIV_CORRECT` | S3 | observe |
| `x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT` | S3 | observe |
| `x86.bignum_cmod.BIGNUM_CMOD_CORRECT` | S3 | observe |
| `x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT` | S3 | observe |
| `x86.bignum_modexp.BIGNUM_MODEXP_CORRECT` | S4 | baseline-refuses |
| `x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT` | S3 | observe |

`expected_primary` is derived from the strata prediction, not invented per
target: S2/S3 are predicted `Residual`, so a strictly certified invariant can be
observed; S4 is predicted `Refuse`, so the baseline arm refuses before
obligations exist.

## Guard test

`tests/xcii250_pilot_endpoint.rs` pins the document against the frozen manifest
and the strata using the crate's own JSON reader (`tekmerion::tools::json`). It
asserts the schema, `pre_registration == true`, the manifest digest matches
`strata.json`; that `stratum_counts` equals both the per-target labels recomputed
from `strata.json` and the hardcoded `{S1:0, S2:3, S3:7, S4:2}`; that
`per_target` is exactly the 12 frozen task ids (no duplicate, no extra, order
preserved) with strata matching `strata.json`; the primary metric and the
`TEKMERION_DSFB_BASELINE` baseline with `budget_equals_primary == true`; and the
secondary `0 / 12` prediction.

## Acceptance — actual command output

### 1. New guard test

```
tools/cap.sh 12G -- cargo test --offline --test xcii250_pilot_endpoint
```

```
running 4 tests
test the_primary_endpoint_and_baseline_arm_are_fixed ... ok
test stratum_counts_match_strata_and_the_hardcoded_prediction ... ok
test the_endpoint_is_pre_registered_and_bound_to_the_frozen_manifest ... ok
test per_target_covers_exactly_the_frozen_targets_with_matching_strata ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1350971 rc=0 sampled_group_peak_rss_kb=27292 max_process_vmhwm_kb=103764
```

### 2. Existing sealed guard tests

```
tools/cap.sh 12G -- cargo test --offline --test xcii227_strata --test xcii228_sealed_freeze --test xcii218_sealed_targets
```

```
     Running tests/xcii218_sealed_targets.rs (target/debug/deps/xcii218_sealed_targets-2d7ad3fc6605e65a)

running 5 tests
test the_selected_ops_are_outside_the_touched_set ... ok
test the_manifest_parses_and_has_twelve_targets ... ok
test every_hashed_object_exists_and_rehashes ... ok
test no_sealed_target_is_in_the_253 ... ok
test the_script_is_deterministic ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.29s

     Running tests/xcii227_strata.rs (target/debug/deps/xcii227_strata-5d8811f254724773)

running 5 tests
test the_attestation_is_present ... ok
test no_target_is_expected_to_close_unconditionally_without_a_rationale ... ok
test the_manifest_hash_matches ... ok
test every_frozen_target_has_a_stratum ... ok
test the_classification_is_deterministic ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s

     Running tests/xcii228_sealed_freeze.rs (target/debug/deps/xcii228_sealed_freeze-b212c1d58fbb1557)

running 4 tests
test queries_are_never_taken_from_the_proof ... ok
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s

cap.sh: group=1351089 rc=0 sampled_group_peak_rss_kb=115436 max_process_vmhwm_kb=85240
```

### 3. Full suite

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
```

The run exited with `rc=0`; every reported test binary and the doc-tests ended
`0 failed`, including the tail:

```
     Running tests/xcii250_pilot_endpoint.rs (target/debug/deps/xcii250_pilot_endpoint-e1a4536c2ff92776)

running 4 tests
test the_primary_endpoint_and_baseline_arm_are_fixed ... ok
test stratum_counts_match_strata_and_the_hardcoded_prediction ... ok
test the_endpoint_is_pre_registered_and_bound_to_the_frozen_manifest ... ok
test per_target_covers_exactly_the_frozen_targets_with_matching_strata ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests tekmerion

running 9 tests
test src/tools/holes.rs - tools::holes::Search (line 1022) ... ignored
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2987) - compile ... ok
test src/tools/dropin.rs - tools::dropin::IdentityBoundComparison (line 2977) - compile fail ... ok
test src/tools/arith_derive/lift.rs - tools::arith_derive::lift::ZeroCarryWitness (line 281) - compile fail ... ok
test src/tools/arith_derive/lift.rs - tools::arith_derive::lift::InitialCarry (line 448) - compile fail ... ok
test src/tools/dropin.rs - tools::dropin::DiagnosticComparison (line 2914) - compile fail ... ok
test src/tools/arith_derive/sum.rs - tools::arith_derive::sum::DischargedObligation (line 1856) - compile fail ... ok
test src/tools/arith_derive/sum.rs - tools::arith_derive::Evidence (line 1704) - compile fail ... ok
test src/tools/verdict.rs - tools::verdict (line 18) - compile fail ... ok

test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.03s

cap.sh: group=1351255 rc=0 sampled_group_peak_rss_kb=425784 max_process_vmhwm_kb=410104
```

### 4. Clippy

```
tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
```

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.06s
cap.sh: group=1355234 rc=0 sampled_group_peak_rss_kb=48680 max_process_vmhwm_kb=27684
```

### 5. Tree state

```
$ git --no-optional-locks status --short
 M research/experiments/ablation-aligned.md
 M tekmerion-discovery-001/PROTOCOL.md
?? research/receipts/xcii250-pilot-endpoint.md
?? research/sealed/endpoint.json
?? tests/xcii250_pilot_endpoint.rs

$ git --no-pager diff --stat
 research/experiments/ablation-aligned.md | 21 +++++++++++++++++++++
 tekmerion-discovery-001/PROTOCOL.md      | 36 ++++++++++++++++++++++++++++++++++++
 2 files changed, 57 insertions(+)
```

`research/experiments/ablation-aligned.md` was already modified before this task
and is not part of this change. Nothing was committed or pushed.
