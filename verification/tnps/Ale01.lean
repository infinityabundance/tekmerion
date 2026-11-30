/-
  Ale01.lean — ALE.01: encoder representation correspondence (invariance core).

  WHAT THIS IS.  The production encoder `src/native/bitblast.rs` differs from
  `G1.blast` in several representational choices.  This file proves the
  invariance lemmas that any correspondence proof needs, and then combines them
  into a concrete `rustStyle` transformation of `G1.blast`:

    1. `sat_rename` / `satis_rename`: renaming variables by an injective `ρ`
       preserves satisfaction (and satisfiability).  The fixed-assignment form
       only needs a total `τ'` with `τ' (ρ v) = τ v`; the existential form uses
       injectivity to build the inverse witness.
    2. `sat_perm`: permuting the clause list preserves satisfaction.
    3. `sat_dup`: adding a clause already present preserves satisfaction.
    4. `sat_pin_true` / `sat_pin_false`: appending a unit clause that pins a
       variable **not mentioned by the CNF** to `true` / `false` preserves
       satisfiability.
    5. `satis_unused_aux`: appending a CNF over fresh (`av`-style) auxiliaries
       preserves satisfiability, using the `Prim` machinery of `G1`.
    6. `rustStyle` and `rustStyle_equiv`: a concrete composite of 1–5 applied to
       `G1.blast t`, for **every** `Term`; the declared modelled fragment is
       `RS` (below): Boolean terms built from `tru`, `fls`, `not`, and `eq` over
       word terms `RW` built from `var`, `const`, and `add`.

  WHAT IS MODELLED (in `rustStyle`).  Variable renaming (`shift v = v + 1`,
  modelling the Rust encoder's own fresh-variable numbering rather than G1's
  even/odd namespaces); clause-list permutation (`List.reverse`, modelling the
  fact that clause emission order is irrelevant to satisfiability); and the
  addition of a unit clause pinning a fresh variable `0` (the satisfiability-
  neutral pin used for the top-level assertion).

  WHAT IS **NOT** MODELLED (declared boundary).
    * `src/native/bitblast.rs` is **not** proved to emit these clauses; that is
      ALE.09 and is not attempted here.
    * The exact clause emission order is not modelled (only permutation
      invariance is proved).
    * The `or` decomposition inside Rust's `majority` is not modelled; the
      gate-clause sets of `G1` are used as the object language.
    * The top-level assertion `top.neg()` is not modelled as such.  `G1.blast`
      asserts the positive output literal; `rustStyle` adds a fresh,
      satisfiability-neutral pin rather than the negated top literal.  The
      equivalence proved is one of *satisfiability*, not of the exact top
      polarity.
    * For a bare `add`/`sub`/`var`/`const` term, `G1.blast` is the dummy
      Boolean encoding (`[[Lit.pos 0]]`); `rustStyle_equiv` still holds, but it
      says nothing about the real adder emitter (whose proof lives in
      `G1.blastAdd`/`blastSub`).  The modelled Boolean fragment is `RS`.

  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
  no `unsafe`, no `native_decide`.
-/

import G1

namespace Ale01

open G1

attribute [local instance] Classical.propDecidable

/-! ## 1. Renaming variables -/

/-- Rename the variable of a literal. -/
def renameLit (ρ : Nat → Nat) : Lit → Lit
  | .pos v => .pos (ρ v)
  | .neg v => .neg (ρ v)

/-- Rename every literal of a clause. -/
def renameClause (ρ : Nat → Nat) (C : Clause) : Clause :=
  C.map (renameLit ρ)

/-- Rename every variable of a CNF. -/
def renameCnf (ρ : Nat → Nat) (F : Cnf) : Cnf :=
  F.map (renameClause ρ)

@[simp] theorem renameLit_var (ρ : Nat → Nat) (l : Lit) :
    (renameLit ρ l).var = ρ l.var := by
  cases l <;> rfl

/-- The renamed literal has the original truth value under the agreeing
    assignment `τ'` (with `τ' (ρ v) = τ v` for every `v`). -/
theorem eval_renameLit {ρ : Nat → Nat} {τ τ' : Assignment}
    (h : ∀ v, τ' (ρ v) = τ v) (l : Lit) :
    (renameLit ρ l).eval τ' = l.eval τ := by
  cases l with
  | pos v => simp [renameLit, h v]
  | neg v => simp [renameLit, h v]

/-- Clause satisfaction is preserved under renaming with an agreeing
    assignment. -/
theorem csat_renameClause {ρ : Nat → Nat} {τ τ' : Assignment}
    (h : ∀ v, τ' (ρ v) = τ v) (C : Clause) :
    CSat (renameClause ρ C) τ' ↔ CSat C τ := by
  rw [csat_exists, csat_exists]
  constructor
  · rintro ⟨l, hl, he⟩
    obtain ⟨m, hm, rfl⟩ := List.mem_map.mp hl
    exact ⟨m, hm, by rwa [eval_renameLit h m] at he⟩
  · rintro ⟨m, hm, he⟩
    exact ⟨renameLit ρ m, List.mem_map.mpr ⟨m, hm, rfl⟩,
      by rw [eval_renameLit h m]; exact he⟩

/-- `sat_rename`: satisfaction is invariant under renaming, provided the two
    assignments agree along `ρ`.  No injectivity is needed for this form. -/
theorem sat_rename {ρ : Nat → Nat} {F : Cnf} {τ τ' : Assignment}
    (h : ∀ v, τ' (ρ v) = τ v) :
    Sat F τ ↔ Sat (renameCnf ρ F) τ' := by
  rw [sat_forall, sat_forall]
  constructor
  · intro hF C hC
    obtain ⟨D, hD, rfl⟩ := List.mem_map.mp hC
    exact (csat_renameClause h D).mpr (hF D hD)
  · intro hF D hD
    exact (csat_renameClause h D).mp
      (hF (renameClause ρ D) (List.mem_map.mpr ⟨D, hD, rfl⟩))

/-- Forward direction at a fixed assignment. -/
theorem sat_rename_forward {ρ : Nat → Nat} {F : Cnf} {τ τ' : Assignment}
    (hag : ∀ v, τ' (ρ v) = τ v) (h : Sat F τ) :
    Sat (renameCnf ρ F) τ' :=
  (sat_rename hag).mp h

/-- Converse direction on the image: the assignment `τ' ∘ ρ` satisfies the
    original CNF. -/
theorem sat_rename_back {ρ : Nat → Nat} {F : Cnf} {τ' : Assignment}
    (h : Sat (renameCnf ρ F) τ') : Sat F (fun v => τ' (ρ v)) :=
  (sat_rename (F := F) (τ := fun v => τ' (ρ v)) (τ' := τ')
    (by intro v; rfl)).mpr h

/-- A canonical preimage under an injective `ρ` (uses `Classical.choice`). -/
noncomputable def invFun (ρ : Nat → Nat) (_h : Function.Injective ρ) (w : Nat) : Nat :=
  if hw : ∃ v, ρ v = w then Classical.choose hw else 0

theorem invFun_apply {ρ : Nat → Nat} (h : Function.Injective ρ) (v : Nat) :
    invFun ρ h (ρ v) = v := by
  unfold invFun
  have hw : ∃ u, ρ u = ρ v := ⟨v, rfl⟩
  rw [dif_pos hw]
  exact h (Classical.choose_spec hw)

/-- The literal `τ ∘ ρ⁻¹` form of renaming. -/
theorem sat_rename_inv {ρ : Nat → Nat} (hρ : Function.Injective ρ)
    (F : Cnf) (τ : Assignment) :
    Sat F τ ↔ Sat (renameCnf ρ F) (fun w => τ (invFun ρ hρ w)) :=
  sat_rename (by intro v; rw [invFun_apply hρ v])

/-- `satis_rename`: for an injective renaming, satisfiability is invariant. -/
theorem satis_rename {ρ : Nat → Nat} (hρ : Function.Injective ρ) (F : Cnf) :
    Satis F ↔ Satis (renameCnf ρ F) := by
  constructor
  · rintro ⟨τ, hτ⟩
    exact ⟨fun w => τ (invFun ρ hρ w), (sat_rename_inv hρ F τ).mp hτ⟩
  · rintro ⟨τ', hτ'⟩
    exact ⟨fun v => τ' (ρ v), sat_rename_back hτ'⟩

/-! ## 2. Clause permutation -/

/-- `sat_perm`: permuting the clause list preserves satisfaction. -/
theorem sat_perm {F G : Cnf} (hp : F.Perm G) (τ : Assignment) :
    Sat F τ ↔ Sat G τ := by
  rw [sat_forall, sat_forall]
  constructor
  · intro h C hC
    exact h C ((hp.mem_iff).mpr hC)
  · intro h C hC
    exact h C ((hp.mem_iff).mp hC)

theorem sat_perm_forward {F G : Cnf} (hp : F.Perm G) {τ : Assignment}
    (h : Sat F τ) : Sat G τ :=
  (sat_perm hp τ).mp h

theorem sat_perm_back {F G : Cnf} (hp : F.Perm G) {τ : Assignment}
    (h : Sat G τ) : Sat F τ :=
  (sat_perm hp τ).mpr h

/-- Satisfiability is invariant under a clause permutation. -/
theorem satis_perm {F G : Cnf} (hp : F.Perm G) : Satis F ↔ Satis G :=
  ⟨fun ⟨τ, h⟩ => ⟨τ, sat_perm_forward hp h⟩,
   fun ⟨τ, h⟩ => ⟨τ, sat_perm_back hp h⟩⟩

/-! ## 3. Duplicates / set semantics -/

/-- Prepending a clause already present preserves satisfaction. -/
theorem sat_dup {F : Cnf} {C : Clause} (hm : C ∈ F) (τ : Assignment) :
    Sat (C :: F) τ ↔ Sat F τ := by
  constructor
  · intro h
    exact h.2
  · intro h
    exact ⟨sat_mem h hm, h⟩

/-- Appending a clause already present preserves satisfaction. -/
theorem sat_dup_append {F : Cnf} {C : Clause} (hm : C ∈ F) (τ : Assignment) :
    Sat (F ++ [C]) τ ↔ Sat F τ := by
  rw [sat_append]
  constructor
  · intro h
    exact h.1
  · intro h
    exact ⟨h, (sat_single C τ).mpr (sat_mem h hm)⟩

/-! ## 4. Pinning a fresh variable -/

/-- Overriding a variable absent from a clause preserves its satisfaction. -/
theorem csat_override {C : Clause} {v : Nat}
    (hC : ∀ l ∈ C, l.var ≠ v) (α : Assignment) (b : Bool) :
    CSat C (override α v b) ↔ CSat C α := by
  rw [csat_exists, csat_exists]
  constructor
  · rintro ⟨l, hl, he⟩
    exact ⟨l, hl, by rwa [eval_override α v b l (hC l hl)] at he⟩
  · rintro ⟨l, hl, he⟩
    exact ⟨l, hl, by rw [eval_override α v b l (hC l hl)]; exact he⟩

/-- Overriding a variable absent from a CNF preserves its satisfaction. -/
theorem sat_override {F : Cnf} {v : Nat}
    (hF : ∀ C ∈ F, ∀ l ∈ C, l.var ≠ v) (α : Assignment) (b : Bool) :
    Sat F (override α v b) ↔ Sat F α := by
  rw [sat_forall, sat_forall]
  constructor
  · intro h C hC
    exact (csat_override (hF C hC) α b).mp (h C hC)
  · intro h C hC
    exact (csat_override (hF C hC) α b).mpr (h C hC)

theorem sat_pos_pin (α : Assignment) (v : Nat) :
    Sat [[Lit.pos v]] (override α v true) := by
  show CSat [Lit.pos v] (override α v true) ∧ Sat [] (override α v true)
  refine ⟨Or.inl ?_, trivial⟩
  show (Lit.pos v).eval (override α v true) = true
  simp [Lit.eval_pos, override_same]

theorem sat_neg_pin (α : Assignment) (v : Nat) :
    Sat [[Lit.neg v]] (override α v false) := by
  show CSat [Lit.neg v] (override α v false) ∧ Sat [] (override α v false)
  refine ⟨Or.inl ?_, trivial⟩
  show (Lit.neg v).eval (override α v false) = true
  simp [Lit.eval_neg, override_same]

/-- `sat_pin_true`: appending `[[v]]` for a variable `v` absent from `F`
    preserves satisfiability. -/
theorem sat_pin_true {F : Cnf} {v : Nat}
    (hv : ∀ C ∈ F, ∀ l ∈ C, l.var ≠ v) :
    Satis (F ++ [[Lit.pos v]]) ↔ Satis F := by
  constructor
  · rintro ⟨τ, hτ⟩
    exact ⟨τ, (sat_append F [[Lit.pos v]] τ).mp hτ |>.1⟩
  · rintro ⟨τ, hτ⟩
    exact ⟨override τ v true,
      (sat_append F [[Lit.pos v]] (override τ v true)).mpr
        ⟨(sat_override hv τ true).mpr hτ, sat_pos_pin τ v⟩⟩

/-- `sat_pin_false`: appending `[[-v]]` for a variable `v` absent from `F`
    preserves satisfiability. -/
theorem sat_pin_false {F : Cnf} {v : Nat}
    (hv : ∀ C ∈ F, ∀ l ∈ C, l.var ≠ v) :
    Satis (F ++ [[Lit.neg v]]) ↔ Satis F := by
  constructor
  · rintro ⟨τ, hτ⟩
    exact ⟨τ, (sat_append F [[Lit.neg v]] τ).mp hτ |>.1⟩
  · rintro ⟨τ, hτ⟩
    exact ⟨override τ v false,
      (sat_append F [[Lit.neg v]] (override τ v false)).mpr
        ⟨(sat_override hv τ false).mpr hτ, sat_neg_pin τ v⟩⟩

/-! ## 5. Fresh auxiliaries -/

/-- Merge two assignments: keep `α` on `PrimVar k` variables, use `σ`
    elsewhere. -/
noncomputable def merge (k : Nat) (α σ : Assignment) : Assignment :=
  fun m => if _h : PrimVar k m then α m else σ m

/-- Satisfaction depends only on the variables a CNF mentions. -/
theorem sat_congr_vars {F : Cnf} {β α : Assignment}
    (h : ∀ C ∈ F, ∀ l ∈ C, β l.var = α l.var) :
    Sat F β ↔ Sat F α := by
  rw [sat_forall, sat_forall]
  constructor
  · intro hF C hC
    have hb : CSat C β := hF C hC
    rw [csat_exists] at hb
    rw [csat_exists]
    obtain ⟨l, hl, he⟩ := hb
    exact ⟨l, hl, by rwa [eval_congr l (h C hC l hl)] at he⟩
  · intro hF C hC
    have hb : CSat C α := hF C hC
    rw [csat_exists] at hb
    rw [csat_exists]
    obtain ⟨l, hl, he⟩ := hb
    exact ⟨l, hl, by rw [eval_congr l (h C hC l hl)]; exact he⟩

/-- `satis_unused_aux`: appending a satisfiable CNF whose variables are all
    non-`Prim` (fresh `av` auxiliaries) preserves satisfiability of a
    `PrimCnf`. -/
theorem satis_unused_aux {F G : Cnf} {k : Nat}
    (hF : PrimCnf k F)
    (hG : ∀ D ∈ G, ∀ l ∈ D, ¬ PrimVar k l.var)
    (hGsat : Satis G) :
    Satis (F ++ G) ↔ Satis F := by
  constructor
  · rintro ⟨τ, hτ⟩
    exact ⟨τ, (sat_append F G τ).mp hτ |>.1⟩
  · rintro ⟨τ, hτ⟩
    obtain ⟨σ, hσ⟩ := hGsat
    refine ⟨merge k τ σ, (sat_append F G (merge k τ σ)).mpr ⟨?_, ?_⟩⟩
    · exact (sat_congr_vars (β := merge k τ σ) (α := τ) (by
        intro C hC l hl
        simp only [merge]
        rw [dif_pos (hF C hC l hl)])).mpr hτ
    · exact (sat_congr_vars (β := merge k τ σ) (α := σ) (by
        intro C hC l hl
        simp only [merge]
        rw [dif_neg (hG C hC l hl)])).mpr hσ

/-! ## 6. The `rustStyle` instance -/

/-- The renaming used by `rustStyle`: shift every variable by one.  This is
    injective, and it maps V1's even/odd namespaces into `≥ 1`, leaving `0`
    fresh for the pin. -/
def shift (v : Nat) : Nat := v + 1

theorem shift_inj : Function.Injective shift := by
  intro a b h
  unfold shift at h
  omega

/-- Word terms in the declared modelled fragment: `var`, `const`, and `add` of
    two such terms.  (`sub` is deliberately excluded from the declared
    fragment; `G1`'s subtraction has its own proof.) -/
def RW : Term → Prop
  | .var _ _ => True
  | .const _ _ => True
  | .add _ a b => RW a ∧ RW b
  | _ => False

/-- Boolean terms in the declared modelled fragment: `tru`, `fls`, `not`, and
    `eq` over `RW` word terms. -/
def RS : Term → Prop
  | .tru => True
  | .fls => True
  | .not t => RS t
  | .eq _ a b => RW a ∧ RW b
  | _ => False

def rustRename (F : Cnf) : Cnf := renameCnf shift F

def rustPerm (F : Cnf) : Cnf := F.reverse

def rustPin (F : Cnf) : Cnf := F ++ [[Lit.pos 0]]

/-- The composite transformation: rename (shift), permute (reverse), pin a
    fresh variable. -/
def rustStyle (t : Term) : Cnf :=
  rustPin (rustPerm (rustRename (blast t)))

/-- Renamed literals carry `shift`ed variables. -/
theorem renameCnf_shift_var {F : Cnf} :
    ∀ C ∈ renameCnf shift F, ∀ l ∈ C, ∃ v, l.var = shift v := by
  intro C hC l hl
  obtain ⟨D, hD, rfl⟩ := List.mem_map.mp hC
  obtain ⟨m, hm, rfl⟩ := List.mem_map.mp hl
  exact ⟨m.var, by rw [renameLit_var]⟩

/-- After `rustRename`, variable `0` does not occur. -/
theorem rustRename_fresh {F : Cnf} :
    ∀ C ∈ rustRename F, ∀ l ∈ C, l.var ≠ 0 := by
  intro C hC l hl
  unfold rustRename at hC
  obtain ⟨v, hv⟩ := renameCnf_shift_var (F := F) C hC l hl
  intro h0
  rw [h0] at hv
  unfold shift at hv
  omega

/-- Reversing a CNF preserves the freshness of variable `0`. -/
theorem rustPerm_fresh {F : Cnf} :
    ∀ C ∈ rustPerm (rustRename F), ∀ l ∈ C, l.var ≠ 0 := by
  intro C hC l hl
  unfold rustPerm at hC
  exact rustRename_fresh C (List.mem_reverse.mp hC) l hl

theorem satis_rustRename (F : Cnf) : Satis (rustRename F) ↔ Satis F := by
  unfold rustRename
  exact (satis_rename shift_inj F).symm

theorem satis_rustPerm (F : Cnf) : Satis (rustPerm F) ↔ Satis F := by
  unfold rustPerm
  exact satis_perm (List.reverse_perm F)

theorem satis_rustPin (F : Cnf)
    (h : ∀ C ∈ F, ∀ l ∈ C, l.var ≠ 0) :
    Satis (rustPin F) ↔ Satis F := by
  unfold rustPin
  exact sat_pin_true h

/-- **`rustStyle_equiv`.**  Renaming, permuting and fresh-pinning the clauses of
    `G1.blast t` preserve satisfiability, for every term `t`.  The declared
    modelled fragment is `RS`; the theorem itself is syntactic in `t`. -/
theorem rustStyle_equiv (t : Term) :
    (∃ τ, Sat (rustStyle t) τ) ↔ (∃ τ, Sat (blast t) τ) := by
  change Satis (rustStyle t) ↔ Satis (blast t)
  unfold rustStyle
  rw [satis_rustPin _ (rustPerm_fresh (F := blast t))]
  rw [satis_rustPerm (rustRename (blast t))]
  rw [satis_rustRename (blast t)]

/-- The declared Boolean fragment is inhabited: an `eq` over an `add`. -/
example : RS (.eq 2 (.add 2 (.var 2 0) (.var 2 1)) (.const 2 0)) := by
  simp [RS, RW]

end Ale01

/-! ## Axiom audit (standard Lean core axioms only) -/

#print axioms Ale01.renameLit_var
#print axioms Ale01.eval_renameLit
#print axioms Ale01.csat_renameClause
#print axioms Ale01.sat_rename
#print axioms Ale01.sat_rename_forward
#print axioms Ale01.sat_rename_back
#print axioms Ale01.invFun_apply
#print axioms Ale01.sat_rename_inv
#print axioms Ale01.satis_rename
#print axioms Ale01.sat_perm
#print axioms Ale01.sat_perm_forward
#print axioms Ale01.sat_perm_back
#print axioms Ale01.satis_perm
#print axioms Ale01.sat_dup
#print axioms Ale01.sat_dup_append
#print axioms Ale01.csat_override
#print axioms Ale01.sat_override
#print axioms Ale01.sat_pos_pin
#print axioms Ale01.sat_neg_pin
#print axioms Ale01.sat_pin_true
#print axioms Ale01.sat_pin_false
#print axioms Ale01.sat_congr_vars
#print axioms Ale01.satis_unused_aux
#print axioms Ale01.shift_inj
#print axioms Ale01.renameCnf_shift_var
#print axioms Ale01.rustRename_fresh
#print axioms Ale01.rustPerm_fresh
#print axioms Ale01.satis_rustRename
#print axioms Ale01.satis_rustPerm
#print axioms Ale01.satis_rustPin
#print axioms Ale01.rustStyle_equiv
