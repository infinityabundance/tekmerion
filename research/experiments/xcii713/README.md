# XCII.713 — obstruction-directed carry-bound discovery and canonical relational form (T11.113.5)

This directory holds the deterministic report for the concrete development-corpus
carry-bound instance and the canonical relational emission pre-flight prototype.

## Files

- `rust-demo.txt` — verbatim canonical output of the Rust test
  `deterministic_carry_bound_report_and_digest` in
  `tests/xcii713_carry_bound_canonical.rs`.  It binds the decoded fixture digests,
  the lifted `bignum_demont_dev_n4` borrow recurrence, the obstruction witness,
  the certified carry bound and its refusals, and the canonical transition /
  relation / emission fingerprints.
- `experiment_xcii713_report` (`src/bin/experiment_xcii713_report.rs`) — deterministic
  native Rust generator; validates the captured report digest and the input fixture
  digests and writes `report.json` and `report.md`. The retired Python prototype is
  recorded in `research/rust-port-deletions.json`.
- `report.json`, `report.md` — deterministic report and human view.
- `tests/xcii713_carry_bound_canonical.rs` — determinism, digest binding, input
  digest and tamper tests (native Rust).

## Concrete instance

The private development-corpus fixture
`tests/fixtures/xcii707/bignum_demont_dev_n4.dis` (decoded from
`research/dev-corpus/mont/bignum_demont_dev_n4.o`) yields six lifted
carry-consuming updates; the first is `sbcs x4, x4, x6`, whose exact recurrence is
`x4@0 + B*c2 = x4@1 + x6@2 + c1` with `B = 2^64`.  With the `sbcs` equation as
the only discovery fact, the missing relationship is the typed carry bound
`0 <= c2 <= 1` with explicit nonnegative complement witness
`r_borrow_complement = 1 - c2`.  The obstruction witness has support
`r_borrow_complement`, `e^T v = 1`, and the candidate has `r^T v = 1/2^64 != 0`.
`MachineSemantics` verifies the exact linear witness relation and records the
supplied nonnegativity witness in `VerificationEvidence::CertifiedCarryBound`.
A zero-effect bound (`dot=0`) is recorded `NotSelected`; a false zero-upper
bound is refused `FalseUnderFacts`; a bound without the nonnegativity witness is
refused `NeedsNonnegativityWitness`; a degenerate bound is refused
`InvalidCandidate`.

The canonical relational form is exercised on the decoded x86 dev-corpus load
slice (`tests/fixtures/xcii707/bignum_demont_x86_lg_n4.dis`) and on the lifted
ARM carry recurrences via `CanonicalRelationSet`, `CanonicalTransitionForm` and
`emit_preflight`.

## Reproduce

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/xcii713/sessions.jsonl \
  tools/cap_cargo.sh --timeout 1200 6G -- cargo test --offline \
  --test xcii713_carry_bound_canonical deterministic_carry_bound_report_and_digest -- --nocapture
cargo run --offline --quiet --bin experiment_xcii713_report -- --check
cargo test --offline --test xcii713_carry_bound_canonical
```

## Limits

The carry bound is a candidate discovery/verification instance on a decoded
private development-corpus slice; no coverage, synthesis, kernel-proof or
official-evaluator claim is made.  The nonnegativity witness is explicitly
supplied by the caller and is never inferred from syntax.  The canonical
relational pre-flight is a typed API; it is not yet wired into a production
emit route (see `research/receipts/xcii713-carry-bound-canonical-relational.md`
for the exact named blocker).
