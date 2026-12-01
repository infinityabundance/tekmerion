# NOESIS.009/.010 — a checked mathematical-applicability judgment (first vertical slice)

Status: **implemented and checked**. This receipt records the code, the exact
commands run, their real output, the verdict table, the mutation controls, the
differential-oracle domain and the trust boundary. It does **not** establish any
cryptographic security conclusion, and it does not put Episteme on the native
verdict path.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `8a35160`.
No Lean/HOL build, no evaluator run, no network fetch. All arithmetic is
`u128`/`i128` with checked operations; the only crate dependency remains `sha2`.

---

## 1. Environment

`free -g` captured immediately before the test runs:

```
total        used        free      shared  buff/cache   available
Mem:             125          33          80           0           8          91
Swap:            125          49          76
```

Available memory (91 GB) is far above the 12 G cap, so the runs proceeded.

---

## 2. Files written

```
78ddb907790d2ee0dc002def771056d63b05847c5229bf8c45241e4186bd486b  src/episteme/applicability_calculus.rs
29328ab0c628692acd4fb9c8b9dff2e7231a2e9899bbedf42466682255fb9bf3  src/episteme/mod.rs
e25da82990cea5265f4ac2a624939693d0214ca8a412cf4cc65ab45e4d16cf95  tests/applicability_calculus.rs
```

`git status --porcelain` after the work:

```
 M src/episteme/mod.rs
?? src/episteme/applicability_calculus.rs
?? tests/applicability_calculus.rs
```

No other tracked file changed. `mod.rs` received only the module declaration and
re-exports.

### Reachability from the native verdict path

```
$ grep -rn "episteme\|applicability" src/native/
NO_EPISTEME_REFERENCES_IN_NATIVE
```

`crate::native::check` does not reference `episteme` at all, so
`applicability_calculus` is not reachable from it.

### Note on the `Hypothesis` re-export

`src/episteme/mod.rs` already re-exports the evidence-schema
`Hypothesis`. Re-exporting the calculus `Hypothesis` under the same name would be
a duplicate definition, so the module re-exports the non-conflicting calculus
names at `episteme::…` and exposes the calculus type as both
`episteme::applicability_calculus::Hypothesis` and
`episteme::ApplicabilityHypothesis`. This is the only place the requested
re-export list was adapted; the existing public API was not changed.

---

## 3. Commands and real output

### 3.1 Build

```
$ tools/cap.sh 12G -- cargo build --offline
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
cap.sh: group=1087641 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

(The first, uncached build reported `Compiling tekmerion` and
`Finished in 4.62s`, `rc=0`.)

### 3.2 The new test target

```
$ tools/cap.sh 12G -- cargo test --offline --test applicability_calculus
Compiling tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 0.53s
     Running tests/applicability_calculus.rs (target/debug/deps/applicability_calculus-30ae1fe2eb093f24)

running 15 tests
test b_deployed_mldsa_is_inapplicable_on_the_degree ... ok
test a_deployed_mlkem_is_inapplicable_on_the_degree ... ok
test d_boundaries_are_inclusive_for_the_lower_bound_and_the_degree ... ok
test g1_flipping_the_degree_removes_the_deployed_violation ... ok
test e_pow2_le_is_discharged_only_by_a_verified_witness ... ok
test f_overflow_and_underflow_are_pending_not_wrapped ... ok
test g5_replacing_prime_with_ne_still_reports_the_degree_precisely ... ok
test h_opaque_only_is_unresolved_and_empty_is_refused ... ok
test g3_swapping_13n_for_32736n_makes_the_kem_profile_fail ... ok
test g4_using_the_message_threshold_2_30_at_n_2_29_violates_the_degree ... ok
test j_verdicts_and_mechanisms_round_trip_through_json ... ok
test g2_power_of_two_hypothesis_changes_the_verdict ... ok
test report_verdict_table ... ok
test c_synthetic_n_2_29_is_applicable_numerically_but_not_as_the_theorem ... ok
test i_differential_oracle_agrees_on_supported_hypotheses ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=1088781 rc=0 sampled_group_peak_rss_kb=154456 max_process_vmhwm_kb=157952
```

### 3.3 Library unit tests

```
$ tools/cap.sh 12G -- cargo test --offline --lib
Finished `test` profile [optimized + debuginfo] target(s) in 2.40s
     Running unittests src/lib.rs (target/debug/deps/tekmerion-92c6c5f843169316)

running 202 tests
test result: ok. 202 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s

cap.sh: group=1087771 rc=0 sampled_group_peak_rss_kb=744744 max_process_vmhwm_kb=719624
```

(The complete per-test listing was observed; every line was `... ok`. No test was
filtered or ignored.)

### 3.4 Existing Episteme integration tests

```
$ tools/cap.sh 12G -- cargo test --offline --test episteme
Finished `test` profile [optimized + debuginfo] target(s) in 0.90s
     Running tests/episteme.rs (target/debug/deps/episteme-5b6b53783e91df86)

running 32 tests
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

cap.sh: group=1088236 rc=0 sampled_group_peak_rss_kb=285576 max_process_vmhwm_kb=270132
```

No regression in the existing test targets.

### 3.5 Table reporter

The `report_verdict_table` test prints the table below (it also asserts the six
classifications). Verbatim:

```
$ tools/cap.sh 12G -- cargo test --offline --test applicability_calculus report_verdict_table -- --nocapture
running 1 test
ML-KEM deployed (n=256, q=3329)	Full	Inapplicable; violated: n ≥ 2^29 [lattices/PaperDefs/P01/Cases.lean:513]; 2 discharged
ML-KEM deployed (n=256, q=3329)	Numeric	Inapplicable; violated: n ≥ 2^29 [lattices/PaperDefs/P01/Cases.lean:513]; 2 discharged
ML-DSA deployed (n=256, q=8380417)	Full	Inapplicable; violated: n ≥ 2^30 [lattices/PaperDefs/P01/Cases.lean:542]; 2 discharged
ML-DSA deployed (n=256, q=8380417)	Numeric	Inapplicable; violated: n ≥ 2^30 [lattices/PaperDefs/P01/Cases.lean:542]; 2 discharged
synthetic (n=2^29, q=smallest prime >= 13n)	Full	Unresolved; pending: opaque: p ∈ parameterSets = [⟨2,3,2,10,4⟩, ⟨3,2,2,10,4⟩, ⟨4,2,2,11,5⟩] [lattices/PaperDefs/P01/Cases.lean:512] | opaque: program.SolvesAllInstancesButFraction (keyRecovery p n q) (time := 2 ^ (c * log2(n)^2)) (fraction := 2 ^ (-(n : ℝ) / 2^17)) [lattices/PaperDefs/P01/Cases.lean:514]; 5 discharged
synthetic (n=2^29, q=smallest prime >= 13n)	Numeric	Applicable; 5 discharged
test report_verdict_table ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out; finished in 0.00s
```

**Verdict table (as produced above):**

| Subject | Profile | Verdict | Responsible hypotheses |
|---|---|---|---|
| ML-KEM deployed `(n=256, q=3329)` | Full | `Inapplicable` | violated `n ≥ 2^29`; 2 discharged, rest pending |
| ML-KEM deployed `(n=256, q=3329)` | Numeric | `Inapplicable` | violated `n ≥ 2^29`; 2 discharged |
| ML-DSA deployed `(n=256, q=8380417)` | Full | `Inapplicable` | violated `n ≥ 2^30`; 2 discharged, rest pending |
| ML-DSA deployed `(n=256, q=8380417)` | Numeric | `Inapplicable` | violated `n ≥ 2^30`; 2 discharged |
| synthetic `n=2^29, q=6979321901` | Full | `Unresolved` | pending the two `Opaque` premises; 5 numeric discharged |
| synthetic `n=2^29, q=6979321901` | Numeric | `Applicable` | all 5 numeric hypotheses discharged |

The deployed refusals are attributed to the **degree**, not the modulus lower
bound. The tests assert, and the source numbers confirm:

* ML-KEM: `13 · 256 = 3328 ≤ 3329`, so `13n ≤ q` holds; the refusal is
  `256 ≥ 2^29 = 536870912` being false.
* ML-DSA: `32736 · 256 = 8380416 ≤ 8380417`, so `32736n ≤ q` holds; the refusal
  is `256 ≥ 2^30 = 1073741824` being false.

---

## 4. Synthetic prime and trial-division bound

Derived by an independent Python computation (not hand-typed):

```
2^29            = 536870912
2^30            = 1073741824
13*2^29         = 6979321856
synthetic q     = 6979321901  (q-13n = 45, isqrt = 83542, prime = True)
13*256          = 3328
32736*256       = 8380416
32736*2^29      = 17575006175232
3*2^28          = 805306368
13*3*2^28       = 10468982784
G2 q            = 10468982791  (q-13n = 7, isqrt = 102318, prime = True)
G2 pow2 bound m = 34  (2^34 = 17179869184)
```

* Synthetic case `n = 2^29`: `q = 6_979_321_901`, the smallest prime `≥ 13n`
  (`q − 13n = 45`). The test re-finds it by trial division and asserts
  `isqrt(q) = 83_542`; the `PrimeTrialDivision` witness is `bound = 83_542`.
  The `Pow2Le` witness is `m = 33` (`q = 6_979_321_901 < 2^33 = 8_589_934_592`).
* Mutation G2 `n = 805_306_368 = 3·2^28`: `q = 10_468_982_791`, `isqrt = 102_318`,
  `Pow2Bound m = 34`.

Exact integer square roots are computed by Newton iteration in the module and,
independently, by binary search in the test.

---

## 5. Source facts quoted

Revision `487d55985d80f85f6b749248c513ec43eae38336`, file
`lattices/PaperDefs/P01/Cases.lean`.

### ML-KEM-like key recovery (`:511-515`)

```lean
def KeyRecoveryInFamiliesTheorem : Prop :=
  ∃ program : QuantumProgram, ∃ c : ℕ, ∀ p ∈ parameterSets,
    ∀ n ≥ 2 ^ 29, n.isPowerOfTwo → ∀ q ∈ Set.Icc (13 * n) (2 ^ n), q.Prime →
      program.SolvesAllInstancesButFraction (keyRecovery p n q) (told := [n, p.rank]) (time := 2 ^ (c * n.log2 ^ 2))
        (fraction := 2 ^ (-(n : ℝ) / 2 ^ 17))
```

### ML-KEM-like message recovery (`:523-528`)

```lean
def MessageRecoveryInFamiliesTheorem : Prop :=
  ∃ program : QuantumProgram, ∃ c : ℕ, ∀ p ∈ parameterSets,
    ∀ n ≥ 2 ^ 30, n.isPowerOfTwo → ∀ q ∈ Set.Icc (13 * n) (2 ^ n), q.Prime →
      ∀ uBits ≤ n, 2 ^ p.du * q ≤ 3329 * 2 ^ uBits → ∀ message,
        program.SolvesAllInstancesButFraction (messageRecovery p n q uBits message) (told := [n, p.rank])
          (time := 2 ^ (c * n.log2 ^ 2)) (fraction := 2 ^ (-(n : ℝ) / 2 ^ 19))
```

### ML-DSA-like key recovery (`:540-544`)

```lean
def KeyRecoveryInFamiliesTheorem : Prop :=
  ∃ program : QuantumProgram, ∃ c : ℕ, ∀ p ∈ parameterSets,
    ∀ n ≥ 2 ^ 30, n.isPowerOfTwo → ∀ q ∈ Set.Icc (32736 * n) (2 ^ n), q.Prime →
      program.SolvesAllInstancesButFraction (keyRecovery p n q) (told := [n, p.rows]) (time := 2 ^ (c * n.log2 ^ 2))
        (fraction := 2 ^ (-(n : ℝ) / 2 ^ 15))
```

The theorem is `∃ program ∃ c, ∀ p ∈ parameterSets, ∀ n …`. The *subject* here is
a parameter tuple `(n, q)`; family membership and the scheme-semantics conclusion
are not represented by this fragment and enter as `Opaque`.

---

## 6. What was built

`src/episteme/applicability_calculus.rs` adds a checked judgment
`check(antecedent, subject, witnesses) -> Verdict`:

* `Expr` — `Const(u128)`, `Var`, `Add`, `Sub`, `Mul`, `Pow2`. Evaluation is exact
  and checked; overflow, underflow, a missing binding, or an exponent that does
  not fit makes the hypothesis `Pending`. `Sub` below zero is an underflow, not a
  wrap.
* `Hypothesis` — `Ge`, `Le`, `Eq`, `Ne`, `IsPowerOfTwo`, `Pow2Le`, `Prime`,
  `Opaque`, each carrying its `SourceRef` (`file:line`).
* `Pow2Le` — `small ≤ 2^exp` is discharged only by a verified
  `Witness::Pow2Bound { m }` with `small < 2^m` (exact, `m ≤ 127`) **and**
  `m ≤ exp` (exact). `2^exp` is never evaluated. A failed or absent witness is
  `Pending`, never a violation.
* `Prime` — discharged only by `Witness::PrimeTrialDivision { bound }` with
  `bound == isqrt(q)` and no divisor in `2..=bound`, for `q ≤ 2^40`. A divisor is
  a checked violation; anything outside the fragment is `Pending`.
* `Opaque` — always `Pending`. This is the anti-vacuity rule: a theorem carrying
  an opaque premise can never be `Applicable`.
* `Antecedent` — an ordered, non-empty list plus a label; an empty list is
  refused at construction (`SchemaError::EmptyPremises`).
* `Verdict` — `Applicable`, `Inapplicable` (one checked violation suffices),
  `Unresolved`, `Unsupported`, with `to_json`/`from_json` via
  `crate::tools::json`. Each `Check`/`Violation` records its source, the exact
  comparison performed, and the pending reason or failure detail.
* `to_mechanism` — turns an antecedent into an existing `Mechanism`, with opaque
  premises recorded as explicit `UNREPRESENTED (opaque)` limitations.
* `p01` — constructors for the three real antecedents with source `file:line` on
  every hypothesis, including the numeric-only and full (with opaques) forms.

No API lets a caller supply a truth value: the only ways to a discharged
hypothesis are an exact comparison or a witness the checker re-verifies. The
checker reads no environment variable, file, clock or mutable global.

---

## 7. Mutation controls

Each mutation changes either the verdict or the responsible hypothesis; the test
names below assert the stated outcome.

| # | Mutation | Result asserted |
|---|---|---|
| G1 | Flip `n ≥ 2^29` to `n ≤ 2^29`, ML-KEM deployed `(256, 3329)` | no longer `Inapplicable`; becomes `Unresolved`, degree discharged as `n ≤ 2^29`, only `Pow2Le` and `Prime` pending |
| G2 | Drop `IsPowerOfTwo`, use `n = 805306368 = 3·2^28 ≥ 2^29` | with the hypothesis → `Inapplicable` on `IsPowerOfTwo` (4 discharged); without it → `Applicable` (4 discharged) |
| G3 | Replace `13n` by `32736n`, apply to `n=2^29` | `Inapplicable` on `32736 * n ≤ q`; `32736·2^29 = 17575006175232 > q = 6979321901` |
| G4 | Use the message-recovery threshold `2^30` at `n=2^29` | `Inapplicable` on `n ≥ 2^30`: `536870912 ≥ 1073741824` is false |
| G5 | Replace `Prime(q)` by `Ne(q, 3329)` | ML-KEM deployed: `Inapplicable`, both `n ≥ 2^29` and `q ≠ 3329` refuted (precise two-item report); ML-DSA deployed: `Ne(8380417, 3329)` discharged, sole violation is the degree `n ≥ 2^30` |

G5 is reported in both directions because `q = 3329` makes the replacement itself
false on the ML-KEM profile; the ML-DSA profile isolates "one checked violation
is sufficient and is reported precisely".

---

## 8. Differential oracle

An independent brute-force oracle in the test uses `i128`/`u128` and a
binary-search integer square root. Domain and counts:

| Family | Domain | Checks |
|---|---|---|
| `Ge`, `Le`, `Eq`, `Ne`, `IsPowerOfTwo` | `n, q ∈ 0..=64` | `65 · 65 · 5 = 21 125` |
| `Prime` (exact `isqrt` witness) | `q ∈ 0..=64` | `65` |
| `Pow2Le` soundness (too-weak witnesses may stay pending) | `q ∈ 0..=64`, `exp, m ∈ 0..=7` | `65 · 8 · 8 = 4 160` |

Total: **25 350** oracle checks. The test reports
`test i_differential_oracle_agrees_on_supported_hypotheses ... ok`. For `Pow2Le`
the checked direction is soundness (`Applicable ⇒ q ≤ 2^exp`); incompleteness is
by design because a witness can be weaker than the true bound.

---

## 9. Boundary, overflow and JSON evidence

* `q = 13n` passes the lower bound; `q = 13n − 1` is a checked `Le` violation
  (`d_boundaries_…`).
* `n = 2^29` passes `n ≥ 2^29`; `n = 2^29 − 1` is a checked `Ge` violation.
* `Pow2Bound { m: 33 }` discharges `q ≤ 2^n`; `m = 32` is `Pending` (not
  violated); no witness is `Pending` and the exponent is not evaluated.
* `2^200`, `13 · u128::MAX`, and `0 − 1` all yield `Pending` with overflow /
  underflow reasons; none wraps or panics.
* `Verdict` (both `Applicable` and `Inapplicable`) and the `Mechanism` produced
  by `to_mechanism` round-trip through `crate::tools::json` and compare equal.

---

## 10. Trust boundary and residual obligations

(i) **Numerically checked premises.** For the P01 key-recovery families the
fragment exactly checks: the degree bound `n ≥ 2^29` (KEM) or `n ≥ 2^30`
(KEM-message, DSA), `n` a power of two, the modulus lower bound
`13n ≤ q` (KEM) or `32736n ≤ q` (DSA), the upper bound `q ≤ 2^n` via a verified
bit-bound witness, and primality of `q` via verified trial division. These are
the only premises the checker can discharge.

(ii) **Unrepresented premises.** The following are `Opaque` and can **never** be
discharged, so any `Applicable` verdict is scoped to the numeric fragment:

* family membership `p ∈ parameterSets` (including which parameter tuple the
  subject is),
* the scheme-semantics conclusion (`keyRecovery`/`messageRecovery`,
  `SolvesAllInstancesButFraction`, the time and fraction bounds),
* `∀ message`,
* every distributional and computational-model hypothesis (the quantum word RAM,
  success probability `2/3`, coin model).

The theorem's shape is `∃ program ∃ c, ∀ p ∈ parameterSets, ∀ n …`; the subject
used here is a parameter tuple, and the fragment does not represent the
existential over programs, the asymptotic time bound, or the "all but a
fraction" success condition.

(iii) **No security conclusion.** Nothing here establishes a cryptographic
security conclusion, a runtime, or an attack. `Inapplicable` on the deployed
ML-KEM/ML-DSA parameters is a statement about the *numeric* antecedent of this
particular formalisation, not a security claim about the deployed schemes. The
formalisation itself records departures (`docs/departures.md`, audited in
`research/receipts/noesis002-lattice-audit.md`), including that the thresholds
`2^29`/`2^30` are formalisation-introduced and that time counts machine steps.

(iv) **Residual obligations.** The fragment deliberately does not evaluate
`2^n`, so it cannot refute `q ≤ 2^n`; it reports `Pending`. Primality is capped
at `2^40` and requires the exact `isqrt` bound in the witness; outside that it is
`Pending`. No bigint was written and no dependency was added. A future
integration could translate `Opaque` premises into separate checked obligations,
but until then those premises remain explicitly unreceipted here.
