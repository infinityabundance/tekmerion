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
      translation `toTnps` is given below via the now-**injective** name encoding
      `nameNat` (RV.1: `nameNat_injective`, proved), so distinct certificate
      names stay distinct.  What is still missing is a proof
      `WellTyped t = true → HasType (toTnps t) (tyOf t)` for *all* constructors
      (only the `eq` used for the non-vacuity test is instantiated).  The name
      translation is now a proved injection; the remaining gap is the full
      typing bridge, not the name encoding.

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
    LEAN_PATH=. lean -o Tnps.olean Tnps.lean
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
import ProdEnc
import ProdBridge

namespace Ale04


/-! ## 1. Translation from the parsed certificate terms to the abstract logic -/

/-- The base of the positional name encoding.  It exceeds `2 ^ 32`, hence
    exceeds every `Char.toNat + 1` (because `Char.val : UInt32`). -/
def encBase : Nat := 4294967297

theorem char_toNat_lt (c : Char) : c.toNat < 2 ^ 32 := by
  unfold Char.toNat
  exact UInt32.toNat_lt (Char.val c)

theorem char_toNat_succ_lt (c : Char) : c.toNat + 1 < encBase := by
  have := char_toNat_lt c
  unfold encBase
  omega

theorem char_toNat_inj {a b : Char} (h : a.toNat = b.toNat) : a = b := by
  rw [← Char.ofNat_toNat a, ← Char.ofNat_toNat b, h]

/-- Encoding of certificate variable names as abstract variable numbers: a
    little-endian base-`encBase` positional encoding whose digits lie in
    `1 … encBase-1` (so the empty name is the only name encoded as `0`).  This
    encoding is **injective** — see `nameNat_injective`. -/
def nameNat : G2.Str → Nat
  | [] => 0
  | c :: cs => (c.toNat + 1) + nameNat cs * encBase

/-- **The name encoding is injective.**  Distinct certificate names map to
    distinct abstract variables.  This replaces the previous `s.length`
    encoding (RV.1), which was **not** injective: `"x"` and `"y"` both had
    length `1`, so `x = y` would have become `v₁ = v₁`. -/
theorem nameNat_injective : Function.Injective nameNat := by
  intro s
  induction s with
  | nil =>
      intro t h
      cases t with
      | nil => rfl
      | cons d ds =>
          simp only [nameNat] at h
          exfalso
          omega
  | cons c cs ih =>
      intro t h
      cases t with
      | nil =>
          simp only [nameNat] at h
          exfalso
          omega
      | cons d ds =>
          simp only [nameNat] at h
          have hcd : c = d := by
            have m1 : ((c.toNat + 1) + nameNat cs * encBase) % encBase
                = c.toNat + 1 := by
              rw [Nat.add_mul_mod_self_right, Nat.mod_eq_of_lt (char_toNat_succ_lt c)]
            have m2 : ((d.toNat + 1) + nameNat ds * encBase) % encBase
                = d.toNat + 1 := by
              rw [Nat.add_mul_mod_self_right, Nat.mod_eq_of_lt (char_toNat_succ_lt d)]
            have hcalc : ((c.toNat + 1) + nameNat cs * encBase) % encBase
                = ((d.toNat + 1) + nameNat ds * encBase) % encBase := by rw [h]
            rw [m1, m2] at hcalc
            exact char_toNat_inj (by omega)
          have htail : cs = ds := by
            apply ih
            have hBpos : 0 < encBase := by unfold encBase; omega
            have e1 : ((c.toNat + 1) + nameNat cs * encBase) / encBase
                = (c.toNat + 1) / encBase + nameNat cs :=
              Nat.add_mul_div_right (c.toNat + 1) (nameNat cs) hBpos
            have e2 : ((d.toNat + 1) + nameNat ds * encBase) / encBase
                = (d.toNat + 1) / encBase + nameNat ds :=
              Nat.add_mul_div_right (d.toNat + 1) (nameNat ds) hBpos
            have hcalc : ((c.toNat + 1) + nameNat cs * encBase) / encBase
                = ((d.toNat + 1) + nameNat ds * encBase) / encBase := by rw [h]
            rw [e1, e2, Nat.div_eq_of_lt (char_toNat_succ_lt c),
                Nat.div_eq_of_lt (char_toNat_succ_lt d)] at hcalc
            omega
          rw [hcd, htail]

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

/-! ## 1b. Adversarial controls for the name encoding (RV.1)

These are the controls the review asked for: with the old `s.length` encoding
they were all *false*; with the injective encoding they hold. -/

/-- (a) `"x"` and `"y"` have the same length but translate to distinct
    variables. -/
theorem nameNat_x_ne_y : nameNat ['x'] ≠ nameNat ['y'] := by
  intro h
  have : (['x'] : G2.Str) = ['y'] := nameNat_injective h
  exact absurd this (by decide)

/-- (c) Two distinct five-character names likewise translate to distinct
    variables. -/
theorem nameNat_abcde_ne_abcdf :
    nameNat ['a', 'b', 'c', 'd', 'e'] ≠ nameNat ['a', 'b', 'c', 'd', 'f'] := by
  intro h
  have : (['a', 'b', 'c', 'd', 'e'] : G2.Str) = ['a', 'b', 'c', 'd', 'f'] :=
    nameNat_injective h
  exact absurd this (by decide)

/-- (b) The translation of `(eq bv8 (var bv8 "x") (var bv8 "y"))` is **not** a
    reflexive proposition: there is no `t` with it equal to `eq 8 t t`.  Under
    the old non-injective encoding this failed, because `x` and `y` collapsed. -/
theorem trans_eq_xy_not_refl :
    ¬ ∃ t : Term,
        toTnps (.eq 8 (.var 8 ['x']) (.var 8 ['y'])) = Term.eq 8 t t := by
  rintro ⟨t, h⟩
  simp only [toTnps] at h
  injection h with _ hA hB
  have hv : Term.var 8 (nameNat ['x']) = Term.var 8 (nameNat ['y']) :=
    hA.trans hB.symm
  injection hv with _ hxy
  exact nameNat_x_ne_y hxy

/-! ## 2. The canonical initial live set of a CNF -/

/-- The clauses of `F` numbered `k, k+1, …` (an index-carrying LRAT live set). -/
def initLiveFrom : CNF → Nat → Lrat.Live
  | [], _ => []
  | C :: F, k => (k, C) :: initLiveFrom F (k + 1)

/-- The clauses of `F` numbered `1, 2, …, |F|` (the initial LRAT live set).
    One-based, matching `src/native/lrat.rs:146`, which inserts `(i + 1)`; a
    clause id of `0` is never live — in the Rust reader `0` terminates a hint
    list and is never a clause id. -/
def initLive (F : CNF) : Lrat.Live := initLiveFrom F 1

theorem initLiveFrom_cnf (F : CNF) (k : Nat) : (initLiveFrom F k).cnf = F := by
  induction F generalizing k with
  | nil => rfl
  | cons C F ih =>
      show C :: (initLiveFrom F (k + 1)).cnf = C :: F
      rw [ih (k + 1)]

theorem initLive_cnf (F : CNF) : (initLive F).cnf = F := initLiveFrom_cnf F 1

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

theorem initLiveFrom_id_ge {F : CNF} {k i : Nat} {C : Clause}
    (h : (i, C) ∈ initLiveFrom F k) : k ≤ i := by
  induction F generalizing k i C with
  | nil => simp [initLiveFrom] at h
  | cons D F ih =>
      simp only [initLiveFrom, List.mem_cons] at h
      rcases h with h | h
      · injection h with h1 h2
        subst h1
        omega
      · have hge := ih h
        omega

/-- **Numbering bound, lower end (RV.2).**  Every initial clause id is at least
    `1`. -/
theorem initLive_id_ge {F : CNF} {i : Nat} {C : Clause}
    (h : (i, C) ∈ initLive F) : 1 ≤ i :=
  initLiveFrom_id_ge (F := F) (k := 1) h

/-- **Numbering bound, upper end (RV.2).**  Every initial clause id is at most
    `|F|`. -/
theorem initLive_id_le {F : CNF} {i : Nat} {C : Clause}
    (h : (i, C) ∈ initLive F) : i ≤ F.length := by
  have hlt := initLiveFrom_id_lt (F := F) (k := 1) h
  omega

/-- Combined numbering bound: initial ids lie in `1 … |F|`. -/
theorem initLive_id_bounds {F : CNF} {i : Nat} {C : Clause}
    (h : (i, C) ∈ initLive F) : 1 ≤ i ∧ i ≤ F.length :=
  ⟨initLive_id_ge h, initLive_id_le h⟩

/-- No initial clause has id `0` (Rust: `0` terminates a hint list, never a
    clause id). -/
theorem initLive_no_zero (F : CNF) (C : Clause) : (0, C) ∉ initLive F := by
  intro h
  have := initLive_id_ge h
  omega

theorem lookup_initLiveFrom_lt (F : CNF) (k i : Nat) (hi : i < k) :
    Ale02.lookup (initLiveFrom F k) i = none := by
  induction F generalizing k with
  | nil => rfl
  | cons D F ih =>
      simp only [initLiveFrom, Ale02.lookup]
      rw [if_neg (by omega : ¬ i = k)]
      exact ih (k + 1) (by omega)

/-- `lookup` of id `0` in the initial live set is `none`. -/
theorem initLive_lookup_zero (F : CNF) : Ale02.lookup (initLive F) 0 = none :=
  lookup_initLiveFrom_lt F 1 0 (by omega)

/-- Extract the hint-check hypothesis of an accepted addition. -/
theorem haccepted_add_checkHints {n : Nat} {ss : List Ale02.HStep}
    {L L' : Lrat.Live} {i : Nat} {C : Clause} {hints : List Nat}
    (h : Ale02.HAccepted n (.add i C hints :: ss) L L') :
    Ale02.checkHints L (Ale02.falsify C) hints = true := by
  cases h with
  | add ss L L' i C hints hcheck _ _ _ _ _ _ => exact hcheck

/-- **Negative control (RV.2).**  A hint list that names clause id `0` cannot be
    accepted from the initial live set, because id `0` is never live.  This
    mirrors `src/native/lrat.rs`, where `0` terminates the hint list and is
    never a clause id. -/
theorem haccepted_hint_zero_refused {n : Nat} {F : CNF} {ss : List Ale02.HStep}
    {L' : Lrat.Live} {i : Nat} {C : Clause} {rest : List Nat} :
    ¬ Ale02.HAccepted n (.add i C (0 :: rest) :: ss) (initLive F) L' := by
  intro h
  have hcheck := haccepted_add_checkHints h
  obtain ⟨D, hmem, _⟩ := Ale02.hint_mem_cnf hcheck
  exact initLive_no_zero F D hmem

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

/-- The conclusion translated into the concrete encoder's term type (`Bridge.tT`
    is zero-based on the abstract `Term`; it feeds `ProdEnc.enc`). -/
def conclG1 (s : MStep) : G1.Term := Bridge.tT (conclOf s)

/-- The **production** encoding of a conclusion, in the abstract logic's one-based
    `Int` CNF (`ProdBridge.cnfToTnps ∘ ProdEnc.enc`).  This is what a `bitblast`
    step's CNF blob must equal — not `Cert.blast`. -/
def encCnf (c : Term) : CNF := ProdBridge.cnfToTnps (ProdEnc.enc (Bridge.tT c)).clauses

/-- The production encoder's reported variable count (`numVars = next - 1`). -/
def encNumVars (c : Term) : Nat := (ProdEnc.enc (Bridge.tT c)).numVars

/-- The production encoding of `tru` is the single empty clause (its negation
    `¬true` is unsatisfiable). -/
theorem encCnf_tru : encCnf Term.tru = ([[]] : CNF) := rfl

/-- Look a premise up **by step id** (as `src/native/cert.rs` does), returning
    the conclusion of the step whose `id = p`, or `none` if no step of `ss` has
    that id.  (The old positional `ss[p]?` was wrong: ids are only guaranteed
    strictly ascending, so id `5` need not be at position `5`.) -/
def atConcl : List MStep → Nat → Option Term
  | [], _ => none
  | s :: ss, p => if s.id = p then some (conclOf s) else atConcl ss p

/-- A successful id lookup returns the conclusion of a step that is a member of
    the list, with the requested id. -/
theorem atConcl_mem : ∀ (ss : List MStep) (p : Nat) (T : Term),
    atConcl ss p = some T → ∃ s ∈ ss, s.id = p ∧ conclOf s = T
  | [], p, T, h => by simp [atConcl] at h
  | s :: ss, p, T, h => by
      change (if s.id = p then some (conclOf s) else atConcl ss p) = some T at h
      by_cases hid : s.id = p
      · rw [if_pos hid] at h
        exact ⟨s, List.mem_cons_self .., hid, Option.some.inj h⟩
      · rw [if_neg hid] at h
        obtain ⟨s', hmem, hid', hT⟩ := atConcl_mem ss p T h
        exact ⟨s', List.mem_cons_of_mem _ hmem, hid', hT⟩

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
      cnf = encCnf (conclOf s) ∧
      fuel = encNumVars (conclOf s) ∧
      ∃ L, Ale02.HAccepted fuel lrat (initLive cnf) L ∧
        ([] : Clause) ∈ L.cnf

/-- The sequential checker: each step is checked against earlier steps, and a
    premise names an earlier step **by id** (as `cert.rs` resolves premises).
    `hpre` requires every premise id to be the id of a step in the prefix, so
    the checked DAG is acyclic by construction (mirrors `Cert.Checked`). -/
inductive MChecked : List MStep → Prop where
  | nil : MChecked []
  | snoc (ss : List MStep) (s : MStep) :
      MChecked ss →
      (∀ p ∈ s.premises, ∃ t ∈ ss, t.id = p) →
      ShapeOK ss s →
      MChecked (ss ++ [s])

/-- Premise facts from the induction hypothesis. -/
theorem mpremise_facts {ss : List MStep}
    (ih : ∀ s ∈ ss, HasType (conclOf s) .bool ∧ Valid (conclOf s))
    {p : Nat} {T : Term} (h : atConcl ss p = some T) :
    HasType T .bool ∧ Valid T := by
  obtain ⟨s, hmem, _, hT⟩ := atConcl_mem ss p T h
  rw [← hT]
  exact ih s hmem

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
            obtain ⟨hcnf, hfuel, L, hacc, hempty⟩ := hshape
            have hun : Unsat cnf :=
              Ale02.hint_checker_sound (initLive_cnf cnf) hacc hempty
            rw [hcnf] at hun
            have hval : ProdEnc.Valid (Bridge.tT (toTnps concl.val.val)) :=
              ProdBridge.prod_accept (Bridge.tT (toTnps concl.val.val))
                (Bridge.hasTy_tT hty) hun
            intro ρ
            exact (Bridge.eval_bool_bridge hty ρ true).mpr (hval ρ)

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

theorem conclOf_truStep (i : Nat) (r : MRule) : conclOf (truStep i r) = Term.tru := rfl

/-- Inversion for a single-step checked list. -/
theorem mchecked_inv {ss : List MStep} (h : MChecked ss) :
    ss = [] ∨ ∃ (pre : List MStep) (s : MStep),
      ss = pre ++ [s] ∧ MChecked pre ∧
      (∀ p ∈ s.premises, ∃ t ∈ pre, t.id = p) ∧ ShapeOK pre s := by
  cases h with
  | nil => exact Or.inl rfl
  | snoc pre s hc hp hs => exact Or.inr ⟨pre, s, rfl, hc, hp, hs⟩

theorem mchecked_single_inv {s : MStep} (h : MChecked [s]) :
    (∀ p ∈ s.premises, ∃ t ∈ ([] : List MStep), t.id = p) ∧ ShapeOK [] s := by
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
  obtain ⟨t, hmem, _⟩ :=
    hpre 5 (by simp [MStep.premises, MRule.premises, truStep])
  simp at hmem

/-- **Hostile 2: CNF blob does not match the production encoder.**  A `bitblast`
    step whose CNF is empty cannot be accepted, since the production encoding of
    `tru` is the single empty clause. -/
theorem hostile_cnf {P : Term} :
    ¬ ModelAccepts [truStep 1 (.bitblast [] [] 0)] 1 P := by
  intro h
  obtain ⟨_, hshape⟩ := mchecked_single_inv h.1
  simp only [ShapeOK, truStep] at hshape
  have hcnf : ([] : CNF) = encCnf (conclOf (truStep 1 (.bitblast [] [] 0))) := hshape.1
  rw [conclOf_truStep, encCnf_tru] at hcnf
  simp at hcnf

/-- A `bitblast` step whose LRAT **deletes clause id `0`**, which is never a
    live id under the one-based initial numbering (RV.2). -/
def perturbStep : MStep :=
  truStep 1
    (.bitblast (encCnf Term.tru) [Ale02.HStep.del 0] 0)

/-- **Hostile 3: perturbed LRAT (RV.2 negative control).**  A deletion naming
    clause id `0` is refused, because `0` is never live: it contradicts the
    lower numbering bound `1 ≤ i`.  This is exactly the `0`-is-a-terminator
    discipline of `src/native/lrat.rs`. -/
theorem hostile_lrat {P : Term} :
    ¬ ModelAccepts [perturbStep] 1 P := by
  intro h
  obtain ⟨_, hshape⟩ := mchecked_single_inv h.1
  simp only [ShapeOK, perturbStep, truStep] at hshape
  obtain ⟨hcnf, hfuel, L, hacc, hempty⟩ := hshape
  obtain ⟨C, hC⟩ := Ale02.haccepted_del_live hacc
  have hge := initLive_id_ge hC
  omega

/-! ## 7. Non-vacuity: the checker accepts a genuine certificate step -/

/-- The reflexive equation `eq bv1 (var bv1 x) (var bv1 x)`. -/
def eqXX : G2More.RawTerm := .eq 1 (.var 1 ['x']) (.var 1 ['x'])

theorem eqXX_wt : G2More.WellTyped eqXX = true := by decide

theorem eqXX_width : G2More.widthOf eqXX = none := rfl

/-- The typed proposition `eq bv1 (var bv1 x) (var bv1 x)`. -/
def eqXXProp : G2More.TyProp := ⟨⟨eqXX, eqXX_wt⟩, eqXX_width⟩

/-- Its typing witness (both operands are `bv1` variables).  The variable index
    is the injective `nameNat ['x']`, not the literal `1` (RV.1). -/
def eqXX_hty : HasType (toTnps eqXXProp.val.val) .bool :=
  HasType.eq
    (HasType.var (nameNat ['x']) (by omega) (by omega))
    (HasType.var (nameNat ['x']) (by omega) (by omega))

/-- A checked `refl` step concluding `eq bv1 x x`. -/
def reflXX : MStep := ⟨1, .refl, eqXXProp, eqXX_hty⟩

theorem reflXX_shape : ShapeOK [] reflXX :=
  ⟨1, Term.var 1 (nameNat ['x']), rfl⟩

theorem mchecked_reflXX : MChecked [reflXX] := by
  have hpre : ∀ p ∈ reflXX.premises, ∃ t ∈ ([] : List MStep), t.id = p := by
    simp [MStep.premises, MRule.premises, reflXX]
  exact MChecked.snoc [] reflXX MChecked.nil hpre reflXX_shape

/-- Non-vacuity: `[reflXX]` is genuinely accepted, and the returned proposition is
    its own conclusion. -/
theorem accepts_reflXX : ModelAccepts [reflXX] 1 (conclOf reflXX) := by
  refine ⟨mchecked_reflXX, reflXX, ?_, rfl⟩
  simp [theoremStep, reflXX]

/-- Consequently the checker does produce a valid proposition on this input. -/
theorem nonvacuous : Valid (conclOf reflXX) := modelCheck_sound accepts_reflXX

/-! ## 8. Id-based premise lookup: adversarial controls (RV.3) -/

/-- A step with id `5` and conclusion `eq bv1 x x`. -/
def advStep5 : MStep := ⟨5, .refl, eqXXProp, eqXX_hty⟩

/-- A step with id `7` and conclusion `eq bv1 x x`. -/
def advStep7 : MStep := ⟨7, .refl, eqXXProp, eqXX_hty⟩

/-- Prefix with ids `5, 7` (so position `0` is id `5`, position `1` is id `7`). -/
def advPrefix : List MStep := [advStep5, advStep7]

/-- Premise id `5` resolves to the step whose id is `5` (which is at position
    `0`, not position `5`). -/
theorem atConcl_id_5 : atConcl advPrefix 5 = some (conclOf advStep5) := by
  simp [atConcl, advPrefix, advStep5, advStep7]

/-- Premise id `7` resolves to the step whose id is `7`. -/
theorem atConcl_id_7 : atConcl advPrefix 7 = some (conclOf advStep7) := by
  simp [atConcl, advPrefix, advStep5, advStep7]

/-- Premise id `1` is **not** an id of the prefix, even though position `1`
    exists (it is the step with id `7`); id lookup returns `none`. -/
theorem atConcl_position_1_refused : atConcl advPrefix 1 = none := by
  simp [atConcl, advPrefix, advStep5, advStep7]

/-- Likewise position `0` exists but id `0` is not present. -/
theorem atConcl_position_0_refused : atConcl advPrefix 0 = none := by
  simp [atConcl, advPrefix, advStep5, advStep7]

/-- **(a) Premise by id is checked against that step.**  A `sym` step whose
    premise names id `5` (present) is checked against step `5`: `ShapeOK` holds. -/
theorem sym_by_id_checked :
    ShapeOK advPrefix ⟨9, .sym 5, eqXXProp, eqXX_hty⟩ := by
  refine ⟨1, Term.var 1 (nameNat ['x']), Term.var 1 (nameNat ['x']), ?_, ?_⟩
  · rw [atConcl_id_5]
    rfl
  · rfl

/-- **(b) Premise by position is refused.**  A `sym` step whose premise names id
    `1` (a position that exists but is not an id) is refused: `ShapeOK` fails. -/
theorem sym_by_position_refused :
    ¬ ShapeOK advPrefix ⟨9, .sym 1, eqXXProp, eqXX_hty⟩ := by
  intro h
  obtain ⟨n, a, b, hat, _⟩ := h
  rw [atConcl_position_1_refused] at hat
  simp at hat

/-! ## 9. Layer B (RV.3): the typing bridge -/

/-- The sort of a raw certificate term, as an abstract-logic `Ty`. -/
def sortOf : G2More.RawTerm → Ty
  | .tru => .bool | .fls => .bool | .not _ => .bool | .eq _ _ _ => .bool
  | .add w _ _ => .bitvec w | .sub w _ _ => .bitvec w
  | .var w _ => .bitvec w | .const w _ => .bitvec w

theorem sortOf_of_width_none {t : G2More.RawTerm} (h : G2More.widthOf t = none) :
    sortOf t = .bool := by
  cases t <;> simp_all [G2More.widthOf, sortOf]

theorem sortOf_of_width_some {t : G2More.RawTerm} {w : Nat} (h : G2More.widthOf t = some w) :
    sortOf t = .bitvec w := by
  cases t <;> simp_all [G2More.widthOf, sortOf]

/-- **Typing bridge (RV.3).**  Every well-typed raw term translates to a
    `Tnps.Term` of the corresponding sort.  This is the general theorem (by
    induction over `RawTerm`), replacing the previous `eq`-only instantiation. -/
theorem wellTyped_hasType : ∀ (t : G2More.RawTerm),
    G2More.WellTyped t = true → HasType (toTnps t) (sortOf t)
  | .tru, _ => HasType.tru
  | .fls, _ => HasType.fls
  | .not t, h => by
      simp only [G2More.WellTyped, Bool.and_eq_true, decide_eq_true_eq] at h
      have ih := wellTyped_hasType t (by simp_all)
      rw [sortOf_of_width_none (by simp_all)] at ih
      exact HasType.not ih
  | .eq w a b, h => by
      simp only [G2More.WellTyped, Bool.and_eq_true, decide_eq_true_eq] at h
      have ha := wellTyped_hasType a (by simp_all)
      have hb := wellTyped_hasType b (by simp_all)
      rw [sortOf_of_width_some (by simp_all : G2More.widthOf a = some w)] at ha
      rw [sortOf_of_width_some (by simp_all : G2More.widthOf b = some w)] at hb
      exact HasType.eq ha hb
  | .add w a b, h => by
      simp only [G2More.WellTyped, Bool.and_eq_true, decide_eq_true_eq] at h
      have ha := wellTyped_hasType a (by simp_all)
      have hb := wellTyped_hasType b (by simp_all)
      rw [sortOf_of_width_some (by simp_all : G2More.widthOf a = some w)] at ha
      rw [sortOf_of_width_some (by simp_all : G2More.widthOf b = some w)] at hb
      exact HasType.add ha hb
  | .sub w a b, h => by
      simp only [G2More.WellTyped, Bool.and_eq_true, decide_eq_true_eq] at h
      have ha := wellTyped_hasType a (by simp_all)
      have hb := wellTyped_hasType b (by simp_all)
      rw [sortOf_of_width_some (by simp_all : G2More.widthOf a = some w)] at ha
      rw [sortOf_of_width_some (by simp_all : G2More.widthOf b = some w)] at hb
      exact HasType.sub ha hb
  | .var w name, h => by
      simp only [G2More.WellTyped, Bool.and_eq_true, decide_eq_true_eq] at h
      exact HasType.var (nameNat name) (by simp_all) (by simp_all)
  | .const w v, h => by
      simp only [G2More.WellTyped, Bool.and_eq_true, decide_eq_true_eq] at h
      exact HasType.const v (by simp_all) (by simp_all) (by simp_all)

/-- A typed Boolean proposition translates to a well-typed Boolean `Term`. -/
theorem tyProp_hasType (q : G2More.TyProp) :
    HasType (toTnps q.val.val) .bool := by
  have h := wellTyped_hasType q.val.val q.val.property
  rwa [sortOf_of_width_none q.property] at h

/-! ## 10. Layer B (RV.3): the CNF bridge -/

/-- View a blob payload as text (identity on code points; the DIMACS / LRAT
    payload is ASCII). -/
def bytesToStr : G2More.Bytes → G2.Str := fun bs => bs.map (fun (b : Fin 256) => Char.ofNat b.val)

/-- Convert a G2 literal to a G1 literal.  `Lit.mag.val > 0`, so the 0-based G1
    variable index is `mag.val - 1`. -/
def litToG1 (l : G2.Lit) : G1.Lit :=
  if l.neg then .neg (l.mag.val - 1) else .pos (l.mag.val - 1)

/-- Convert a parsed DIMACS instance into the concrete encoder's `G1.Cnf`. -/
def toG1Cnf (c : G2More.CnfRaw) : G1.Cnf :=
  c.clauses.map (fun C => C.map litToG1)

/-- G2 literal truth under a CNF assignment. -/
def g2LitEval (α : Nat → Bool) (l : G2.Lit) : Bool :=
  if l.neg then !(α (l.mag.val - 1)) else α (l.mag.val - 1)

/-- The two literal evaluations agree on translated literals (atomic bridge). -/
theorem litToG1_eval (α : Nat → Bool) (l : G2.Lit) :
    G1.Lit.eval α (litToG1 l) = g2LitEval α l := by
  obtain ⟨neg, mag⟩ := l
  cases neg <;> simp [litToG1, g2LitEval, G1.Lit.eval]

/-- Clause satisfaction is preserved by the literal translation (both ways). -/
theorem toG1Cnf_csat (α : Nat → Bool) (C : List G2.Lit) :
    G1.CSat (C.map litToG1) α ↔ ∃ l ∈ C, g2LitEval α l = true := by
  rw [G1.csat_exists]
  constructor
  · rintro ⟨l, hl, hv⟩
    rw [List.mem_map] at hl
    obtain ⟨l0, hl0, rfl⟩ := hl
    exact ⟨l0, hl0, by rw [← litToG1_eval]; exact hv⟩
  · rintro ⟨l0, hl0, hv⟩
    exact ⟨litToG1 l0, List.mem_map.mpr ⟨l0, hl0, rfl⟩,
      by rw [litToG1_eval]; exact hv⟩

/-- **CNF bridge (satisfaction, both directions).**  `toG1Cnf` preserves the
    clause multiset and satisfaction. -/
theorem toG1Cnf_sat (α : Nat → Bool) (c : G2More.CnfRaw) :
    G1.Sat (toG1Cnf c) α ↔ ∀ C ∈ c.clauses, ∃ l ∈ C, g2LitEval α l = true := by
  rw [G1.sat_forall]
  constructor
  · intro h C hC
    exact (toG1Cnf_csat α C).mp (h (C.map litToG1) (List.mem_map.mpr ⟨C, hC, rfl⟩))
  · intro h C' hC'
    unfold toG1Cnf at hC'
    rw [List.mem_map] at hC'
    obtain ⟨C, hC, rfl⟩ := hC'
    exact (toG1Cnf_csat α C).mpr (h C hC)

/-- Decode a DIMACS string into a `G1.Cnf`. -/
def decodeCnf (s : G2.Str) : Option G1.Cnf :=
  (G2More.parseCnf s).map (fun tyc => toG1Cnf tyc.val)

/-- **Decode/render round-trip (RV.3).**  `decodeCnf` inverts the canonical
    DIMACS renderer on typed CNFs (from `parseCnf_render`). -/
theorem decodeCnf_render (a : G2More.TyCnf) :
    decodeCnf (G2More.renderCnf a.val) = some (toG1Cnf a.val) := by
  unfold decodeCnf
  rw [G2More.parseCnf_render a]
  rfl

/-! ## 11. Layer B (RV.3): decoding the LRAT blob to `Ale02.HStep`s -/

/-- Convert a G2 literal to the abstract logic's signed `Int` literal. -/
def litToInt (l : G2.Lit) : Int :=
  if l.neg then -((l.mag.val : Int)) else (l.mag.val : Int)

/-- Convert one LRAT record to `Ale02` steps.  A G2 deletion `d id₁ … idₖ 0`
    becomes `k` single-id deletions (the `HAccepted` state machine deletes one id
    at a time). -/
def recordToHSteps : G2.Record → List Ale02.HStep
  | .add id lits hints =>
      [Ale02.HStep.add id.val (lits.map litToInt) (hints.map (fun p => p.val))]
  | .del first rest =>
      (first :: rest).map (fun p => Ale02.HStep.del p.val)
  | .annDel _ first rest =>
      (first :: rest).map (fun p => Ale02.HStep.del p.val)

def fileToHSteps (f : G2.File) : List Ale02.HStep :=
  f.records.flatMap recordToHSteps

/-- A run of single-id deletions does not disturb the empty-clause discipline. -/
theorem noAfterEmpty_del_map (ps : List G2.Pos) (rest : List Ale02.HStep) :
    Ale02.NoAfterEmpty (ps.map (fun p => Ale02.HStep.del p.val) ++ rest) ↔
      Ale02.NoAfterEmpty rest := by
  induction ps with
  | nil => simp
  | cons p ps ih =>
      simp only [List.map_cons, List.cons_append, Ale02.NoAfterEmpty]
      exact ih

/-- **Erasure preserves the empty-clause discipline.**  A conforming record
    sequence (annotated deletions included) erases to an `HStep` sequence that
    obeys `NoAfterEmpty` — the history-dependent precondition of `HAccepted`.
    The remaining `HAccepted` requirements (hint checking, legality, ranges,
    freshness) are content checks, not implied by grammar conformance. -/
theorem conformFrom_erase_noAfterEmpty :
    ∀ (rs : List G2.Record) (st : G2.CSt),
      G2.conformFrom st rs → Ale02.NoAfterEmpty (rs.flatMap recordToHSteps)
  | [], _, _ => by simp [List.flatMap, Ale02.NoAfterEmpty]
  | r :: rs, st, h => by
      cases r with
      | add id lits hints =>
          obtain ⟨_, _, hemp, hrest⟩ := h
          rw [List.flatMap_cons]
          rw [show recordToHSteps (G2.Record.add id lits hints) =
                [Ale02.HStep.add id.val (lits.map litToInt) (hints.map (fun p => p.val))]
              from rfl]
          rw [List.singleton_append]
          refine ⟨?_, conformFrom_erase_noAfterEmpty rs _ hrest⟩
          intro hnil
          have hl : lits = [] := by
            cases lits with
            | nil => rfl
            | cons _ _ => simp at hnil
          rw [hemp hl]
          simp
      | del first rest =>
          obtain ⟨_, hrest⟩ := h
          rw [List.flatMap_cons]
          rw [show recordToHSteps (G2.Record.del first rest) =
                (first :: rest).map (fun p => Ale02.HStep.del p.val) from rfl]
          rw [noAfterEmpty_del_map]
          exact conformFrom_erase_noAfterEmpty rs _ hrest
      | annDel ann first rest =>
          obtain ⟨_, _, hrest⟩ := h
          rw [List.flatMap_cons]
          rw [show recordToHSteps (G2.Record.annDel ann first rest) =
                (first :: rest).map (fun p => Ale02.HStep.del p.val) from rfl]
          rw [noAfterEmpty_del_map]
          exact conformFrom_erase_noAfterEmpty rs _ hrest

/-- **Conformance ⇒ erased `NoAfterEmpty`.**  Erasing annotations (and splitting
    deletions) cannot hide a violation of the empty-clause discipline: if the
    annotated sequence conforms, its erasure obeys `NoAfterEmpty`. -/
theorem conform_erase_noAfterEmpty (rs : List G2.Record) (h : G2.Conform rs) :
    Ale02.NoAfterEmpty (rs.flatMap recordToHSteps) :=
  conformFrom_erase_noAfterEmpty rs _ h

/-- Parse an LRAT blob payload into the `G2.File` (records preserved, so
    conformance can be checked **before** annotation erasure). -/
def decLratFile (b : G2More.RBlob) : Option G2.File :=
  G2.parseFile (bytesToStr b.bytes)

/-- Decode an LRAT blob **with conformance** (RV.38): the parsed record sequence
    must conform relative to `initial` (the CNF clause count) before it is erased
    to `List Ale02.HStep`. -/
def decLratBlobFor (initial : Nat) (b : G2More.RBlob) : Option (List Ale02.HStep) :=
  match decLratFile b with
  | none => none
  | some f => if G2.conformForB initial f.records then some (fileToHSteps f) else none

/-- Zero-boundary decode (kept for compatibility; `buildStep` uses the CNF clause
    count via `decLratBlobFor`). -/
def decLratBlob (b : G2More.RBlob) : Option (List Ale02.HStep) := decLratBlobFor 0 b

/-- Decode a DIMACS blob payload into a `G1.Cnf` together with its declared
    variable count (used as the `HAccepted` range bound). -/
def decCnfBlob (b : G2More.RBlob) : Option (G1.Cnf × Nat) :=
  (G2More.parseCnf (bytesToStr b.bytes)).map (fun tyc => (toG1Cnf tyc.val, tyc.val.numVars))

/-- Find a blob by kind and digest (first match). -/
def findBlob : List G2More.RBlob → G2More.BlobKind → G2More.Digest → Option G2More.RBlob
  | [], _, _ => none
  | b :: bs, k, d => if b.kind = k ∧ b.digest = d then some b else findBlob bs k d

/-! ## 12. Layer B (RV.3): building the modelled steps from the parsed certificate -/

/-- Build one modelled step from a parsed certificate step.  A `bitblast` step
    is accepted only if both referenced blobs decode: the CNF blob to a
    `G1.Cnf` (translated to `CNF` via `Bridge.tCnf`) and the LRAT blob to a list
    of `Ale02.HStep`. -/
def buildStep (cert : G2More.RCert) (s : G2More.RStep) : Option MStep :=
  match s.rule with
  | .refl => some { id := s.id, rule := .refl, concl := s.concl, hty := tyProp_hasType s.concl }
  | .sym p => some { id := s.id, rule := .sym p, concl := s.concl, hty := tyProp_hasType s.concl }
  | .trans p q =>
      some { id := s.id, rule := .trans p q, concl := s.concl, hty := tyProp_hasType s.concl }
  | .congr p => some { id := s.id, rule := .congr p, concl := s.concl, hty := tyProp_hasType s.concl }
  | .bitblast dc dl =>
      match findBlob cert.blobs .cnf dc, findBlob cert.blobs .lrat dl with
      | some cb, some lb =>
          match decCnfBlob cb with
          | some (cnf, nv) =>
              match decLratBlobFor cnf.length lb with
              | some lrat =>
                  some { id := s.id, rule := .bitblast (Bridge.tCnf cnf) lrat nv,
                         concl := s.concl, hty := tyProp_hasType s.concl }
              | none => none
          | none => none
      | _, _ => none

def buildSteps (cert : G2More.RCert) : List G2More.RStep → Option (List MStep)
  | [] => some []
  | s :: ss =>
      match buildStep cert s, buildSteps cert ss with
      | some a, some b => some (a :: b)
      | _, _ => none

/-- **Successful LRAT decoding implies conformance (RV.38).**  `decLratBlobFor`
    returns `some` only after the parsed record sequence passed conformance for
    the given initial boundary, and the returned steps are its erasure. -/
theorem decode_conform {initial : Nat} {b : G2More.RBlob} {steps : List Ale02.HStep}
    (h : decLratBlobFor initial b = some steps) :
    ∃ f : G2.File, decLratFile b = some f ∧
      G2.conformForB initial f.records = true ∧ steps = fileToHSteps f := by
  unfold decLratBlobFor at h
  cases hf : decLratFile b with
  | none => rw [hf] at h; simp at h
  | some f =>
      rw [hf] at h
      change (if G2.conformForB initial f.records then some (fileToHSteps f) else none) = some steps at h
      by_cases hc : G2.conformForB initial f.records
      · rw [if_pos hc] at h
        exact ⟨f, rfl, hc, (Option.some.inj h).symm⟩
      · rw [if_neg hc] at h; simp at h

/-- **`buildStep` refuses a nonconforming LRAT.**  If the CNF decodes and the
    LRAT blob is refused by the conformance-checked decoder for that CNF's clause
    count, the `bitblast` step builds to `none`. -/
theorem buildStep_bitblast_none_of_lrat_none
    (cert : G2More.RCert) (s : G2More.RStep) (dc dl : G2More.Digest)
    (hrule : s.rule = G2More.Rule.bitblast dc dl)
    {cb lb : G2More.RBlob}
    (hcb : findBlob cert.blobs G2More.BlobKind.cnf dc = some cb)
    (hlb : findBlob cert.blobs G2More.BlobKind.lrat dl = some lb)
    {cnf : G1.Cnf} {nv : Nat}
    (hcnf : decCnfBlob cb = some (cnf, nv))
    (hlrat : decLratBlobFor cnf.length lb = none) :
    buildStep cert s = none := by
  unfold buildStep
  rw [hrule]
  simp only [hcb, hlb, hcnf, hlrat]

/-! ### RV.38: annotation mismatch is refused -/

/-- The annotation-mismatch record sequence (annotation `6` does not follow the
    most recent addition `5`), from `G2`'s RV.25 control. -/
def annMismatchRecords : List G2.Record :=
  [G2.Record.add ⟨5, by decide⟩ [G2.cLit] [],
   G2.Record.annDel ⟨6, by decide⟩ ⟨1, by decide⟩ []]

def annMismatchFile : G2.File :=
  ⟨annMismatchRecords, by simp [annMismatchRecords]⟩

/-- The mismatch sequence fails conformance for every initial boundary. -/
theorem annMismatch_conformForB_false (initial : Nat) :
    G2.conformForB initial annMismatchRecords = false := by
  unfold annMismatchRecords
  by_cases h5 : initial < 5
  · simp [G2.conformForB, G2.conformFromB, G2.cLit, h5]
  · simp [G2.conformForB, G2.conformFromB, G2.cLit, h5]

/-- **Any blob whose text is the annotation-mismatch file is refused** by the
    conformance-checked decoder, for every initial boundary. -/
theorem annMismatch_refused (initial : Nat) (b : G2More.RBlob)
    (hb : bytesToStr b.bytes = G2.renderFile annMismatchFile) :
    decLratBlobFor initial b = none := by
  unfold decLratBlobFor decLratFile
  rw [hb, G2.parseFile_renderFile]
  simp only [annMismatchFile, annMismatch_conformForB_false, Bool.false_eq_true, if_false]

/-- **A `bitblast` step referencing the annotation-mismatch LRAT is refused by
    `buildStep`** (for any CNF blob that decodes).  This is the defect of RV.38
    fixed: the mismatch is now visible because conformance is checked before
    erasure. -/
theorem annMismatch_step_refused
    (cert : G2More.RCert) (s : G2More.RStep) (dc dl : G2More.Digest)
    (hrule : s.rule = G2More.Rule.bitblast dc dl)
    {cb lb : G2More.RBlob}
    (hcb : findBlob cert.blobs G2More.BlobKind.cnf dc = some cb)
    (hlb : findBlob cert.blobs G2More.BlobKind.lrat dl = some lb)
    {cnf : G1.Cnf} {nv : Nat} (hcnf : decCnfBlob cb = some (cnf, nv))
    (hbytes : bytesToStr lb.bytes = G2.renderFile annMismatchFile) :
    buildStep cert s = none :=
  buildStep_bitblast_none_of_lrat_none cert s dc dl hrule hcb hlb hcnf
    (annMismatch_refused cnf.length lb hbytes)

/-! ## 13. Layer B (RV.3): the string-level checker and its soundness -/

section LayerB
open Classical

/-- **Layer B checker (RV.3).**  Parse the certificate text, decode every blob
    from its bytes, build the modelled steps, and return the conclusion of the
    certificate's theorem step — but only if the decoded steps pass the
    relational check `MChecked`.  (The acceptance decision `MChecked ss` is
    classical; see the receipt for the exact algorithmic gap.) -/
noncomputable def modelCheckStr (s : G2.Str) : Option Term :=
  (G2More.parseCert s).bind fun cert =>
    (buildSteps cert.val cert.val.steps).bind fun ss =>
      (theoremStep ss cert.val.thm).bind fun ts =>
        if _h : MChecked ss then some (conclOf ts) else none

/-- **Headline (Layer B): soundness on an input string.**  If the checker
    returns `P`, then `P` is `Tnps.Valid`.  No `blast_sound` parameter and no
    new axioms. -/
theorem modelCheckStr_sound {s : G2.Str} {P : Term}
    (h : modelCheckStr s = some P) : Valid P := by
  unfold modelCheckStr at h
  cases hpc : G2More.parseCert s with
  | none => rw [hpc] at h; simp at h
  | some cert =>
      rw [hpc] at h
      simp only [Option.bind_some] at h
      cases hbs : buildSteps cert.val cert.val.steps with
      | none => rw [hbs] at h; simp at h
      | some ss =>
          rw [hbs] at h
          simp only [Option.bind_some] at h
          cases hts : theoremStep ss cert.val.thm with
          | none => rw [hts] at h; simp at h
          | some ts =>
              rw [hts] at h
              simp only [Option.bind_some] at h
              by_cases hmc : MChecked ss
              · rw [dif_pos hmc] at h
                simp only [Option.some.injEq] at h
                subst h
                exact modelCheck_sound ⟨hmc, ts, hts, rfl⟩
              · rw [dif_neg hmc] at h
                simp at h

/-- Decompose `o.bind f = some b` into a witness `a` with `o = some a`.  This
    eliminates on the *variable* `o`, so it does not disturb any goal. -/
theorem option_bind_some {α β : Type} (o : Option α) (f : α → Option β) (b : β) :
    o.bind f = some b → ∃ a, o = some a ∧ f a = some b := by
  intro h
  cases o with
  | none => simp at h
  | some a => exact ⟨a, rfl, by simpa [Option.bind_some] using h⟩

/-- **Layer B: bound property.**  The returned `P` is exactly the conclusion of
    the certificate's theorem step (of the parsed, decoded certificate) — not
    merely *some* valid proposition. -/
theorem modelCheckStr_bound {s : G2.Str} {P : Term}
    (h : modelCheckStr s = some P) :
    ∃ (cert : G2More.TyCert) (ss : List MStep) (ts : MStep),
      G2More.parseCert s = some cert ∧
      buildSteps cert.val cert.val.steps = some ss ∧
      theoremStep ss cert.val.thm = some ts ∧
      P = conclOf ts := by
  unfold modelCheckStr at h
  obtain ⟨cert, hpc, h1⟩ := option_bind_some _ _ _ h
  obtain ⟨ss, hbs, h2⟩ := option_bind_some _ _ _ h1
  obtain ⟨ts, hts, h3⟩ := option_bind_some _ _ _ h2
  by_cases hmc : MChecked ss
  · rw [dif_pos hmc] at h3
    exact ⟨cert, ss, ts, hpc, hbs, hts, (Option.some.inj h3).symm⟩
  · rw [dif_neg hmc] at h3
    simp at h3

end LayerB

/-! ## 15. Computable acceptance (RV.12) -/

/-! ### 15.1 Decidable side conditions (Bools mirroring the `HAccepted` guards) -/

/-- `Lrat.Legal` as a `Bool`. -/
def legalB (C : Clause) : Bool := C.all (fun l => decide (l ≠ 0))

theorem legalB_iff (C : Clause) : legalB C = true ↔ Lrat.Legal C := by
  unfold legalB Lrat.Legal
  rw [List.all_eq_true]
  simp

/-- `Lrat.NonTaut` as a `Bool`. -/
def nonTautB (C : Clause) : Bool := C.all (fun l => decide (negLit l ∉ C))

theorem nonTautB_iff (C : Clause) : nonTautB C = true ↔ Lrat.NonTaut C := by
  unfold nonTautB Lrat.NonTaut
  rw [List.all_eq_true]
  simp

/-- `Ale02.InRange` as a `Bool`. -/
def inRangeB (n : Nat) (C : Clause) : Bool := C.all (fun l => decide (litVar l ≤ n))

theorem inRangeB_iff (n : Nat) (C : Clause) : inRangeB n C = true ↔ Ale02.InRange n C := by
  unfold inRangeB Ale02.InRange
  rw [List.all_eq_true]
  simp

/-- `Lrat.Fresh` as a `Bool`. -/
def freshB (i : Nat) (L : Lrat.Live) : Bool := L.all (fun p => decide (p.1 ≠ i))

theorem freshB_iff (i : Nat) (L : Lrat.Live) : freshB i L = true ↔ Lrat.Fresh i L := by
  unfold freshB Lrat.Fresh
  rw [List.all_eq_true]
  constructor
  · intro h C hmem'
    have h2 : (i, C).1 ≠ i := of_decide_eq_true (h (i, C) hmem')
    exact h2 rfl
  · intro h p hp
    obtain ⟨a, b⟩ := p
    rw [decide_eq_true_eq]
    intro hai
    exact h b (hai ▸ hp)

/-- Deletion liveness as a `Bool`. -/
def liveB (i : Nat) (L : Lrat.Live) : Bool := L.any (fun p => decide (p.1 = i))

theorem liveB_iff (i : Nat) (L : Lrat.Live) : liveB i L = true ↔ ∃ C, (i, C) ∈ L := by
  unfold liveB
  rw [List.any_eq_true]
  constructor
  · rintro ⟨p, hp, hpi⟩
    obtain ⟨a, b⟩ := p
    rw [decide_eq_true_eq] at hpi
    exact ⟨b, hpi ▸ hp⟩
  · rintro ⟨C, hC⟩
    exact ⟨(i, C), hC, by simp⟩

/-- `Ale02.NoAfterEmpty` as a `Bool`. -/
def noAfterEmptyB : List Ale02.HStep → Bool
  | [] => true
  | .del _ :: ss => noAfterEmptyB ss
  | .add _ C _ :: ss => (if C = [] then ss.isEmpty else true) && noAfterEmptyB ss

theorem noAfterEmptyB_iff (ss : List Ale02.HStep) :
    noAfterEmptyB ss = true ↔ Ale02.NoAfterEmpty ss := by
  induction ss with
  | nil => simp [noAfterEmptyB, Ale02.NoAfterEmpty]
  | cons s ss ih =>
      cases s with
      | del i => simp [noAfterEmptyB, Ale02.NoAfterEmpty, ih]
      | add id C hints =>
          simp only [noAfterEmptyB, Ale02.NoAfterEmpty, ih, Bool.and_eq_true]
          by_cases hC : C = []
          · subst hC; simp [List.isEmpty_iff]
          · simp [hC]

/-! ### 15.2 The Boolean run of the hint state machine -/

def addSideB (n : Nat) (L : Lrat.Live) (i : Nat) (C : Clause) (hints : List Nat)
    (ss : List Ale02.HStep) : Bool :=
  Ale02.checkHints L (Ale02.falsify C) hints &&
    (legalB C && (nonTautB C && (inRangeB n C && (freshB i L && noAfterEmptyB (.add i C hints :: ss)))))

def delSideB (i : Nat) (L : Lrat.Live) (ss : List Ale02.HStep) : Bool :=
  liveB i L && noAfterEmptyB (.del i :: ss)

theorem addSideB_iff (n : Nat) (L : Lrat.Live) (i : Nat) (C : Clause) (hints : List Nat)
    (ss : List Ale02.HStep) :
    addSideB n L i C hints ss = true ↔
      (Ale02.checkHints L (Ale02.falsify C) hints = true ∧ Lrat.Legal C ∧ Lrat.NonTaut C ∧
        Ale02.InRange n C ∧ Lrat.Fresh i L ∧ Ale02.NoAfterEmpty (.add i C hints :: ss)) := by
  unfold addSideB
  simp only [Bool.and_eq_true, legalB_iff, nonTautB_iff, inRangeB_iff, freshB_iff,
    noAfterEmptyB_iff]

theorem delSideB_iff (i : Nat) (L : Lrat.Live) (ss : List Ale02.HStep) :
    delSideB i L ss = true ↔
      ((∃ C, (i, C) ∈ L) ∧ Ale02.NoAfterEmpty (.del i :: ss)) := by
  unfold delSideB
  simp only [Bool.and_eq_true, liveB_iff, noAfterEmptyB_iff]

/-- Deterministic run of the hint state machine: the final live set, or `none`
    if some record is refused. -/
def runHA (n : Nat) : List Ale02.HStep → Lrat.Live → Option Lrat.Live
  | [], L => some L
  | .add i C hints :: ss, L =>
      if addSideB n L i C hints ss then runHA n ss (Lrat.Live.insert i C L) else none
  | .del i :: ss, L =>
      if delSideB i L ss then runHA n ss (Lrat.Live.delete i L) else none

/-- **`runHA` is exact.**  The Boolean run reaches `L'` iff the relational
    `HAccepted` relates the initial and final states. -/
theorem runHA_some_iff (n : Nat) : ∀ (ss : List Ale02.HStep) (L L' : Lrat.Live),
    runHA n ss L = some L' ↔ Ale02.HAccepted n ss L L'
  | [], L, L' => by
      simp only [runHA]
      constructor
      · intro h; exact (Option.some.inj h) ▸ Ale02.HAccepted.nil L
      · intro h; cases h with | nil => rfl
  | .add i C hints :: ss, L, L' => by
      cases hc : addSideB n L i C hints ss with
      | true =>
          have hrw : runHA n (.add i C hints :: ss) L = runHA n ss (Lrat.Live.insert i C L) := by
            simp only [runHA, hc, if_true]
          rw [hrw, runHA_some_iff n ss (Lrat.Live.insert i C L) L']
          constructor
          · intro hrec
            obtain ⟨hck, hleg, hnt, hinr, hfresh, hnae⟩ :=
              (addSideB_iff n L i C hints ss).mp hc
            exact Ale02.HAccepted.add ss L L' i C hints hck hleg hnt hinr
              hfresh hnae hrec
          · intro h
            cases h with
            | add _ _ _ _ _ _ _ _ _ _ _ _ hrec => exact hrec
      | false =>
          have hrw : runHA n (.add i C hints :: ss) L = none := by
            simp only [runHA, hc, Bool.false_eq_true, if_false]
          rw [hrw]
          constructor
          · intro h; exact absurd h (by simp)
          · intro h
            exfalso
            have hT : addSideB n L i C hints ss = true := by
              rw [addSideB_iff]
              cases h with
              | add _ _ _ _ _ _ hck hleg hnt hinr hfresh hnae _ =>
                  exact ⟨hck, hleg, hnt, hinr, hfresh, hnae⟩
            rw [hT] at hc; exact absurd hc (by simp)
  | .del i :: ss, L, L' => by
      cases hc : delSideB i L ss with
      | true =>
          have hrw : runHA n (.del i :: ss) L = runHA n ss (Lrat.Live.delete i L) := by
            simp only [runHA, hc, if_true]
          rw [hrw, runHA_some_iff n ss (Lrat.Live.delete i L) L']
          constructor
          · intro hrec
            obtain ⟨hlive, hnae⟩ := (delSideB_iff i L ss).mp hc
            exact Ale02.HAccepted.del ss L L' i hlive hnae hrec
          · intro h
            cases h with
            | del _ _ _ _ _ _ hrec => exact hrec
      | false =>
          have hrw : runHA n (.del i :: ss) L = none := by
            simp only [runHA, hc, Bool.false_eq_true, if_false]
          rw [hrw]
          constructor
          · intro h; exact absurd h (by simp)
          · intro h
            exfalso
            have hT : delSideB i L ss = true := by
              rw [delSideB_iff]
              cases h with
              | del _ _ _ _ hlive hnae _ => exact ⟨hlive, hnae⟩
            rw [hT] at hc; exact absurd hc (by simp)

/-! ## 15 (cont.) Computable shape checks and the Boolean checker (RV.12) -/

/-! ### 15.3 Boolean mirrors of the `ShapeOK` alternatives -/

def reflB (c : Term) : Bool :=
  match c with
  | .eq _ a b => decide (a = b)
  | _ => false

def symB (prem : Option Term) (c : Term) : Bool :=
  match prem, c with
  | some (.eq n a b), .eq m cc d => decide (n = m ∧ b = cc ∧ a = d)
  | _, _ => false

def transB (p q : Option Term) (c : Term) : Bool :=
  match p, q, c with
  | some (.eq n a b), some (.eq m cc d), .eq k e f =>
      decide (n = m ∧ m = k ∧ a = e ∧ b = cc ∧ d = f)
  | _, _, _ => false

/-- The two `congr` orientations (`slot = true` replaces the second operand,
    `slot = false` the first), OR-ed because both must be accepted for an
    `add`/`add` (or `sub`/`sub`) pair. -/
def congrShapeB (n : Nat) (a b : Term) : Term → Term → Bool
  | .add n1 x1 y1, .add n2 x2 y2 =>
      decide (n1 = n ∧ n2 = n ∧ x1 = a ∧ x2 = b ∧ y1 = y2) ||
      decide (n1 = n ∧ n2 = n ∧ x1 = x2 ∧ y1 = a ∧ y2 = b)
  | .sub n1 x1 y1, .sub n2 x2 y2 =>
      decide (n1 = n ∧ n2 = n ∧ x1 = a ∧ x2 = b ∧ y1 = y2) ||
      decide (n1 = n ∧ n2 = n ∧ x1 = x2 ∧ y1 = a ∧ y2 = b)
  | _, _ => false

def congrB (prem : Option Term) (concl : Term) : Bool :=
  match prem, concl with
  | some (.eq n a b), .eq k L R => decide (k = n) && congrShapeB n a b L R
  | _, _ => false

theorem reflB_iff (c : Term) :
    reflB c = true ↔ ∃ n t, c = Term.eq n t t := by
  cases c with
  | eq n a b =>
      simp only [reflB, decide_eq_true_eq]
      constructor
      · intro h; exact ⟨n, a, by rw [h]⟩
      · rintro ⟨m, t, ht⟩
        simp only [Term.eq.injEq] at ht
        obtain ⟨_, h1, h2⟩ := ht
        rw [h1, h2]
  | tru => simp [reflB]
  | fls => simp [reflB]
  | not t => simp [reflB]
  | add n a b => simp [reflB]
  | sub n a b => simp [reflB]
  | var n x => simp [reflB]
  | const n v => simp [reflB]

theorem symB_iff (prem : Option Term) (c : Term) :
    symB prem c = true ↔
      ∃ n a b, prem = some (Term.eq n a b) ∧ c = Term.eq n b a := by
  cases prem with
  | none => simp [symB]
  | some T =>
    cases T with
    | eq n a b =>
      cases c with
      | eq m cc d =>
          simp only [symB, decide_eq_true_eq]
          constructor
          · rintro ⟨h1, h2, h3⟩
            exact ⟨n, a, b, rfl, by rw [← h1, ← h2, ← h3]⟩
          · rintro ⟨n', a', b', hp, hc⟩
            simp only [Option.some.injEq, Term.eq.injEq] at hp hc
            rcases hp with ⟨h11, h12, h13⟩
            rcases hc with ⟨h21, h22, h23⟩
            exact ⟨by rw [h11, h21], by rw [h13, h22], by rw [h12, h23]⟩
      | tru => simp [symB]
      | fls => simp [symB]
      | not _ => simp [symB]
      | add _ _ _ => simp [symB]
      | sub _ _ _ => simp [symB]
      | var _ _ => simp [symB]
      | const _ _ => simp [symB]
    | tru => cases c <;> simp [symB]
    | fls => cases c <;> simp [symB]
    | not _ => cases c <;> simp [symB]
    | add _ _ _ => cases c <;> simp [symB]
    | sub _ _ _ => cases c <;> simp [symB]
    | var _ _ => cases c <;> simp [symB]
    | const _ _ => cases c <;> simp [symB]

theorem transB_iff (p q : Option Term) (c : Term) :
    transB p q c = true ↔
      ∃ n a b c', p = some (Term.eq n a b) ∧ q = some (Term.eq n b c') ∧
        c = Term.eq n a c' := by
  cases p with
  | none => simp [transB]
  | some T =>
    cases T with
    | eq n a b =>
      cases q with
      | none => simp [transB]
      | some U =>
        cases U with
        | eq m cc d =>
          cases c with
          | eq k e f =>
              simp only [transB, decide_eq_true_eq]
              constructor
              · rintro ⟨h1, h2, h3, h4, h5⟩
                refine ⟨n, a, b, d, rfl, ?_, ?_⟩
                · rw [← h1, ← h4]
                · rw [← h2, ← h1, ← h3, ← h5]
              · rintro ⟨n', a', b', c', hp1, hp2, hc⟩
                simp only [Option.some.injEq, Term.eq.injEq] at hp1 hp2 hc
                rcases hp1 with ⟨h11, h12, h13⟩
                rcases hp2 with ⟨h21, h22, h23⟩
                rcases hc with ⟨h31, h32, h33⟩
                exact ⟨by rw [h11, h21], by rw [h21, h31],
                  by rw [h12, h32], by rw [h13, h22], by rw [h23, h33]⟩
          | tru => simp [transB]
          | fls => simp [transB]
          | not _ => simp [transB]
          | add _ _ _ => simp [transB]
          | sub _ _ _ => simp [transB]
          | var _ _ => simp [transB]
          | const _ _ => simp [transB]
        | tru => cases c <;> simp [transB]
        | fls => cases c <;> simp [transB]
        | not _ => cases c <;> simp [transB]
        | add _ _ _ => cases c <;> simp [transB]
        | sub _ _ _ => cases c <;> simp [transB]
        | var _ _ => cases c <;> simp [transB]
        | const _ _ => cases c <;> simp [transB]
    | tru => cases q <;> (try cases ‹Term›) <;> simp [transB]
    | fls => cases q <;> (try cases ‹Term›) <;> simp [transB]
    | not _ => cases q <;> (try cases ‹Term›) <;> simp [transB]
    | add _ _ _ => cases q <;> (try cases ‹Term›) <;> simp [transB]
    | sub _ _ _ => cases q <;> (try cases ‹Term›) <;> simp [transB]
    | var _ _ => cases q <;> (try cases ‹Term›) <;> simp [transB]
    | const _ _ => cases q <;> (try cases ‹Term›) <;> simp [transB]

theorem congrShapeB_iff (n : Nat) (a b L R : Term) :
    congrShapeB n a b L R = true ↔
      (∃ t, L = Term.add n a t ∧ R = Term.add n b t) ∨
      (∃ t, L = Term.sub n a t ∧ R = Term.sub n b t) ∨
      (∃ t, L = Term.add n t a ∧ R = Term.add n t b) ∨
      (∃ t, L = Term.sub n t a ∧ R = Term.sub n t b) := by
  cases L with
  | add n1 x1 y1 =>
      cases R with
      | add n2 x2 y2 =>
          simp only [congrShapeB, Bool.or_eq_true, decide_eq_true_eq]
          constructor
          · rintro (⟨h1, h2, h3, h4, h5⟩ | ⟨h1, h2, h3, h4, h5⟩)
            · left
              exact ⟨y1, by rw [h1, h3], by rw [h2, h4, ← h5]⟩
            · right; right; left
              exact ⟨x1, by rw [h1, h4], by rw [h2, ← h3, h5]⟩
          · rintro (⟨t, hL, hR⟩ | ⟨t, hL, hR⟩ | ⟨t, hL, hR⟩ | ⟨t, hL, hR⟩)
            · simp only [Term.add.injEq] at hL hR
              obtain ⟨e1, e2, e3⟩ := hL
              obtain ⟨f1, f2, f3⟩ := hR
              exact Or.inl ⟨e1, f1, e2, f2, e3.trans f3.symm⟩
            · simp_all
            · simp only [Term.add.injEq] at hL hR
              obtain ⟨e1, e2, e3⟩ := hL
              obtain ⟨f1, f2, f3⟩ := hR
              exact Or.inr ⟨e1, f1, e2.trans f2.symm, e3, f3⟩
            · simp_all
      | eq _ _ _ => simp [congrShapeB]
      | sub _ _ _ => simp [congrShapeB]
      | tru => simp [congrShapeB]
      | fls => simp [congrShapeB]
      | not _ => simp [congrShapeB]
      | var _ _ => simp [congrShapeB]
      | const _ _ => simp [congrShapeB]
  | sub n1 x1 y1 =>
      cases R with
      | sub n2 x2 y2 =>
          simp only [congrShapeB, Bool.or_eq_true, decide_eq_true_eq]
          constructor
          · rintro (⟨h1, h2, h3, h4, h5⟩ | ⟨h1, h2, h3, h4, h5⟩)
            · right; left
              exact ⟨y1, by rw [h1, h3], by rw [h2, h4, ← h5]⟩
            · right; right; right
              exact ⟨x1, by rw [h1, h4], by rw [h2, ← h3, h5]⟩
          · rintro (⟨t, hL, hR⟩ | ⟨t, hL, hR⟩ | ⟨t, hL, hR⟩ | ⟨t, hL, hR⟩)
            · simp_all
            · simp only [Term.sub.injEq] at hL hR
              obtain ⟨e1, e2, e3⟩ := hL
              obtain ⟨f1, f2, f3⟩ := hR
              exact Or.inl ⟨e1, f1, e2, f2, e3.trans f3.symm⟩
            · simp_all
            · simp only [Term.sub.injEq] at hL hR
              obtain ⟨e1, e2, e3⟩ := hL
              obtain ⟨f1, f2, f3⟩ := hR
              exact Or.inr ⟨e1, f1, e2.trans f2.symm, e3, f3⟩
      | eq _ _ _ => simp [congrShapeB]
      | add _ _ _ => simp [congrShapeB]
      | tru => simp [congrShapeB]
      | fls => simp [congrShapeB]
      | not _ => simp [congrShapeB]
      | var _ _ => simp [congrShapeB]
      | const _ _ => simp [congrShapeB]
  | eq _ _ _ => cases R <;> simp [congrShapeB]
  | tru => cases R <;> simp [congrShapeB]
  | fls => cases R <;> simp [congrShapeB]
  | not _ => cases R <;> simp [congrShapeB]
  | var _ _ => cases R <;> simp [congrShapeB]
  | const _ _ => cases R <;> simp [congrShapeB]

theorem congrB_iff (prem : Option Term) (concl : Term) :
    congrB prem concl = true ↔
      ∃ n a b op t slot,
        prem = some (Term.eq n a b) ∧
        concl = (match slot with
          | true => Term.eq n (Term.mkBin op n a t) (Term.mkBin op n b t)
          | false => Term.eq n (Term.mkBin op n t a) (Term.mkBin op n t b)) := by
  cases prem with
  | none => simp [congrB]
  | some T =>
    cases T with
    | eq n a b =>
      cases concl with
      | eq k L R =>
          simp only [congrB, Bool.and_eq_true, decide_eq_true_eq, congrShapeB_iff]
          constructor
          · rintro ⟨hkn, hD⟩
            rcases hD with ⟨t, hL, hR⟩ | ⟨t, hL, hR⟩ | ⟨t, hL, hR⟩ | ⟨t, hL, hR⟩
            · refine ⟨n, a, b, true, t, true, rfl, ?_⟩
              show Term.eq k L R = Term.eq n (Term.add n a t) (Term.add n b t)
              rw [hkn, hL, hR]
            · refine ⟨n, a, b, false, t, true, rfl, ?_⟩
              show Term.eq k L R = Term.eq n (Term.sub n a t) (Term.sub n b t)
              rw [hkn, hL, hR]
            · refine ⟨n, a, b, true, t, false, rfl, ?_⟩
              show Term.eq k L R = Term.eq n (Term.add n t a) (Term.add n t b)
              rw [hkn, hL, hR]
            · refine ⟨n, a, b, false, t, false, rfl, ?_⟩
              show Term.eq k L R = Term.eq n (Term.sub n t a) (Term.sub n t b)
              rw [hkn, hL, hR]
          · rintro ⟨n', a', b', op, t, slot, hp, hconcl⟩
            simp only [Option.some.injEq, Term.eq.injEq] at hp
            obtain ⟨rfl, rfl, rfl⟩ := hp
            cases op <;> cases slot
            · have hc : Term.eq k L R = Term.eq n (Term.sub n t a) (Term.sub n t b) :=
                hconcl
              simp only [Term.eq.injEq] at hc
              obtain ⟨hk, hL, hR⟩ := hc
              exact ⟨hk, Or.inr (Or.inr (Or.inr ⟨t, hL, hR⟩))⟩
            · have hc : Term.eq k L R = Term.eq n (Term.sub n a t) (Term.sub n b t) :=
                hconcl
              simp only [Term.eq.injEq] at hc
              obtain ⟨hk, hL, hR⟩ := hc
              exact ⟨hk, Or.inr (Or.inl ⟨t, hL, hR⟩)⟩
            · have hc : Term.eq k L R = Term.eq n (Term.add n t a) (Term.add n t b) :=
                hconcl
              simp only [Term.eq.injEq] at hc
              obtain ⟨hk, hL, hR⟩ := hc
              exact ⟨hk, Or.inr (Or.inr (Or.inl ⟨t, hL, hR⟩))⟩
            · have hc : Term.eq k L R = Term.eq n (Term.add n a t) (Term.add n b t) :=
                hconcl
              simp only [Term.eq.injEq] at hc
              obtain ⟨hk, hL, hR⟩ := hc
              exact ⟨hk, Or.inl ⟨t, hL, hR⟩⟩
      | tru => simp [congrB]
      | fls => simp [congrB]
      | not _ => simp [congrB]
      | add _ _ _ => simp [congrB]
      | sub _ _ _ => simp [congrB]
      | var _ _ => simp [congrB]
      | const _ _ => simp [congrB]
    | tru => cases concl <;> simp [congrB]
    | fls => cases concl <;> simp [congrB]
    | not _ => cases concl <;> simp [congrB]
    | add _ _ _ => cases concl <;> simp [congrB]
    | sub _ _ _ => cases concl <;> simp [congrB]
    | var _ _ => cases concl <;> simp [congrB]
    | const _ _ => cases concl <;> simp [congrB]

/-! ### 15.4 Boolean `bitblast` side condition (using the `runHA` state machine) -/

def hasEmptyB (L : Lrat.Live) : Bool := L.any (fun p => decide (p.2 = []))

theorem hasEmptyB_iff (L : Lrat.Live) :
    hasEmptyB L = true ↔ ([] : Clause) ∈ L.cnf := by
  unfold hasEmptyB
  rw [List.any_eq_true]
  constructor
  · rintro ⟨p, hp, hd⟩
    have h2 : p.2 = [] := of_decide_eq_true hd
    rw [Lrat.Live.cnf, ← h2]
    exact List.mem_map_of_mem hp
  · intro hmem
    rw [Lrat.Live.cnf] at hmem
    rw [List.mem_map] at hmem
    obtain ⟨p, hp, hpC⟩ := hmem
    refine ⟨p, hp, ?_⟩
    rw [hpC]
    exact decide_eq_true rfl

def bitblastB (concl : Term) (cnf : CNF) (lrat : List Ale02.HStep) (fuel : Nat) : Bool :=
  decide (cnf = encCnf concl) && decide (fuel = encNumVars concl) &&
    (match runHA fuel lrat (initLive cnf) with
     | some L => hasEmptyB L
     | none => false)

theorem bitblastB_iff (concl : Term) (cnf : CNF) (lrat : List Ale02.HStep) (fuel : Nat) :
    bitblastB concl cnf lrat fuel = true ↔
      (cnf = encCnf concl ∧ fuel = encNumVars concl ∧
        ∃ L, Ale02.HAccepted fuel lrat (initLive cnf) L ∧ ([] : Clause) ∈ L.cnf) := by
  unfold bitblastB
  simp only [Bool.and_eq_true, decide_eq_true_eq]
  constructor
  · rintro ⟨⟨hc, hf⟩, hm⟩
    refine ⟨hc, hf, ?_⟩
    cases hr : runHA fuel lrat (initLive cnf) with
    | none => rw [hr] at hm; simp at hm
    | some L =>
        rw [hr] at hm
        exact ⟨L, (runHA_some_iff fuel lrat (initLive cnf) L).mp hr, (hasEmptyB_iff L).mp hm⟩
  · rintro ⟨hc, hf, L, hacc, hempty⟩
    have hr : runHA fuel lrat (initLive cnf) = some L :=
      (runHA_some_iff fuel lrat (initLive cnf) L).mpr hacc
    refine ⟨⟨hc, hf⟩, ?_⟩
    rw [hr]
    exact (hasEmptyB_iff L).mpr hempty

/-! ### 15.5 The Boolean shape checker and its equivalence to `ShapeOK` -/

def shapeOKB (ss : List MStep) (s : MStep) : Bool :=
  match s.rule with
  | .refl => reflB (conclOf s)
  | .sym p => symB (atConcl ss p) (conclOf s)
  | .trans p q => transB (atConcl ss p) (atConcl ss q) (conclOf s)
  | .congr p => congrB (atConcl ss p) (conclOf s)
  | .bitblast cnf lrat fuel => bitblastB (conclOf s) cnf lrat fuel

theorem shapeOKB_iff (ss : List MStep) (s : MStep) :
    shapeOKB ss s = true ↔ ShapeOK ss s := by
  obtain ⟨id, rule, concl, hty⟩ := s
  cases rule with
  | refl => exact reflB_iff _
  | sym p => exact symB_iff _ _
  | trans p q => exact transB_iff _ _ _
  | congr p => exact congrB_iff _ _
  | bitblast cnf lrat fuel =>
      exact bitblastB_iff (conclOf ⟨id, .bitblast cnf lrat fuel, concl, hty⟩) cnf lrat fuel

/-! ### 15.6 The Boolean sequential checker `checkedB` and `checkedB_iff` -/

def premiseMemB (acc : List MStep) (p : Nat) : Bool :=
  acc.any (fun t => decide (t.id = p))

theorem premiseMemB_iff (acc : List MStep) (p : Nat) :
    premiseMemB acc p = true ↔ ∃ t ∈ acc, t.id = p := by
  unfold premiseMemB
  rw [List.any_eq_true]
  constructor
  · rintro ⟨t, ht, hd⟩; exact ⟨t, ht, of_decide_eq_true hd⟩
  · rintro ⟨t, ht, hid⟩; exact ⟨t, ht, by simp [hid]⟩

def checkedFrom (acc : List MStep) : List MStep → Bool
  | [] => true
  | s :: ss =>
      (s.premises.all (fun p => premiseMemB acc p)) &&
      shapeOKB acc s &&
      checkedFrom (acc ++ [s]) ss

def checkedB (ss : List MStep) : Bool := checkedFrom [] ss

theorem checkedFrom_sound :
    ∀ (ss acc : List MStep), checkedFrom acc ss = true → MChecked acc →
      MChecked (acc ++ ss)
  | [], acc, _, hacc => by simpa using hacc
  | s :: ss, acc, h, hacc => by
      simp only [checkedFrom, Bool.and_eq_true] at h
      obtain ⟨⟨hpre, hshape⟩, hrest⟩ := h
      have hpre' : ∀ p ∈ s.premises, ∃ t ∈ acc, t.id = p := fun p hp =>
        (premiseMemB_iff acc p).mp ((List.all_eq_true.mp hpre) p hp)
      have hshape' : ShapeOK acc s := (shapeOKB_iff acc s).mp hshape
      have hacc' : MChecked (acc ++ [s]) := MChecked.snoc acc s hacc hpre' hshape'
      have hrec := checkedFrom_sound ss (acc ++ [s]) hrest hacc'
      simpa [List.append_assoc] using hrec

theorem checkedFrom_append_singleton (acc : List MStep) :
    ∀ (p : List MStep) (s : MStep),
      checkedFrom acc (p ++ [s]) = true ↔
        (checkedFrom acc p = true ∧
         (∀ q ∈ s.premises, ∃ t ∈ acc ++ p, t.id = q) ∧
         ShapeOK (acc ++ p) s)
  | [], s => by
      have hL : checkedFrom acc ([] ++ [s]) =
          ((s.premises.all (fun p => premiseMemB acc p)) && shapeOKB acc s) := by
        simp only [List.nil_append, checkedFrom, Bool.and_true]
      rw [hL]
      constructor
      · intro h
        rw [Bool.and_eq_true] at h
        obtain ⟨hpre, hshape⟩ := h
        refine ⟨rfl, ?_, ?_⟩
        · intro q hq
          have := (premiseMemB_iff acc q).mp ((List.all_eq_true.mp hpre) q hq)
          simpa using this
        · simpa using (shapeOKB_iff acc s).mp hshape
      · rintro ⟨_, hpre, hshape⟩
        rw [Bool.and_eq_true]
        refine ⟨?_, ?_⟩
        · exact List.all_eq_true.mpr
            (fun q hq => (premiseMemB_iff acc q).mpr (by simpa using hpre q hq))
        · exact (shapeOKB_iff acc s).mpr (by simpa using hshape)
  | a :: p, s => by
      have ih := checkedFrom_append_singleton (acc ++ [a]) p s
      simp only [List.cons_append, checkedFrom, Bool.and_eq_true, ih,
        List.append_assoc, List.nil_append, and_assoc]

theorem checkedB_iff (ss : List MStep) : checkedB ss = true ↔ MChecked ss := by
  unfold checkedB
  constructor
  · intro h
    have := checkedFrom_sound ss [] h MChecked.nil
    simpa using this
  · intro h
    induction h with
    | nil => rfl
    | snoc pre s hchk hpre hshape ih =>
        rw [checkedFrom_append_singleton []]
        refine ⟨ih, ?_, ?_⟩
        · intro q hq
          obtain ⟨t, ht, hid⟩ := hpre q hq
          exact ⟨t, by simpa using ht, hid⟩
        · simpa using hshape

/-! ### 15.7 The computable checker `checkStr` (RV.12) -/

/-- Computable string-level checker.  Identical algebra to `modelCheckStr`,
    except that acceptance is decided by the executable `checkedB` (a `Bool`)
    rather than the classical `if _h : MChecked ss`.  By `checkedB_iff` the two
    accept exactly the same strings. -/
def checkStr (s : G2.Str) : Option Term :=
  (G2More.parseCert s).bind fun cert =>
    (buildSteps cert.val cert.val.steps).bind fun ss =>
      (theoremStep ss cert.val.thm).bind fun ts =>
        match checkedB ss with
        | true => some (conclOf ts)
        | false => none

/-- **Computable soundness.**  An accepted string yields a valid proposition. -/
theorem checkStr_sound {s : G2.Str} {P : Term}
    (h : checkStr s = some P) : Valid P := by
  unfold checkStr at h
  obtain ⟨cert, hpc, h1⟩ := option_bind_some _ _ _ h
  obtain ⟨ss, hbs, h2⟩ := option_bind_some _ _ _ h1
  obtain ⟨ts, hts, h3⟩ := option_bind_some _ _ _ h2
  cases hb : checkedB ss with
  | false => rw [hb] at h3; simp at h3
  | true =>
      rw [hb] at h3
      simp only [Option.some.injEq] at h3
      subst h3
      exact modelCheck_sound ⟨(checkedB_iff ss).mp hb, ts, hts, rfl⟩

/-- **Computable bound property.**  The returned `P` is the conclusion of the
    certificate's theorem step. -/
theorem checkStr_bound {s : G2.Str} {P : Term}
    (h : checkStr s = some P) :
    ∃ (cert : G2More.TyCert) (ss : List MStep) (ts : MStep),
      G2More.parseCert s = some cert ∧
      buildSteps cert.val cert.val.steps = some ss ∧
      theoremStep ss cert.val.thm = some ts ∧ P = conclOf ts := by
  unfold checkStr at h
  obtain ⟨cert, hpc, h1⟩ := option_bind_some _ _ _ h
  obtain ⟨ss, hbs, h2⟩ := option_bind_some _ _ _ h1
  obtain ⟨ts, hts, h3⟩ := option_bind_some _ _ _ h2
  cases hb : checkedB ss with
  | false => rw [hb] at h3; simp at h3
  | true =>
      rw [hb] at h3
      exact ⟨cert, ss, ts, hpc, hbs, hts, (Option.some.inj h3).symm⟩

/-! ### 15.8 Execution evidence: a `refl` certificate, checked without kernel reduction
    of the (well-founded) renderer -/

def execTerm : G2More.RawTerm := .eq 1 (.var 1 ['x']) (.var 1 ['x'])

theorem execTerm_wt : G2More.WellTyped execTerm = true := by decide
theorem execTerm_wf : G2More.widthOf execTerm = none := by decide

def execProp : G2More.TyProp := ⟨⟨execTerm, execTerm_wt⟩, execTerm_wf⟩
def execStep : G2More.RStep := ⟨1, .refl, execProp⟩
def execCert : G2More.RCert := ⟨1, [execStep], []⟩

def execMStep : MStep :=
  { id := 1, rule := .refl, concl := execProp, hty := tyProp_hasType execProp }

/-- The rendered certificate text (a magic line, `theorem 1`, one `refl` step,
    `end`). -/
def execCertText : G2.Str := G2More.renderCert execCert

theorem execCert_wf : G2More.WellFormedCert execCert = true := by decide

theorem execMStep_checked : checkedB [execMStep] = true := by decide

/-- Generic positive result for **any** well-formed, checkable certificate text.
    Built from the proved `parseCert_render` (no kernel reduction of the
    well-founded renderer is needed). -/
theorem checkStr_of (cert : G2More.TyCert) (ss : List MStep) (ts : MStep)
    (hbs : buildSteps cert.val cert.val.steps = some ss)
    (hts : theoremStep ss cert.val.thm = some ts)
    (hck : checkedB ss = true) :
    checkStr (G2More.renderCert cert.val) = some (conclOf ts) := by
  unfold checkStr
  rw [G2More.parseCert_render cert]
  simp only [Option.bind_some]
  rw [hbs]
  simp only [Option.bind_some]
  rw [hts]
  simp only [Option.bind_some]
  rw [hck]

/-- The classical Layer-B analogue of `checkStr_of`. -/
theorem modelCheckStr_of (cert : G2More.TyCert) (ss : List MStep) (ts : MStep)
    (hbs : buildSteps cert.val cert.val.steps = some ss)
    (hts : theoremStep ss cert.val.thm = some ts)
    (hmc : MChecked ss) :
    modelCheckStr (G2More.renderCert cert.val) = some (conclOf ts) := by
  unfold modelCheckStr
  rw [G2More.parseCert_render cert]
  simp only [Option.bind_some]
  rw [hbs]
  simp only [Option.bind_some]
  rw [hts]
  simp only [Option.bind_some]
  rw [dif_pos hmc]

/-- The executable checker accepts the concrete certificate string and returns
    the translated conclusion. -/
theorem execCheck :
    checkStr execCertText = some (toTnps execTerm) :=
  checkStr_of ⟨execCert, execCert_wf⟩ [execMStep] execMStep rfl rfl execMStep_checked

/-- The same string is accepted by the classical Layer-B checker. -/
theorem execCheck_model :
    modelCheckStr execCertText = some (toTnps execTerm) := by
  have hmc : MChecked [execMStep] := (checkedB_iff [execMStep]).mp execMStep_checked
  exact modelCheckStr_of ⟨execCert, execCert_wf⟩ [execMStep] execMStep rfl rfl hmc

/-! ### 15.9 Negative controls (RV.12) -/

/-- Wrong magic line (`BAD` instead of `tekmerion-native-cert v1`): refused. -/
theorem badMagic_refused :
    checkStr (['B', 'A', 'D', '\n', 't', 'h', 'e', 'o', 'r', 'e', 'm', ' ', '1',
      '\n', 'e', 'n', 'd', '\n'] : G2.Str) = none := by
  decide

/-- Two steps with descending ids (`2`, `1`), violating the ascending rule. -/
def stepTwo : G2More.RStep := ⟨2, .refl, execProp⟩
def badOrderCert : G2More.RCert := ⟨1, [stepTwo, execStep], []⟩

theorem badOrder_wf_false : G2More.WellFormedCert badOrderCert = false := by decide

theorem badOrder_refused : checkStr (G2More.renderCert badOrderCert) = none := by
  have hp := G2More.parseCert_render_not_wellFormed badOrderCert badOrder_wf_false
  unfold checkStr
  rw [hp]
  rfl

/-- A `bitblast` step whose referenced CNF blob is absent (`blobs = []`): the
    blob cannot decode, and the certificate is not well-formed. -/
def d0 : G2More.Digest := ⟨List.replicate 32 0, by simp⟩
def badBitsStep : G2More.RStep := ⟨1, .bitblast d0 d0, G2More.conclTru⟩
def badBitsCert : G2More.RCert := ⟨1, [badBitsStep], []⟩

theorem badBits_wf_false : G2More.WellFormedCert badBitsCert = false := by decide

theorem badBits_refused : checkStr (G2More.renderCert badBitsCert) = none := by
  have hp := G2More.parseCert_render_not_wellFormed badBitsCert badBits_wf_false
  unfold checkStr
  rw [hp]
  rfl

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

-- RV.1: injectivity and adversarial controls
#check @Ale04.nameNat_injective
#check @Ale04.nameNat_x_ne_y
#check @Ale04.nameNat_abcde_ne_abcdf
#check @Ale04.trans_eq_xy_not_refl

-- RV.2: one-based numbering and the `0`-refusals
#check @Ale04.initLive_id_bounds
#check @Ale04.initLive_no_zero
#check @Ale04.initLive_lookup_zero
#check @Ale04.haccepted_hint_zero_refused

#print axioms Ale04.modelCheck_sound
#print axioms Ale04.modelCheck_bound
#print axioms Ale04.bitblast_rule_sound
#print axioms Ale04.hostile_dangling
#print axioms Ale04.hostile_cnf
#print axioms Ale04.hostile_lrat
#print axioms Ale04.accepts_reflXX
#print axioms Ale04.nonvacuous
#print axioms Ale04.nameNat_injective
#print axioms Ale04.nameNat_x_ne_y
#print axioms Ale04.nameNat_abcde_ne_abcdf
#print axioms Ale04.trans_eq_xy_not_refl
#print axioms Ale04.initLive_id_bounds
#print axioms Ale04.initLive_no_zero
#print axioms Ale04.initLive_lookup_zero
#print axioms Ale04.haccepted_hint_zero_refused

/-! ## 14. Layer B self-checks (RV.3) -/

#check @Ale04.wellTyped_hasType
#check @Ale04.tyProp_hasType
#check @Ale04.toG1Cnf_sat
#check @Ale04.litToG1_eval
#check @Ale04.decodeCnf_render
#check @Ale04.modelCheckStr
#check @Ale04.modelCheckStr_sound
#check @Ale04.modelCheckStr_bound

#print axioms Ale04.wellTyped_hasType
#print axioms Ale04.tyProp_hasType
#print axioms Ale04.toG1Cnf_sat
#print axioms Ale04.litToG1_eval
#print axioms Ale04.decodeCnf_render
#print axioms Ale04.modelCheckStr_sound
#print axioms Ale04.modelCheckStr_bound

/-! ## 14b. Id-lookup and adversarial-control self-checks (RV.3) -/

#check @Ale04.atConcl
#check @Ale04.atConcl_mem
#check @Ale04.atConcl_id_5
#check @Ale04.atConcl_id_7
#check @Ale04.atConcl_position_1_refused
#check @Ale04.atConcl_position_0_refused
#check @Ale04.sym_by_id_checked
#check @Ale04.sym_by_position_refused

#print axioms Ale04.atConcl_mem
#print axioms Ale04.atConcl_id_5
#print axioms Ale04.atConcl_position_1_refused
#print axioms Ale04.sym_by_id_checked
#print axioms Ale04.sym_by_position_refused

/-! ## 15 (self-checks). Computable acceptance (RV.12) -/

#check @Ale04.checkedB_iff
#check @Ale04.checkStr
#check @Ale04.checkStr_sound
#check @Ale04.checkStr_bound
#check @Ale04.execCheck
#check @Ale04.execCheck_model
#check @Ale04.badMagic_refused
#check @Ale04.badOrder_refused
#check @Ale04.badBits_refused

#print axioms Ale04.checkedB_iff
#print axioms Ale04.checkStr_sound
#print axioms Ale04.checkStr_bound
#print axioms Ale04.execCheck
#print axioms Ale04.execCheck_model
#print axioms Ale04.badMagic_refused
#print axioms Ale04.badOrder_refused
#print axioms Ale04.badBits_refused

-- Execution evidence: the compiler evaluates the real (well-founded) renderer.
#eval Ale04.checkStr Ale04.execCertText

/-! ## RV.25: annotation erasure and the empty-clause discipline -/

#check @Ale04.recordToHSteps
#check @Ale04.fileToHSteps
#check @Ale04.noAfterEmpty_del_map
#check @Ale04.conform_erase_noAfterEmpty
#print axioms Ale04.conform_erase_noAfterEmpty

/-! ## RV.51: the production encoder on the acceptance path — fixture transcript -/

def fixtureReport (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  let s : G2.Str := content.toList
  match G2More.parseCert s with
  | none => IO.println s!"{path}: parseCert = none"
  | some cert =>
      match Ale04.checkStr s with
      | some P =>
          IO.println s!"{path}: checkStr = SOME {repr P} (steps {cert.val.steps.length}, blobs {cert.val.blobs.length})"
      | none =>
          IO.println s!"{path}: checkStr = none (parsed: steps {cert.val.steps.length}, blobs {cert.val.blobs.length})"

#eval fixtureReport "../../tests/fixtures/native/add_comm_8.cert"
#eval fixtureReport "../../tests/fixtures/native/sub_add_64.cert"
