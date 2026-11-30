# RV.22 — contract module with negative controls

Status: **done**. New file `verification/tnps/Contracts.lean` (imports `Ale01b`,
`Ale04`). Three contracts, proved for both encoders where the vocabulary permits,
plus two machine-checked negative controls that the axiom audit cannot give.

Write set: `verification/tnps/Contracts.lean`, this receipt.

## 1. The contracts

The acceptance-critical direction for a checker that bit-blasts the **negation**
of a goal is *countermodel preservation*, not `Sat → eval = false` (a broken
encoder emitting the empty clause satisfies the latter vacuously).

**(i) Countermodel preserving** (G1 / `Ale01b` vocabulary):

```lean
def CountermodelPreserving (enc : G1.Term → G1.Cnf) : Prop :=
  ∀ (t : G1.Term) (ρ : Nat → Nat),
    G1.HasTy t G1.Ty.bool → Ale01b.WidthsOK t →
    G1.evalBool ρ t = some false →
    ∃ τ : G1.Assignment, Ale01b.agrees τ ρ ∧ G1.Sat (enc t) τ
```

**(ii) Unsat implies valid** (G1 / `Ale01b` vocabulary):

```lean
def UnsatValid (enc : G1.Term → G1.Cnf) : Prop :=
  ∀ (t : G1.Term),
    G1.HasTy t G1.Ty.bool → Ale01b.WidthsOK t →
    (¬ ∃ τ : G1.Assignment, G1.Sat (enc t) τ) → Ale01b.Valid t
```

**(iii) Acceptance implies validity** (encoder-independent):

```lean
def AcceptsImpliesValid : Prop :=
  ∀ (s : G2.Str) (P : Term), Ale04.checkStr s = some P → Valid P
```

## 2. Instances

### For the independent encoder `Ale01b.rustBlastNeg`

```lean
theorem countermodel_rustBlastNeg : CountermodelPreserving Ale01b.rustBlastNeg :=
  fun t ρ hty hw hev => Ale01b.rustBlastNeg_complete (t := t) (ρ := ρ) hty hw hev

theorem unsatValid_rustBlastNeg : UnsatValid Ale01b.rustBlastNeg :=
  fun t hty hw hun => Ale01b.rustBlastNeg_valid (t := t) hty hw hun
```

### For the `Tnps` concrete encoder `Cert.blast`

`Cert.blast : Term → CNF` lives in the `Tnps` vocabulary, which has `Sat`,
`Unsat`, `Valid`, `HasType`, `eval` but **no `agrees`**. We therefore state the
two contracts in that vocabulary, using `G1.Agrees` as the agreement relation
(the same one `G1.blast_equiv` produces):

```lean
def TnpsUnsatValid (enc : Term → CNF) : Prop :=
  ∀ (t : Term), HasType t Ty.bool → Unsat (enc t) → Valid t

def TnpsCountermodelPreserving (enc : Term → CNF) : Prop :=
  ∀ (t : Term) (ρ : Nat → Nat),
    HasType t Ty.bool →
    eval ρ t = some (.bool false) →
    ∃ τ : G1.Assignment, G1.Agrees τ ρ ∧ Sat (enc t)

theorem tnpsUnsatValid_blast : TnpsUnsatValid Cert.blast :=
  fun t hty hun => Cert.blast_sound_derived t hty hun
```

`tnpsCountermodel_blast : TnpsCountermodelPreserving Cert.blast` is proved from
the existing bridge, with no new hypotheses:

```lean
theorem tnpsCountermodel_blast : TnpsCountermodelPreserving Cert.blast := by
  intro t ρ hty hev
  have htyT : G1.HasTy (Bridge.tT t) G1.Ty.bool := Bridge.hasTy_tT hty
  have htyN : G1.HasTy (G1.Term.not (Bridge.tT t)) G1.Ty.bool := G1.HasTy.not htyT
  have hevF : G1.evalBool ρ (Bridge.tT t) = some false :=
    (Bridge.eval_bool_bridge hty ρ false).mp hev
  have hevT : G1.evalBool ρ (G1.Term.not (Bridge.tT t)) = some true := by
    simp only [G1.evalBool, hevF, Bool.not_false]
  obtain ⟨τ, hsat, hag⟩ :=
    (G1.blast_equiv (G1.Term.not (Bridge.tT t)) ρ htyN).mpr hevT
  refine ⟨τ, hag, ?_⟩
  show Sat (Bridge.tCnf (G1.blast (G1.Term.not (Bridge.tT t))))
  exact (Bridge.sat_tCnf (G1.blast (G1.Term.not (Bridge.tT t)))).mpr ⟨τ, hsat⟩
```

It uses `Bridge.eval_bool_bridge` (`Tnps.eval` ↔ `G1.evalBool` on `tT`),
`G1.blast_equiv` (satisfiability of `blast (¬t)` iff `¬t` true), and
`Bridge.sat_tCnf` (`Tnps.Sat` of `tCnf F` iff `∃ τ, G1.Sat F τ`).

### (iii) Acceptance

```lean
theorem acceptsImpliesValid : AcceptsImpliesValid :=
  fun _s _P h => Ale04.checkStr_sound h
```

`checkStr_sound` (RV.12) is the executable checker's soundness; the contract is
exactly that statement. Note (iii) is encoder-independent: it holds for *both*
encoders, because it is about the checker, not an `enc`.

## 3. Negative controls (the regression protection)

`badEnc := fun _ => [[]]` — the CNF consisting of the single empty clause.

```lean
def badEnc : G1.Term → G1.Cnf := fun _ => [[]]

theorem badEnc_unsat (τ : G1.Assignment) : ¬ G1.Sat (badEnc G1.Term.fls) τ := by
  intro h; exact h.1

theorem badEnc_not_countermodel : ¬ CountermodelPreserving badEnc := by
  intro h
  obtain ⟨τ, _, hsat⟩ := h G1.Term.fls (fun _ => 0) G1.HasTy.fls trivial rfl
  exact badEnc_unsat τ hsat

theorem badEnc_not_unsatValid : ¬ UnsatValid badEnc := by
  intro h
  have hun : ¬ ∃ τ : G1.Assignment, G1.Sat (badEnc G1.Term.fls) τ :=
    fun ⟨τ, hsat⟩ => badEnc_unsat τ hsat
  have hval : Ale01b.Valid G1.Term.fls := h G1.Term.fls G1.HasTy.fls trivial hun
  have := hval (fun _ => 0)
  simp [G1.evalBool] at this
```

Why these are *not* vacuous:

- `badEnc` fails **(i)**: `fls` evaluates to `some false` under the zero
  valuation (and `fls` is well-typed and `WidthsOK`), but `Sat [[]] τ` is false
  for every `τ` (an empty clause has no true literal), so no `τ` can be found.
- `badEnc` fails **(ii)**: `[[]]` *is* unsatisfiable, so the hypothesis `(¬∃ τ,
  Sat …)` holds, while `fls` is not valid (`evalBool ρ fls = some false ≠ some
  true`).

`badEnc` is genuinely refutable, so no alternative broken encoder is needed; the
empty clause is the sharpest test (it is exactly the vacuous case the earlier
`Sat → eval = false` direction would have accepted).

## 4. Verbatim outputs

Build chain in (real) dependency order, all exit code 0:

```
$ ~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean --version
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
Sha256=0  G1=0  Tnps=0  G2=0  G2More=0  Ale01=0  Ale01b=0  Ale02=0  Ale04=0  Contracts=0
```

(`Sha256` must precede `G2More`, which now imports it; the task's listed order
placed `Sha256` after `Ale04`, but the real graph requires it first.)

`#check` and `#print axioms` for the contracts and controls:

```
CountermodelPreserving : (G1.Term → G1.Cnf) → Prop
UnsatValid : (G1.Term → G1.Cnf) → Prop
AcceptsImpliesValid : Prop
countermodel_rustBlastNeg : CountermodelPreserving Ale01b.rustBlastNeg
unsatValid_rustBlastNeg : UnsatValid Ale01b.rustBlastNeg
acceptsImpliesValid : AcceptsImpliesValid
TnpsUnsatValid : (Term → CNF) → Prop
TnpsCountermodelPreserving : (Term → CNF) → Prop
tnpsUnsatValid_blast : TnpsUnsatValid Cert.blast
tnpsCountermodel_blast : TnpsCountermodelPreserving Cert.blast
badEnc : G1.Term → G1.Cnf
badEnc_not_countermodel : ¬CountermodelPreserving badEnc
badEnc_not_unsatValid : ¬UnsatValid badEnc

'Contracts.countermodel_rustBlastNeg' depends on axioms: [propext, Classical.choice, Quot.sound]
'Contracts.unsatValid_rustBlastNeg' depends on axioms: [propext, Classical.choice, Quot.sound]
'Contracts.acceptsImpliesValid' depends on axioms: [propext, Classical.choice, Quot.sound]
'Contracts.tnpsUnsatValid_blast' depends on axioms: [propext, Classical.choice, Quot.sound]
'Contracts.tnpsCountermodel_blast' depends on axioms: [propext, Classical.choice, Quot.sound]
'Contracts.badEnc_not_countermodel' depends on axioms: [propext]
'Contracts.badEnc_not_unsatValid' depends on axioms: [propext]
```

The two negative controls are `Classical.choice`-free. The five positive
instances inherit `Classical.choice` from the underlying theorems (RV.23 found
it enters through the `bval`/`testBit` lemmas, not through `exists_agrees`).

`sorry` scan on `Contracts.lean`: no matches.

`git status --short` (after deleting all `.olean`/`.ilean`):

```
 M verification/tnps/Ale01b.lean
 M verification/tnps/G2More.lean
?? verification/tnps/Contracts.lean
?? verification/tnps/Sha256.lean
```

(plus the receipts).

## 5. What this does NOT establish

- **No Rust refinement (ALE.09).** Neither contract says the Rust binary
  produces the clauses; `Contract`s are properties of the *models*
  `rustBlastNeg` / `Cert.blast`.
- **RV.20 (real-certificate acceptance) is still open.** The contracts are about
  the encoder semantics, not about `checkStr` accepting the committed fixtures.
  The fixture CNF is the Rust emitter's, not `Cert.blast`'s, so acceptance needs
  RV.24.
- **RV.24 (exact encoder) is still open.** `rustBlastNeg` is an independent model
  of `bitblast.rs`; `Contracts` does not prove it byte-identical to the emitter,
  nor equal to `Cert.blast`.
- **`agrees` differs by layer.** The G1/`Ale01b` contracts use `Ale01b.agrees`
  (restricted to `i < 64`, with `WidthsOK`); the `Tnps` contracts use
  `G1.Agrees` and no `WidthsOK` (the `Tnps` side has no width bound). The two
  agreement relations are not proved to coincide. This is the "independent
  statements" the task asked for, not a claim that they are the same predicate.
- **The `Tnps` `eval`↔`G1.evalBool` bridge is on well-typed Boolean terms only**
  (`Bridge.eval_bool_bridge`), which is exactly the contract's hypothesis.
