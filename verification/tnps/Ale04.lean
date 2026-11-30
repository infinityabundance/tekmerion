/-
  Ale04.lean — composing the native word-checker soundness in the model.

  ARCHITECTURE (two layers; see the receipt `research/receipts/ale04-composition.md`)

  * **Layer A (proved here).**  A *relational* checker `ModelAccepts` over a
    list of modelled certificate steps `MStep`.  Each step carries a
    `G2More.TyProp` conclusion (the parsed certificate's term), a translation
    `toTnps` into the abstract logic's `Term`, and a typing witness
    `HasType` for the translated Boolean conclusion.  Rules:

      - `refl`   : conclusion is `eq n t t`;
      - `sym`    : premise `eq n a b`, conclusion `eq n b a`;
      - `trans`  : premises `eq n a b`, `eq n b c`, conclusion `eq n a c`;
      - `congr`  : premise `eq n a b`, conclusion replaces one operand of
                   `add`/`sub` by an equal term;
      - `bitblast`: the attached CNF equals `Cert.blast` of the
                   translated conclusion (which bit-blasts the *negation*), and
                   the attached LRAT hint list is `Ale02.HAccepted` from the
                   canonical initial live set of that CNF, ending with the empty
                   clause.

    `MChecked` checks the steps in order (premises are earlier-step indices,
    as in `G1`/`Cert`), and `ModelAccepts ss i P` additionally requires
    that `P` is exactly the translated conclusion of the step whose id is
    `i` (the certificate's theorem id).

    `mchecked_sound` gives, for every step of a checked list, `HasType … .bool`
    and `Valid …`.  `modelCheck_sound` is the headline: an accepted `P` is
    `Valid`.  `modelCheck_bound` states that `P` is the bound theorem
    step's conclusion.

  * **Layer B (NOT implemented; named gap).**  Composing with
    `G2More.parseCert` on a string requires two things that are deliberately
    not attempted here, and each is a genuine obstruction rather than a skipped
    exercise:

      (a) **Typing bridge.**  `G2More`'s typed terms are `RawTerm` with `Str`
      variable names; the abstract logic uses `Term` with `Nat` names.  The
      translation `toTnps` is given below, but a proof `WellTyped t = true →
      HasType (toTnps t) (tyOf t)` for *all* constructors (not just the `eq`)
      used for the non-vacuity test) is not written, and `toTnps` on `.var`
      uses `nameNat s = s.length`, which is **not** injective — so distinct
      certificate names can collide in the translation.  This is a modelling
      choice, not a proved refinement.

      (b) **Blob decoding + digest correspondence.**  The `bitblast` rule needs
      `cnf = Cert.blast (negated conclusion)`, a *structural* equality with the
      computed `Tnps.CNF`.  The certificate carries the CNF and LRAT as a byte
      payload plus an (uninterpreted) `digestBytes` field; there is (i) no
      byte→`Tnps.CNF` decoder defined here, (ii) no proof that such a decoder
      inverts the canonical DIMACS renderer, and (iii) no connection between
      the declared digest and the payload, because `digestBytes`/SHA-256 is
      modelled as an uninterpreted function with no axioms.  Consequently the
      blob bytes cannot be tied to `Cert.blast` at this layer.

    No string-level `modelCheck : Str → Option _` is therefore claimed; the
    relational `ModelAccepts`/`MChecked` of Layer A is the proved object.

  BUILD (the real chain):
    lean -o G1.olean G1.lean
    LEAN_PATH=. lean -o olean lean
    LEAN_PATH=. lean -o G2.olean G2.lean
    LEAN_PATH=. lean -o G2More.olean G2More.lean
    LEAN_PATH=. lean -o Ale02.olean Ale02.lean
    LEAN_PATH=. lean Ale04.lean

  Lean 4 core only: no Mathlib, no lake, no `sorry`, no `admit`, no `axiom`,
  no `unsafe`, no `native_decide`.
-/

import Tnps
import G2More
import Ale02

namespace Ale04


/-! ## 1. Translation from the parsed certificate terms to the abstract logic -/

/-- Encoding of certificate variable names as abstract variable numbers.
    This is a *fixed modelling choice* (it is not proved injective); the whole
    subsequent development is about the translated terms. -/
def nameNat (s : G2.Str) : Nat := s.length

/-- Translation of `G2More` raw terms into `Term`. -/
def toTnps : G2More.RawTerm → Term
  | .tru => .tru
  | .fls => .fls
  | .not t => .not (toTnps t)
  | .eq n a b => .eq n (toTnps a) (toTnps b)
  | .add n a b => .add n (toTnps a) (toTnps b)
  | .sub n a b => .sub n (toTnps a) (toTnps b)
  | .var n name => .var n (nameNat name)
  | .const n v => .const n v

/-- The translated conclusion of a typed certificate proposition. -/
def toTnpsProp (q : G2More.TyProp) : Term := toTnps q.val.val

/-! ## 2. The canonical initial live set of a CNF -/

/-- The clauses of `F` numbered `k, k+1, …` (an index-carrying LRAT live set). -/
def initLiveFrom : CNF → Nat → Lrat.Live
  | [], _ => []
  | C :: F, k => (k, C) :: initLiveFrom F (k + 1)

/-- The clauses of `F` numbered `0, 1, …` (the initial LRAT live set). -/
def initLive (F : CNF) : Lrat.Live := initLiveFrom F 0

theorem initLiveFrom_cnf (F : CNF) (k : Nat) : (initLiveFrom F k).cnf = F := by
  induction F generalizing k with
  | nil => rfl
  | cons C F ih =>
      show C :: (initLiveFrom F (k + 1)).cnf = C :: F
      rw [ih (k + 1)]

theorem initLive_cnf (F : CNF) : (initLive F).cnf = F := initLiveFrom_cnf F 0

theorem initLiveFrom_id_lt {F : CNF} {k i : Nat} {C : Clause}
    (h : (i, C) ∈ initLiveFrom F k) : i < F.length + k := by
  induction F generalizing k i C with
  | nil => simp [initLiveFrom] at h
  | cons D F ih =>
      simp only [initLiveFrom, List.mem_cons, List.length_cons] at h ⊢
      rcases h with h | h
      · injection h with h1 h2
        subst h1
        omega
      · have hlt := ih h
        omega

theorem initLive_id_lt {F : CNF} {i : Nat} {C : Clause}
    (h : (i, C) ∈ initLive F) : i < F.length := by
  have := initLiveFrom_id_lt (F := F) (k := 0) h
  simpa using this

/-- `blast P` is never the empty CNF (the encoder appends a final unit clause). -/
theorem blast_ne_nil (P : Term) : Cert.blast P ≠ [] := by
  intro h
  have hl : (Cert.blast P).length = 0 := by rw [h]; rfl
  rw [Cert.blast, Bridge.tCnf, List.length_map, G1.blast] at hl
  simp only [List.length_append, List.length_cons, List.length_nil] at hl
  omega

/-! ## 3. Modelled certificate steps and the relational checker -/

inductive MRule where
  | refl
  | sym (p : Nat)
  | trans (p q : Nat)
  | congr (p : Nat)
  | bitblast (cnf : CNF) (lrat : List Ale02.HStep) (fuel : Nat)

def MRule.premises : MRule → List Nat
  | .refl => []
  | .sym p => [p]
  | .trans p q => [p, q]
  | .congr p => [p]
  | .bitblast .. => []

structure MStep where
  id : Nat
  rule : MRule
  concl : G2More.TyProp
  hty : HasType (toTnps concl.val.val) .bool

def MStep.premises (s : MStep) : List Nat := s.rule.premises

def conclOf (s : MStep) : Term := toTnps s.concl.val.val

def atConcl (ss : List MStep) (p : Nat) : Option Term :=
  (ss[p]?).map conclOf

/-- The rule check against the earlier steps. -/
def ShapeOK (ss : List MStep) (s : MStep) : Prop :=
  match s.rule with
  | .refl => ∃ n t, conclOf s = Term.eq n t t
  | .sym p =>
      ∃ n a b, atConcl ss p = some (Term.eq n a b) ∧
        conclOf s = Term.eq n b a
  | .trans p q =>
      ∃ n a b c, atConcl ss p = some (Term.eq n a b) ∧
        atConcl ss q = some (Term.eq n b c) ∧
        conclOf s = Term.eq n a c
  | .congr p =>
      ∃ n a b op t slot,
        atConcl ss p = some (Term.eq n a b) ∧
        conclOf s = (match slot with
          | true => Term.eq n (Term.mkBin op n a t) (Term.mkBin op n b t)
          | false => Term.eq n (Term.mkBin op n t a) (Term.mkBin op n t b))
  | .bitblast cnf lrat fuel =>
      cnf = Cert.blast (conclOf s) ∧
      ∃ L, Ale02.HAccepted fuel lrat (initLive cnf) L ∧
        ([] : Clause) ∈ L.cnf

/-- The sequential checker: each step is checked against the steps before it.
    Premise indices therefore point backwards, so the checked DAG is acyclic by
    construction (as in `Cert.Checked`). -/
inductive MChecked : List MStep → Prop where
  | nil : MChecked []
  | snoc (ss : List MStep) (s : MStep) :
      MChecked ss →
      (∀ p ∈ s.premises, p < ss.length) →
      ShapeOK ss s →
      MChecked (ss ++ [s])

/-- Premise facts from the induction hypothesis. -/
theorem mpremise_facts {ss : List MStep}
    (ih : ∀ s ∈ ss, HasType (conclOf s) .bool ∧ Valid (conclOf s))
    {p : Nat} {T : Term} (h : atConcl ss p = some T) :
    HasType T .bool ∧ Valid T := by
  unfold atConcl at h
  cases hg : ss[p]? with
  | none =>
      rw [hg] at h
      simp at h
  | some s =>
      rw [hg] at h
      have hT : T = conclOf s := (Option.some.inj h).symm
      subst hT
      exact ih s (List.mem_of_getElem? hg)

/-- **Layer A soundness.**  Every step of a checked certificate has a
    well-typed Boolean conclusion that is valid in the abstract logic. -/
theorem mchecked_sound :
    ∀ {ss : List MStep}, MChecked ss →
      ∀ s ∈ ss, HasType (conclOf s) .bool ∧ Valid (conclOf s) := by
  intro ss h
  induction h with
  | nil => intro s hs; simp at hs
  | snoc ss s hchk hpre hshape ih =>
      intro x hx
      rcases List.mem_append.mp hx with hx | hx
      · exact ih x hx
      · have hxs : x = s := List.mem_singleton.mp hx
        rw [hxs]
        obtain ⟨id, rule, concl, hty⟩ := s
        refine ⟨hty, ?_⟩
        show Valid (toTnps concl.val.val)
        cases rule with
        | refl =>
            obtain ⟨n, t, hc⟩ := hshape
            have hct : toTnps concl.val.val = Term.eq n t t := hc
            rw [hct] at hty ⊢
            cases hty with
            | eq ha hb => exact (valid_eq_iff ha hb).mpr (fun _ => rfl)
        | sym p =>
            obtain ⟨n, a, b, hprem, hc⟩ := hshape
            obtain ⟨hpty, hpv⟩ := mpremise_facts ih hprem
            have hct : toTnps concl.val.val = Term.eq n b a := hc
            rw [hct] at hty ⊢
            cases hty with
            | eq hb ha =>
                cases hpty with
                | eq ha' hb' =>
                    rw [valid_eq_iff hb ha]
                    intro ρ
                    exact ((valid_eq_iff ha' hb').mp hpv ρ).symm
        | trans p q =>
            obtain ⟨n, a, b, c, hprem1, hprem2, hc⟩ := hshape
            obtain ⟨hty1, hv1⟩ := mpremise_facts ih hprem1
            obtain ⟨hty2, hv2⟩ := mpremise_facts ih hprem2
            have hct : toTnps concl.val.val = Term.eq n a c := hc
            rw [hct] at hty ⊢
            cases hty with
            | eq ha hc' =>
                cases hty1 with
                | eq ha' hb' =>
                    cases hty2 with
                    | eq hb'' hc'' =>
                        rw [valid_eq_iff ha hc']
                        intro ρ
                        exact ((valid_eq_iff ha' hb').mp hv1 ρ).trans
                          ((valid_eq_iff hb'' hc'').mp hv2 ρ)
        | congr p =>
            obtain ⟨n, a, b, op, t, slot, hprem, hc⟩ := hshape
            obtain ⟨hpty, hpv⟩ := mpremise_facts ih hprem
            cases hpty with
            | eq ha hb =>
                have hv : ∀ ρ : Nat → Nat, eval ρ a = eval ρ b :=
                  (valid_eq_iff ha hb).mp hpv
                cases slot with
                | true =>
                    have hct : toTnps concl.val.val =
                        Term.eq n (Term.mkBin op n a t) (Term.mkBin op n b t) := hc
                    rw [hct] at hty ⊢
                    cases hty with
                    | eq hL hR =>
                        rw [valid_eq_iff hL hR]
                        intro ρ
                        cases op <;>
                          simp [Term.mkBin, eval, hv ρ]
                | false =>
                    have hct : toTnps concl.val.val =
                        Term.eq n (Term.mkBin op n t a) (Term.mkBin op n t b) := hc
                    rw [hct] at hty ⊢
                    cases hty with
                    | eq hL hR =>
                        rw [valid_eq_iff hL hR]
                        intro ρ
                        cases op <;>
                          simp [Term.mkBin, eval, hv ρ]
        | bitblast cnf lrat fuel =>
            obtain ⟨hcnf, L, hacc, hempty⟩ := hshape
            have hun : Unsat cnf :=
              Ale02.hint_checker_sound (initLive_cnf cnf) hacc hempty
            rw [hcnf] at hun
            exact Cert.blast_sound_derived _ hty hun

/-! ## 4. Bound theorem: the returned proposition is the named one -/

def theoremStep : List MStep → Nat → Option MStep
  | [], _ => none
  | s :: ss, i => if s.id = i then some s else theoremStep ss i

theorem theoremStep_mem : ∀ {ss : List MStep} {i : Nat} {s : MStep},
    theoremStep ss i = some s → s ∈ ss
  | [], i, s, h => by simp [theoremStep] at h
  | x :: xs, i, s, h => by
      simp only [theoremStep] at h
      by_cases hx : x.id = i
      · rw [if_pos hx] at h
        rw [Option.some.injEq] at h
        subst h
        exact List.mem_cons_self ..
      · rw [if_neg hx] at h
        exact List.mem_cons_of_mem _ (theoremStep_mem h)

/-- Relational model checker: the certificate is checked and the returned
    proposition is exactly the translated conclusion of the theorem step. -/
def ModelAccepts (ss : List MStep) (i : Nat) (P : Term) : Prop :=
  MChecked ss ∧ ∃ s, theoremStep ss i = some s ∧ P = conclOf s

/-- **Headline (Layer A).**  An accepted proposition is valid. -/
theorem modelCheck_sound {ss : List MStep} {i : Nat} {P : Term}
    (h : ModelAccepts ss i P) : Valid P := by
  obtain ⟨hc, s, hs, rfl⟩ := h
  exact (mchecked_sound hc s (theoremStep_mem hs)).2

/-- **Bound property.**  The returned proposition is exactly the translated
    conclusion of the certificate's theorem step.  This is not automatic for a
    checker that merely returns *some* valid theorem: it is part of the
    acceptance relation (`∃ s, theoremStep ss i = some s ∧ P = conclOf s`). -/
theorem modelCheck_bound {ss : List MStep} {i : Nat} {P : Term}
    (h : ModelAccepts ss i P) :
    ∃ s, theoremStep ss i = some s ∧ P = conclOf s := h.2

/-! ## 5. A reusable composition lemma (G1 + Ale02 + Tnps) -/

/-- The `bitblast` rule, discharged: a canonical CNF for the negated conclusion
    plus an accepted hint-directed LRAT refutation of it implies validity. -/
theorem bitblast_rule_sound (P : Term) (hty : HasType P .bool)
    (cnf : CNF) (lrat : List Ale02.HStep) (fuel : Nat) (L : Lrat.Live)
    (hcnf : cnf = Cert.blast P)
    (hacc : Ale02.HAccepted fuel lrat (initLive cnf) L)
    (hempty : ([] : Clause) ∈ L.cnf) :
    Valid P := by
  have hun : Unsat cnf :=
    Ale02.hint_checker_sound (initLive_cnf cnf) hacc hempty
  rw [hcnf] at hun
  exact Cert.blast_sound_derived P hty hun

/-! ## 6. Hostile inputs (the checker refuses them) -/

/-- A step with the trivial Boolean conclusion `true`, for tests. -/
def truStep (id : Nat) (r : MRule) : MStep :=
  { id := id, rule := r, concl := G2More.conclTru, hty := HasType.tru }

/-- Inversion for a single-step checked list. -/
theorem mchecked_inv {ss : List MStep} (h : MChecked ss) :
    ss = [] ∨ ∃ (pre : List MStep) (s : MStep),
      ss = pre ++ [s] ∧ MChecked pre ∧
      (∀ p ∈ s.premises, p < pre.length) ∧ ShapeOK pre s := by
  cases h with
  | nil => exact Or.inl rfl
  | snoc pre s hc hp hs => exact Or.inr ⟨pre, s, rfl, hc, hp, hs⟩

theorem mchecked_single_inv {s : MStep} (h : MChecked [s]) :
    (∀ p ∈ s.premises, p < 0) ∧ ShapeOK [] s := by
  rcases mchecked_inv h with hnil | ⟨pre, s', heq, hc, hp, hshape⟩
  · exact absurd hnil (by simp)
  · have hlen := congrArg List.length heq
    simp only [List.length_singleton, List.length_append] at hlen
    have hpre0 : pre = [] := List.eq_nil_of_length_eq_zero (by omega)
    subst hpre0
    have heq2 : [s] = [s'] := by simpa using heq
    have hss : s = s' := (List.cons.inj heq2).1
    subst hss
    exact ⟨hp, hshape⟩

/-- **Hostile 1: dangling premise.**  A `sym` step whose premise index is past
    the end of the (empty) prefix is refused. -/
theorem hostile_dangling : ¬ MChecked [truStep 1 (.sym 5)] := by
  intro h
  obtain ⟨hpre, _⟩ := mchecked_single_inv h
  have h5 : (5 : Nat) < 0 :=
    hpre 5 (by simp [MStep.premises, MRule.premises, truStep])
  omega

/-- **Hostile 2: CNF blob does not match `blast`.**  A `bitblast` step whose CNF
    is empty cannot be accepted, since `blast P` is never empty. -/
theorem hostile_cnf {P : Term} :
    ¬ ModelAccepts [truStep 1 (.bitblast [] [] 0)] 1 P := by
  intro h
  obtain ⟨_, hshape⟩ := mchecked_single_inv h.1
  simp only [ShapeOK, truStep] at hshape
  have hcnf : ([] : CNF) = Cert.blast (conclOf (truStep 1 (.bitblast [] [] 0))) :=
    hshape.1
  exact blast_ne_nil _ hcnf.symm

/-- A `bitblast` step whose LRAT deletes an id equal to the CNF length (so the
    id is not in the canonical initial live set). -/
def perturbStep : MStep :=
  truStep 1
    (.bitblast (Cert.blast Term.tru)
      [Ale02.HStep.del (Cert.blast Term.tru).length] 0)

/-- **Hostile 3: perturbed LRAT.**  A deletion of an absent id is refused by
    `Ale02.HAccepted`. -/
theorem hostile_lrat {P : Term} :
    ¬ ModelAccepts [perturbStep] 1 P := by
  intro h
  obtain ⟨_, hshape⟩ := mchecked_single_inv h.1
  simp only [ShapeOK, perturbStep, truStep] at hshape
  obtain ⟨hcnf, L, hacc, hempty⟩ := hshape
  have hlive : ∃ C, ((Cert.blast Term.tru).length, C)
      ∈ initLive (Cert.blast Term.tru) :=
    Ale02.haccepted_del_live hacc
  obtain ⟨C, hC⟩ := hlive
  have hid := initLive_id_lt hC
  omega

/-! ## 7. Non-vacuity: the checker accepts a genuine certificate step -/

/-- The reflexive equation `eq bv1 (var bv1 x) (var bv1 x)`. -/
def eqXX : G2More.RawTerm := .eq 1 (.var 1 ['x']) (.var 1 ['x'])

theorem eqXX_wt : G2More.WellTyped eqXX = true := by decide

theorem eqXX_width : G2More.widthOf eqXX = none := rfl

/-- The typed proposition `eq bv1 (var bv1 x) (var bv1 x)`. -/
def eqXXProp : G2More.TyProp := ⟨⟨eqXX, eqXX_wt⟩, eqXX_width⟩

/-- Its typing witness (both operands are `bv1` variables). -/
def eqXX_hty : HasType (toTnps eqXXProp.val.val) .bool :=
  HasType.eq
    (HasType.var 1 (by omega) (by omega))
    (HasType.var 1 (by omega) (by omega))

/-- A checked `refl` step concluding `eq bv1 x x`. -/
def reflXX : MStep := ⟨1, .refl, eqXXProp, eqXX_hty⟩

theorem reflXX_shape : ShapeOK [] reflXX :=
  ⟨1, Term.var 1 1, rfl⟩

theorem mchecked_reflXX : MChecked [reflXX] := by
  have hpre : ∀ p ∈ reflXX.premises, p < ([] : List MStep).length := by
    simp [MStep.premises, MRule.premises, reflXX]
  exact MChecked.snoc [] reflXX MChecked.nil hpre reflXX_shape

/-- Non-vacuity: `[reflXX]` is genuinely accepted, and the returned proposition is
    its own conclusion. -/
theorem accepts_reflXX : ModelAccepts [reflXX] 1 (conclOf reflXX) := by
  refine ⟨mchecked_reflXX, reflXX, ?_, rfl⟩
  simp [theoremStep, reflXX]

/-- Consequently the checker does produce a valid proposition on this input. -/
theorem nonvacuous : Valid (conclOf reflXX) := modelCheck_sound accepts_reflXX

end Ale04

/-! ## 8. Self-checks printed on every compile -/

#check @Ale04.modelCheck_sound
#check @Ale04.modelCheck_bound
#check @Ale04.bitblast_rule_sound
#check @Ale04.hostile_dangling
#check @Ale04.hostile_cnf
#check @Ale04.hostile_lrat
#check @Ale04.accepts_reflXX
#check @Ale04.nonvacuous

#print axioms Ale04.modelCheck_sound
#print axioms Ale04.modelCheck_bound
#print axioms Ale04.bitblast_rule_sound
#print axioms Ale04.hostile_dangling
#print axioms Ale04.hostile_cnf
#print axioms Ale04.hostile_lrat
#print axioms Ale04.accepts_reflXX
#print axioms Ale04.nonvacuous
