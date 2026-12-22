# XCII.708 — T11.112.9 compact-certificate plan and arithmetic boundary

This directory records the honest scaling evidence from XCII.695/XII.706, the
sparse per-limb compact-certificate prototype/interface for widths beyond 9
limbs, and the arithmetic-boundary audit.  It is a development record: no
coverage, synthesis, HOL Light kernel-proof or RSA memory claim is made.

## Files

- `prototype-report.txt` — deterministic structural report emitted by
  `examples/xcii708_compact_certificate.rs` (concrete synthetic moduli/steps at
  widths 4..9; structural certificate data at widths 10..16; refusal
  demonstrations).  This is a structural/prototype check, not a kernel proof and
  not a measured memory prediction.
- `experiment_xcii708_report` (`src/bin/experiment_xcii708_report.rs`) — deterministic
  native Rust report generator/checker. The retired Python prototype is recorded in
  `research/rust-port-deletions.json`.
- `report.json`, `report.md` — measured XCII.695 scaling table and rising local
  exponent, the XCII.706 preloaded-image wall-time-only record, explicitly
  hypothetical/unmeasured extrapolation ratios (no RSA memory claim), prototype
  counts and the native `arith_boundary` (`src/bin/arith_boundary.rs`) audit metrics.

## Reproduce

```sh
tools/cap_cargo.sh --timeout 900 6G -- cargo run --offline \
  --example xcii708_compact_certificate \
  > research/experiments/xcii708/prototype-report.txt

cargo run --offline --quiet --bin arith_boundary -- --check
cargo run --offline --quiet --bin experiment_xcii708_report -- --check
cargo test --offline --test t11_131_7h_experiments_batch3 xcii708_report
```

## Scope and limits

- The measured widths are 4..9 only, one closed run each; the fitted log-log
  slope is 2.828396 and the local exponent at 8→9 is 3.904718.
- The XCII.706 preloaded HOL Light image reduces helper-module load wall time
  (643.404 s → 47.366 s in the width-4 capture) and leaves the measured peak
  RSS essentially unchanged (40,236 → 40,068 kB).  It is not a proof-memory
  reduction.
- The compact-certificate module is a typed Rust prototype with unit tests and
  deterministic serialization/checking; it does not replay HOL Light kernel
  proofs and produces no RSA memory estimate.
