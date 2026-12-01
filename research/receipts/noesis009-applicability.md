# NOESIS.009/.010 — a checked mathematical-applicability judgment (first vertical slice)

Status: **implemented and checked**, revision R2 (defect repair). This receipt
records the code, the exact commands run and their real output, the verdict
table, the theorem/hypothesis/conclusion separation, the exact `q ≤ 2^n` decision
procedure, the mutation controls, the differential-oracle domain and the trust
boundary. It does **not** establish any cryptographic security conclusion, does
not put Episteme on the native verdict path, and does not claim Lean soundness.

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `3f4156f`.
No Lean/HOL build, no evaluator run, no network fetch. All arithmetic is
`u128`/`i128` with checked operations; the only crate dependency remains `sha2`.
No dependency was added or changed.

R2 supersedes the earlier count of 15 tests and the witness-only `Pow2Le` rule.
Both changes are recorded and justified in §7.2 and §9.

---

## 1. Environment

`free -g` captured immediately before the final runs:

```
total        used        free      shared  buff/cache   available
Mem:             125          34          84           0           6          90
Swap:            125          48          77
```

Available memory (90 GB) is far above the 12 G cap, so the runs proceeded.

---

## 2. Files written

```
b603e647c45da1e80790e24263d06507a6be4bee4f1329244ae369ea759af090  src/episteme/applicability_calculus.rs
60d4528a062db327e6869e555d457e302c1d2b08a810f6cc71fb5baca2cc09ae  src/episteme/mod.rs
787bddf352e44d43de39421f9b1cffda738a4e0a049403770d6dace3a4e1b5b2  tests/applicability_calculus.rs
```

`git status --porcelain` after the work:

```
 M src/episteme/applicability_calculus.rs
 M src/episteme/assurance_closure.rs
 M src/episteme/mod.rs
 M tests/applicability_calculus.rs
 M tests/assurance_closure.rs
```

No other tracked file changed. `mod.rs` received only re-exports.

### Reachability from the native verdict path

```
$ grep -rn "episteme" src/native/
rc=1
```

`grep` exited `1` (no matches). `crate::native::check` does not reference
`episteme`, so this module is not reachable from the native verdict path.

---

## 3. Commands and real output

### 3.1 Build

```
$ tools/cap.sh 12G -- cargo build --offline
   Compiling tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.44s
cap.sh: group=1163782 rc=0 sampled_group_peak_rss_kb=3993004 max_process_vmhwm_kb=510396
```

### 3.2 Clippy (library and tests, warnings denied)

```
$ tools/cap.sh 12G -- cargo clippy --offline --lib --tests -- -D warnings
    Checking tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.27s
cap.sh: group=1163366 rc=0 sampled_group_peak_rss_kb=709208 max_process_vmhwm_kb=629388
```

### 3.3 The applicability-calculus test target (16 tests)

```
$ tools/cap.sh 12G -- cargo test --offline --test applicability_calculus
running 16 tests
test a_deployed_mlkem_is_inapplicable_on_the_degree ... ok
test b_deployed_mldsa_is_inapplicable_on_the_degree ... ok
test d_boundaries_are_inclusive_for_the_lower_bound_and_the_degree ... ok
test e_pow2_le_is_decided_exactly_for_u128_operands ... ok
test f_overflow_and_underflow_are_pending_not_wrapped ... ok
test g1_flipping_the_degree_removes_the_deployed_violation ... ok
test g5_replacing_prime_with_ne_still_reports_the_degree_precisely ... ok
test h_opaque_only_is_unresolved_and_empty_is_refused ... ok
test g3_swapping_13n_for_32736n_makes_the_kem_profile_fail ... ok
test g4_using_the_message_threshold_2_30_at_n_2_29_violates_the_degree ... ok
test j_verdicts_and_mechanisms_round_trip_through_json ... ok
test l_theorem_separates_hypotheses_from_the_conclusion ... ok
test report_verdict_table ... ok
test g2_power_of_two_hypothesis_changes_the_verdict ... ok
test c_synthetic_n_2_29_is_applicable_numerically_but_not_as_the_theorem ... ok
test i_differential_oracle_agrees_on_supported_hypotheses ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

cap.sh: group=1166875 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

The new test `l_theorem_separates_hypotheses_from_the_conclusion` is the
defect-1 control. The renamed `e_pow2_le_is_decided_exactly_for_u128_operands`
replaces the earlier witness-only test; the change is explained in §7.2.

### 3.4 Library unit tests

```
$ tools/cap.sh 12G -- cargo test --offline --lib
test result: ok. 207 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s
cap.sh: group=1166379 rc=0 sampled_group_peak_rss_kb=737928 max_process_vmhwm_kb=712756
```

The earlier receipt recorded 202 library unit tests at an older base. The
current base has 207; this task added no library unit tests (all new tests are
integration tests in the two targets named here).

### 3.5 Existing Episteme integration tests

```
$ tools/cap.sh 12G -- cargo test --offline --test episteme
test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=1166972 rc=0 sampled_group_peak_rss_kb=296468 max_process_vmhwm_kb=286388
```

---

## 4. The theorem representation (defect 1)

`Theorem` keeps five things distinct:

* `hypotheses()` — the **logical hypotheses** the checker discharges;
* `variables()` — the **quantified variables / existential witnesses**
  (`program`, `c`, `p`, `n`, `q`, `uBits`, `du`, `message`);
* `conclusion()` — what **follows**; never a premise;
* `correspondence()` — **correspondence obligations** such as
  `p ∈ parameterSets`, scheme semantics and the computational model; the numeric
  checker cannot discharge these, and they are not the conclusion;
* `validation()` — **validation requirements** that the source theorem was itself
  checked; always open here.

`Theorem::antecedent()` projects only the logical hypotheses plus the
correspondence obligations (the latter as pending `Opaque` items). The
conclusion and the validation requirements are excluded. `Theorem::check` calls
`check` on that projection; `check` itself still takes an `Antecedent`, a
subject and witnesses, never a theorem conclusion.

For `mlkem_key_recovery_full()` the theorem now records:

* conclusion: `program.SolvesAllInstancesButFraction (keyRecovery p n q) …`
  (source `:514`);
* correspondence: family membership (source `:512`) and scheme/computational
  model semantics (source `:514`);
* the five numeric hypotheses (source `:513`);
* variables `program`, `c`, `p`, `n`, `q`;
* one validation requirement naming `KeyRecoveryInFamiliesTheorem`.

`l_theorem_separates_hypotheses_from_the_conclusion` asserts the conclusion
string appears in `theorem.conclusion()` and in **no** logical hypothesis and
**no** checkable-antecedent hypothesis. `c_…` and
`synthetic-with-correspondence` assert the synthetic pending list is exactly the
two correspondence obligations and does not contain
`SolvesAllInstancesButFraction`.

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

The `SolvesAllInstancesButFraction …` line is the conclusion. It is not a premise.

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
* `Pow2Le` — `small ≤ 2^exp` is decided **exactly** by `le_pow2` on `u128`
  operands (§7).
* `Prime` — discharged only by `Witness::PrimeTrialDivision { bound }` with
  `bound == isqrt(q)` and no divisor in `2..=bound`, for `q ≤ 2^40`. A divisor is
  a checked violation; anything outside the fragment is `Pending`.
* `Opaque` — always `Pending` (anti-vacuity).
* `Theorem`, `Antecedent`, `Conclusion`, `CorrespondenceObligation`,
  `QuantifiedVariable`, `ValidationRequirement` — the structure of §4.
* `Verdict` — `Applicable`, `Inapplicable` (one checked violation suffices),
  `Unresolved`, `Unsupported`, with `to_json`/`from_json`.
* `to_mechanism` — turns a checkable antecedent into an existing `Mechanism`,
  with opaque correspondence recorded as explicit `UNREPRESENTED (opaque)`
  limitations.
* `p01` — constructors for the three real families, numeric-only and full.

No API lets a caller supply a truth value: the only ways to a discharged
hypothesis are an exact comparison or a witness the checker re-verifies. The
checker reads no environment variable, file, clock or mutable global.

---

## 7. The exact `q ≤ 2^n` decision procedure (defect 5)

### 7.1 Rule

```rust
fn le_pow2(q: u128, n: u128) -> bool {
    if n >= 128 { true } else { q <= (1u128 << (n as u32)) }
}
```

`Pow2Le` is decided by this rule. It constructs no enormous integer: for
`n ≥ 128`, every `u128` satisfies `q ≤ 2^n` because `q < 2^128 ≤ 2^n`; for
`n < 128`, the single shift is exact. A failed evaluation (missing binding or
overflow) is still `Pending`. A `Witness::Pow2Bound` is retained only as
corroborating detail and never decides the verdict.

### 7.2 Tests and the justified change

`e_pow2_le_is_decided_exactly_for_u128_operands` asserts:

* `256 ≤ 2^8` discharges (the witness-only rule could not discharge it);
* `257 ≤ 2^8` is a checked violation (`Inapplicable`, not `Pending`), with and
  without a witness;
* `q = u128::MAX ≤ 2^n` discharges for `n ∈ {128, 129, 200, u128::MAX}`;
* the synthetic `q ≤ 2^n` discharges regardless of the witness (`m = 33`,
  `m = 0`, or none).

This test is the renamed and updated form of the earlier
`e_pow2_le_is_discharged_only_by_a_verified_witness`; it was not deleted. The old
expectation (`m = 32` and no witness stay `Pending`) is now genuinely different:
the exact rule is complete for `u128` operands, so those cases discharge. The old
test name would be false. The renamed test keeps the boundary coverage and adds
the exact-violation and `n ≥ 128` cases.

The differential oracle's `Pow2Le` section was updated from soundness-only
("never violated") to exact agreement with `q ≤ 2^exp` for every `q ∈ 0..=64`,
`exp ∈ 0..=7`, `m ∈ 0..=7` (`4 160` checks). The witness is varied and must not
change the verdict.

---

## 8. Verdict table (machine-produced)

```
$ tools/cap.sh 12G -- cargo test --offline --test applicability_calculus report_verdict_table -- --nocapture
ML-KEM deployed (n=256, q=3329)	Full	Inapplicable; violated: n ≥ 2^29 [lattices/PaperDefs/P01/Cases.lean:513]; 3 discharged
ML-KEM deployed (n=256, q=3329)	Numeric	Inapplicable; violated: n ≥ 2^29 [lattices/PaperDefs/P01/Cases.lean:513]; 3 discharged
ML-DSA deployed (n=256, q=8380417)	Full	Inapplicable; violated: n ≥ 2^30 [lattices/PaperDefs/P01/Cases.lean:542]; 3 discharged
ML-DSA deployed (n=256, q=8380417)	Numeric	Inapplicable; violated: n ≥ 2^30 [lattices/PaperDefs/P01/Cases.lean:542]; 3 discharged
synthetic (n=2^29, q=smallest prime >= 13n)	Full	Unresolved; pending: opaque: p ∈ parameterSets = [⟨2,3,2,10,4⟩, ⟨3,2,2,10,4⟩, ⟨4,2,2,11,5⟩] [lattices/PaperDefs/P01/Cases.lean:512] | opaque: keyRecovery p n q denotes the ML-KEM key-recovery problem on the source's quantum word-RAM model [lattices/PaperDefs/P01/Cases.lean:514]; 5 discharged
synthetic (n=2^29, q=smallest prime >= 13n)	Numeric	Applicable; 5 discharged
```

| Subject | Profile | Verdict | Responsible hypotheses |
|---|---|---|---|
| ML-KEM deployed `(n=256, q=3329)` | Full | `Inapplicable` | violated `n ≥ 2^29`; 3 discharged, 2 correspondence pending |
| ML-KEM deployed `(n=256, q=3329)` | Numeric | `Inapplicable` | violated `n ≥ 2^29`; 3 discharged, 1 pending |
| ML-DSA deployed `(n=256, q=8380417)` | Full | `Inapplicable` | violated `n ≥ 2^30`; 3 discharged, 2 correspondence pending |
| ML-DSA deployed `(n=256, q=8380417)` | Numeric | `Inapplicable` | violated `n ≥ 2^30`; 3 discharged |
| synthetic `n=2^29, q=6979321901` | Full | `Unresolved` | pending the two correspondence obligations; 5 numeric discharged |
| synthetic `n=2^29, q=6979321901` | Numeric | `Applicable` | all 5 numeric hypotheses discharged |

The deployed refusals are attributed to the **degree**, not the modulus lower
bound:

* ML-KEM: `13 · 256 = 3328 ≤ 3329`, so `13n ≤ q` holds; the refusal is
  `256 ≥ 2^29 = 536870912` false.
* ML-DSA: `32736 · 256 = 8380416 ≤ 8380417`, so `32736n ≤ q` holds; the refusal
  is `256 ≥ 2^30 = 1073741824` false.

The change from "2 discharged" to "3 discharged" on the deployed rows is the
exact `Pow2Le` rule: `q ≤ 2^n` with `n = 256 ≥ 128` is now discharged.
`Inapplicable` is unchanged because the degree is checked first as a violation.
The synthetic full pending list is exactly the two correspondence obligations and
contains no `SolvesAllInstancesButFraction`.

---

## 9. Synthetic prime and trial-division bound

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
  The `Pow2Le` hypothesis is now discharged exactly by `n = 2^29 ≥ 128`.
* Mutation G2 `n = 805_306_368 = 3·2^28`: `q = 10_468_982_791`, `isqrt = 102_318`.

Exact integer square roots are computed by Newton iteration in the module and,
independently, by binary search in the test.

---

## 10. Mutation controls

| # | Mutation | Result asserted |
|---|---|---|
| G1 | Flip `n ≥ 2^29` to `n ≤ 2^29`, ML-KEM deployed `(256, 3329)` | no longer `Inapplicable`; becomes `Unresolved`, degree discharged as `n ≤ 2^29`, `Pow2Le` discharged exactly, only `Prime` pending (1 pending) |
| G2 | Drop `IsPowerOfTwo`, use `n = 805306368 = 3·2^28 ≥ 2^29` | with the hypothesis → `Inapplicable` on `IsPowerOfTwo` (4 discharged); without it → `Applicable` (4 discharged) |
| G3 | Replace `13n` by `32736n`, apply to `n=2^29` | `Inapplicable` on `32736 * n ≤ q`; `32736·2^29 = 17575006175232 > q = 6979321901` |
| G4 | Use the message-recovery threshold `2^30` at `n=2^29` | `Inapplicable` on `n ≥ 2^30`: `536870912 ≥ 1073741824` false |
| G5 | Replace `Prime(q)` by `Ne(q, 3329)` | ML-KEM deployed: `Inapplicable`, both `n ≥ 2^29` and `q ≠ 3329` refuted; ML-DSA deployed: `Ne(8380417, 3329)` discharged, sole violation is the degree `n ≥ 2^30` |

G1's pending count changed from 2 to 1 because `Pow2Le` is now decided exactly.

---

## 11. Differential oracle

An independent brute-force oracle in the test uses `i128`/`u128` and a
binary-search integer square root. Domain and counts:

| Family | Domain | Checks |
|---|---|---|
| `Ge`, `Le`, `Eq`, `Ne`, `IsPowerOfTwo` | `n, q ∈ 0..=64` | `65 · 65 · 5 = 21 125` |
| `Prime` (exact `isqrt` witness) | `q ∈ 0..=64` | `65` |
| `Pow2Le` exact agreement (witness varied) | `q ∈ 0..=64`, `exp, m ∈ 0..=7` | `65 · 8 · 8 = 4 160` |

Total: **25 350** oracle checks. The test reports
`test i_differential_oracle_agrees_on_supported_hypotheses ... ok`.

---

## 12. Boundary, overflow and JSON evidence

* `q = 13n` passes the lower bound; `q = 13n − 1` is a checked `Le` violation.
* `n = 2^29` passes `n ≥ 2^29`; `n = 2^29 − 1` is a checked `Ge` violation.
* `256 ≤ 2^8` discharges; `257 ≤ 2^8` is a checked `Pow2Le` violation.
* `2^200`, `13 · u128::MAX`, and `0 − 1` all yield `Pending` with overflow /
  underflow reasons; none wraps or panics.
* `Verdict` (both `Applicable` and `Inapplicable`) and the `Mechanism` produced
  by `to_mechanism` round-trip through `crate::tools::json` and compare equal.

---

## 13. Trust boundary and residual obligations

(i) **Numerically checked premises.** For the P01 key-recovery families the
fragment exactly checks: the degree bound `n ≥ 2^29` (KEM) or `n ≥ 2^30`
(KEM-message, DSA), `n` a power of two, the modulus lower bound
`13n ≤ q` (KEM) or `32736n ≤ q` (DSA), the upper bound `q ≤ 2^n` exactly on
`u128` operands, and primality of `q` via verified trial division.

(ii) **Unrepresented premises.** Family membership `p ∈ parameterSets`, the
scheme semantics and the computational model are **correspondence
obligations**, and the `SolvesAllInstancesButFraction …` statement is the
**conclusion**. None is a premise the numeric checker discharges. Any
`Applicable` verdict is therefore scoped to the numeric fragment.

(iii) **No security conclusion.** Nothing here establishes a cryptographic
security conclusion, a runtime, or an attack. `Inapplicable` on the deployed
ML-KEM/ML-DSA parameters is a statement about the *numeric* antecedent of this
particular formalisation, not a security claim about the deployed schemes.

(iv) **Residual obligations.**

* **No Lean soundness theorem for the fragment.** The exact `Pow2Le` decision
  procedure is implemented and tested in Rust; a Lean soundness theorem for this
  fragment remains a separate, still-open obligation. Nothing here claims it.
* **No external theorem replay.** `validation()` records that the source theorem
  was checked elsewhere; this module does not replay Lean/HOL.
* Primality is capped at `2^40` and requires the exact `isqrt` bound; outside
  that it is `Pending`. No bigint was written and no dependency was added.
* The canonical encodings introduced for content identity are a storage
  identity, not a semantic-equivalence proof.
