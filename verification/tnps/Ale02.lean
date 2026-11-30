/-
  Ale02.lean — ALE.02: hint-directed LRAT acceptance.

  This file models the hint-directed RUP check of `src/native/lrat.rs`:

    * a candidate clause `C` with hints `[h₁, …, hₖ]`;
    * the checker starts from the assignment falsifying `C` (`falsify`);
    * each hint names a **live** clause id; the hinted clause must be unit under
      the current partial assignment (exactly one unassigned literal) and its
      literal is assigned true;
    * acceptance requires the last hint to be a conflict (all literals false);
    * a hint after the conflict, a non-live hint, a satisfied/not-unit clause,
      or an un-reached conflict are refusals;
    * deletions remove clauses from the live set; records after the empty
      clause are refused (`NoAfterEmpty`).

  PROVED HERE.
    * `hints_forces`: a successful hint run has no total model that satisfies
      the live CNF and agrees with the initial falsifying assignment.
    * `checkHints_semantic`: a successful hint run makes `C` a **semantic** RUP
      consequence of the live CNF: every model of the live CNF satisfies `C`.
    * `hints_sound`: the syntactic bridge.  A successful hint run makes `C` a
      `Tnps.Rup` consequence of the live CNF, i.e. the *greedy* unit-propagation
      run of `Tnps.propagate` also reaches a conflict.  The hint order is
      therefore sufficient, not merely a heuristic (see §6).
    * `haccepted_models`, `hint_checker_sound`: model preservation through the
      hint-accepted state machine, and `Unsat` of the initial CNF when the final
      live set contains the empty clause.
    * `delete_models` / `delete_sat` / `delete_unsat`: deletions are
      model-preserving and cannot turn a satisfiable CNF unsatisfiable.
    * the refusal lemmas of §5 of the brief (`hint_live`, `lookup_live`,
      `haccepted_add_{fresh,legal,nontaut,inrange}`, `haccepted_del_live`,
      `haccepted_noAfterEmpty`, `noAfterEmpty_*`).  `HAccepted` carries the
      `NoAfterEmpty` side condition, so an accepted run cannot place a record
      after the empty clause — this is proved, not assumed.

  HOW THE SYNTACTIC BRIDGE IS CLOSED (§6).  `Tnps.Rup` uses the greedy
  `Tnps.propagate`, which repeatedly picks the *first* unit clause, whereas the
  hint algorithm follows the supplied order.  The proof shows that at any
  genuine fixpoint of the greedy run, every clause used by the hint chain is
  either satisfied or unit, and the chain's final conflict clause is therefore
  a conflict under the greedy assignment (`fix_dom_chain`, via the domination
  relation `Dom`).  A counting argument (`propagate_fix_steps`,
  `propagate_genuine`) shows that the fuel `litCount F + C.length + 1` is enough
  for this fixpoint to be genuine rather than fuel-exhausted, because each
  propagation step assigns one previously-unassigned variable.  The bridge
  assumes, as a grammatical precondition mirroring Rust's R-L12, that no live
  clause repeats a literal (`NodupCnf`).

  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
  no `unsafe`, no `native_decide`.
-/

import Tnps

namespace Ale02

open Lrat

/-! ## 1. The hint-directed checker -/

/-- Falsify a clause: assign each variable the value that makes the literal
    false.  Later occurrences win, matching the Rust loop in `check_rup`. -/
def falsify : Clause → PartialAssign
  | [] => fun _ => none
  | l :: ls => fun x => if x = litVar l then some (!(litPos l)) else falsify ls x

/-- Look up a live clause by LRAT id.  A deleted or unknown id yields `none`. -/
def lookup : Live → Nat → Option Clause
  | [], _ => none
  | (j, C) :: rest, i => if i = j then some C else lookup rest i

/-- Process hints in the given order.  `true` means a conflict was reached on
    the **last** hint.  A non-live hint, a satisfied or non-unit clause, or an
    early conflict all yield `false`. -/
def checkHints (L : Live) : PartialAssign → List Nat → Bool
  | _, [] => false
  | σ, id :: rest =>
      match lookup L id with
      | none => false
      | some D =>
          match scan σ D with
          | .confl => rest.isEmpty
          | .unit l => checkHints L (assign σ l) rest
          | _ => false

/-- The successful hint runs, as a relational specification of `checkHints`. -/
inductive HintsOK (L : Live) : PartialAssign → List Nat → Prop where
  | confl {σ : PartialAssign} {id : Nat} {D : Clause} :
      lookup L id = some D → scan σ D = .confl → HintsOK L σ [id]
  | unit {σ : PartialAssign} {id : Nat} {D : Clause} {l : Lit} {rest : List Nat} :
      lookup L id = some D → scan σ D = .unit l →
      HintsOK L (assign σ l) rest → HintsOK L σ (id :: rest)

theorem checkHints_ok {L : Live} :
    ∀ (hs : List Nat) (σ : PartialAssign), checkHints L σ hs = true →
      HintsOK L σ hs
  | [], σ, h => by simp [checkHints] at h
  | id :: rest, σ, h => by
      simp only [checkHints] at h
      cases hl : lookup L id with
      | none =>
          rw [hl] at h
          simp at h
      | some D =>
          simp only [hl] at h
          change (match scan σ D with
                  | .confl => rest.isEmpty
                  | .unit l => checkHints L (assign σ l) rest
                  | _ => false) = true at h
          cases hs : scan σ D with
          | confl =>
              simp only [hs] at h
              have hrest : rest = [] := List.isEmpty_iff.mp h
              subst hrest
              exact HintsOK.confl hl hs
          | unit l =>
              simp only [hs] at h
              exact HintsOK.unit hl hs (checkHints_ok rest (assign σ l) h)
          | sat =>
              simp only [hs] at h
              simp at h
          | undef =>
              simp only [hs] at h
              simp at h

theorem lookup_sound {L : Live} {i : Nat} {D : Clause} (h : lookup L i = some D) :
    (i, D) ∈ L := by
  induction L with
  | nil => simp [lookup] at h
  | cons p rest ih =>
      obtain ⟨j, C⟩ := p
      simp only [lookup] at h
      by_cases hij : i = j
      · rw [if_pos hij] at h
        have hDC : D = C := (Option.some.inj h).symm
        subst hDC
        subst hij
        exact List.mem_cons_self ..
      · rw [if_neg hij] at h
        exact List.mem_cons_of_mem _ (ih h)

theorem lookup_live {L : Live} {i : Nat} {D : Clause} (h : lookup L i = some D) :
    (i, D) ∈ L ∧ D ∈ L.cnf :=
  ⟨lookup_sound h, List.mem_map.mpr ⟨(i, D), lookup_sound h, rfl⟩⟩

/-! ## 2. Semantic soundness of the hint run -/

/-- A successful hint run has no total model that satisfies the live CNF and
    agrees with the starting partial assignment. -/
theorem hints_forces {L : Live} {σ : PartialAssign} {hs : List Nat} {α : TotalAssign}
    (h : HintsOK L σ hs) (hag : Agrees σ α) (hL : FSat α L.cnf) : False := by
  induction h with
  | confl hl hsc =>
      rename_i σ id D
      obtain ⟨hmem, hD⟩ := lookup_live hl
      obtain ⟨l, hlD, htrue⟩ := hL D hD
      have hfalse : litTrue α l = false :=
        litTrueP_agree_false hag l (scan_conflict hsc l hlD)
      rw [hfalse] at htrue
      exact absurd htrue (by simp)
  | unit hl hsc hrest ih =>
      rename_i σ id D l rest
      obtain ⟨hmem, hD⟩ := lookup_live hl
      have hα : α (litVar l) = litPos l := unit_forces hsc (hL D hD) hag
      exact ih (Agrees.assign hag hα)

/-! ### Falsifying a clause -/

theorem litTrue_false_iff {α : TotalAssign} {l : Lit} (h : l ≠ 0) :
    litTrue α l = false ↔ α (litVar l) = !(litPos l) := by
  cases l with
  | ofNat n =>
      cases n with
      | zero => exact absurd rfl h
      | succ k =>
          simp [litTrue, litVar, litPos]
  | negSucc n =>
      simp only [litTrue, litVar, litPos, Bool.not_false]
      cases α (n + 1) <;> simp

/-- Two literals with the same variable are equal or negations of each other. -/
theorem lit_eq_or_neg_of_var_eq {a b : Lit} (h : litVar a = litVar b) :
    a = b ∨ a = negLit b := by
  cases a with
  | ofNat n =>
      cases n with
      | zero =>
          cases b with
          | ofNat m =>
              cases m with
              | zero => exact Or.inl rfl
              | succ j => simp [litVar] at h
          | negSucc m => simp [litVar] at h
      | succ k =>
          cases b with
          | ofNat m =>
              cases m with
              | zero => simp [litVar] at h
              | succ j =>
                  have hkj : k = j := Nat.succ.inj h
                  subst hkj
                  exact Or.inl rfl
          | negSucc m =>
              have hkm : k = m := Nat.succ.inj h
              subst hkm
              exact Or.inr rfl
  | negSucc n =>
      cases b with
      | ofNat m =>
          cases m with
          | zero => simp [litVar] at h
          | succ j =>
              have hnj : n = j := Nat.succ.inj h
              subst hnj
              exact Or.inr rfl
      | negSucc m =>
          have hnm : n = m := Nat.succ.inj h
          subst hnm
          exact Or.inl rfl

/-- In a legal, non-tautological clause, `falsify` gives every literal's
    variable the value that falsifies that literal. -/
theorem falsify_var_of_mem {C : Clause} {l : Lit} (hleg : Legal C) (hnt : NonTaut C)
    (hl : l ∈ C) :
    falsify C (litVar l) = some (!(litPos l)) := by
  induction C with
  | nil => simp at hl
  | cons l' rest ih =>
      simp only [falsify]
      by_cases hx : litVar l = litVar l'
      · rw [if_pos hx]
        have hln : negLit l ∉ l' :: rest := hnt l hl
        rcases lit_eq_or_neg_of_var_eq hx.symm with h | h
        · rw [h]
        · exfalso
          apply hln
          rw [h]
          exact List.mem_cons_self ..
      · rw [if_neg hx]
        apply ih
        · intro m hm
          exact hleg m (List.mem_cons_of_mem _ hm)
        · intro m hm hneg
          exact hnt m (List.mem_cons_of_mem _ hm) (List.mem_cons_of_mem _ hneg)
        · rcases List.mem_cons.mp hl with h | h
          · subst h
            exact absurd rfl hx
          · exact h

/-- If every literal of a legal clause is false under `α`, then `falsify C`
    agrees with `α`. -/
theorem agrees_falsify {α : TotalAssign} {C : Clause} (hleg : Legal C)
    (hfalse : ∀ l, l ∈ C → litTrue α l = false) :
    Agrees (falsify C) α := by
  induction C with
  | nil =>
      intro x b hx
      simp [falsify] at hx
  | cons l rest ih =>
      intro x b hx
      simp only [falsify] at hx
      by_cases hx' : x = litVar l
      · rw [if_pos hx'] at hx
        have hb : b = !(litPos l) := (Option.some.inj hx).symm
        have hl : litTrue α l = false := hfalse l (List.mem_cons_self ..)
        have hl0 : l ≠ 0 := hleg l (List.mem_cons_self ..)
        rw [hb, hx']
        exact (litTrue_false_iff hl0).mp hl
      · rw [if_neg hx'] at hx
        exact ih
          (fun m hm => hleg m (List.mem_cons_of_mem _ hm))
          (fun m hm => hfalse m (List.mem_cons_of_mem _ hm))
          x b hx

/-- **Semantic RUP for the hint checker.**  A successful hint run makes `C` a
    semantic consequence of the live CNF (every model of the live CNF satisfies
    `C`), for a legal candidate clause. -/
theorem checkHints_semantic {L : Live} {C : Clause} {hs : List Nat}
    (h : checkHints L (falsify C) hs = true) (hleg : Legal C) :
    ∀ α, FSat α L.cnf → CSat α C := by
  intro α hL
  by_cases hC : CSat α C
  · exact hC
  · exfalso
    have hfalse : ∀ l, l ∈ C → litTrue α l = false := by
      intro l hl
      by_cases ht : litTrue α l = true
      · exact absurd ⟨l, hl, ht⟩ hC
      · cases hv : litTrue α l with
        | false => rfl
        | true => exact absurd hv ht
    exact hints_forces (checkHints_ok hs (falsify C) h) (agrees_falsify hleg hfalse) hL

/-! ## 3. The hint-accepted state machine and refutation soundness -/

/-- A hint-directed LRAT record: additions carry their hint list. -/
inductive HStep where
  | add (id : Nat) (C : Clause) (hints : List Nat)
  | del (id : Nat)

/-- Every literal of the clause is within the declared variable bound. -/
def InRange (n : Nat) (C : Clause) : Prop := ∀ l, l ∈ C → litVar l ≤ n

/-- No record follows an addition of the empty clause (Rust's R-L03 refusal).
    An addition of `[]` must be the last record of the file. -/
def NoAfterEmpty : List HStep → Prop
  | [] => True
  | .del _ :: ss => NoAfterEmpty ss
  | .add _ C _ :: ss => (C = [] → ss = []) ∧ NoAfterEmpty ss

/-- Hint-directed acceptance.  Additions pass the hint checker, are legal,
    non-tautological and in range, and use a fresh id; deletions remove a live
    id.  An accepted prefix also obeys the "nothing after the empty clause"
    discipline (`NoAfterEmpty`), mirroring Rust's R-L03. -/
inductive HAccepted (n : Nat) : List HStep → Live → Live → Prop where
  | nil (L : Live) : HAccepted n [] L L
  | add (ss : List HStep) (L : Live) (L' : Live) (i : Nat) (C : Clause) (hints : List Nat) :
      checkHints L (falsify C) hints = true → Legal C → NonTaut C → InRange n C →
      Fresh i L → NoAfterEmpty (.add i C hints :: ss) →
      HAccepted n ss (Live.insert i C L) L' →
      HAccepted n (.add i C hints :: ss) L L'
  | del (ss : List HStep) (L : Live) (L' : Live) (i : Nat) :
      (∃ C, (i, C) ∈ L) → NoAfterEmpty (.del i :: ss) →
      HAccepted n ss (Live.delete i L) L' → HAccepted n (.del i :: ss) L L'

/-- **Model preservation through hint-directed acceptance.**  A model of the
    live set survives every accepted record: additions are semantic RUP
    consequences, deletions only shrink the set. -/
theorem haccepted_models (α : TotalAssign) {n : Nat} {ss : List HStep} {L L' : Live}
    (h : HAccepted n ss L L') (hα : FSat α L.cnf) : FSat α L'.cnf := by
  induction h with
  | nil L => exact hα
  | add ss L L' i C hints hcheck hleg hnt hinr hfresh hnae hrest ih =>
      apply ih
      rw [Lrat.cnf_insert]
      intro D hD
      rcases List.mem_cons.mp hD with rfl | hD
      · exact checkHints_semantic hcheck hleg α hα
      · exact hα D hD
  | del ss L L' i hlive hnae hrest ih =>
      apply ih
      intro D hD
      exact hα D (Lrat.cnf_delete_mem hD)

/-- **`hint_checker_sound`.**  If a file is hint-accepted and its final live set
    contains the empty clause, the initial CNF is unsatisfiable. -/
theorem hint_checker_sound {n : Nat} {F : CNF} {L₀ : Live} {ss : List HStep} {L : Live}
    (hinit : L₀.cnf = F) (h : HAccepted n ss L₀ L) (hempty : ([] : Clause) ∈ L.cnf) :
    Unsat F := by
  intro hsat
  obtain ⟨α, hα⟩ := hsat
  have hα₀ : FSat α L₀.cnf := by
    rw [hinit]
    exact hα
  have hempty' : CSat α [] := haccepted_models α h hα₀ [] hempty
  obtain ⟨l, hl, _⟩ := hempty'
  simp at hl

/-! ## 4. Deletion soundness -/

theorem delete_models {α : TotalAssign} {L : Live} {i : Nat}
    (hα : FSat α L.cnf) : FSat α (Live.delete i L).cnf := by
  intro D hD
  exact hα D (Lrat.cnf_delete_mem hD)

theorem delete_sat {L : Live} {i : Nat} (h : Sat L.cnf) : Sat (Live.delete i L).cnf := by
  obtain ⟨α, hα⟩ := h
  exact ⟨α, delete_models hα⟩

/-- Deletions cannot create unsatisfiability: if the deleted CNF is
    unsatisfiable, so was the original. -/
theorem delete_unsat {L : Live} {i : Nat} (h : Unsat (Live.delete i L).cnf) : Unsat L.cnf := by
  intro hsat
  exact h (delete_sat hsat)

/-! ## 5. Refusal lemmas -/

/-- A successful run never processes a non-live hint (unknown or deleted). -/
theorem hint_live {L : Live} {σ : PartialAssign} {id : Nat} {rest : List Nat}
    (h : checkHints L σ (id :: rest) = true) : ∃ D, lookup L id = some D := by
  simp only [checkHints] at h
  cases hl : lookup L id with
  | none =>
      rw [hl] at h
      simp at h
  | some D => exact ⟨D, rfl⟩

/-- A processed hint names a live clause, which occurs in the live CNF. -/
theorem hint_mem_cnf {L : Live} {σ : PartialAssign} {id : Nat} {rest : List Nat}
    (h : checkHints L σ (id :: rest) = true) : ∃ D, (id, D) ∈ L ∧ D ∈ L.cnf := by
  obtain ⟨D, hl⟩ := hint_live h
  obtain ⟨hmem, hcnf⟩ := lookup_live hl
  exact ⟨D, hmem, hcnf⟩

theorem haccepted_add_legal {n : Nat} {ss : List HStep} {L L' : Live}
    {i : Nat} {C : Clause} {hints : List Nat}
    (h : HAccepted n (.add i C hints :: ss) L L') : Legal C := by
  cases h with
  | add ss L L' i C hints hcheck hleg hnt hinr hfresh hnae hrest => exact hleg

theorem haccepted_add_nontaut {n : Nat} {ss : List HStep} {L L' : Live}
    {i : Nat} {C : Clause} {hints : List Nat}
    (h : HAccepted n (.add i C hints :: ss) L L') : NonTaut C := by
  cases h with
  | add ss L L' i C hints hcheck hleg hnt hinr hfresh hnae hrest => exact hnt

theorem haccepted_add_inrange {n : Nat} {ss : List HStep} {L L' : Live}
    {i : Nat} {C : Clause} {hints : List Nat}
    (h : HAccepted n (.add i C hints :: ss) L L') : InRange n C := by
  cases h with
  | add ss L L' i C hints hcheck hleg hnt hinr hfresh hnae hrest => exact hinr

/-- No clause id is reused: an accepted addition uses an id absent from the live
    set (Rust's R-L06 refusal). -/
theorem haccepted_add_fresh {n : Nat} {ss : List HStep} {L L' : Live}
    {i : Nat} {C : Clause} {hints : List Nat}
    (h : HAccepted n (.add i C hints :: ss) L L') : Fresh i L := by
  cases h with
  | add ss L L' i C hints hcheck hleg hnt hinr hfresh hnae hrest => exact hfresh

/-- An accepted deletion names a live id (Rust's R-L07/R-L08 refusals). -/
theorem haccepted_del_live {n : Nat} {ss : List HStep} {L L' : Live} {i : Nat}
    (h : HAccepted n (.del i :: ss) L L') : ∃ C, (i, C) ∈ L := by
  cases h with
  | del ss L L' i hlive hnae hrest => exact hlive

/-- An accepted record sequence obeys the "nothing after the empty clause"
    discipline (Rust's R-L03). -/
theorem haccepted_noAfterEmpty {n : Nat} {ss : List HStep} {L L' : Live}
    (h : HAccepted n ss L L') : NoAfterEmpty ss := by
  induction h with
  | nil L => exact True.intro
  | add ss L L' i C hints hcheck hleg hnt hinr hfresh hnae hrest ih => exact hnae
  | del ss L L' i hlive hnae hrest ih => exact hnae

theorem noAfterEmpty_tail {s : HStep} {ss : List HStep}
    (h : NoAfterEmpty (s :: ss)) : NoAfterEmpty ss := by
  cases s with
  | add i C hints => exact h.2
  | del i => exact h

theorem noAfterEmpty_empty {i : Nat} {hints : List Nat} {ss : List HStep}
    (h : NoAfterEmpty (.add i [] hints :: ss)) : ss = [] := by
  exact h.1 rfl


/-! ## 6. The syntactic `Rup` bridge

  `Tnps.Rup` is the greedy propagation predicate.  The hint algorithm may
  propagate in any order.  The lemmas below show that the greedy run reaches a
  conflict whenever the hint run does: at any genuine fixpoint of the greedy
  run, every unit clause used by the hint run must already have its unit
  literal true (domination), so the final conflicting clause cannot be
  non-conflicting.  A counting argument shows that `propagate`'s
  `litCount F + C.length + 1` fuel is enough to make a `.fix` genuine (rather
  than fuel-exhausted).  The proof assumes, as a grammatical precondition
  mirroring Rust's R-L12, that no live clause repeats a literal
  (`NodupCnf`). -/

/-- `σ_g` dominates `σ`: it assigns the same values wherever `σ` is defined. -/
def Dom (σ_g σ : PartialAssign) : Prop := ∀ x b, σ x = some b → σ_g x = some b

theorem Dom.litTrueP {σ_g σ : PartialAssign} (h : Dom σ_g σ) (l : Lit) (b : Bool)
    (hl : litTrueP σ l = some b) : litTrueP σ_g l = some b := by
  cases l with
  | ofNat n =>
      cases n with
      | zero => simpa [litTrueP_zero] using hl
      | succ k => exact h (k + 1) b hl
  | negSucc n =>
      simp only [litTrueP_neg] at hl ⊢
      cases hs : σ (n + 1) with
      | none => rw [hs] at hl; simp at hl
      | some v =>
          rw [hs] at hl
          have hg : σ_g (n + 1) = some v := h (n + 1) v hs
          rw [hg]
          simpa using hl

/-- No live clause repeats a literal (Rust's R-L12 precondition). -/
def NodupCnf (F : CNF) : Prop := ∀ C, C ∈ F → C.Nodup

theorem scan_all_false {σ : PartialAssign} {D : Clause}
    (h : ∀ l, l ∈ D → litTrueP σ l = some false) : scan σ D = .confl := by
  induction D with
  | nil => rfl
  | cons l ls ih =>
      simp only [scan, h l (by simp)]
      exact ih (fun m hm => h m (by simp [hm]))

theorem scan_dom_confl {σ_g σ : PartialAssign} (h : Dom σ_g σ) {D : Clause}
    (hsc : scan σ D = .confl) : scan σ_g D = .confl := by
  apply scan_all_false
  intro m hm
  exact Dom.litTrueP h m false (scan_conflict hsc m hm)

/-- Status of a duplicate-free clause in which every literal is either `l` or
    already false. -/
theorem scan_of_parts {σ : PartialAssign} {D : Clause} {l : Lit}
    (hnd : D.Nodup) (hl : l ∈ D)
    (h : ∀ m, m ∈ D → m = l ∨ litTrueP σ m = some false) :
    (litTrueP σ l = some true → scan σ D = .sat) ∧
    (litTrueP σ l = some false → scan σ D = .confl) ∧
    (litTrueP σ l = none → scan σ D = .unit l) := by
  induction D with
  | nil => simp at hl
  | cons m ms ih =>
      by_cases hml : m = l
      · subst hml
        obtain ⟨hmlms, hndms⟩ := List.nodup_cons.mp hnd
        refine ⟨?_, ?_, ?_⟩
        · intro ht
          simp only [scan, ht]
        · intro hf
          simp only [scan, hf]
          apply scan_all_false
          intro x hx
          rcases h x (by simp [hx]) with hxl | hxf
          · rw [hxl]; exact hf
          · exact hxf
        · intro hn
          simp only [scan, hn]
          have hc : scan σ ms = .confl := by
            apply scan_all_false
            intro x hx
            rcases h x (by simp [hx]) with hxl | hxf
            · exfalso
              exact hmlms (hxl ▸ hx)
            · exact hxf
          simp [hc]
      · have hml' : l ∈ ms := by
          rcases List.mem_cons.mp hl with h' | h'
          · exact absurd h'.symm hml
          · exact h'
        have hmf : litTrueP σ m = some false := by
          rcases h m (by simp) with hm | hm
          · exact absurd hm hml
          · exact hm
        obtain ⟨-, hndms⟩ := List.nodup_cons.mp hnd
        simp only [scan, hmf]
        exact ih hndms hml' (fun x hx => h x (by simp [hx]))

theorem scan_dom_unit_cases {σ_g σ : PartialAssign} {D : Clause} {l : Lit}
    (hnd : D.Nodup) (hdom : Dom σ_g σ) (hun : scan σ D = .unit l) :
    (litTrueP σ_g l = some false → scan σ_g D = .confl) ∧
    (litTrueP σ_g l = some true → scan σ_g D = .sat) ∧
    (litTrueP σ_g l = none → scan σ_g D = .unit l) := by
  obtain ⟨hlD, hlnone, hfalse⟩ := scan_unit hun
  have hcond : ∀ m, m ∈ D → m = l ∨ litTrueP σ_g m = some false := by
    intro m hm
    by_cases hml : m = l
    · exact Or.inl hml
    · exact Or.inr (Dom.litTrueP hdom m false (hfalse m hm hml))
  obtain ⟨hT, hF, hN⟩ := scan_of_parts hnd hlD hcond
  exact ⟨hF, hT, hN⟩

theorem hasConflict_of_mem_confl {σ : PartialAssign} {F : CNF} {D : Clause}
    (hD : D ∈ F) (hsc : scan σ D = .confl) : hasConflict σ F = true := by
  induction F with
  | nil => simp at hD
  | cons C F ih =>
      simp only [hasConflict]
      rcases List.mem_cons.mp hD with rfl | hD
      · rw [hsc]
      · cases hs : scan σ C with
        | confl => rfl
        | sat => exact ih hD
        | undef => exact ih hD
        | unit l => exact ih hD

theorem findUnit_none {σ : PartialAssign} {F : CNF} (h : findUnit σ F = none) :
    ∀ D, D ∈ F → ∀ l, scan σ D ≠ .unit l := by
  induction F with
  | nil => intro D hD; simp at hD
  | cons C F ih =>
      simp only [findUnit] at h
      cases hs : scan σ C with
      | unit l =>
          rw [hs] at h
          simp at h
      | confl =>
          rw [hs] at h
          intro D hD m hm
          rcases List.mem_cons.mp hD with rfl | hD
          · rw [hs] at hm
            cases hm
          · exact ih h D hD m hm
      | sat =>
          rw [hs] at h
          intro D hD m hm
          rcases List.mem_cons.mp hD with rfl | hD
          · rw [hs] at hm
            cases hm
          · exact ih h D hD m hm
      | undef =>
          rw [hs] at h
          intro D hD m hm
          rcases List.mem_cons.mp hD with rfl | hD
          · rw [hs] at hm
            cases hm
          · exact ih h D hD m hm

theorem Dom.assign {σ_g σ : PartialAssign} (hdom : Dom σ_g σ) {l : Lit}
    (hl : σ_g (litVar l) = litPos l) : Dom σ_g (assign σ l) := by
  intro x b hx
  by_cases hx' : x = litVar l
  · rw [hx'] at hx
    rw [assign_self] at hx
    have hb : b = litPos l := (Option.some.inj hx).symm
    rw [hb, hx', hl]
  · rw [assign_other σ l x hx'] at hx
    exact hdom x b hx

theorem litTrueP_some_true_pos {σ : PartialAssign} {l : Lit}
    (h : litTrueP σ l = some true) : σ (litVar l) = litPos l := by
  cases l with
  | ofNat n =>
      cases n with
      | zero => simp [litTrueP] at h
      | succ k => simpa [litVar, litPos] using h
  | negSucc n =>
      simp only [litVar, litPos]
      cases hs : σ (n + 1) with
      | none => rw [litTrueP_neg, hs] at h; simp at h
      | some v =>
          rw [litTrueP_neg, hs] at h
          have hv : v = false := by
            cases v with
            | false => rfl
            | true => simp at h
          rw [hv]

theorem litTrueP_neg_true {σ : PartialAssign} {l : Lit}
    (h : litTrueP σ (negLit l) = some true) : σ (litVar l) = !(litPos l) := by
  cases l with
  | ofNat n =>
      cases n with
      | zero => simp [negLit, litTrueP] at h
      | succ k =>
          have h' : litTrueP σ (Int.negSucc k) = some true := by simpa [negLit] using h
          simp only [litTrueP_neg] at h'
          simp only [litVar, litPos]
          cases hs : σ (k + 1) with
          | none => rw [hs] at h'; simp at h'
          | some v =>
              rw [hs] at h'
              have hv : v = false := by
                cases v with
                | false => rfl
                | true => simp at h'
              rw [hv]
              simp
  | negSucc n =>
      have h' : litTrueP σ (Int.ofNat (n + 1)) = some true := by simpa [negLit] using h
      simp only [litTrueP_pos] at h'
      simp only [litVar, litPos, Bool.not_false]
      exact h'

theorem falsify_some {C : Clause} {x : Nat} {b : Bool}
    (h : falsify C x = some b) :
    ∃ l, l ∈ C ∧ litVar l = x ∧ b = !(litPos l) := by
  induction C with
  | nil => simp [falsify] at h
  | cons l rest ih =>
      simp only [falsify] at h
      by_cases hx : x = litVar l
      · rw [if_pos hx] at h
        exact ⟨l, List.mem_cons_self .., hx.symm, (Option.some.inj h).symm⟩
      · rw [if_neg hx] at h
        obtain ⟨m, hm, hv, hb⟩ := ih h
        exact ⟨m, List.mem_cons_of_mem _ hm, hv, hb⟩

theorem dom_falsify {F : CNF} {C : Clause} {σ : PartialAssign}
    (_hleg : Legal C) (_hnt : NonTaut C)
    (hconf : hasConflict σ (F ++ C.map (fun l => [negLit l])) = false)
    (hunit : findUnit σ (F ++ C.map (fun l => [negLit l])) = none) :
    Dom σ (falsify C) := by
  intro x b hx
  obtain ⟨l, hlC, hlx, hb⟩ := falsify_some hx
  have hmem : [negLit l] ∈ F ++ C.map (fun m => [negLit m]) :=
    List.mem_append.mpr (Or.inr (List.mem_map.mpr ⟨l, hlC, rfl⟩))
  have hnotconfl : scan σ [negLit l] ≠ .confl := by
    intro hsc
    have := hasConflict_of_mem_confl hmem hsc
    rw [hconf] at this
    exact absurd this (by simp)
  have hnotunit : ∀ m, scan σ [negLit l] ≠ .unit m :=
    findUnit_none hunit [negLit l] hmem
  cases hs : scan σ [negLit l] with
  | confl => exact absurd hs hnotconfl
  | unit m => exact absurd hs (hnotunit m)
  | sat =>
      have ht : litTrueP σ (negLit l) = some true := by
        obtain ⟨m, hm, hmt⟩ := scan_sat hs
        rw [List.mem_singleton] at hm
        subst hm
        exact hmt
      have hp := litTrueP_neg_true ht
      rw [hb, ← hlx]
      exact hp
  | undef =>
      exfalso
      cases hl : litTrueP σ (negLit l) with
      | some b' => cases b' <;> simp [scan, hl] at hs
      | none => simp [scan, hl] at hs

/-- The hint run as a chain of unit clause steps in the live CNF. -/
inductive HintChain (F : CNF) : PartialAssign → List Clause → Prop where
  | confl {σ : PartialAssign} {D : Clause} :
      D ∈ F → D.Nodup → scan σ D = .confl → HintChain F σ [D]
  | unit {σ : PartialAssign} {D : Clause} {l : Lit} {rest : List Clause} :
      D ∈ F → D.Nodup → scan σ D = .unit l →
      HintChain F (assign σ l) rest → HintChain F σ (D :: rest)

theorem HintChain.mono {F F' : CNF} {σ : PartialAssign} {Ds : List Clause}
    (hsub : ∀ D, D ∈ F → D ∈ F') (h : HintChain F σ Ds) : HintChain F' σ Ds := by
  induction h with
  | confl hD hnd hsc => exact HintChain.confl (hsub _ hD) hnd hsc
  | unit hD hnd hsc _ ih => exact HintChain.unit (hsub _ hD) hnd hsc ih

theorem hintsOK_chain {L : Live} {σ : PartialAssign} {hs : List Nat}
    (hnd : NodupCnf L.cnf) (h : HintsOK L σ hs) :
    ∃ Ds, HintChain L.cnf σ Ds := by
  induction h with
  | confl hl hsc =>
      rename_i σ id D
      obtain ⟨hD, hDcnf⟩ := lookup_live hl
      exact ⟨[D], HintChain.confl hDcnf (hnd D hDcnf) hsc⟩
  | unit hl hsc hrest ih =>
      rename_i σ id D l rest
      obtain ⟨hD, hDcnf⟩ := lookup_live hl
      obtain ⟨Ds, hDs⟩ := ih
      exact ⟨D :: Ds, HintChain.unit hDcnf (hnd D hDcnf) hsc hDs⟩

/-- A genuine greedy fixpoint cannot dominate a successful hint chain. -/
theorem fix_dom_chain {F : CNF} {σ_g σ : PartialAssign} {Ds : List Clause}
    (hconf : hasConflict σ_g F = false) (hunit : findUnit σ_g F = none)
    (hdom : Dom σ_g σ) (hc : HintChain F σ Ds) : False := by
  induction hc with
  | confl hD hnd hsc =>
      have hc' : scan σ_g _ = .confl := scan_dom_confl hdom hsc
      have htrue := hasConflict_of_mem_confl hD hc'
      rw [hconf] at htrue
      exact absurd htrue (by simp)
  | unit hD hnd hsc hrest ih =>
      rename_i σ D l rest
      have hnotconfl : scan σ_g D ≠ .confl := by
        intro hc'
        have htrue := hasConflict_of_mem_confl hD hc'
        rw [hconf] at htrue
        exact absurd htrue (by simp)
      have hnotunit : ∀ m, scan σ_g D ≠ .unit m := findUnit_none hunit D hD
      have hu := scan_dom_unit_cases hnd hdom hsc
      obtain ⟨hlD, hlnone, -⟩ := scan_unit hsc
      have hl0 : l ≠ 0 := by
        intro h0
        have hz : litTrueP σ l = some false := by
          rw [h0]; exact litTrueP_zero σ
        rw [hz] at hlnone
        exact absurd hlnone (by simp)
      have hsome : litTrueP σ_g l = some true := by
        cases hv : litTrueP σ_g l with
        | none => exact absurd (hu.2.2 hv) (hnotunit l)
        | some b =>
            cases b with
            | true => rfl
            | false => exact absurd (hu.1 hv) hnotconfl
      have hpos : σ_g (litVar l) = litPos l := litTrueP_some_true_pos hsome
      exact ih (Dom.assign hdom hpos)

/-! ### Fuel and counting -/

def varsOfClause (C : Clause) : List Nat := C.map litVar

def varsOfCnf : CNF → List Nat
  | [] => []
  | C :: F => varsOfClause C ++ varsOfCnf F

theorem varsOfCnf_length (F : CNF) : (varsOfCnf F).length = litCount F := by
  induction F with
  | nil => rfl
  | cons C F ih =>
      simp [varsOfCnf, varsOfClause, litCount, ih]

def assignedCount (σ : PartialAssign) : List Nat → Nat
  | [] => 0
  | x :: xs => (if σ x = none then 0 else 1) + assignedCount σ xs

theorem assignedCount_none (vs : List Nat) : assignedCount (fun _ => none) vs = 0 := by
  induction vs with
  | nil => rfl
  | cons x xs ih => simp [assignedCount, ih]

theorem assignedCount_le_length (σ : PartialAssign) :
    ∀ vs, assignedCount σ vs ≤ vs.length
  | [] => by simp [assignedCount]
  | x :: xs => by
      simp only [assignedCount, List.length_cons]
      have := assignedCount_le_length σ xs
      split <;> omega

theorem assignedCount_mono {σ : PartialAssign} {l : Lit} :
    ∀ vs, assignedCount σ vs ≤ assignedCount (assign σ l) vs
  | [] => by simp [assignedCount]
  | x :: xs => by
      simp only [assignedCount]
      by_cases hx : x = litVar l
      · rw [hx, assign_self]
        by_cases hs : σ (litVar l) = none
        · simp [hs]
          have := assignedCount_mono (σ := σ) (l := l) xs
          omega
        · simp [hs]
          have := assignedCount_mono (σ := σ) (l := l) xs
          omega
      · rw [assign_other σ l x hx]
        have := assignedCount_mono (σ := σ) (l := l) xs
        split <;> omega

theorem assignedCount_assign_ge {σ : PartialAssign} {l : Lit} {vs : List Nat}
    (hnone : σ (litVar l) = none) (hvar : litVar l ∈ vs) :
    assignedCount (assign σ l) vs ≥ assignedCount σ vs + 1 := by
  induction vs with
  | nil => simp at hvar
  | cons x xs ih =>
      simp only [assignedCount]
      by_cases hx : x = litVar l
      · subst hx
        rw [assign_self, hnone]
        have hmono := assignedCount_mono (σ := σ) (l := l) xs
        have hif1 : (if some (litPos l) = none then 0 else 1) = 1 := by simp
        have hif2 : (if (none : Option Bool) = none then 0 else 1) = 0 := by simp
        rw [hif1, hif2]
        omega
      · rw [assign_other σ l x hx]
        have hmem : litVar l ∈ xs := by
          rcases List.mem_cons.mp hvar with h | h
          · exact absurd h.symm hx
          · exact h
        have := ih hmem
        split <;> omega

theorem litVar_mem_varsOfCnf {F : CNF} {C : Clause} {l : Lit}
    (hC : C ∈ F) (hl : l ∈ C) : litVar l ∈ varsOfCnf F := by
  induction F with
  | nil => simp at hC
  | cons D F ih =>
      rcases List.mem_cons.mp hC with rfl | hC
      · exact List.mem_append.mpr (Or.inl (List.mem_map.mpr ⟨l, hl, rfl⟩))
      · exact List.mem_append.mpr (Or.inr (ih hC))

theorem litTrueP_none_var {σ : PartialAssign} {l : Lit}
    (h : litTrueP σ l = none) : σ (litVar l) = none := by
  cases l with
  | ofNat n =>
      cases n with
      | zero => rw [litTrueP_zero] at h; exact absurd h (by simp)
      | succ k => simpa [litVar] using h
  | negSucc n =>
      simp only [litTrueP_neg] at h
      cases hs : σ (n + 1) with
      | none => simpa [litVar] using hs
      | some b => rw [hs] at h; simp at h

/-- Outcome of the greedy propagation: either it exhausted the fuel (and hence
    assigned at least `n` new variables) or it stopped at a genuine fixpoint. -/
theorem propagate_fix_steps (F : CNF) :
    ∀ (n : Nat) (σ ρ : PartialAssign), propagate n F σ = .fix ρ →
      assignedCount ρ (varsOfCnf F) ≥ assignedCount σ (varsOfCnf F) + n ∨
      (hasConflict ρ F = false ∧ findUnit ρ F = none) := by
  intro n
  induction n with
  | zero =>
      intro σ ρ h
      simp only [propagate] at h
      cases h
      left
      omega
  | succ n ih =>
      intro σ ρ h
      simp only [propagate] at h
      by_cases hc : hasConflict σ F = true
      · rw [if_pos hc] at h
        simp at h
      · rw [if_neg hc] at h
        cases hf : findUnit σ F with
        | none =>
            rw [hf] at h
            have hfix : ρ = σ := by cases h; rfl
            right
            rw [hfix]
            refine ⟨?_, hf⟩
            cases hb : hasConflict σ F with
            | false => rfl
            | true => exact absurd hb hc
        | some l =>
            rw [hf] at h
            rcases ih (assign σ l) ρ h with hbound | hgen
            · left
              obtain ⟨D, hD, hsc⟩ := findUnit_sound hf
              obtain ⟨hlD, hlnone, -⟩ := scan_unit hsc
              have hvar : litVar l ∈ varsOfCnf F := litVar_mem_varsOfCnf hD hlD
              have hnone : σ (litVar l) = none := litTrueP_none_var hlnone
              have hge := assignedCount_assign_ge hnone hvar
              omega
            · right
              exact hgen

theorem propagate_genuine {F : CNF} {n : Nat} {σ ρ : PartialAssign}
    (h : propagate n F σ = .fix ρ)
    (hbig : assignedCount σ (varsOfCnf F) + n > (varsOfCnf F).length) :
    hasConflict ρ F = false ∧ findUnit ρ F = none := by
  rcases propagate_fix_steps F n σ ρ h with hbound | hgen
  · exfalso
    have hle := assignedCount_le_length ρ (varsOfCnf F)
    omega
  · exact hgen

theorem litCount_append (F G : CNF) : litCount (F ++ G) = litCount F + litCount G := by
  induction F with
  | nil => simp [litCount]
  | cons C F ih => simp [litCount, ih]; omega

theorem litCount_map_singleton (C : Clause) :
    litCount (C.map (fun l => [negLit l])) = C.length := by
  induction C with
  | nil => rfl
  | cons l ls ih => simp [litCount, ih]; omega

/-- **`hints_sound`.**  A successful hint run makes `C` a syntactic RUP
    consequence of the live CNF (`Tnps.Rup`), provided no live clause repeats a
    literal (the R-L12 precondition). -/
theorem hints_sound {L : Live} {C : Clause} {hs : List Nat}
    (hnd : NodupCnf L.cnf) (h : checkHints L (falsify C) hs = true)
    (hleg : Legal C) (hnt : NonTaut C) :
    Rup L.cnf C := by
  unfold Rup
  obtain ⟨Ds, hchain⟩ := hintsOK_chain hnd (checkHints_ok hs (falsify C) h)
  let F : CNF := L.cnf
  let G : CNF := F ++ C.map (fun l => [negLit l])
  let fuel : Nat := litCount F + C.length + 1
  have hchainG : HintChain G (falsify C) Ds :=
    HintChain.mono (fun D hD => List.mem_append.mpr (Or.inl hD)) hchain
  have hnotfix : ∀ ρ, propagate fuel G (fun _ => none) ≠ .fix ρ := by
    intro ρ hfix
    have hlenG : (varsOfCnf G).length = litCount G := varsOfCnf_length G
    have hlitG : litCount G = litCount F + C.length := by
      simp only [G, litCount_append, litCount_map_singleton]
    have h0 : assignedCount (fun _ => none) (varsOfCnf G) = 0 := assignedCount_none _
    have hbig : assignedCount (fun _ => none) (varsOfCnf G) + fuel > (varsOfCnf G).length := by
      rw [h0, hlenG, hlitG]
      simp only [fuel]
      omega
    obtain ⟨hconf, hunit⟩ := propagate_genuine hfix hbig
    have hdom : Dom ρ (falsify C) := dom_falsify hleg hnt hconf hunit
    exact fix_dom_chain hconf hunit hdom hchainG
  cases ho : propagate fuel G (fun _ => none) with
  | confl => rfl
  | fix ρ => exact absurd ho (hnotfix ρ)

end Ale02

/-! ## Axiom audit (standard Lean core axioms only) -/

#print axioms Ale02.checkHints_ok
#print axioms Ale02.lookup_sound
#print axioms Ale02.lookup_live
#print axioms Ale02.hints_forces
#print axioms Ale02.litTrue_false_iff
#print axioms Ale02.lit_eq_or_neg_of_var_eq
#print axioms Ale02.falsify_var_of_mem
#print axioms Ale02.agrees_falsify
#print axioms Ale02.checkHints_semantic
#print axioms Ale02.haccepted_models
#print axioms Ale02.hint_checker_sound
#print axioms Ale02.delete_models
#print axioms Ale02.delete_sat
#print axioms Ale02.delete_unsat
#print axioms Ale02.hint_live
#print axioms Ale02.hint_mem_cnf
#print axioms Ale02.haccepted_add_legal
#print axioms Ale02.haccepted_add_nontaut
#print axioms Ale02.haccepted_add_inrange
#print axioms Ale02.haccepted_add_fresh
#print axioms Ale02.haccepted_del_live
#print axioms Ale02.noAfterEmpty_tail
#print axioms Ale02.noAfterEmpty_empty
#print axioms Ale02.HintChain.mono
#print axioms Ale02.haccepted_noAfterEmpty
#print axioms Ale02.hints_sound
