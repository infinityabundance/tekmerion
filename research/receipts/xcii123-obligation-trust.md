# XCII.123 — the obligation trust boundary

**Tasks.** T11.24.1 (unforgeable obligation discharge), T11.24.2 (the required
obligation set is derived from the rule, not supplied), T11.24.3 (correct signed
product decomposition). All three are in `src/tools/arith_derive.rs`. No proof
was constructed: the `CheckedVerdict`s used by the tests are synthetic tokens, and
"discharged" means "the evidence binds exactly this proposition in this context",
not "a kernel theorem exists".

---

## 1. Environment

`free -g` before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          64           8           1          51          61
Swap:            125           0         125
```

`free -g` after the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          68           4           1          49          57
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 61/3 G) = 12G` before and
`min(12G, 57/3 G) = 12G` after. Every build, test, clippy run and emit went
through `tools/cap.sh`, one process at a time. Disk after the work:

```
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.1T  161G  88% /mnt/1tb_kingston
```

No network, no HOL rebuild, no proof ran. `.bench/` artefacts are git-ignored
and not committed.

---

## 2. T11.24.1 — the discharge is unforgeable

### 2.1 The defect (pre-fix, `feab87d`)

```
$ git show feab87d:src/tools/arith_derive.rs | grep -n "pub fn new(obligation: SummationObligation)"
4118:    pub fn new(obligation: SummationObligation) -> ObligationWitness {
```

The constructor accepted any `SummationObligation` and `is_fully_checked()`
only asked whether the *recorded* pending list was empty, so an unproved
assertion could be named as discharged.

### 2.2 The fix

`ObligationWitness` is replaced by the opaque `DischargedObligation`:

```rust
pub struct DischargedObligation {
    obligation: ObligationId,
    proposition: PropositionDigest,
    evidence: CheckedTheoremId,
    context: SemanticContextId,
}
```

The fields are private and there is no raw constructor. The only constructors
are:

- `DischargedObligation::from_checked_verdict(verdict, obligation, context)`:
  requires `verdict.conclusion_sha256() == obligation.proposition_digest()` and
  `verdict.source() == context.as_str()`;
- `DischargedObligation::from_checked_theorem(theorem, obligation, proposition,
  context)`: requires the supplied proposition to be the obligation's and the
  theorem's checked conclusion to equal it, and the theorem's source to bind the
  context (`CheckedTheoremId` now carries the verdict's source).

`SummationCertificate::check()` discharges a required obligation only through a
witness whose `matches(obligation, context)` holds: equal obligation id, equal
proposition digest, equal semantic context.

### 2.3 Fail → pass

| Test | Pre-fix | Post-fix |
| --- | --- | --- |
| `a_hand_constructed_obligation_witness_is_rejected` | any obligation could be named; no context check existed | a verdict bound to a different context is refused (`ContextMismatch`); the compile-fail doctest on `DischargedObligation` rejects a hand-built struct |
| `is_fully_checked_is_false_without_evidence` | `is_fully_checked()` was true whenever the recorded pending list was emptied | it is false while any required obligation lacks matching evidence |
| `a_checked_verdict_discharges_the_matching_obligation` | no positive proposition/context binding existed | evidence for the obligation's exact proposition and context removes exactly that obligation; all five make the certificate fully checked |
| `a_verdict_for_a_different_proposition_does_not_discharge_it` | the name alone discharged | a verdict for another proposition is refused (`PropositionMismatch`) |

The compile-fail doctest is part of `cargo test --doc`:

```
test src/tools/arith_derive.rs - tools::arith_derive::DischargedObligation (line 4450) - compile fail ... ok
```

---

## 3. T11.24.2 — the required set is derived from the rule

### 3.1 The defect (pre-fix, `feab87d`)

```
$ git show feab87d:src/tools/arith_derive.rs | grep -n "expected_pending\|if self.pending != expected_pending"
4414:        let expected_pending: Vec<SummationObligation> = self
4419:        if self.pending != expected_pending {
```

The checker compared the pending list with the side conditions recorded on the
same certificate. Deleting a required condition from both lists made the two
lists agree, so the certificate passed.

### 3.2 The fix

`SummationCertificate::required_obligations()` derives the complete set from the
rule and its inputs — the recurrence must have a telescoping front and a
contribution (`split_front`), and the decoded `LoopBound` supplies the counter,
direction, extent and CFG region. The five obligations are:

1. `BoundMonotone { counter, direction }`
2. `BoundBounded { counter, region_blocks }`
3. `CounterAdvanced { counter }`
4. `NoWraparound { counter, width }`
5. `TerminationAtBound { counter, extent }`

`check()` recomputes this set and:

- refuses a required obligation that is neither recorded as pending nor
  discharged (`SummationRefusal::MissingRequiredObligation`),
- refuses a recorded pending obligation the rule does not require
  (`SummationRefusal::UnexpectedObligation`),
- reports only required, undischarged obligations as outstanding.

The constructor `sum_over_bound` records the derived set as its proposal; it no
longer picks the set from the side conditions.

### 3.3 The derived set for the summation fixture

Actual output from the test (temporary print, since removed):

```
$ cargo test --offline --test tools_arith_derive \
    the_required_set_is_computed_from_the_rule_and_inputs -- --nocapture
DERIVED_REQUIRED=[BoundMonotone { counter: "X13", direction: Down },
  BoundBounded { counter: "X13", region_blocks: 1 },
  CounterAdvanced { counter: "X13" },
  NoWraparound { counter: "X13", width: 64 },
  TerminationAtBound { counter: "X13", extent: "N" }]
test result: ok. 1 passed; 0 failed; 0 ignored; ... 51 filtered out
```

The same test clears both `pending` and `side_conditions` and asserts the set is
unchanged, which is the "computed from the rule and inputs" property.

### 3.4 Fail → pass

| Test | Pre-fix | Post-fix |
| --- | --- | --- |
| `removing_a_required_bound_condition_from_both_lists_is_still_refused` | deleting `BoundBounded` from both lists passed | `check()` returns `MissingRequiredObligation { BoundBounded }` and `is_fully_checked()` is false |
| `the_required_set_is_computed_from_the_rule_and_inputs` | there was no derivation to assert | the exact five-element set above, independent of the recorded lists |

---

## 4. T11.24.3 — correct signed-product decomposition

### 4.1 The defect (pre-fix, `feab87d`)

```
$ git show feab87d:src/tools/arith_derive.rs | grep -n "relation.add_term(self.high_quantity(), BasePoly::base_pow(1));"
1089:        relation.add_term(self.high_quantity(), BasePoly::base_pow(1));
```

`decomposition()` emitted `low + B*high - product = 0` for both interpretations.
For a signed product the exact identity is

```
product = low + B*high - B^2*sigma,   sigma = high word's sign bit
```

(equivalently `low + B*signed(high)`). Omitting `sigma` reconstructs the unsigned
value.

### 4.2 The fix

- `Quantity::ProductSign(SignedProductSign)` is the typed correction channel: it
  is a function of the high word and the width.
- `decomposition()` emits `low + B*high - B^2*sigma - product = 0` for
  `ProductSemantics::Signed` and the unchanged unsigned form otherwise.
- `invariant()` includes the `-B^2` sign channel for signed products.
- `SideCondition::ProductSemantics { product, high, semantics }` is recorded on
  the composition certificate; `EliminationCertificate::check()` refuses a signed
  product without the correction, an unsigned one with it, or a width mismatch.
- `ProductChannels::reconstruct(low, high)` evaluates the decomposition at
  concrete words under the recorded interpretation.

### 4.3 The `-1 * 1` values

The 128-bit two's-complement pattern of `-1` is all ones:

```
low  = B - 1
high = B - 1            (unsigned reading of the high word)
naive reconstruction = low + B*high = B^2 - 1 = u128::MAX
signed reconstruction = B^2 - 1 - B^2*1 = -1
```

`the_signed_decomposition_reproduces_minus_one` asserts exactly this and that
`unsigned_pair.reconstruct(low, high)` is `Unsigned(u128::MAX)`, which is not
`Signed(-1)`. It also composes the signed `mul`/`smulh` body and asserts the
composition certificate replays (three equations: the signed decomposition plus
the two carry equations).

### 4.4 Fail → pass

| Test | Pre-fix | Post-fix |
| --- | --- | --- |
| `the_signed_decomposition_reproduces_minus_one` | the signed relation had no `-B^2*sigma`, so `-1*1` was reconstructed as `B^2-1` | the signed relation carries the correction and reconstructs `-1`; the signed composition certificate replays |

---

## 5. Non-regression

### 5.1 Six anchors byte-identical

Rebuilt `target/debug/emit` and `target/debug/emit_x86`, then re-emitted all six
answers from `.bench`, one capped process at a time, into
`.bench/xcii123/anchors/`:

```
$ sha256sum .bench/xcii123/anchors/*.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_add.txt           376129
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_sub.txt           376644
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_add.txt           372319
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_sub.txt           376452
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_add_windows.txt   373177
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_sub_windows.txt   377206
```

Each is `cmp`-identical to `.bench/xcii121/anchors/`:

```
arm_add byte-identical
arm_sub byte-identical
x86_add byte-identical
x86_sub byte-identical
x86_add_windows byte-identical
x86_sub_windows byte-identical
```

### 5.2 Full suite

```
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline
...
     Running tests/tools_arith_derive.rs
running 52 tests
...
test result: ok. 52 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
...
   Doc-tests tekmerion
test result: ok. 7 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
cap.sh: group=1497467 rc=0 ...
```

Aggregate over every test invocation: **1165 passed, 0 failed, 7 ignored**; rc =
0; no `FAILED` line and no `panicked at`. The ledger test
`accepted_count_matches_the_verdict_csvs ... ok` ran, so the ledger is untouched
at **253 accepted**. The eight new/changed assertions all pass:

```
test a_hand_constructed_obligation_witness_is_rejected ... ok
test is_fully_checked_is_false_without_evidence ... ok
test a_checked_verdict_discharges_the_matching_obligation ... ok
test a_verdict_for_a_different_proposition_does_not_discharge_it ... ok
test removing_a_required_bound_condition_from_both_lists_is_still_refused ... ok
test the_required_set_is_computed_from_the_rule_and_inputs ... ok
test the_signed_decomposition_reproduces_minus_one ... ok
```

### 5.3 Clippy

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.37s
cap.sh: group=1496496 rc=0 sampled_group_peak_rss_kb=1968080 max_process_vmhwm_kb=1001384
```

rc = 0, no warning.

### 5.4 Diff

Only the permitted files change; `emit.rs`, the ledger, `REPORT.md`, the
evaluator and the anchors are untouched.

---

## 6. What remains

These are **not** closed here; none of them is a proof of a summation obligation.

- **Complete state versioning (T11.22.3).** Every instruction must have a state
  effect or invalidate its outputs. The summation and product layers reason over
  the SSA versions that reach them; a write the lift does not model still needs a
  complete invalidation discipline.
- **Certified loop bounds (T11.22.6).** `LoopBound::from_decoded` recovers the
  counter, direction, extent and CFG region, but the bound itself is still
  supplied as a symbolic name. The five obligations derived here are the right
  set; discharging them needs certified bounds, not a decoded shape.
- **Indexed summands (T11.22.7).** `PartialSum { term: quantity.render(), .. }`
  stores the summand text, not a typed function of the index. The register-level
  sum telescopes, but the schoolbook positional weight `B^(i+j)` is not carried.
- **Kernel telescoping (T11.22.9).** The two-instance cancellation is not a
  universal telescoping theorem. No `DischargedObligation` in this change is
  backed by a kernel proof; the verdicts are synthetic test tokens.

The `-1*1` signed decomposition is exact and the certificate replays, but the
`madd` routine still refuses: the inner sum is not yet composed with the outer
loop, and the range obligation `A + x*y < B^3` remains stated, not proved.
