/-
  ProdBridge.lean — RV.50: the one-based bridge between the exact production
  encoder (`ProdEnc.enc`, `src/native/bitblast.rs`) and the abstract CNF logic
  of `Tnps.lean`.

  REPRESENTATION DECISION
  -----------------------
  `ProdEnc` emits **one-based** literals: the interning/gate counter starts at
  `1`, so every emitted variable `v` is `1 ≤ v ≤ numVars` (`numVars = next-1`).
  `Tnps` uses signed `Int` literals (`Lit := Int`) with `litTrue`.  The bridge
  `litToTnps` is **one-based**: `.pos v ↦ Int.ofNat v` and
  `.neg v ↦ Int.negSucc (v-1)`.  This deliberately differs from
  `Tnps.Bridge.tLit`, which is the *zero-based* translation used for `G1.blast`;
  using `tLit` on `ProdEnc`'s literals would shift every variable by one.  The
  two conventions are kept apart by function name, not by type (the underlying
  `G1.Lit`/`Int` carriers are shared); the acceptance path in `Ale04` uses only
  this one-based translation for `ProdEnc` blobs.

  WHAT IS PROVED
  --------------
  * `litToTnps`/`clauseToTnps`/`cnfToTnps` and the evaluation bridge
    `litToTnps_eval` (under `1 ≤ l.var`), clause/CNF satisfaction both ways,
    and `cnfToTnps_sat : Sat (cnfToTnps F) ↔ ∃ τ, G1.Sat F τ` (under the
    positivity hypothesis `1 ≤ l.var` for every literal — exactly what
    `enc_bounds` provides for the production encoder).
  * `enc_bounds` — every variable in `(enc t).clauses` satisfies
    `1 ≤ v ≤ (enc t).numVars` for a Boolean-typed term.
  * `prod_accept` — the **direction acceptance needs**:
    `Unsat (cnfToTnps (enc t).clauses) → ProdEnc.Valid t`.
    (Exact equality with `Cert.blast` is *false* for the production encoder; we
    prove the implication, transported through `ProdEnc.enc_valid`.)

  Lean 4 core only: no `sorry`, no `admit`, no `axiom`, no `unsafe`, no
  `native_decide`.  `enc`'s emitted bytes are unchanged (byte equality with the
  committed fixtures still holds; see `ProdEnc`'s `#eval` driver).
-/

import ProdEnc
import Tnps
import G1

namespace ProdBridge

/-! ## 1. One-based literal/clause/CNF translation -/

/-- A **one-based** literal: a sign bit and a `OneBased` variable.  It is a
    distinct type from `Tnps.Bridge.ZLit` (zero-based), so a zero-based literal
    cannot be passed to a one-based conversion, or vice versa. -/
structure OLit where
  neg : Bool
  var : OneBased
deriving DecidableEq, Repr

/-- Wrap a `G1` literal (as `ProdEnc` emits it, one-based) as an `OLit`. -/
def OLit.ofG1 : G1.Lit → OLit
  | .pos v => ⟨false, ⟨v⟩⟩
  | .neg v => ⟨true, ⟨v⟩⟩

/-- One-based translation of a **wrapped** literal into the abstract logic's
    signed `Int` literal.  Because it takes an `OLit`, a zero-based literal
    (`Bridge.ZLit`) is a type error here.  Emitted `ProdEnc` literals have
    `1 ≤ var`; on those this is an exact correspondence with `litTrue`. -/
def litToTnps : OLit → Lit
  | ⟨false, ⟨v⟩⟩ => Int.ofNat v
  | ⟨true, ⟨v⟩⟩ => Int.negSucc (v - 1)

def clauseToTnps (C : G1.Clause) : Clause := C.map (fun l => litToTnps (OLit.ofG1 l))

def cnfToTnps (F : G1.Cnf) : CNF := F.map clauseToTnps

/-- One-based literal evaluation agrees. -/
theorem litToTnps_eval (α : Nat → Bool) (l : G1.Lit) (h : 1 ≤ l.var) :
    litTrue α (litToTnps (OLit.ofG1 l)) = G1.Lit.eval α l := by
  cases l with
  | pos v =>
      have hv0 : 0 < v := by simp only [G1.Lit.var_pos] at h; omega
      have hv : (v - 1) + 1 = v := Nat.succ_pred_eq_of_pos hv0
      show litTrue α (Int.ofNat v) = α v
      rw [← hv, litTrue_pos]
  | neg v =>
      have hv0 : 0 < v := by simp only [G1.Lit.var_neg] at h; omega
      have hv : (v - 1) + 1 = v := Nat.succ_pred_eq_of_pos hv0
      show litTrue α (Int.negSucc (v - 1)) = !(α v)
      rw [litTrue_neg, hv]

/-- Clause satisfaction is preserved by the literal translation. -/
theorem clauseToTnps_csat (α : Nat → Bool) (C : G1.Clause) (h : ∀ l ∈ C, 1 ≤ l.var) :
    CSat α (clauseToTnps C) ↔ G1.CSat C α := by
  rw [G1.csat_exists]
  show (∃ l', l' ∈ clauseToTnps C ∧ litTrue α l' = true) ↔ _
  constructor
  · rintro ⟨l', hl', ht⟩
    rw [clauseToTnps, List.mem_map] at hl'
    obtain ⟨l, hl, rfl⟩ := hl'
    exact ⟨l, hl, by simpa [litToTnps_eval α l (h l hl)] using ht⟩
  · rintro ⟨l, hl, ht⟩
    exact ⟨litToTnps (OLit.ofG1 l), List.mem_map.mpr ⟨l, hl, rfl⟩,
      by simpa [litToTnps_eval α l (h l hl)] using ht⟩

/-- CNF satisfaction is preserved by the clause translation. -/
theorem cnfToTnps_fsat (α : Nat → Bool) (F : G1.Cnf)
    (hb : ∀ C ∈ F, ∀ l ∈ C, 1 ≤ l.var) :
    FSat α (cnfToTnps F) ↔ G1.Sat F α := by
  rw [G1.sat_forall]
  show (∀ C', C' ∈ F.map clauseToTnps → CSat α C') ↔ _
  constructor
  · intro h C hC
    exact (clauseToTnps_csat α C (hb C hC)).mp
      (h (clauseToTnps C) (List.mem_map.mpr ⟨C, hC, rfl⟩))
  · intro h C' hC'
    rw [List.mem_map] at hC'
    obtain ⟨C, hC, rfl⟩ := hC'
    exact (clauseToTnps_csat α C (hb C hC)).mpr (h C hC)

/-- **Satisfiability is preserved.**  `cnfToTnps F` is satisfiable iff `F` is
    (under the positivity hypothesis). -/
theorem cnfToTnps_sat (F : G1.Cnf) (hb : ∀ C ∈ F, ∀ l ∈ C, 1 ≤ l.var) :
    Sat (cnfToTnps F) ↔ ∃ τ : Nat → Bool, G1.Sat F τ := by
  unfold Sat
  exact ⟨fun ⟨α, hα⟩ => ⟨α, (cnfToTnps_fsat α F hb).mp hα⟩,
         fun ⟨τ, hτ⟩ => ⟨τ, (cnfToTnps_fsat τ F hb).mpr hτ⟩⟩

/-! ## 2. Positivity of the emitted variables (`enc_bounds`, the `1 ≤ v` half)

  Every literal the encoder emits is one-based: gate outputs are `Lit.pos s.next`
  and interned bits are `Lit.pos (s.next + i)` with `s.next ≥ 1`, and all clause
  literals are those atoms, negations of them, or the fresh output.  The
  predicate `PLitPos` records `1 ≤ var` for a Rust literal; `ClausesPos` for a
  clause list. -/

/-- A Rust literal whose non-constant case has a positive variable. -/
def PLitPos : ProdEnc.PLit → Prop
  | .pc _ => True
  | .pv l => 1 ≤ l.var

/-- Every literal in every clause is a positive-variable literal. -/
def ClausesPos (F : G1.Cnf) : Prop := ∀ C ∈ F, ∀ l ∈ C, 1 ≤ l.var

theorem andC_pos (a b : G1.Lit) (v : Nat) (ha : 1 ≤ a.var) (hb : 1 ≤ b.var) (hv : 1 ≤ v) :
    ClausesPos (G1.andC a b v) := by
  intro C hC l hl
  simp only [G1.andC] at hC
  rcases List.mem_cons.mp hC with rfl | hC
  · rcases List.mem_cons.mp hl with rfl | hl
    · simpa [G1.Lit.var_not] using ha
    · rcases List.mem_cons.mp hl with rfl | hl
      · simpa [G1.Lit.var_not] using hb
      · rcases List.mem_cons.mp hl with rfl | hl
        · simpa [G1.Lit.var_pos] using hv
        · simp at hl
  · rcases List.mem_cons.mp hC with rfl | hC
    · rcases List.mem_cons.mp hl with rfl | hl
      · simpa [G1.Lit.var_pos] using ha
      · rcases List.mem_cons.mp hl with rfl | hl
        · simpa [G1.Lit.var_neg] using hv
        · simp at hl
    · rcases List.mem_cons.mp hC with rfl | hC
      · rcases List.mem_cons.mp hl with rfl | hl
        · simpa [G1.Lit.var_pos] using hb
        · rcases List.mem_cons.mp hl with rfl | hl
          · simpa [G1.Lit.var_neg] using hv
          · simp at hl
      · simp at hC

theorem xorC_pos (a b : G1.Lit) (v : Nat) (ha : 1 ≤ a.var) (hb : 1 ≤ b.var) (hv : 1 ≤ v) :
    ClausesPos (G1.xorC a b v) := by
  intro C hC l hl
  simp only [G1.xorC] at hC
  rcases List.mem_cons.mp hC with rfl | hC
  · rcases List.mem_cons.mp hl with rfl | hl
    · simpa [G1.Lit.var_not] using ha
    · rcases List.mem_cons.mp hl with rfl | hl
      · simpa [G1.Lit.var_not] using hb
      · rcases List.mem_cons.mp hl with rfl | hl
        · simpa [G1.Lit.var_neg] using hv
        · simp at hl
  · rcases List.mem_cons.mp hC with rfl | hC
    · rcases List.mem_cons.mp hl with rfl | hl
      · simpa [G1.Lit.var_pos] using ha
      · rcases List.mem_cons.mp hl with rfl | hl
        · simpa [G1.Lit.var_pos] using hb
        · rcases List.mem_cons.mp hl with rfl | hl
          · simpa [G1.Lit.var_neg] using hv
          · simp at hl
    · rcases List.mem_cons.mp hC with rfl | hC
      · rcases List.mem_cons.mp hl with rfl | hl
        · simpa [G1.Lit.var_pos] using ha
        · rcases List.mem_cons.mp hl with rfl | hl
          · simpa [G1.Lit.var_not] using hb
          · rcases List.mem_cons.mp hl with rfl | hl
            · simpa [G1.Lit.var_pos] using hv
            · simp at hl
      · rcases List.mem_cons.mp hC with rfl | hC
        · rcases List.mem_cons.mp hl with rfl | hl
          · simpa [G1.Lit.var_not] using ha
          · rcases List.mem_cons.mp hl with rfl | hl
            · simpa [G1.Lit.var_pos] using hb
            · rcases List.mem_cons.mp hl with rfl | hl
              · simpa [G1.Lit.var_pos] using hv
              · simp at hl
        · simp at hC

theorem PLitPos_neg {p : ProdEnc.PLit} (h : PLitPos p) : PLitPos p.neg := by
  cases p with
  | pc b => exact trivial
  | pv l => simpa [PLitPos, ProdEnc.PLit.neg, G1.Lit.var_not] using h

theorem andL_pos (a b : ProdEnc.PLit) (s : ProdEnc.St) (ha : PLitPos a) (hb : PLitPos b)
    (hn : 1 ≤ s.next) :
    ClausesPos (ProdEnc.andL a b s).1 ∧ PLitPos (ProdEnc.andL a b s).2.1 := by
  unfold ProdEnc.andL
  cases a with
  | pv l =>
    cases b with
    | pv m =>
      by_cases h1 : (ProdEnc.PLit.pv l) = (ProdEnc.PLit.pv m)
      · rw [if_pos h1]; exact ⟨fun C hC => by simp at hC, ha⟩
      · rw [if_neg h1]
        by_cases h2 : (ProdEnc.PLit.pv l) = (ProdEnc.PLit.pv m).neg
        · rw [if_pos h2]; exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
        · rw [if_neg h2]
          exact ⟨andC_pos l m s.next (by simpa [PLitPos] using ha)
                   (by simpa [PLitPos] using hb) hn, by simp only [PLitPos]; exact hn⟩
    | pc bb =>
      cases bb with
      | false => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
      | true => exact ⟨fun C hC => by simp at hC, ha⟩
  | pc ba =>
    cases ba with
    | false =>
      cases b with
      | pv m => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
      | pc bb =>
        cases bb with
        | false => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
        | true => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
    | true =>
      cases b with
      | pv m => exact ⟨fun C hC => by simp at hC, hb⟩
      | pc bb =>
        cases bb with
        | false => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
        | true => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩

theorem xorL_pos (a b : ProdEnc.PLit) (s : ProdEnc.St) (ha : PLitPos a) (hb : PLitPos b)
    (hn : 1 ≤ s.next) :
    ClausesPos (ProdEnc.xorL a b s).1 ∧ PLitPos (ProdEnc.xorL a b s).2.1 := by
  unfold ProdEnc.xorL
  cases a with
  | pv l =>
    cases b with
    | pv m =>
      by_cases h1 : (ProdEnc.PLit.pv l) = (ProdEnc.PLit.pv m)
      · rw [if_pos h1]; exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
      · rw [if_neg h1]
        by_cases h2 : (ProdEnc.PLit.pv l) = (ProdEnc.PLit.pv m).neg
        · rw [if_pos h2]; exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
        · rw [if_neg h2]
          exact ⟨xorC_pos l m s.next (by simpa [PLitPos] using ha)
                   (by simpa [PLitPos] using hb) hn, by simp only [PLitPos]; exact hn⟩
    | pc bb =>
      cases bb with
      | false => exact ⟨fun C hC => by simp at hC, ha⟩
      | true => exact ⟨fun C hC => by simp at hC, PLitPos_neg ha⟩
  | pc ba =>
    cases ba with
    | false =>
      cases b with
      | pv m => exact ⟨fun C hC => by simp at hC, hb⟩
      | pc bb =>
        cases bb with
        | false => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
        | true => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
    | true =>
      cases b with
      | pv m => exact ⟨fun C hC => by simp at hC, PLitPos_neg hb⟩
      | pc bb =>
        cases bb with
        | false => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩
        | true => exact ⟨fun C hC => by simp at hC, by simp [PLitPos]⟩

theorem orL_pos (a b : ProdEnc.PLit) (s : ProdEnc.St) (ha : PLitPos a) (hb : PLitPos b)
    (hn : 1 ≤ s.next) :
    ClausesPos (ProdEnc.orL a b s).1 ∧ PLitPos (ProdEnc.orL a b s).2.1 := by
  unfold ProdEnc.orL
  obtain ⟨hc, hr⟩ := andL_pos a.neg b.neg s (PLitPos_neg ha) (PLitPos_neg hb) hn
  exact ⟨hc, PLitPos_neg hr⟩

theorem xnorL_pos (a b : ProdEnc.PLit) (s : ProdEnc.St) (ha : PLitPos a) (hb : PLitPos b)
    (hn : 1 ≤ s.next) :
    ClausesPos (ProdEnc.xnorL a b s).1 ∧ PLitPos (ProdEnc.xnorL a b s).2.1 := by
  unfold ProdEnc.xnorL
  obtain ⟨hc, hr⟩ := xorL_pos a b s ha hb hn
  exact ⟨hc, PLitPos_neg hr⟩

theorem majL_pos (a b c : ProdEnc.PLit) (s : ProdEnc.St) (ha : PLitPos a) (hb : PLitPos b)
    (hc : PLitPos c) (hn : 1 ≤ s.next) :
    ClausesPos (ProdEnc.majL a b c s).1 ∧ PLitPos (ProdEnc.majL a b c s).2.1 := by
  simp only [ProdEnc.majL]
  have h01 : s.next ≤ (ProdEnc.andL a b s).2.2.next := ProdEnc.andL_next_ge a b s
  have h12 : (ProdEnc.andL a b s).2.2.next
      ≤ (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.2.next :=
    ProdEnc.xorL_next_ge a b (ProdEnc.andL a b s).2.2
  have h23 : (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.2.next
      ≤ (ProdEnc.andL c (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.1
          (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.2).2.2.next :=
    ProdEnc.andL_next_ge c _ _
  obtain ⟨hc1, hr1⟩ := andL_pos a b s ha hb hn
  have hn1 : 1 ≤ (ProdEnc.andL a b s).2.2.next := Nat.le_trans hn h01
  obtain ⟨hc2, hr2⟩ := xorL_pos a b (ProdEnc.andL a b s).2.2 ha hb hn1
  have hn2 : 1 ≤ (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.2.next :=
    Nat.le_trans hn1 h12
  obtain ⟨hc3, hr3⟩ := andL_pos c (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.1
      (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.2 hc hr2 hn2
  have hn3 : 1 ≤ (ProdEnc.andL c (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.1
      (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.2).2.2.next := Nat.le_trans hn2 h23
  obtain ⟨hc4, hr4⟩ := orL_pos (ProdEnc.andL a b s).2.1
      (ProdEnc.andL c (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.1
        (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.2).2.1
      (ProdEnc.andL c (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.1
        (ProdEnc.xorL a b (ProdEnc.andL a b s).2.2).2.2).2.2 hr1 hr3 hn3
  refine ⟨?_, hr4⟩
  intro C hC l hl
  rcases List.mem_append.mp hC with hC | hC
  · rcases List.mem_append.mp hC with hC | hC
    · rcases List.mem_append.mp hC with hC | hC
      · exact hc1 C hC l hl
      · exact hc2 C hC l hl
    · exact hc3 C hC l hl
  · exact hc4 C hC l hl

theorem addBitsL_pos : ∀ (ps : List (ProdEnc.PLit × ProdEnc.PLit)) (carry : ProdEnc.PLit)
    (s : ProdEnc.St),
    (∀ p ∈ ps, PLitPos p.1 ∧ PLitPos p.2) → PLitPos carry → 1 ≤ s.next →
    ClausesPos (ProdEnc.addBitsL ps carry s).1
    ∧ (∀ l ∈ (ProdEnc.addBitsL ps carry s).2.1, PLitPos l)
    ∧ PLitPos (ProdEnc.addBitsL ps carry s).2.2.1
  | [], carry, s, _, hc, _ => by
      show ClausesPos [] ∧ (∀ l ∈ ([] : List ProdEnc.PLit), PLitPos l) ∧ PLitPos carry
      exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hc⟩
  | (x, y) :: rest, carry, s, hps, hc, hn => by
      simp only [ProdEnc.addBitsL]
      obtain ⟨hx, hy⟩ := hps (x, y) (by simp)
      have hn01 : 1 ≤ (ProdEnc.xorL x y s).2.2.next :=
        Nat.le_trans hn (ProdEnc.xorL_next_ge x y s)
      have hn12 : 1 ≤ (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2.next :=
        Nat.le_trans hn01 (ProdEnc.xorL_next_ge _ _ _)
      have hn23 : 1 ≤ (ProdEnc.majL x y carry
          (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2).2.2.next :=
        Nat.le_trans hn12 (ProdEnc.majL_next_ge _ _ _ _)
      obtain ⟨hc1, hr1⟩ := xorL_pos x y s hx hy hn
      obtain ⟨hc2, hr2⟩ := xorL_pos (ProdEnc.xorL x y s).2.1 carry
        (ProdEnc.xorL x y s).2.2 hr1 hc hn01
      obtain ⟨hc3, hr3⟩ := majL_pos x y carry
          (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2
          hx hy hc hn12
      have hps' : ∀ p ∈ rest, PLitPos p.1 ∧ PLitPos p.2 := fun p hp => hps p (by simp [hp])
      obtain ⟨hc4, hr4, hcarry⟩ := addBitsL_pos rest
          (ProdEnc.majL x y carry
            (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2).2.1
          (ProdEnc.majL x y carry
            (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2).2.2
          hps' hr3 hn23
      refine ⟨?_, ?_, hcarry⟩
      · intro C hC l hl
        rcases List.mem_append.mp hC with hC | hC
        · rcases List.mem_append.mp hC with hC | hC
          · rcases List.mem_append.mp hC with hC | hC
            · exact hc1 C hC l hl
            · exact hc2 C hC l hl
          · exact hc3 C hC l hl
        · exact hc4 C hC l hl
      · intro l hl
        rcases List.mem_cons.mp hl with rfl | hl
        · exact hr2
        · exact hr4 l hl

theorem eqBitsL_pos : ∀ (ps : List (ProdEnc.PLit × ProdEnc.PLit)) (acc : ProdEnc.PLit)
    (s : ProdEnc.St),
    (∀ p ∈ ps, PLitPos p.1 ∧ PLitPos p.2) → PLitPos acc → 1 ≤ s.next →
    ClausesPos (ProdEnc.eqBitsL ps acc s).1 ∧ PLitPos (ProdEnc.eqBitsL ps acc s).2.1
  | [], acc, s, _, hacc, _ => by
      show ClausesPos [] ∧ PLitPos acc
      exact ⟨fun C hC => by simp at hC, hacc⟩
  | (x, y) :: rest, acc, s, hps, hacc, hn => by
      simp only [ProdEnc.eqBitsL]
      obtain ⟨hx, hy⟩ := hps (x, y) (by simp)
      have hn01 : 1 ≤ (ProdEnc.xnorL x y s).2.2.next :=
        Nat.le_trans hn (ProdEnc.xnorL_next_ge x y s)
      have hn12 : 1 ≤ (ProdEnc.andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2).2.2.next :=
        Nat.le_trans hn01 (ProdEnc.andL_next_ge _ _ _)
      obtain ⟨hc1, hr1⟩ := xnorL_pos x y s hx hy hn
      obtain ⟨hc2, hr2⟩ := andL_pos acc (ProdEnc.xnorL x y s).2.1
        (ProdEnc.xnorL x y s).2.2 hacc hr1 hn01
      have hps' : ∀ p ∈ rest, PLitPos p.1 ∧ PLitPos p.2 := fun p hp => hps p (by simp [hp])
      obtain ⟨hc3, hr3⟩ := eqBitsL_pos rest
          (ProdEnc.andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2).2.1
          (ProdEnc.andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2).2.2
          hps' hr2 hn12
      refine ⟨?_, hr3⟩
      intro C hC l hl
      rcases List.mem_append.mp hC with hC | hC
      · rcases List.mem_append.mp hC with hC | hC
        · exact hc1 C hC l hl
        · exact hc2 C hC l hl
      · exact hc3 C hC l hl

/-! ## 3. Positive-variable closure up the pipeline, and `enc_bounds` / `prod_accept` -/

/-- Every internally-stored word bit has a positive variable. -/
def VarsPos (s : ProdEnc.St) : Prop :=
  ∀ (x w : Nat) (bits : List G1.Lit), ProdEnc.lookupVar x w s.vars = some bits →
    ∀ l ∈ bits, 1 ≤ l.var

def PosState (s : ProdEnc.St) : Prop := 1 ≤ s.next ∧ VarsPos s

theorem varsPos_of_vars_eq {s s' : ProdEnc.St} (hv : s'.vars = s.vars) (h : VarsPos s) :
    VarsPos s' := by
  intro x w bits hlk
  rw [hv] at hlk
  exact h x w bits hlk

theorem posState_initial : PosState ProdEnc.initialSt := by
  refine ⟨by decide, ?_⟩
  intro x w bits h
  simp [ProdEnc.initialSt, ProdEnc.lookupVar] at h

theorem posState_andL (a b : ProdEnc.PLit) (s : ProdEnc.St) (hs : PosState s) :
    PosState (ProdEnc.andL a b s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.andL_next_ge a b s),
   varsPos_of_vars_eq (ProdEnc.andL_vars a b s) hs.2⟩

theorem posState_xorL (a b : ProdEnc.PLit) (s : ProdEnc.St) (hs : PosState s) :
    PosState (ProdEnc.xorL a b s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.xorL_next_ge a b s),
   varsPos_of_vars_eq (ProdEnc.xorL_vars a b s) hs.2⟩

theorem posState_orL (a b : ProdEnc.PLit) (s : ProdEnc.St) (hs : PosState s) :
    PosState (ProdEnc.orL a b s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.orL_next_ge a b s),
   varsPos_of_vars_eq (ProdEnc.orL_vars a b s) hs.2⟩

theorem posState_xnorL (a b : ProdEnc.PLit) (s : ProdEnc.St) (hs : PosState s) :
    PosState (ProdEnc.xnorL a b s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.xnorL_next_ge a b s),
   varsPos_of_vars_eq (ProdEnc.xnorL_vars a b s) hs.2⟩

theorem posState_majL (a b c : ProdEnc.PLit) (s : ProdEnc.St) (hs : PosState s) :
    PosState (ProdEnc.majL a b c s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.majL_next_ge a b c s),
   varsPos_of_vars_eq (ProdEnc.majL_vars a b c s) hs.2⟩

theorem posState_addBitsL : ∀ (ps : List (ProdEnc.PLit × ProdEnc.PLit)) (carry : ProdEnc.PLit)
    (s : ProdEnc.St), PosState s → PosState (ProdEnc.addBitsL ps carry s).2.2.2
  | [], carry, s, hs => hs
  | (x, y) :: rest, carry, s, hs => by
      have h1 := posState_xorL x y s hs
      have h2 := posState_xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2 h1
      have h3 := posState_majL x y carry
        (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2 h2
      exact posState_addBitsL rest
        (ProdEnc.majL x y carry
          (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2).2.1
        (ProdEnc.majL x y carry
          (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2).2.2 h3

theorem posState_eqBitsL : ∀ (ps : List (ProdEnc.PLit × ProdEnc.PLit)) (acc : ProdEnc.PLit)
    (s : ProdEnc.St), PosState s → PosState (ProdEnc.eqBitsL ps acc s).2.2
  | [], acc, s, hs => hs
  | (x, y) :: rest, acc, s, hs => by
      have h1 := posState_xnorL x y s hs
      have h2 := posState_andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2 h1
      exact posState_eqBitsL rest
        (ProdEnc.andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2).2.1
        (ProdEnc.andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2).2.2 h2

theorem bitsL_pos (t : G1.Term) :
    ∀ (s : ProdEnc.St), PosState s →
      ClausesPos (ProdEnc.bitsL t s).1
      ∧ (∀ l ∈ (ProdEnc.bitsL t s).2.1, PLitPos l)
      ∧ PosState (ProdEnc.bitsL t s).2.2 := by
  induction t with
  | tru => intro s hs; simp only [ProdEnc.bitsL]; exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hs⟩
  | fls => intro s hs; simp only [ProdEnc.bitsL]; exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hs⟩
  | not t ih => intro s hs; simp only [ProdEnc.bitsL]; exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hs⟩
  | eq n a b iha ihb => intro s hs; simp only [ProdEnc.bitsL]; exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hs⟩
  | var n x =>
      intro s hs
      obtain ⟨hn, hv⟩ := hs
      cases hlk : ProdEnc.lookupVar x n s.vars with
      | some bits =>
          rw [ProdEnc.bitsL_var_hit n x s bits hlk]
          refine ⟨fun C hC => by simp at hC, ?_, ⟨hn, hv⟩⟩
          intro l hl
          rw [List.mem_map] at hl
          obtain ⟨b, hb, rfl⟩ := hl
          exact hv x n bits hlk b hb
      | none =>
          rw [ProdEnc.bitsL_var_miss n x s hlk]
          refine ⟨fun C hC => by simp at hC, ?_, ?_⟩
          · intro l hl
            rw [List.mem_map] at hl
            obtain ⟨b, hb, rfl⟩ := hl
            exact Nat.le_trans hn (ProdEnc.allocBits_mem_bounds s n b hb).1
          · refine ⟨?_, ?_⟩
            · show 1 ≤ (ProdEnc.missSt s x n).next
              simp only [ProdEnc.missSt]; omega
            · intro x' w' bits hlk'
              simp only [ProdEnc.missSt, ProdEnc.lookupVar] at hlk'
              split at hlk'
              · simp only [Option.some.injEq] at hlk'
                rw [← hlk']
                exact fun l hl => Nat.le_trans hn (ProdEnc.allocBits_mem_bounds s n l hl).1
              · exact hv x' w' bits hlk'
  | const n v0 =>
      intro s hs
      simp only [ProdEnc.bitsL]
      refine ⟨fun C hC => by simp at hC, ?_, hs⟩
      intro l hl
      rw [List.mem_map] at hl
      obtain ⟨i, _, rfl⟩ := hl
      exact trivial
  | add n a b iha ihb =>
      intro s hs
      simp only [ProdEnc.bitsL]
      obtain ⟨hc1, hb1, hp1⟩ := iha s hs
      obtain ⟨hc2, hb2, hp2⟩ := ihb (ProdEnc.bitsL a s).2.2 hp1
      have hzip : ∀ p ∈ (ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1,
          PLitPos p.1 ∧ PLitPos p.2 :=
        fun p hp => ⟨hb1 p.1 (ProdEnc.mem_zip_fst hp), hb2 p.2 (ProdEnc.mem_zip_snd hp)⟩
      obtain ⟨hc3, hb3, _⟩ := addBitsL_pos
        ((ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1)
        (ProdEnc.PLit.pc false) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hzip trivial hp2.1
      refine ⟨?_, hb3, posState_addBitsL _ _ _ hp2⟩
      intro C hC l hl
      rcases List.mem_append.mp hC with hC | hC
      · rcases List.mem_append.mp hC with hC | hC
        · exact hc1 C hC l hl
        · exact hc2 C hC l hl
      · exact hc3 C hC l hl
  | sub n a b iha ihb =>
      intro s hs
      simp only [ProdEnc.bitsL]
      obtain ⟨hc1, hb1, hp1⟩ := iha s hs
      obtain ⟨hc2, hb2, hp2⟩ := ihb (ProdEnc.bitsL a s).2.2 hp1
      have hzip : ∀ p ∈ (ProdEnc.bitsL a s).2.1.zip ((ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1.map ProdEnc.PLit.neg),
          PLitPos p.1 ∧ PLitPos p.2 :=
        fun p hp => ⟨hb1 p.1 (ProdEnc.mem_zip_fst hp),
          (by obtain ⟨b2, hb2', hb2eq⟩ := List.mem_map.mp (ProdEnc.mem_zip_snd hp)
              rw [← hb2eq]; exact PLitPos_neg (hb2 b2 hb2'))⟩
      obtain ⟨hc3, hb3, _⟩ := addBitsL_pos
        ((ProdEnc.bitsL a s).2.1.zip ((ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1.map ProdEnc.PLit.neg))
        (ProdEnc.PLit.pc true) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hzip trivial hp2.1
      refine ⟨?_, hb3, posState_addBitsL _ _ _ hp2⟩
      intro C hC l hl
      rcases List.mem_append.mp hC with hC | hC
      · rcases List.mem_append.mp hC with hC | hC
        · exact hc1 C hC l hl
        · exact hc2 C hC l hl
      · exact hc3 C hC l hl

theorem boolLitL_pos (t : G1.Term) :
    ∀ (s : ProdEnc.St), PosState s →
      ClausesPos (ProdEnc.boolLitL t s).1
      ∧ PLitPos (ProdEnc.boolLitL t s).2.1
      ∧ PosState (ProdEnc.boolLitL t s).2.2 := by
  induction t with
  | tru => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | fls => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | not t ih =>
      intro s hs
      obtain ⟨hc, hr, hp⟩ := ih s hs
      simp only [ProdEnc.boolLitL]
      exact ⟨hc, PLitPos_neg hr, hp⟩
  | eq n a b iha ihb =>
      intro s hs
      simp only [ProdEnc.boolLitL]
      obtain ⟨hc1, hb1, hp1⟩ := bitsL_pos a s hs
      obtain ⟨hc2, hb2, hp2⟩ := bitsL_pos b (ProdEnc.bitsL a s).2.2 hp1
      have hzip : ∀ p ∈ (ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1,
          PLitPos p.1 ∧ PLitPos p.2 :=
        fun p hp => ⟨hb1 p.1 (ProdEnc.mem_zip_fst hp), hb2 p.2 (ProdEnc.mem_zip_snd hp)⟩
      obtain ⟨hc3, hr3⟩ := eqBitsL_pos
        ((ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1)
        (ProdEnc.PLit.pc true) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hzip trivial hp2.1
      refine ⟨?_, hr3, posState_eqBitsL _ _ _ hp2⟩
      intro C hC l hl
      rcases List.mem_append.mp hC with hC | hC
      · rcases List.mem_append.mp hC with hC | hC
        · exact hc1 C hC l hl
        · exact hc2 C hC l hl
      · exact hc3 C hC l hl
  | var n x => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | const n v0 => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | add n a b iha ihb => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | sub n a b iha ihb => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩

theorem assertNeg_pos (top : ProdEnc.PLit) (h : PLitPos top) :
    ClausesPos (ProdEnc.assertNeg top) := by
  unfold ProdEnc.assertNeg
  cases top with
  | pc b => cases b with
    | false =>
        show ClausesPos ([] : G1.Cnf)
        intro C hC; simp at hC
    | true =>
        show ClausesPos ([[]] : G1.Cnf)
        intro C hC l hl
        rcases List.mem_cons.mp hC with rfl | hC
        · simp at hl
        · simp at hC
  | pv l =>
      show ClausesPos ([[l.not]] : G1.Cnf)
      intro C hC l' hl'
      rcases List.mem_cons.mp hC with rfl | hC
      · rcases List.mem_cons.mp hl' with rfl | hl'
        · simpa [G1.Lit.var_not] using (show 1 ≤ l.var from h)
        · simp at hl'
      · simp at hC

/-- **`enc_bounds` (positivity half).**  Every literal of `enc t` has a positive
    variable — the one-based invariant of the production encoder. -/
theorem enc_bounds_pos (t : G1.Term) (hty : G1.HasTy t .bool) :
    ∀ C ∈ (ProdEnc.enc t).clauses, ∀ l ∈ C, 1 ≤ l.var := by
  have hs : PosState ProdEnc.initialSt := posState_initial
  obtain ⟨hc, hr, _⟩ := boolLitL_pos t ProdEnc.initialSt hs
  intro C hC l hl
  show 1 ≤ l.var
  change C ∈ (ProdEnc.boolLitL t ProdEnc.initialSt).1
      ++ ProdEnc.assertNeg (ProdEnc.boolLitL t ProdEnc.initialSt).2.1 at hC
  rcases List.mem_append.mp hC with hC | hC
  · exact hc C hC l hl
  · exact assertNeg_pos (ProdEnc.boolLitL t ProdEnc.initialSt).2.1 hr C hC l hl

/-! ### The upper half: clause support (`l.var < next`) for `boolLitL`

  The missing piece for `enc_bounds`'s `≤ numVars` half: a structural
  clause-support induction showing every literal emitted by `boolLitL`/`bitsL`
  is below the resulting counter `next`.  This reuses the already-proved support
  machinery (`*_mentions` via `addBitsL_transitionOK`/`eqBitsL_transitionOK`,
  `addBitsL_bounds`/`eqBitsL_bounds`) rather than the eval-threaded
  `bitsL_extend`. -/

/-- Every internally-stored word bit is below the counter. -/
def VarsBelowSt (s : ProdEnc.St) : Prop :=
  ∀ (x w : Nat) (bits : List G1.Lit), ProdEnc.lookupVar x w s.vars = some bits →
    ∀ l ∈ bits, l.var < s.next

def BelowState (s : ProdEnc.St) : Prop := 1 ≤ s.next ∧ VarsBelowSt s

theorem varsBelowSt_of_vars_eq {s s' : ProdEnc.St} (hv : s'.vars = s.vars)
    (hn : s.next ≤ s'.next) (h : VarsBelowSt s) : VarsBelowSt s' := by
  intro x w bits hlk
  rw [hv] at hlk
  exact fun l hl => Nat.lt_of_lt_of_le (h x w bits hlk l hl) hn

theorem belowState_initial : BelowState ProdEnc.initialSt := by
  refine ⟨by decide, ?_⟩
  intro x w bits h
  simp [ProdEnc.initialSt, ProdEnc.lookupVar] at h

theorem belowState_andL (a b : ProdEnc.PLit) (s : ProdEnc.St) (hs : BelowState s) :
    BelowState (ProdEnc.andL a b s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.andL_next_ge a b s),
   varsBelowSt_of_vars_eq (ProdEnc.andL_vars a b s) (ProdEnc.andL_next_ge a b s) hs.2⟩

theorem belowState_xorL (a b : ProdEnc.PLit) (s : ProdEnc.St) (hs : BelowState s) :
    BelowState (ProdEnc.xorL a b s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.xorL_next_ge a b s),
   varsBelowSt_of_vars_eq (ProdEnc.xorL_vars a b s) (ProdEnc.xorL_next_ge a b s) hs.2⟩

theorem belowState_orL (a b : ProdEnc.PLit) (s : ProdEnc.St) (hs : BelowState s) :
    BelowState (ProdEnc.orL a b s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.orL_next_ge a b s),
   varsBelowSt_of_vars_eq (ProdEnc.orL_vars a b s) (ProdEnc.orL_next_ge a b s) hs.2⟩

theorem belowState_xnorL (a b : ProdEnc.PLit) (s : ProdEnc.St) (hs : BelowState s) :
    BelowState (ProdEnc.xnorL a b s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.xnorL_next_ge a b s),
   varsBelowSt_of_vars_eq (ProdEnc.xnorL_vars a b s) (ProdEnc.xnorL_next_ge a b s) hs.2⟩

theorem belowState_majL (a b c : ProdEnc.PLit) (s : ProdEnc.St) (hs : BelowState s) :
    BelowState (ProdEnc.majL a b c s).2.2 :=
  ⟨Nat.le_trans hs.1 (ProdEnc.majL_next_ge a b c s),
   varsBelowSt_of_vars_eq (ProdEnc.majL_vars a b c s) (ProdEnc.majL_next_ge a b c s) hs.2⟩

theorem belowState_addBitsL : ∀ (ps : List (ProdEnc.PLit × ProdEnc.PLit)) (carry : ProdEnc.PLit)
    (s : ProdEnc.St), BelowState s → BelowState (ProdEnc.addBitsL ps carry s).2.2.2
  | [], carry, s, hs => hs
  | (x, y) :: rest, carry, s, hs => by
      have h1 := belowState_xorL x y s hs
      have h2 := belowState_xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2 h1
      have h3 := belowState_majL x y carry
        (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2 h2
      exact belowState_addBitsL rest
        (ProdEnc.majL x y carry
          (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2).2.1
        (ProdEnc.majL x y carry
          (ProdEnc.xorL (ProdEnc.xorL x y s).2.1 carry (ProdEnc.xorL x y s).2.2).2.2).2.2 h3

theorem belowState_eqBitsL : ∀ (ps : List (ProdEnc.PLit × ProdEnc.PLit)) (acc : ProdEnc.PLit)
    (s : ProdEnc.St), BelowState s → BelowState (ProdEnc.eqBitsL ps acc s).2.2
  | [], acc, s, hs => hs
  | (x, y) :: rest, acc, s, hs => by
      have h1 := belowState_xnorL x y s hs
      have h2 := belowState_andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2 h1
      exact belowState_eqBitsL rest
        (ProdEnc.andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2).2.1
        (ProdEnc.andL acc (ProdEnc.xnorL x y s).2.1 (ProdEnc.xnorL x y s).2.2).2.2 h2

theorem bitsL_next_ge (t : G1.Term) : ∀ (s : ProdEnc.St), s.next ≤ (ProdEnc.bitsL t s).2.2.next := by
  induction t with
  | tru => intro s; simp [ProdEnc.bitsL]
  | fls => intro s; simp [ProdEnc.bitsL]
  | not t ih => intro s; simp [ProdEnc.bitsL]
  | eq n a b iha ihb => intro s; simp [ProdEnc.bitsL]
  | var n x =>
      intro s
      cases hlk : ProdEnc.lookupVar x n s.vars with
      | some bits => rw [ProdEnc.bitsL_var_hit n x s bits hlk]; exact Nat.le_refl _
      | none => rw [ProdEnc.bitsL_var_miss n x s hlk]; simp only [ProdEnc.missSt]; omega
  | const n v0 => intro s; simp [ProdEnc.bitsL]
  | add n a b iha ihb =>
      intro s
      simp only [ProdEnc.bitsL]
      exact Nat.le_trans (iha s) (Nat.le_trans (ihb _) (ProdEnc.addBitsL_next_ge _ _ _))
  | sub n a b iha ihb =>
      intro s
      simp only [ProdEnc.bitsL]
      exact Nat.le_trans (iha s) (Nat.le_trans (ihb _) (ProdEnc.addBitsL_next_ge _ _ _))

theorem bitsL_below (t : G1.Term) :
    ∀ (s : ProdEnc.St), BelowState s →
      (∀ C ∈ (ProdEnc.bitsL t s).1, ∀ l ∈ C, l.var < (ProdEnc.bitsL t s).2.2.next)
      ∧ (∀ l ∈ (ProdEnc.bitsL t s).2.1, ProdEnc.VarsBelow (ProdEnc.bitsL t s).2.2.next l)
      ∧ BelowState (ProdEnc.bitsL t s).2.2 := by
  induction t with
  | tru => intro s hs; simp only [ProdEnc.bitsL]; exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hs⟩
  | fls => intro s hs; simp only [ProdEnc.bitsL]; exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hs⟩
  | not t ih => intro s hs; simp only [ProdEnc.bitsL]; exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hs⟩
  | eq n a b iha ihb => intro s hs; simp only [ProdEnc.bitsL]; exact ⟨fun C hC => by simp at hC, fun l hl => by simp at hl, hs⟩
  | var n x =>
      intro s hs
      obtain ⟨hn, hv⟩ := hs
      cases hlk : ProdEnc.lookupVar x n s.vars with
      | some bits =>
          rw [ProdEnc.bitsL_var_hit n x s bits hlk]
          refine ⟨fun C hC => by simp at hC, ?_, ⟨hn, hv⟩⟩
          intro l hl
          rw [List.mem_map] at hl
          obtain ⟨b, hb, rfl⟩ := hl
          exact hv x n bits hlk b hb
      | none =>
          rw [ProdEnc.bitsL_var_miss n x s hlk]
          refine ⟨fun C hC => by simp at hC, ?_, ?_⟩
          · intro l hl
            rw [List.mem_map] at hl
            obtain ⟨b, hb, rfl⟩ := hl
            exact (ProdEnc.allocBits_mem_bounds s n b hb).2
          · refine ⟨?_, ?_⟩
            · show 1 ≤ (ProdEnc.missSt s x n).next
              simp only [ProdEnc.missSt]; omega
            · intro x' w' bits hlk' l hl
              simp only [ProdEnc.missSt, ProdEnc.lookupVar] at hlk'
              split at hlk'
              · simp only [Option.some.injEq] at hlk'
                rw [← hlk'] at hl
                simpa [ProdEnc.missSt] using (ProdEnc.allocBits_mem_bounds s n l hl).2
              · exact Nat.lt_of_lt_of_le (hv x' w' bits hlk' l hl) (by simp only [ProdEnc.missSt]; omega)
  | const n v0 =>
      intro s hs
      simp only [ProdEnc.bitsL]
      refine ⟨fun C hC => by simp at hC, ?_, hs⟩
      intro l hl
      rw [List.mem_map] at hl
      obtain ⟨i, _, rfl⟩ := hl
      exact trivial
  | add n a b iha ihb =>
      intro s hs
      simp only [ProdEnc.bitsL]
      obtain ⟨hc1, hb1, hp1⟩ := iha s hs
      obtain ⟨hc2, hb2, hp2⟩ := ihb (ProdEnc.bitsL a s).2.2 hp1
      have hge2 : (ProdEnc.bitsL a s).2.2.next ≤ (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next :=
        bitsL_next_ge b (ProdEnc.bitsL a s).2.2
      have hpsb : ∀ p ∈ (ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1,
          ProdEnc.VarsBelow (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next p.1
          ∧ ProdEnc.VarsBelow (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next p.2 :=
        fun p hp => ⟨ProdEnc.VarsBelow_mono hge2 (hb1 p.1 (ProdEnc.mem_zip_fst hp)),
                     hb2 p.2 (ProdEnc.mem_zip_snd hp)⟩
      have hTO := ProdEnc.addBitsL_transitionOK
        ((ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1)
        (ProdEnc.PLit.pc false) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hpsb trivial
      obtain ⟨hob, _⟩ := ProdEnc.addBitsL_bounds
        ((ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1)
        (ProdEnc.PLit.pc false) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hpsb trivial
      refine ⟨?_, hob, belowState_addBitsL _ _ _ hp2⟩
      intro C hC l hl
      rcases List.mem_append.mp hC with hC | hC
      · rcases List.mem_append.mp hC with hC | hC
        · exact Nat.lt_of_lt_of_le (hc1 C hC l hl) (Nat.le_trans hge2 hTO.1)
        · exact Nat.lt_of_lt_of_le (hc2 C hC l hl) hTO.1
      · exact hTO.2.1 C hC l hl
  | sub n a b iha ihb =>
      intro s hs
      simp only [ProdEnc.bitsL]
      obtain ⟨hc1, hb1, hp1⟩ := iha s hs
      obtain ⟨hc2, hb2, hp2⟩ := ihb (ProdEnc.bitsL a s).2.2 hp1
      have hge2 : (ProdEnc.bitsL a s).2.2.next ≤ (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next :=
        bitsL_next_ge b (ProdEnc.bitsL a s).2.2
      have hpsb : ∀ p ∈ (ProdEnc.bitsL a s).2.1.zip ((ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1.map ProdEnc.PLit.neg),
          ProdEnc.VarsBelow (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next p.1
          ∧ ProdEnc.VarsBelow (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next p.2 :=
        fun p hp => ⟨ProdEnc.VarsBelow_mono hge2 (hb1 p.1 (ProdEnc.mem_zip_fst hp)),
          (by obtain ⟨b2, hb2', hb2eq⟩ := List.mem_map.mp (ProdEnc.mem_zip_snd hp)
              rw [← hb2eq]; exact ProdEnc.VarsBelow_neg (hb2 b2 hb2'))⟩
      have hTO := ProdEnc.addBitsL_transitionOK
        ((ProdEnc.bitsL a s).2.1.zip ((ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1.map ProdEnc.PLit.neg))
        (ProdEnc.PLit.pc true) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hpsb trivial
      obtain ⟨hob, _⟩ := ProdEnc.addBitsL_bounds
        ((ProdEnc.bitsL a s).2.1.zip ((ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1.map ProdEnc.PLit.neg))
        (ProdEnc.PLit.pc true) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hpsb trivial
      refine ⟨?_, hob, belowState_addBitsL _ _ _ hp2⟩
      intro C hC l hl
      rcases List.mem_append.mp hC with hC | hC
      · rcases List.mem_append.mp hC with hC | hC
        · exact Nat.lt_of_lt_of_le (hc1 C hC l hl) (Nat.le_trans hge2 hTO.1)
        · exact Nat.lt_of_lt_of_le (hc2 C hC l hl) hTO.1
      · exact hTO.2.1 C hC l hl

theorem boolLitL_below (t : G1.Term) :
    ∀ (s : ProdEnc.St), BelowState s →
      (∀ C ∈ (ProdEnc.boolLitL t s).1, ∀ l ∈ C, l.var < (ProdEnc.boolLitL t s).2.2.next)
      ∧ ProdEnc.VarsBelow (ProdEnc.boolLitL t s).2.2.next (ProdEnc.boolLitL t s).2.1
      ∧ BelowState (ProdEnc.boolLitL t s).2.2 := by
  induction t with
  | tru => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | fls => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | not t ih =>
      intro s hs
      obtain ⟨hc, hr, hp⟩ := ih s hs
      simp only [ProdEnc.boolLitL]
      exact ⟨hc, ProdEnc.VarsBelow_neg hr, hp⟩
  | eq n a b iha ihb =>
      intro s hs
      simp only [ProdEnc.boolLitL]
      obtain ⟨hc1, hb1, hp1⟩ := bitsL_below a s hs
      obtain ⟨hc2, hb2, hp2⟩ := bitsL_below b (ProdEnc.bitsL a s).2.2 hp1
      have hge2 : (ProdEnc.bitsL a s).2.2.next ≤ (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next :=
        bitsL_next_ge b (ProdEnc.bitsL a s).2.2
      have hpsb : ∀ p ∈ (ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1,
          ProdEnc.VarsBelow (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next p.1
          ∧ ProdEnc.VarsBelow (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2.next p.2 :=
        fun p hp => ⟨ProdEnc.VarsBelow_mono hge2 (hb1 p.1 (ProdEnc.mem_zip_fst hp)),
                     hb2 p.2 (ProdEnc.mem_zip_snd hp)⟩
      have hTO := ProdEnc.eqBitsL_transitionOK
        ((ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1)
        (ProdEnc.PLit.pc true) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hpsb trivial
      have hres := ProdEnc.eqBitsL_bounds
        ((ProdEnc.bitsL a s).2.1.zip (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.1)
        (ProdEnc.PLit.pc true) (ProdEnc.bitsL b (ProdEnc.bitsL a s).2.2).2.2 hpsb trivial
      refine ⟨?_, hres, belowState_eqBitsL _ _ _ hp2⟩
      intro C hC l hl
      rcases List.mem_append.mp hC with hC | hC
      · rcases List.mem_append.mp hC with hC | hC
        · exact Nat.lt_of_lt_of_le (hc1 C hC l hl) (Nat.le_trans hge2 hTO.1)
        · exact Nat.lt_of_lt_of_le (hc2 C hC l hl) hTO.1
      · exact hTO.2.1 C hC l hl
  | var n x => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | const n v0 => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | add n a b iha ihb => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩
  | sub n a b iha ihb => intro s hs; simp only [ProdEnc.boolLitL]; exact ⟨fun C hC => by simp at hC, trivial, hs⟩

theorem assertNeg_below (top : ProdEnc.PLit) (k : Nat) (h : ProdEnc.VarsBelow k top) :
    ∀ C ∈ ProdEnc.assertNeg top, ∀ l ∈ C, l.var < k := by
  unfold ProdEnc.assertNeg
  cases top with
  | pc b => cases b with
    | false =>
        show ∀ C ∈ ([] : G1.Cnf), ∀ l ∈ C, l.var < k
        intro C hC; simp at hC
    | true =>
        show ∀ C ∈ ([[]] : G1.Cnf), ∀ l ∈ C, l.var < k
        intro C hC l hl
        rcases List.mem_cons.mp hC with rfl | hC
        · simp at hl
        · simp at hC
  | pv l =>
      show ∀ C ∈ ([[l.not]] : G1.Cnf), ∀ l' ∈ C, l'.var < k
      intro C hC l' hl'
      rcases List.mem_cons.mp hC with rfl | hC
      · rcases List.mem_cons.mp hl' with rfl | hl'
        · simpa [G1.Lit.var_not] using (show l.var < k from h)
        · simp at hl'
      · simp at hC

/-- **`enc_bounds` (upper half): `l.var ≤ numVars`.** -/
theorem enc_bounds_le (t : G1.Term) (hty : G1.HasTy t .bool) :
    ∀ C ∈ (ProdEnc.enc t).clauses, ∀ l ∈ C, l.var ≤ (ProdEnc.enc t).numVars := by
  have hs : BelowState ProdEnc.initialSt := belowState_initial
  obtain ⟨hc, hr, hp⟩ := boolLitL_below t ProdEnc.initialSt hs
  have hnext1 : 1 ≤ (ProdEnc.boolLitL t ProdEnc.initialSt).2.2.next := hp.1
  intro C hC l hl
  rw [ProdEnc.enc_numVars t]
  change C ∈ (ProdEnc.boolLitL t ProdEnc.initialSt).1
      ++ ProdEnc.assertNeg (ProdEnc.boolLitL t ProdEnc.initialSt).2.1 at hC
  have hlt : l.var < (ProdEnc.boolLitL t ProdEnc.initialSt).2.2.next := by
    rcases List.mem_append.mp hC with hC | hC
    · exact hc C hC l hl
    · exact assertNeg_below _ _ hr C hC l hl
  omega

/-- **`enc_bounds`.**  Every variable mentioned by `enc t`'s clauses satisfies
    `1 ≤ v ≤ numVars`.  The `1 ≤ v` half is `enc_bounds_pos`; the `≤ numVars`
    half is `enc_bounds_le`. -/
theorem enc_bounds (t : G1.Term) (hty : G1.HasTy t .bool) :
    ∀ C ∈ (ProdEnc.enc t).clauses, ∀ l ∈ C, 1 ≤ l.var ∧ l.var ≤ (ProdEnc.enc t).numVars :=
  fun C hC l hl => ⟨enc_bounds_pos t hty C hC l hl, enc_bounds_le t hty C hC l hl⟩

/-- **The acceptance direction (`prod_accept`).**  If the one-based translation
    of the production encoding is unsatisfiable, the term is valid.  This is
    the implication a refuting checker needs — *not* the reverse — and it is
    transported through `ProdEnc.enc_valid` via `cnfToTnps_sat`. -/
theorem prod_accept (t : G1.Term) (hty : G1.HasTy t .bool)
    (hunsat : Unsat (cnfToTnps (ProdEnc.enc t).clauses)) : ProdEnc.Valid t := by
  intro ρ
  obtain ⟨b, hb⟩ := G1.evalBool_some (ρ := ρ) t hty
  cases b with
  | true => exact hb
  | false =>
      obtain ⟨τ, _, hsat⟩ := ProdEnc.enc_complete t ρ hty hb
      have hsatT : Sat (cnfToTnps (ProdEnc.enc t).clauses) :=
        (cnfToTnps_sat (ProdEnc.enc t).clauses (enc_bounds_pos t hty)).mpr ⟨τ, hsat⟩
      exact absurd hsatT hunsat

/-! ## Self-checks -/

#check @ProdBridge.cnfToTnps_sat
#check @ProdBridge.litToTnps
#check @ProdBridge.OLit
#check @ProdBridge.OLit.ofG1
#check @Bridge.tLitZ
#check @Bridge.ZLit
#check @Bridge.tLit
#check @ProdBridge.enc_bounds_pos
#check @ProdBridge.enc_bounds_le
#check @ProdBridge.enc_bounds
#check @ProdBridge.prod_accept
#print axioms ProdBridge.cnfToTnps_sat
#print axioms ProdBridge.enc_bounds_pos
#print axioms ProdBridge.enc_bounds_le
#print axioms ProdBridge.enc_bounds
#print axioms ProdBridge.prod_accept

end ProdBridge
