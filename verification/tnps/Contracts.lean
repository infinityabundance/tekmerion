/-
  Contracts.lean — the two-axis soundness contract for a bit-blaster encoder,
  plus the acceptance contract, with independent statements and negative
  controls (RV.22).

  The *acceptance-critical* property of a checker that bit-blasts the
  **negation** of a goal and refutes the resulting CNF is not "satisfiable ⇒ P
  false" (which a broken encoder emitting the empty clause satisfies vacuously);
  it is:

    * `CountermodelPreserving enc` — every valuation making `P` false extends to
      a CNF assignment (agreeing with it) that satisfies `enc P`; and
    * `UnsatValid enc` — if `enc P` has no model then `P` is valid.

  These two are inter-derivable by classical logic, but we state and prove both
  explicitly, over **two** encoders:

    * `Ale01b.rustBlastNeg` (the independent model of `src/native/bitblast.rs`),
      in the `G1`/`Ale01b` vocabulary (`G1.Sat`, `Ale01b.agrees`,
      `Ale01b.WidthsOK`, `Ale01b.Valid`); and
    * `Cert.blast` (the `Tnps` concrete encoder), in the `Tnps` vocabulary
      (`Sat`, `Unsat`, `Valid`), with `G1.Agrees` as the agreement relation
      (there is no `Tnps`-level `agrees`).

  The **negative controls** (`badEnc := fun _ => [[]]`) show the contracts are
  not vacuous: the empty-clause encoder fails *both*.

  Boundary: the Rust emitter is still not proved to produce these clauses
  (ALE.09); RV.20 real-certificate acceptance and RV.24 exact encoder remain
  open.
-/

import Ale01b
import Ale04

namespace Contracts

/-! ## 1. The contracts (G1 / Ale01b vocabulary) -/

/-- **(i) Countermodel preservation.**  For every Boolean term `t` in the
    admitted width fragment, every valuation `ρ` making `t` false has a CNF
    assignment `τ` that agrees with `ρ` and satisfies `enc t`.  This is the
    contrapositive of "unsatisfiable ⇒ valid", and — unlike `Sat → eval = false`
    — it is *not* satisfied by an encoder that emits the empty clause. -/
def CountermodelPreserving (enc : G1.Term → G1.Cnf) : Prop :=
  ∀ (t : G1.Term) (ρ : Nat → Nat),
    G1.HasTy t G1.Ty.bool → Ale01b.WidthsOK t →
    G1.evalBool ρ t = some false →
    ∃ τ : G1.Assignment, Ale01b.agrees τ ρ ∧ G1.Sat (enc t) τ

/-- **(ii) Unsat implies valid.**  If `enc t` has no satisfying assignment then
    every valuation makes `t` true. -/
def UnsatValid (enc : G1.Term → G1.Cnf) : Prop :=
  ∀ (t : G1.Term),
    G1.HasTy t G1.Ty.bool → Ale01b.WidthsOK t →
    (¬ ∃ τ : G1.Assignment, G1.Sat (enc t) τ) → Ale01b.Valid t

/-- **(iii) Acceptance implies validity** (encoder-independent): a checker that
    returns `P` from a certificate string only does so for valid `P`. -/
def AcceptsImpliesValid : Prop :=
  ∀ (s : G2.Str) (P : Term), Ale04.checkStr s = some P → Valid P

/-! ## 2. Instances for the independent encoder `rustBlastNeg` -/

theorem countermodel_rustBlastNeg :
    CountermodelPreserving Ale01b.rustBlastNeg :=
  fun t ρ hty hw hev => Ale01b.rustBlastNeg_complete (t := t) (ρ := ρ) hty hw hev

theorem unsatValid_rustBlastNeg :
    UnsatValid Ale01b.rustBlastNeg :=
  fun t hty hw hun => Ale01b.rustBlastNeg_valid (t := t) hty hw hun

theorem acceptsImpliesValid : AcceptsImpliesValid :=
  fun _s _P h => Ale04.checkStr_sound h

/-! ## 3. Contracts in the `Tnps` vocabulary, for `Cert.blast` -/

/-- **(ii′) `Tnps` unsat-implies-valid**, for the concrete `Cert.blast`. -/
def TnpsUnsatValid (enc : Term → CNF) : Prop :=
  ∀ (t : Term), HasType t Ty.bool → Unsat (enc t) → Valid t

/-- **(i′) `Tnps` countermodel preservation**, for the concrete `Cert.blast`.
    The agreement relation is `G1.Agrees` (the `Tnps` layer has no `agrees` of
    its own); `Tnps.eval` and `G1.evalBool` agree on Boolean terms through
    `Bridge.eval_bool_bridge`. -/
def TnpsCountermodelPreserving (enc : Term → CNF) : Prop :=
  ∀ (t : Term) (ρ : Nat → Nat),
    HasType t Ty.bool →
    eval ρ t = some (.bool false) →
    ∃ τ : G1.Assignment, G1.Agrees τ ρ ∧ Sat (enc t)

theorem tnpsUnsatValid_blast : TnpsUnsatValid Cert.blast :=
  fun t hty hun => Cert.blast_sound_derived t hty hun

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

/-! ## 4. Negative controls: the empty-clause encoder fails both contracts -/

/-- The canonical broken encoder: always the single empty clause. -/
def badEnc : G1.Term → G1.Cnf := fun _ => [[]]

/-- `[[]]` has no model: an empty clause is unsatisfiable. -/
theorem badEnc_unsat (τ : G1.Assignment) : ¬ G1.Sat (badEnc G1.Term.fls) τ := by
  intro h
  exact h.1

/-- `badEnc` **violates** countermodel preservation: `fls` is false under the
    zero valuation, but there is no model of `[[]]` to extend to. -/
theorem badEnc_not_countermodel : ¬ CountermodelPreserving badEnc := by
  intro h
  obtain ⟨τ, _, hsat⟩ :=
    h G1.Term.fls (fun _ => 0) G1.HasTy.fls trivial rfl
  exact badEnc_unsat τ hsat

/-- `badEnc` **violates** unsat-implies-valid: `[[]]` is unsatisfiable, yet
    `fls` is not valid. -/
theorem badEnc_not_unsatValid : ¬ UnsatValid badEnc := by
  intro h
  have hun : ¬ ∃ τ : G1.Assignment, G1.Sat (badEnc G1.Term.fls) τ :=
    fun ⟨τ, hsat⟩ => badEnc_unsat τ hsat
  have hval : Ale01b.Valid G1.Term.fls :=
    h G1.Term.fls G1.HasTy.fls trivial hun
  have := hval (fun _ => 0)
  simp [G1.evalBool] at this

/-! ## 5. Self-checks -/

#check @Contracts.CountermodelPreserving
#check @Contracts.UnsatValid
#check @Contracts.AcceptsImpliesValid
#check @Contracts.countermodel_rustBlastNeg
#check @Contracts.unsatValid_rustBlastNeg
#check @Contracts.acceptsImpliesValid
#check @Contracts.TnpsUnsatValid
#check @Contracts.TnpsCountermodelPreserving
#check @Contracts.tnpsUnsatValid_blast
#check @Contracts.tnpsCountermodel_blast
#check @Contracts.badEnc
#check @Contracts.badEnc_not_countermodel
#check @Contracts.badEnc_not_unsatValid

#print axioms Contracts.countermodel_rustBlastNeg
#print axioms Contracts.unsatValid_rustBlastNeg
#print axioms Contracts.acceptsImpliesValid
#print axioms Contracts.tnpsUnsatValid_blast
#print axioms Contracts.tnpsCountermodel_blast
#print axioms Contracts.badEnc_not_countermodel
#print axioms Contracts.badEnc_not_unsatValid

end Contracts
