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
      cnf = Cert.blast (conclOf s) ∧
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

/-- A `bitblast` step whose LRAT **deletes clause id `0`**, which is never a
    live id under the one-based initial numbering (RV.2). -/
def perturbStep : MStep :=
  truStep 1
    (.bitblast (Cert.blast Term.tru) [Ale02.HStep.del 0] 0)

/-- **Hostile 3: perturbed LRAT (RV.2 negative control).**  A deletion naming
    clause id `0` is refused, because `0` is never live: it contradicts the
    lower numbering bound `1 ≤ i`.  This is exactly the `0`-is-a-terminator
    discipline of `src/native/lrat.rs`. -/
theorem hostile_lrat {P : Term} :
    ¬ ModelAccepts [perturbStep] 1 P := by
  intro h
  obtain ⟨_, hshape⟩ := mchecked_single_inv h.1
  simp only [ShapeOK, perturbStep, truStep] at hshape
  obtain ⟨hcnf, L, hacc, hempty⟩ := hshape
  have hlive : ∃ C, ((0 : Nat), C) ∈ initLive (Cert.blast Term.tru) :=
    Ale02.haccepted_del_live hacc
  obtain ⟨C, hC⟩ := hlive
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

def fileToHSteps (f : G2.File) : List Ale02.HStep :=
  f.records.flatMap recordToHSteps

/-- Decode an LRAT blob payload (bytes → text → `G2.File` → `HStep`s). -/
def decLratBlob (b : G2More.RBlob) : Option (List Ale02.HStep) :=
  (G2.parseFile (bytesToStr b.bytes)).map fileToHSteps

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
          match decCnfBlob cb, decLratBlob lb with
          | some (cnf, nv), some lrat =>
              some { id := s.id, rule := .bitblast (Bridge.tCnf cnf) lrat nv,
                     concl := s.concl, hty := tyProp_hasType s.concl }
          | _, _ => none
      | _, _ => none

def buildSteps (cert : G2More.RCert) : List G2More.RStep → Option (List MStep)
  | [] => some []
  | s :: ss =>
      match buildStep cert s, buildSteps cert ss with
      | some a, some b => some (a :: b)
      | _, _ => none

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
