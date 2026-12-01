# XCII.1 hardening — re-executed D1 proof, tightened route contract, generic op token

- **Date:** 2026-12-01
- **Branch:** `staging`
- **HEAD at start:** `9328d07`
- **Scope:** respond to the review of `c14c884`/`d0e6f99`: re-execute the recorded D1 proof,
  close the "missing log can still pass" hole in the route contract, and remove the name-keyed
  operation whitelist in `stmt_check.sh`.

## 1. D1 proof re-executed from the current tree

The prior D1 acceptance was a recorded run. It is now re-executed on the current tree (which carries
the D1–D4 route table):

```
mv .bench/dropin/arm/curve25519/bignum_double_p25519.correct /tmp/…prior
make -j1 -B HOLDIR=… curve25519/bignum_double_p25519.correct   # under cap.sh --timeout 1800 12G
```

Fresh output:

```
TEKMERION_RESIDUE_CLOSE fired=1 kind=add limbs=4 radix_bits=256
STATEMENT_OK task=arm.bignum_double_p25519 aconv=1 hyps=0 axioms=3
STATEMENT_CHECK_COMPLETE task=arm.bignum_double_p25519
```

| artifact | size | sha256 |
|---|---|---|
| `.bench/dropin/arm/curve25519/bignum_double_p25519.correct` (re-run) | 799,319 B | `f5a6c2e285926d1611e8a24266d4b552b1bee7f09463f644fc1c323ca14dc95f` |
| same file, prior recorded run (for reference) | 799,335 B | `b148f4d64df08b184140d5770f4df6385bc53ceafd60e9d501d979a7b866ca82` |

The two outputs differ only in timing lines (`Running time`, unixtime); the kernel-checked theorem and
the `STATEMENT_OK` line are identical. Cap peak ≈ 2.11 GB, no cap fired.

**Scope.** This is a phase-B rebuild of the recorded `.ml`, not a full clean-checkout clone + HOL rebuild.
The phase-A *emission* was separately re-run byte-identically earlier (`c1585fa8…`). A clean-checkout
reproduction and an official-evaluator rerun remain the honest open items.

## 2. Route contract no longer passes on a subset

`tests/ix89/structure_routing_contract.sh` previously did `[ -r "$log" ] || continue` for a missing
log, so one present log could yield `ROUTE_CONTRACT_OK` while others were absent. Fixed:

- a **missing** log is now `NO_ROUTE_RECORD … (missing)` and a failure;
- a log with neither `ROUTE ` nor `REFUSED by structure` is a failure;
- new `--require-count N` pins the number of registered tasks.

Demonstrated on the six-doubling set:

```
# all six logs present, --require-count 6
ROUTE_CONTRACT_OK                                   (rc=0)
# one log removed, --require-count 6
NO_ROUTE_RECORD task=arm.bignum_double_p521.BIGNUM_DOUBLE_P521_CORRECT log=… (missing)
ROUTE_CONTRACT_FAIL                                 (rc=1)
```

## 3. `stmt_check.sh` admits any operation token (no name whitelist)

The `add|sub|neg|double` whitelists at the dispatcher and the `verdict` spec map are gone. `<op>` is
any lowercase token naming a `bignum_<op>_<family>` routine; an invalid token fails at the downstream
provenance/structure checks, so a new operation needs no edit here.

```
TEKMERION_IX89_FAMILY=p256 tests/ix89/stmt_check.sh validate double
STATEMENT_CACHE_VALID task=arm.bignum_double_p256 …          (rc=0)
TEKMERION_IX89_FAMILY=p256 tests/ix89/stmt_check.sh validate bogus
STATEMENT_CACHE_REJECT task=arm.bignum_bogus_p256 reason=cache-missing … (rc=91)
TEKMERION_IX89_FAMILY=p521 tests/ix89/stmt_check.sh provenance double
UPSTREAM_COMMIT 5e0fc782…
SOURCE_DIGEST ffe94d9b…  THEORY_DIGEST ae8d1969…  OBJECT_DIGEST 30de622b…   (rc=0)
```

## 4. The remaining name-keyed boundary, recorded rather than hidden

The **emitter** still invokes the shape classifier only for `op == "double"` (`src/tools/emit.rs`).
This is deliberate and transitional, not an oversight:

- the classifier's carry-chain detection looks for **self-addressed** `ADDS d, a, a` (doubling) before
  the first selector; a generic add (`ADDS d, a, b`, operands distinct) has no such chain and would
  classify `Unknown`, so routing add/sub/neg through it today would refuse the 36 accepted tasks;
- add/sub/neg therefore keep their tested emitters; only doubling (D1–D4) goes through the classifier.

Removing this boundary requires the classifier to model distinct-operand additive chains as well — a
separate mechanism. It is recorded here so the claim "dispatch is by structure" is read precisely:
for the doubling family, routing is by shape; for the original add/sub/neg surface, routing is the
pre-existing per-operation emitter.

## 5. Validation

`cargo test --offline --lib` → 186 passed; `cargo test --offline --test structure_dispatch` → 8 passed
(no Rust change in this step). The contract and `stmt_check.sh` changes were exercised by the runs above.

## 6. Not done here (named, not implied)

- Human-double task-only cost via the matched-session harness: `tests/ix89/matched_session.sh` admits
  only `add|sub|neg`; extending it to doubling is a separate change. Deferred per the review's own
  priority (coverage before economy).
- Complete official-evaluator rerun (36 regression + 6 new).
- x86 doubling.

## 7. Semantics unification (append 2026-12-01)

`x86_semantics` is now the single canonical table. `adc r,r` = 2r + CF is **not** carry
materialisation (only `sbb r,r` = −CF is); `adcx` likewise; `bt`/`btr`/`btc`/`bts` are CF writers.
`x86_doubling_semantics` and `accumulate_set_doubling_x86` are removed; `build_x86` uses one table
for every postcondition. The wrong "ADC r,r copies CF" comment is corrected to "ADC r,r is r + r + CF".

Regression (old table vs unified, emitted accumulate sets, `cargo test` 192 pass):

- 8 of the 9 accepted x86 add/sub/neg are byte-identical: add_p25519, add_p256k1, sub_p25519,
  sub_p256k1, sub_sm2, neg_p25519, neg_p256k1, neg_sm2.
- `add_sm2` changes: old `[3,5,7,9,11,13,…]` → new `[3,5,7,9,10,11,13,…]`. The `adc r,r` at step 10
  was wrongly excluded as carry materialisation; it is a true 2r+CF relation. With the corrected
table `add_sm2` re-closes — `val BIGNUM_ADD_SM2_CORRECT` (build rc=0).
- All six x86 doubles: accumulate identical, so the six doubling proofs are unchanged.

So the merge is byte-identical except for the one genuine semantic correction, which was re-proved.
