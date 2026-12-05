# XCII.120 — certificate correctness: signedness, ancestry, obligations, repeated contributions

Scope: four correctness defects in `src/tools/arith_derive.rs` (T11.22.2, T11.22.4,
T11.22.8, T11.22.10). No proof construction, no HOL rebuild, no network. Branch
`staging`, base commit `24a17ce`.

## Resources

`free -g` before any run:

```
               total        used        free      shared  buff/cache   available
Mem:             125          63           5           1          55          62
Swap:            125           0         125
```

Cap = min(12 GiB, 62/3 = 20.6 GiB) = **12 GiB**. Every build/test/clippy invocation below
ran through `tools/cap.sh 12G --`. The wrapper's own tail lines are quoted where relevant
(e.g. `cap.sh: group=1385041 rc=0 ...`, `cap.sh: group=1400595 rc=0 ...`). One build at a
time; no proof ran.

## Fail → pass evidence

A transient `tests/xcii120_probe.rs` used only API present on both the pre-fix tree and
the fixed tree, so the same four assertions could be run against each. It was removed
before the commit. Baseline (stashed fixes) failed all four; the fixed tree passes all
four.

### Baseline (`git stash` of the two source files), verbatim panics

```
---- probe_persistent_contribution_accumulates stdout ----
a persistent contribution must accumulate, not be refused: InteriorNotCancelled { quantity: Value(Name("p")) }

---- probe_signed_and_unsigned_do_not_unify stdout ----
assertion `left != right` failed: the signed and unsigned high words unified
  left: ProductTerm { left: "x11@0", right: "x12@0" }
 right: ProductTerm { left: "x11@0", right: "x12@0" }

---- probe_bound_condition_now_bites stdout ----
the boundedness side condition must not be a no-op

---- probe_three_equation_ancestry_is_kept stdout ----
assertion `left == right` failed: the certificate lost its ancestry (only the last pair survived)
  left: 2
 right: 3

test result: FAILED. 0 passed; 4 failed; 0 ignored
```

### Fixed tree

```
test probe_signed_and_unsigned_do_not_unify ... ok
test probe_persistent_contribution_accumulates ... ok
test probe_bound_condition_now_bites ... ok
test probe_three_equation_ancestry_is_kept ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The committed tests that encode the required cases all pass on the fixed tree:

```
test umulh_and_smulh_are_not_the_same_semantics ... ok
test the_signed_high_word_of_minus_one_times_one_differs_from_unsigned ... ok
test the_product_certificate_records_its_semantics ... ok
test a_three_equation_chain_checks_against_the_original_equations ... ok
test a_tampered_intermediate_premise_is_refused ... ok
test bound_conditions_are_pending_not_discharged ... ok
test a_certificate_with_pending_obligations_is_not_fully_checked ... ok
test a_discharged_bound_condition_clears_the_obligation ... ok
test a_persistent_contribution_accumulates_instead_of_refusing ... ok
test an_interior_accumulator_state_still_telescopes ... ok
```

## T11.22.2 — signed vs unsigned products

`ProductSemantics { Unsigned { width }, Signed { width } }` is added and is part of the
`ProductTerm` identity (and stored on `ProductChannels`). The pair's signedness is fixed
by its high word: `umulh`/`mul`/`mulx` are unsigned, `smulh` and one-operand x86 `imul`
are signed. Pairing compares operand names only, because the low word of `mul` is the low
64 bits of either interpretation; the recorded product atom then takes the high word's
semantics.

For the 64-bit bit pattern of `-1 * 1` the high words computed in
`the_signed_high_word_of_minus_one_times_one_differs_from_unsigned` are:

| interpretation | 128-bit product | high word |
|---|---|---|
| unsigned (`0xffff_ffff_ffff_ffff * 1`) | `0xffff_ffff_ffff_ffff` | `0` |
| signed (`(-1) * 1`) | `-1` (`0xffff…ffff` in two's complement) | `0xffff_ffff_ffff_ffff` = `18446744073709551615` |

They differ; `umulh_and_smulh_are_not_the_same_semantics` also shows the recorded product
atoms differ (`mul/umulh` unsigned vs `mul/smulh` signed), and
`the_product_certificate_records_its_semantics` shows the decomposition's product atom
carries `Signed { width: 64 }`.

## T11.22.4 — certificate ancestry

Implemented option (b): `compose_preserving_ancestry` propagates the multiplier vector. If
the prior certificate is `R_prev = Σ_j λ_j E_j` and the two-equation composition with
`E_next` chose `(m_prev, m_next)`, the new certificate records
`R = Σ_j (m_prev λ_j) E_j + m_next E_next` over the **original** equations. No accumulated
relation is passed as an opaque premise.

`a_three_equation_chain_checks_against_the_original_equations` (3 `adcs` writes to `x4`)
reports:

- `certificate.equations.len() == 3`, `certificate.multipliers.len() == 3`;
- each recorded equation equals the corresponding
  `lift_body(...)[i].linear_over_labels()` term-for-term;
- `check()` replays; `x4@1` and `x4@2` are both eliminated from the result.

`a_tampered_intermediate_premise_is_refused` alters `equations[1].terms[0].coefficient`
and asserts `check()` is `Err`.

## T11.22.8 — summation side conditions are obligations

`SummationObligation { BoundMonotone { .. }, BoundBounded { .. } }`,
`ObligationWitness`, and `OutstandingObligations` are added. The certificate carries
`pending: Vec<SummationObligation>` and `witnesses: Vec<ObligationWitness>`.
`SummationCertificate::check()` returns `Result<OutstandingObligations, SummationRefusal>`;
`is_fully_checked()` is true only when the algebra replays and the outstanding set is
empty. A witness discharges an obligation only by exact match.

For `sum_over_bound` over the decoded inner loop (counter `X13`, extent `N`, `down`,
`region_blocks = 1`), the pending/outstanding set is:

```
BOUND counter=X13 direction=Down extent=N region_blocks=1 update_offset=0x14
PENDING BoundMonotone { counter: "X13", direction: Down }
PENDING BoundBounded { counter: "X13", region_blocks: 1 }
OUTSTANDING len=2 fully_checked=false
```

`a_discharged_bound_condition_clears_the_obligation` attaches one explicit witness per
pending obligation and observes `pending_obligations().is_empty()`,
`outstanding.is_empty()`, and `certificate.is_fully_checked()`. This records that a
discharge was supplied; it does not itself prove the monotonicity/boundedness predicate.

## T11.22.10 — repeated contributions accumulate

`telescope_iterations` now separates:

- a repeated quantity with a zero total → interior accumulator state, listed in
  `cancelled` and absent from the result;
- a repeated quantity with one sign throughout → persistent contribution, kept and
  accumulated;
- a repeated quantity taking both signs whose total is non-zero → still refused as
  `InteriorNotCancelled`.

For `A1-A0=p`, `A2-A1=p` the result is exact:

```
A2: +1, A0: -1, p: -2, A1: absent
cancelled = [A1]; p is not in cancelled
```

i.e. `A2 - A0 = 2p`. `an_interior_accumulator_state_still_telescopes` confirms the existing
`x0@1`/`x1@1` interior window still cancels.

## Non-regression

`src/tools/emit.rs` is untouched and none of the `arith_derive` items it consumes
(`lift_step`, `Arrays`, `Expr`, `InitialCarry`, `CarryValue`, `RenderStyle`, `sum`,
`sum_word`, `sum_with`) changed; the new code is reached only through the compose /
summation certificates. The six recorded anchor answer artefacts under
`.bench/xcii115/anchors/` are byte-identical (hashes and sizes re-read, not modified):

| anchor | sha256 | size |
|---|---|---|
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` | 376129 |
| `arm.bignum_sub.BIGNUM_SUB_CORRECT` | `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9` | 376644 |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` | 372319 |
| `x86.bignum_sub.BIGNUM_SUB_CORRECT` | `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355` | 376452 |
| `x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT` | `9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc` | 373177 |
| `x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT` | `035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc` | 377206 |

`.bench/**` contents were not modified; `git status` shows no anchor, `.bench`, emit,
ledger or aggregate file.

### Tests

```
$ tools/cap.sh 12G -- cargo test --offline
...
test result: ok. ... (100 result lines)
passed=1152 failed=0 ignored=7
cap.sh: group=1385041 rc=0 sampled_group_peak_rss_kb=8780900 max_process_vmhwm_kb=719352
```

`tests/axis_a_ledger.rs` asserts `exactly 253 official_accepted rows` and passed; the
ledger is untouched at 253.

### Clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.41s
cap.sh: group=1400595 rc=0 sampled_group_peak_rss_kb=3070224 max_process_vmhwm_kb=981440
```

### Diff

```
 src/tools/arith_derive.rs   | 413 ++++++++++++++++++++++++++++++++++++++++++++++++++++++-----
 tests/tools_arith_derive.rs | 357 +++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 2 files changed, 735 insertions(+), 35 deletions(-)
```

(`CHANGELOG.md` and `TODO.md` are also updated in the commit.)

## What remains

- **T11.22.1** explicit overflow channel: the three-word accumulator is still
  `A' = A + x*y`; the unobservable outgoing carry is not yet a typed `q` channel
  eliminated only against a proved range condition.
- **T11.22.6** certified loop bounds: `LoopBound::from_decoded` still takes the extent
  (and the bound's truth) from the caller; the pending `BoundMonotone`/`BoundBounded`
  witnesses now make this explicit but do not prove termination.
- **T11.22.7** indexed summands: `PartialSum { term }` still renders the summand before
  substitution, so there is no `k` dependence.
- **T11.22.9** a kernel-checked telescoping theorem; the current cancellation is the
  two-instance algebraic replay, not a universal induction.

The remaining T11.22 items that are outside this task (T11.22.3, T11.22.5, T11.22.11,
T11.22.12) are unchanged and stay open in `TODO.md`.
