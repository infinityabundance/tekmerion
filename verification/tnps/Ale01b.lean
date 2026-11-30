/-
  Ale01b.lean — an **independent** model of `src/native/bitblast.rs`.

  This file deliberately does *not* derive its encoder from `G1.blast`, does not
  map to `G1.blast` to inherit soundness, and does not reuse `G1`'s gate clause
  sets by definition.  `import G1` is used **only** for the shared syntax and
  semantics:

    * `G1.Lit` (`pos`/`neg`), `G1.Cnf`, `G1.Sat`, `G1.CSat`, `G1.Lit.eval`,
      `G1.Lit.not`, `G1.Assignment`;
    * `G1.Term`, `G1.evalWord`, `G1.evalBool`, `G1.HasTy`, `G1.Ty`.

  Everything downstream of the syntax — the extended literal, the gate clause
  emission (`andCl`, `xorCl`, `majCl`…), the constant folding, the ripple-carry
  adder, the two's-complement subtraction `a + ¬b + 1`, the variable numbering,
  and the final `assert ¬top` — is re-modelled here from the Rust source.

  Line-level references for the model are given in the receipt
  `research/receipts/rv4-independent-encoder.md`.
-/

import G1

namespace Ale01b

open G1

/-! ## 1. Extended literals (`bitblast.rs` `enum Lit = Var(i32) | Const(bool)`) -/

/-- A literal as the Rust blaster sees it: either a CNF variable with a sign
    (represented by `G1.Lit`), or a folded Boolean constant. -/
inductive ELit where
  | ev (l : Lit)
  | ec (b : Bool)

namespace ELit

/-- `Lit::neg`. -/
def neg : ELit → ELit
  | .ev l => .ev l.not
  | .ec b => .ec (!b)

/-- Truth of an extended literal under a CNF assignment. -/
def val (τ : Assignment) : ELit → Bool
  | .ev l => l.eval τ
  | .ec b => b

@[simp] theorem val_ev (τ : Assignment) (l : Lit) : (ev l).val τ = l.eval τ := rfl
@[simp] theorem val_ec (τ : Assignment) (b : Bool) : (ec b).val τ = b := rfl

@[simp] theorem val_neg (τ : Assignment) (a : ELit) : a.neg.val τ = !(a.val τ) := by
  cases a <;> simp [neg, val]

end ELit

/-! ## 2. Variable numbering (`Blaster::fresh`, `bits`)

  The Rust blaster allocates a fresh CNF variable for every variable bit the
  first time it occurs, and a fresh variable for every Tseitin gate; the whole
  set is one namespace `1, 2, 3, …`.  We model the same *shape* with a
  parity-separated allocation, which keeps the two namespaces provably disjoint:

    * the `i`-th bit of word variable `x` is CNF variable `vbit x i = 2*(x*64+i)`
      (always **even**);
    * the `m`-th Tseitin gate output is `gvar m = 2*m + 1` (always **odd**).

  `(x, i) ↦ vbit x i` is injective for `i < 64`, and no gate variable equals any
  variable bit.  See `vbit_inj`, `gvar_inj`, `vbit_ne_gvar`.
-/

/-- CNF variable for bit `i` of word variable `x` (`i < 64`). -/
def vbit (x i : Nat) : Nat := 2 * (x * 64 + i)

/-- CNF variable for the `m`-th Tseitin gate output. -/
def gvar (m : Nat) : Nat := 2 * m + 1

theorem vbit_inj {x i x' i' : Nat} (hi : i < 64) (hi' : i' < 64)
    (h : vbit x i = vbit x' i') : x = x' ∧ i = i' := by
  unfold vbit at h
  omega

theorem gvar_inj {m m' : Nat} (h : gvar m = gvar m') : m = m' := by
  unfold gvar at h
  omega

theorem vbit_even (x i : Nat) : vbit x i = 2 * (x * 64 + i) := rfl

theorem gvar_odd (m : Nat) : gvar m = 2 * m + 1 := rfl

/-- The variable-bit namespace is disjoint from the gate namespace. -/
theorem vbit_ne_gvar (x i m : Nat) : vbit x i ≠ gvar m := by
  unfold vbit gvar
  omega

/-! ## 3. Gate clause emission (`Blaster::and`, `Blaster::xor`, …)

  Clause shapes are transcribed from `bitblast.rs`:

  * `and` emits `[-a, -b, v]`, `[a, -v]`, `[b, -v]`;
  * `xor` emits `[-a, -b, -v]`, `[a, b, -v]`, `[a, -b, v]`, `[-a, b, v]`.

  Constant operands are folded (`Lit::Const`) exactly as in the `match` arms of
  the Rust methods; a gate that has a constant operand allocates *no* variable
  and emits *no* clause. -/

/-- AND gate clauses over literals `x`, `y`, output variable `gvar m`. -/
def andCl (x y : Lit) (m : Nat) : Cnf :=
  [[x.not, y.not, Lit.pos (gvar m)], [x, Lit.neg (gvar m)], [y, Lit.neg (gvar m)]]

/-- XOR gate clauses over literals `x`, `y`, output variable `gvar m`. -/
def xorCl (x y : Lit) (m : Nat) : Cnf :=
  [[x.not, y.not, Lit.neg (gvar m)], [x, y, Lit.neg (gvar m)],
   [x, y.not, Lit.pos (gvar m)], [x.not, y, Lit.pos (gvar m)]]

/-- `Blaster::and` (constant folding + Tseitin emission). -/
def eAnd (a b : ELit) (m : Nat) : Cnf × ELit × Nat :=
  match a, b with
  | .ec false, _ => ([], .ec false, m)
  | .ec true, x => ([], x, m)
  | .ev _, .ec false => ([], .ec false, m)
  | .ev _, .ec true => ([], a, m)
  | .ev x, .ev y => (andCl x y m, .ev (.pos (gvar m)), m + 1)

/-- `Blaster::xor`. -/
def eXor (a b : ELit) (m : Nat) : Cnf × ELit × Nat :=
  match a, b with
  | .ec false, x => ([], x, m)
  | .ec true, x => ([], x.neg, m)
  | .ev _, .ec false => ([], a, m)
  | .ev _, .ec true => ([], a.neg, m)
  | .ev x, .ev y => (xorCl x y m, .ev (.pos (gvar m)), m + 1)

/-- `Blaster::xnor` — `xor(a,b).neg`. -/
def eXnor (a b : ELit) (m : Nat) : Cnf × ELit × Nat :=
  let r := eXor a b m
  (r.1, r.2.1.neg, r.2.2)

/-! ### 3.1 Gate soundness (the two directions for `AND` and `XOR`)

  These are the exact truth conditions of the emitted clause sets: under any
  satisfying assignment the output variable carries `a ∧ b` (resp. `a ⊕ b`), and
  conversely any assignment to the inputs is *extendable* to one satisfying the
  gate with the output correct. -/

/-- Unfold a three-literal clause into a disjunction of its literals. -/
theorem csat3 (a b c : Lit) (τ : Assignment) :
    CSat [a, b, c] τ ↔ (a.eval τ = true ∨ b.eval τ = true ∨ c.eval τ = true) := by
  simp [CSat]

theorem sat_andCl (x y : Lit) (m : Nat) (τ : Assignment)
    (h : Sat (andCl x y m) τ) : τ (gvar m) = (x.eval τ && y.eval τ) := by
  simp only [andCl, Sat, CSat, or_false, and_true] at h
  obtain ⟨h1, h2, h3⟩ := h
  cases hx : x.eval τ <;> cases hy : y.eval τ <;> cases hv : τ (gvar m) <;>
    simp_all [Lit.eval_not, Lit.eval_pos, Lit.eval_neg]

theorem sat_xorCl (x y : Lit) (m : Nat) (τ : Assignment)
    (h : Sat (xorCl x y m) τ) : τ (gvar m) = (x.eval τ != y.eval τ) := by
  simp only [xorCl, Sat, CSat, or_false, and_true] at h
  obtain ⟨h1, h2, h3, h4⟩ := h
  cases hx : x.eval τ <;> cases hy : y.eval τ <;> cases hv : τ (gvar m) <;>
    simp_all [Lit.eval_not, Lit.eval_pos, Lit.eval_neg]

/-- `eAnd` soundness: any satisfying assignment makes the output carry `a ∧ b`. -/
theorem eAnd_sound (a b : ELit) (m : Nat) (τ : Assignment) (h : Sat (eAnd a b m).1 τ) :
    (eAnd a b m).2.1.val τ = (a.val τ && b.val τ) := by
  cases a with
  | ec ba => cases ba <;> (cases b <;> simp [eAnd] at h ⊢)
  | ev x =>
      cases b with
      | ec bb => cases bb <;> simp [eAnd] at h ⊢
      | ev y =>
          simp only [eAnd] at h ⊢
          change τ (gvar m) = (x.eval τ && y.eval τ)
          exact sat_andCl x y m τ h

/-- `eXor` soundness. -/
theorem eXor_sound (a b : ELit) (m : Nat) (τ : Assignment) (h : Sat (eXor a b m).1 τ) :
    (eXor a b m).2.1.val τ = (a.val τ != b.val τ) := by
  cases a with
  | ec ba => cases ba <;> (cases b <;> simp [eXor] at h ⊢)
  | ev x =>
      cases b with
      | ec bb => cases bb <;> simp [eXor] at h ⊢
      | ev y =>
          simp only [eXor] at h ⊢
          change τ (gvar m) = (x.eval τ != y.eval τ)
          exact sat_xorCl x y m τ h

theorem bne_not (x y : Bool) : (!(x != y)) = (x == y) := by
  cases x <;> cases y <;> rfl

/-- `eXnor` soundness. -/
theorem eXnor_sound (a b : ELit) (m : Nat) (τ : Assignment)
    (h : Sat (eXnor a b m).1 τ) : (eXnor a b m).2.1.val τ = (a.val τ == b.val τ) := by
  simp only [eXnor, ELit.val_neg] at h ⊢
  rw [eXor_sound a b m τ h, bne_not]

/-! ## 4. Remaining gates (`or`, `majority`) and the ripple-carry adder

  `or` and `majority` are derived exactly as in the Rust (`or = and(¬a,¬b).neg`,
  `majority a b c = or(and a b, and c (xor a b))`).  `addBits` is the ripple-carry
  loop: `s = x ⊕ y ⊕ c`, `c' = majority x y c`, least-significant bit first.
  `esub` is two's-complement `a + ¬b + 1` (carry-in `true`, right operand
  negated).  These are used only by the `add`/`sub` cases (declared boundary,
  see the receipt). -/

/-- `Blaster::or` — `and(a.neg, b.neg).neg`. -/
def eOr (a b : ELit) (m : Nat) : Cnf × ELit × Nat :=
  let r := eAnd a.neg b.neg m
  (r.1, r.2.1.neg, r.2.2)

/-- `Blaster::majority` — `or(and a b, and c (xor a b))`. -/
def eMaj (a b c : ELit) (m : Nat) : Cnf × ELit × Nat :=
  let r1 := eAnd a b m
  let r2 := eXor a b r1.2.2
  let r3 := eAnd c r2.2.1 r2.2.2
  let r4 := eOr r1.2.1 r3.2.1 r3.2.2
  (r1.1 ++ r2.1 ++ r3.1 ++ r4.1, r4.2.1, r4.2.2)

/-- `Blaster::add_bits` (ripple-carry; the carry-out is discarded by callers). -/
def addBits : List (ELit × ELit) → ELit → Nat → Cnf × List ELit × Nat
  | [], _, m => ([], [], m)
  | (x, y) :: rest, carry, m =>
      let r1 := eXor x y m
      let r2 := eXor r1.2.1 carry r1.2.2
      let r3 := eMaj x y carry r2.2.2
      let rt := addBits rest r3.2.1 r3.2.2
      (r1.1 ++ r2.1 ++ r3.1 ++ rt.1, r2.2.1 :: rt.2.1, rt.2.2)

/-- `Blaster::eq_bits` (left-to-right XNOR-and-accumulate). -/
def eqFoldAux (acc : ELit) (cl : Cnf) :
    List (ELit × ELit) → Nat → Cnf × ELit × Nat
  | [], m => (cl, acc, m)
  | (x, y) :: rest, m =>
      let r1 := eXnor x y m
      let r2 := eAnd acc r1.2.1 r1.2.2
      eqFoldAux r2.2.1 (cl ++ r1.1 ++ r2.1) rest r2.2.2

def eqFold (ps : List (ELit × ELit)) (m : Nat) : Cnf × ELit × Nat :=
  eqFoldAux (.ec true) [] ps m

/-! ## 5. `Blaster::bits` and `Blaster::bool_lit` -/

/-- `Blaster::bits`: bit literals of a bit-vector term, plus clauses and next
    gate index.  `var`/`const` are leaves; `add`/`sub` are ripple-carry. -/
def bits : Term → Nat → Cnf × List ELit × Nat
  | .var n x, m => ([], (List.range n).map (fun i => .ev (Lit.pos (vbit x i))), m)
  | .const n v, m => ([], (List.range n).map (fun i => .ec (v.testBit i)), m)
  | .add n a b, m =>
      let ra := bits a m
      let rb := bits b ra.2.2
      let r := addBits (ra.2.1.zip rb.2.1) (.ec false) rb.2.2
      (ra.1 ++ rb.1 ++ r.1, r.2.1, r.2.2)
  | .sub n a b, m =>
      let ra := bits a m
      let rb := bits b ra.2.2
      let r := addBits (ra.2.1.zip (rb.2.1.map ELit.neg)) (.ec true) rb.2.2
      (ra.1 ++ rb.1 ++ r.1, r.2.1, r.2.2)
  | _, m => ([], [], m)

/-- `Blaster::bool_lit`: the Boolean literal of a proposition. -/
def boolLit : Term → Nat → Cnf × ELit × Nat
  | .tru, m => ([], .ec true, m)
  | .fls, m => ([], .ec false, m)
  | .not t, m =>
      let r := boolLit t m
      (r.1, r.2.1.neg, r.2.2)
  | .eq n a b, m =>
      let ra := bits a m
      let rb := bits b ra.2.2
      let r := eqFold (ra.2.1.zip rb.2.1) rb.2.2
      (ra.1 ++ rb.1 ++ r.1, r.2.1, r.2.2)
  | _, m => ([], .ec false, m)

/-- `assertLit l` asserts the literal `l` (the Rust final-clause emission). -/
def assertLit : ELit → Cnf
  | .ec false => [[]]
  | .ec true => []
  | .ev l => [[l]]

/-- **`rustBlastNeg P`**: bit-blast `P` and assert `¬top` (the polarity of
    `bitblast.rs`'s `top.neg()`).  The resulting CNF is unsatisfiable iff `P` is
    valid; a satisfying assignment makes `P` *false*. -/
def rustBlastNeg (P : Term) : Cnf :=
  let r := boolLit P 0
  r.1 ++ assertLit r.2.1.neg

/-! ## 6. The leaf fragment and agreement -/

/-- The bits of the value `v` masked to width `n`, least-significant first. -/
def bitsOf (v n : Nat) : List Bool := (List.range n).map (fun i => v.testBit i)

/-- Agreement between a CNF assignment `τ` and a term valuation `ρ`: the CNF
    variable for bit `i` of word variable `x` carries the `i`-th bit of `ρ x`. -/
def agrees (τ : Assignment) (ρ : Nat → Nat) : Prop := ∀ x i, τ (vbit x i) = (ρ x).testBit i

/-- Declared fragment: `eq` operands are bit-vector *leaves* (`var`/`const`). -/
def LeafWord : Term → Prop
  | .var _ _ => True | .const _ _ => True | _ => False

def LeafBool : Term → Prop
  | .tru => True | .fls => True | .not t => LeafBool t
  | .eq _ a b => LeafWord a ∧ LeafWord b
  | _ => False

theorem testBit_mod {x n i : Nat} (h : i < n) : (x % 2 ^ n).testBit i = x.testBit i := by
  rw [Nat.testBit_mod_two_pow, decide_eq_true h, Bool.true_and]

/-! ## 7. Term-level soundness / completeness for the Boolean-connective fragment

  The propositional layer of `bool_lit` is `Bool(b) ↦ Const(b)`,
  `Not(inner) ↦ inner.neg()`; this fragment emits **no gate clauses** (every
  literal is `Const`), so `rustBlastNeg` is a constant CNF.  We prove the exact
  two directions for it.  `eq`/`add`/`sub` compose the gate layer above but are
  declared out of this theorem's scope (see the receipt): their term-level
  composition is the remaining boundary. -/

/-- The Boolean-connective fragment: `tru`, `fls`, and `not` of it. -/
def BoolOnly : Term → Prop
  | .tru => True
  | .fls => True
  | .not t => BoolOnly t
  | _ => False

/-- On the Boolean fragment, `bool_lit` folds to a constant matching `evalBool`. -/
theorem boolLit_boolOnly : ∀ (t : Term) (m : Nat) (τ : Assignment) (ρ : Nat → Nat),
    BoolOnly t → HasTy t .bool →
      ∃ b, boolLit t m = ([], .ec b, m) ∧ evalBool ρ t = some b
  | .tru, m, _, _, _, _ => ⟨true, rfl, rfl⟩
  | .fls, m, _, _, _, _ => ⟨false, rfl, rfl⟩
  | .not t, m, τ, ρ, hw, hty => by
      cases hty with
      | not hb =>
          obtain ⟨b', hbl, hev⟩ := boolLit_boolOnly t m τ ρ hw hb
          exact ⟨!b', by rw [boolLit, hbl]; rfl, by simp only [evalBool, hev]⟩
  | .eq .., _, _, _, hw, _ => absurd hw (by simp [BoolOnly])
  | .add .., _, _, _, hw, _ => absurd hw (by simp [BoolOnly])
  | .sub .., _, _, _, hw, _ => absurd hw (by simp [BoolOnly])
  | .var .., _, _, _, hw, _ => absurd hw (by simp [BoolOnly])
  | .const .., _, _, _, hw, _ => absurd hw (by simp [BoolOnly])

/-- **Soundness (Boolean fragment).**  A satisfying assignment of
    `rustBlastNeg P` (which asserts `¬P`) makes `P` false.  Equivalently,
    `Unsat (rustBlastNeg P) → P` is valid on this fragment. -/
theorem rustBlastNeg_sound_bool {t : Term} {ρ : Nat → Nat} {τ : Assignment}
    (hw : BoolOnly t) (hty : HasTy t .bool)
    (h : Sat (rustBlastNeg t) τ) : evalBool ρ t = some false := by
  obtain ⟨b, hbl, hev⟩ := boolLit_boolOnly t 0 τ ρ hw hty
  rw [hev]
  rw [rustBlastNeg, hbl] at h
  cases b with
  | false => rfl
  | true =>
      simp only [List.nil_append, ELit.neg, assertLit, Bool.not_true, Sat, CSat,
        and_true] at h

/-- **Completeness (Boolean fragment).**  If `P` is false under `ρ`, then
    `rustBlastNeg P` is satisfiable. -/
theorem rustBlastNeg_complete_bool {t : Term} {ρ : Nat → Nat}
    (hw : BoolOnly t) (hty : HasTy t .bool)
    (hf : evalBool ρ t = some false) : ∃ τ, Sat (rustBlastNeg t) τ := by
  obtain ⟨b, hbl, hev⟩ := boolLit_boolOnly t 0 (fun _ => false) ρ hw hty
  have hb : b = false := by rw [hev] at hf; exact Option.some.inj hf
  refine ⟨fun _ => false, ?_⟩
  rw [rustBlastNeg, hbl, hb]
  simp [ELit.neg, assertLit, Sat]

/-! ## 8. Negative controls (polarity / canonicality) -/

/-- `rustBlastNeg true` asserts the empty clause (there is no assignment making
    `¬true`). -/
theorem rustBlastNeg_tru : rustBlastNeg .tru = [[]] := by
  simp [rustBlastNeg, boolLit, assertLit, ELit.neg]

/-- `rustBlastNeg false` asserts nothing (`¬false` is a tautology). -/
theorem rustBlastNeg_fls : rustBlastNeg .fls = [] := by
  simp [rustBlastNeg, boolLit, assertLit, ELit.neg]

/-- The two CNFs differ in exactly the final assertion clause — so the model is
    sensitive to the polarity of the top literal, not just its shape. -/
theorem rustBlastNeg_tru_ne_fls : rustBlastNeg .tru ≠ rustBlastNeg .fls := by
  rw [rustBlastNeg_tru, rustBlastNeg_fls]
  simp

/-- `true`'s assertion is unsatisfiable (it is a valid proposition). -/
theorem rustBlastNeg_tru_unsat : ¬ ∃ τ, Sat (rustBlastNeg .tru) τ := by
  rintro ⟨τ, h⟩
  rw [rustBlastNeg_tru] at h
  simp [Sat, CSat] at h

/-- `false`'s assertion is satisfiable (it is not a valid proposition). -/
theorem rustBlastNeg_fls_sat : ∃ τ, Sat (rustBlastNeg .fls) τ :=
  ⟨fun _ => true, by rw [rustBlastNeg_fls]; exact sat_nil _⟩

end Ale01b

/-! ## 9. Self-checks -/

#check @Ale01b.vbit_inj
#check @Ale01b.gvar_inj
#check @Ale01b.vbit_ne_gvar
#check @Ale01b.eAnd_sound
#check @Ale01b.eXor_sound
#check @Ale01b.eXnor_sound
#check @Ale01b.boolLit_boolOnly
#check @Ale01b.rustBlastNeg_sound_bool
#check @Ale01b.rustBlastNeg_complete_bool
#check @Ale01b.rustBlastNeg_tru_unsat
#check @Ale01b.rustBlastNeg_fls_sat
#check @Ale01b.rustBlastNeg_tru_ne_fls

#print axioms Ale01b.eAnd_sound
#print axioms Ale01b.eXor_sound
#print axioms Ale01b.eXnor_sound
#print axioms Ale01b.vbit_inj
#print axioms Ale01b.vbit_ne_gvar
#print axioms Ale01b.rustBlastNeg_sound_bool
#print axioms Ale01b.rustBlastNeg_complete_bool
#print axioms Ale01b.rustBlastNeg_tru_unsat
#print axioms Ale01b.rustBlastNeg_fls_sat
