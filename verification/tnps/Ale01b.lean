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

  ## Status of this file (RV.4, critical-path formalisation)

  **What acceptance needs — and the direction it comes from.**  A proof checker
  is sound when "`rustBlastNeg P` is unsatisfiable" implies "`P` is valid".
  The contrapositive of that is **countermodel preservation**: for every `ρ` with
  `evalBool ρ P = some false` there is `τ` with `agrees τ ρ` and
  `Sat (rustBlastNeg P) τ`.  Proving `Sat → evalBool = false` (the "soundness"
  direction, `rustBlastNeg_sound` below) is **not** the acceptance-critical fact:
  a broken encoder emitting `[[]]` satisfies it vacuously.  This file now proves
  the pieces of the *countermodel* direction (RV.14/RV.15).

  **Representation fix (RV.1/RV.2).**  `agrees` is restricted to `i < 64` and
  carries `WidthsOK t` (all widths `1..=64`).  The production numbering
  `vbit x i = 2*(x*64+i)` is *not* globally injective — `vbit 0 64 = vbit 1 0`
  (`vbit_collision`) — so an unrestricted `∀ i` would make `agrees` unsatisfiable
  for e.g. `ρ ≡ 1`; controls `not_widthsOK_var65` (width 65 rejected) and
  `widthsOK_var64` (width 64 admitted) pin the admitted fragment.

  **Proved (this round):**
  * the extension invariant `Ext` and its lemmas (`ext_refl`, `ext_mono`,
    `ext_override`, `ext_of_chain`, `sat_ext`), the primitive-variable facts
    (`prim_vbit`, `prim_gvar`, `not_prim_gvar`, `prim_lit_ne`,
    `ELit.prim_neg`, `ELit.prim_mono`, `ELit.val_override`), two-stage
    composition (`sat_compose`), mentions transport (`mentions_append`), and the
    gate counter/mentions lemmas (`eAnd_next`…`eOr_next`, `eAnd_mentions`…);
  * **gate completeness for all five gates** — `eAnd_sat`, `eXor_sat`,
    `eXnor_sat`, `eOr_sat`, `eMaj_sat` (each: some `τ'` with `Ext m τ' τ`,
    `Sat` of the clauses, and the output literal primitive at the finish counter),
    plus the clause iff directions `andCl_sat_iff`/`xorCl_sat_iff`;
  * **fold completeness** — `addBits_sat` (ripple-carry), `eqFoldAux_sat` /
    `eqFold_sat` (equality chain); **word-level** `bits_sat` and `boolLit_sat`
    (for all constructors, incl. `add`/`sub`/`eq`);
  * **countermodel preservation and acceptance**:
    `rustBlastNeg_complete : HasTy t .bool → WidthsOK t →
      evalBool ρ t = some false → ∃ τ, agrees τ ρ ∧ Sat (rustBlastNeg t) τ`
    and `rustBlastNeg_valid : HasTy t .bool → WidthsOK t →
      (¬ ∃ τ, Sat (rustBlastNeg t) τ) → Valid t` (with `Valid t := ∀ ρ, evalBool ρ t = some true`);
  * soundness (`rustBlastNeg_sound`) and Boolean-fragment completeness
    (`rustBlastNeg_complete_bool`), unchanged from the prior round.

  **Boundary.**  Everything is stated for the admitted fragment `WidthsOK`
  (`1 ≤ width ≤ 64`) under `HasTy`, with `agrees` restricted to `i < 64`.  This is
  a statement about the *model* `rustBlastNeg`; it does **not** prove the Rust
  binary emits these clauses (ALE.09) and makes no byte-level claim.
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

/-- `Blaster::add_bits` (ripple-carry).  Returns the clause set, the sum-bit
    literals, the **carry-out** literal, and the next gate index (Rust returns
    `(sum, carry_out)`; we keep all four). -/
def addBits : List (ELit × ELit) → ELit → Nat → Cnf × List ELit × ELit × Nat
  | [], carry, m => ([], [], carry, m)
  | (x, y) :: rest, carry, m =>
      let r1 := eXor x y m
      let r2 := eXor r1.2.1 carry r1.2.2
      let r3 := eMaj x y carry r2.2.2
      let rt := addBits rest r3.2.1 r3.2.2
      (r1.1 ++ r2.1 ++ r3.1 ++ rt.1, r2.2.1 :: rt.2.1, rt.2.2.1, rt.2.2.2)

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
      (ra.1 ++ rb.1 ++ r.1, r.2.1, r.2.2.2)
  | .sub n a b, m =>
      let ra := bits a m
      let rb := bits b ra.2.2
      let r := addBits (ra.2.1.zip (rb.2.1.map ELit.neg)) (.ec true) rb.2.2
      (ra.1 ++ rb.1 ++ r.1, r.2.1, r.2.2.2)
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
    variable for bit `i < 64` of word variable `x` carries the `i`-th bit of `ρ x`.

    **The `i < 64` restriction is essential** (RV.13): the numbering
    `vbit x i = 2*(x*64 + i)` is *not* globally injective — `vbit 0 64 = vbit 1 0`
    (see `vbit_collision`).  An unrestricted `∀ i` would demand
    `τ 128 = (ρ 0).testBit 64` and `τ 128 = (ρ 1).testBit 0`, contradictory for
    e.g. `ρ ≡ 1`; the hypothesis could never hold.  Restricting to `i < 64` (the
    width bound the Rust checker enforces) makes `agrees` satisfiable, and the
    accompanying `WidthsOK` records that every width is in `1..=64`. -/
def agrees (τ : Assignment) (ρ : Nat → Nat) : Prop :=
  ∀ x i, i < 64 → τ (vbit x i) = (ρ x).testBit i

/-- The widths occurring in a term are all in `1..=64`, matching `logic.rs`'s
    accepted input (`G1.HasTy` alone does not enforce this).  This is the
    ``admitted fragment'' for the theorems that read `agrees`. -/
def WidthsOK : Term → Prop
  | .tru => True
  | .fls => True
  | .not t => WidthsOK t
  | .eq n a b => 1 ≤ n ∧ n ≤ 64 ∧ WidthsOK a ∧ WidthsOK b
  | .add n a b => 1 ≤ n ∧ n ≤ 64 ∧ WidthsOK a ∧ WidthsOK b
  | .sub n a b => 1 ≤ n ∧ n ≤ 64 ∧ WidthsOK a ∧ WidthsOK b
  | .var n _ => 1 ≤ n ∧ n ≤ 64
  | .const n _ => 1 ≤ n ∧ n ≤ 64

/-- Control: the production numbering `2*(x*64+i)` **collides** at `i = 64`.
    This is exactly why `agrees` must be restricted to `i < 64`. -/
theorem vbit_collision : vbit 0 64 = vbit 1 0 := rfl

/-- Control: a width-65 term is *outside* the admitted fragment. -/
theorem not_widthsOK_var65 : ¬ WidthsOK (.var 65 0) := by
  simp [WidthsOK]

/-- Control: a width-64 term is inside the admitted fragment. -/
theorem widthsOK_var64 : WidthsOK (.var 64 0) := by
  simp [WidthsOK]

/-- Declared fragment: `eq` operands are bit-vector *leaves* (`var`/`const`). -/
def LeafWord : Term → Prop
  | .var _ _ => True | .const _ _ => True | _ => False

def LeafBool : Term → Prop
  | .tru => True | .fls => True | .not t => LeafBool t
  | .eq _ a b => LeafWord a ∧ LeafWord b
  | _ => False

theorem testBit_mod {x n i : Nat} (h : i < n) : (x % 2 ^ n).testBit i = x.testBit i := by
  rw [Nat.testBit_mod_two_pow, decide_eq_true h, Bool.true_and]

/-- **Item 1a — `bitsOf` determines the masked value.**  If the `n` low bits of
    `va` and `vb` agree, their `2^n`-residues are equal. -/
theorem bitsOf_determine {va vb n : Nat} (h : bitsOf va n = bitsOf vb n) :
    va % 2 ^ n = vb % 2 ^ n := by
  apply Nat.eq_of_testBit_eq
  intro i
  by_cases hi : i < n
  · rw [testBit_mod hi, testBit_mod hi]
    exact List.map_inj_left.mp h i (List.mem_range.mpr hi)
  · have hle : n ≤ i := Nat.le_of_not_lt hi
    have hlt : va % 2 ^ n < 2 ^ i :=
      Nat.lt_of_lt_of_le (Nat.mod_lt _ (Nat.two_pow_pos n))
        (Nat.pow_le_pow_right (by decide : 0 < 2) hle)
    have hlt' : vb % 2 ^ n < 2 ^ i :=
      Nat.lt_of_lt_of_le (Nat.mod_lt _ (Nat.two_pow_pos n))
        (Nat.pow_le_pow_right (by decide : 0 < 2) hle)
    rw [Nat.testBit_lt_two_pow hlt, Nat.testBit_lt_two_pow hlt']

/-- **Item 1b — the converse.**  Equal `2^n`-residues have equal low bits. -/
theorem bitsOf_congr {va vb n : Nat} (h : va % 2 ^ n = vb % 2 ^ n) :
    bitsOf va n = bitsOf vb n := by
  unfold bitsOf
  apply List.map_congr_left
  intro i hi
  have hi' : i < n := List.mem_range.mp hi
  calc va.testBit i = (va % 2 ^ n).testBit i := (testBit_mod hi').symm
    _ = (vb % 2 ^ n).testBit i := by rw [h]
    _ = vb.testBit i := testBit_mod hi'

/-! ## 6b. The remaining gate semantics (`or`, `majority`) and `assert` -/

/-- `majority` of three Booleans (the full-adder carry). -/
def maj3 (a b c : Bool) : Bool := (a && b) || (a && c) || (b && c)

/-- `eOr` soundness. -/
theorem eOr_sound (a b : ELit) (m : Nat) (τ : Assignment) (h : Sat (eOr a b m).1 τ) :
    (eOr a b m).2.1.val τ = (a.val τ || b.val τ) := by
  simp only [eOr] at h ⊢
  simp only [ELit.val_neg]
  rw [eAnd_sound a.neg b.neg m τ h]
  simp only [ELit.val_neg]
  cases a.val τ <;> cases b.val τ <;> rfl

/-- `eMaj` soundness: the output carries the majority of the three inputs. -/
theorem eMaj_sound (a b c : ELit) (m : Nat) (τ : Assignment) (h : Sat (eMaj a b c m).1 τ) :
    (eMaj a b c m).2.1.val τ = maj3 (a.val τ) (b.val τ) (c.val τ) := by
  simp only [eMaj] at h ⊢
  rw [sat_append, sat_append, sat_append] at h
  obtain ⟨⟨⟨h1, h2⟩, h3⟩, h4⟩ := h
  rw [eOr_sound _ _ _ _ h4, eAnd_sound _ _ _ _ h3, eXor_sound _ _ _ _ h2,
    eAnd_sound _ _ _ _ h1]
  cases a.val τ <;> cases b.val τ <;> cases c.val τ <;> rfl

/-- The final-clause assertion forces the asserted literal true. -/
theorem assertLit_sat (l : ELit) (τ : Assignment) (h : Sat (assertLit l) τ) : l.val τ = true := by
  cases l with
  | ec b =>
      cases b with
      | true => rfl
      | false => simp [assertLit, Sat, CSat] at h
  | ev v =>
      simp only [assertLit, Sat, CSat, or_false, and_true] at h
      simpa [ELit.val_ev] using h

/-! ## 6c. Bit-list value `bval` and the full-adder identity -/

/-- A Boolean as a `Nat` bit (`0`/`1`). -/
def bit (b : Bool) : Nat := if b then 1 else 0

@[simp] theorem bit_true : bit true = 1 := rfl
@[simp] theorem bit_false : bit false = 0 := rfl

/-- Interpret a little-endian Boolean list as a `Nat` (`Σ bᵢ·2ⁱ`). -/
def bval : List Bool → Nat
  | [] => 0
  | b :: bs => bit b + 2 * bval bs

/-- The full-adder identity: sum-bit `s = (x⊕y)⊕c` and carry `maj3 x y c` satisfy
    `s + 2·carry = x + y + c` in `Nat`. -/
theorem fullAdder_id (x y c : Bool) :
    bit ((x != y) != c) + 2 * bit (maj3 x y c) = bit x + bit y + bit c := by
  cases x <;> cases y <;> cases c <;> rfl

/-- **Item 3 — the ripple-carry invariant.**  Under any satisfying assignment the
    `addBits` sum and carry-out satisfy
    `Σ sumᵢ·2ⁱ + carry-out·2ᵏ = (Σ aᵢ·2ⁱ) + (Σ bᵢ·2ⁱ) + carry-in` (with `k = ps.length`). -/
theorem addBits_sound : ∀ (ps : List (ELit × ELit)) (carry : ELit) (m : Nat) (τ : Assignment),
    Sat (addBits ps carry m).1 τ →
    bval ((addBits ps carry m).2.1.map (fun l => l.val τ))
      + bit ((addBits ps carry m).2.2.1.val τ) * 2 ^ ps.length
      = bval (ps.map (fun p => p.1.val τ)) + bval (ps.map (fun p => p.2.val τ))
        + bit (carry.val τ)
  | [], carry, m, τ, _ => by simp [addBits, bval]
  | (x, y) :: rest, carry, m, τ, h => by
      simp only [addBits] at h ⊢
      rw [sat_append, sat_append, sat_append] at h
      obtain ⟨⟨⟨h1, h2⟩, h3⟩, h4⟩ := h
      have hxy : (eXor x y m).2.1.val τ = (x.val τ != y.val τ) := eXor_sound x y m τ h1
      have hsc : (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.1.val τ
          = ((eXor x y m).2.1.val τ != carry.val τ) :=
        eXor_sound (eXor x y m).2.1 carry (eXor x y m).2.2 τ h2
      have hmc : (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.1.val τ
          = maj3 (x.val τ) (y.val τ) (carry.val τ) :=
        eMaj_sound x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2 τ h3
      have hih := addBits_sound rest
        (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.1
        (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.2 τ h4
      have hfa := fullAdder_id (x.val τ) (y.val τ) (carry.val τ)
      simp only [bval, List.map_cons, List.length_cons, hsc, hxy, hmc] at hih ⊢
      have hpow : 2 ^ (rest.length + 1) = 2 * 2 ^ rest.length := by
        rw [Nat.pow_succ, Nat.mul_comm]
      rw [hpow]
      cases hcov : (addBits rest
          (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.1
          (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.2).2.2.1.val τ <;>
        simp only [hcov, bit_true, bit_false, Nat.one_mul, Nat.zero_mul] at hih ⊢ <;> omega

/-! ## 6d. `bval`/`bitsOf` reconstruction (connects the ripple to word values) -/

theorem bit_lt_two (b : Bool) : bit b < 2 := by cases b <;> simp [bit]

theorem bit_testBit_zero (v : Nat) : bit (v.testBit 0) = v % 2 := by
  rw [Nat.testBit_zero]
  rcases Nat.mod_two_eq_zero_or_one v with h | h <;> (rw [h]; rfl)

theorem bitsOf_succ (v n : Nat) : bitsOf v (n + 1) = v.testBit 0 :: bitsOf (v / 2) n := by
  unfold bitsOf
  rw [List.range_succ_eq_map, List.map_cons, List.map_map]
  congr 1
  apply List.map_congr_left
  intro i _
  simp only [Function.comp_apply, Nat.testBit_succ]

/-- `bval` of the low `n` bits of `v` recovers `v % 2^n`. -/
theorem bval_bitsOf (v n : Nat) : bval (bitsOf v n) = v % 2 ^ n := by
  induction n generalizing v with
  | zero => simp [bitsOf, bval, Nat.mod_one]
  | succ n ih =>
      rw [bitsOf_succ, bval, ih (v / 2), bit_testBit_zero]
      rw [show 2 ^ (n + 1) = 2 * 2 ^ n from by rw [Nat.pow_succ, Nat.mul_comm], ← Nat.mod_mul]

/-- A little-endian bit list is exactly the low bits of the number it encodes. -/
theorem bits_eq_of_bval : ∀ (l : List Bool) (v : Nat), bval l = v → l = bitsOf v l.length
  | [], v, h => by simp [bval] at h; subst h; simp [bitsOf]
  | a :: as, v, h => by
      simp only [bval] at h
      have hbit : bit a = v % 2 := by
        have h2 : (bit a + 2 * bval as) % 2 = bit a := by
          rw [Nat.mul_comm 2 (bval as), Nat.add_mul_mod_self_right,
            Nat.mod_eq_of_lt (bit_lt_two a)]
        rw [h] at h2; exact h2.symm
      have ha : a = v.testBit 0 := by
        rw [Nat.testBit_zero]
        cases a with
        | false =>
            have hv0 : v % 2 = 0 := by rw [← hbit]; rfl
            rw [hv0]; rfl
        | true =>
            have hv1 : v % 2 = 1 := by rw [← hbit]; rfl
            rw [hv1]; rfl
      have hb : bval as = v / 2 := by
        have h' : v % 2 + 2 * bval as = v := by rw [← hbit]; exact h
        have hv : v = v % 2 + 2 * (v / 2) := (Nat.mod_add_div v 2).symm
        omega
      have key : as = bitsOf (v / 2) as.length := bits_eq_of_bval as (v / 2) hb
      rw [ha]
      show v.testBit 0 :: as = bitsOf v (as.length + 1)
      rw [bitsOf_succ]
      exact congrArg (List.cons (v.testBit 0)) key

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

/-! ## 6e. The equality chain (`eq_bits`) and its soundness

  `eqFold` XORs corresponding bits, XNORs each pair, and ANDs the results into an
  accumulator.  Under a satisfying assignment the accumulated output carries
  `acc ∧ (every pair equal)`; the base accumulator is `true`, so the final output
  is `true` exactly when all pairs agree. -/

theorem and_eq_true_iff (a b : Bool) : ((a && b) = true) ↔ (a = true ∧ b = true) := by
  cases a <;> cases b <;> simp

/-- Conjunction of the pairwise XNOR values over the literal pairs, in the
    right-fold order the `eqFold` accumulator realises. -/
def conjEq : List (ELit × ELit) → Assignment → Bool
  | [], _ => true
  | p :: ps, τ => ((p.1.val τ == p.2.val τ) && conjEq ps τ)

/-- The accumulator `cl` is a prefix of the clause list `eqFoldAux` produces, so
    any assignment satisfying the latter satisfies `cl`. -/
theorem eqFoldAux_prefix : ∀ (acc : ELit) (cl : Cnf) (ps : List (ELit × ELit))
    (m : Nat) (τ : Assignment), Sat (eqFoldAux acc cl ps m).1 τ → Sat cl τ
  | acc, cl, [], m, τ, h => by simpa [eqFoldAux] using h
  | acc, cl, (x, y) :: rest, m, τ, h => by
      simp only [eqFoldAux] at h
      have h2 := eqFoldAux_prefix _ _ rest _ τ h
      rw [sat_append, sat_append] at h2
      exact h2.1.1

/-- **Item 2a — `eqFoldAux` soundness.**  A satisfying assignment makes the
    accumulated output carry `acc ∧ (every pair equal)`. -/
theorem eqFoldAux_sound : ∀ (acc : ELit) (cl : Cnf) (ps : List (ELit × ELit))
    (m : Nat) (τ : Assignment), Sat (eqFoldAux acc cl ps m).1 τ →
    (eqFoldAux acc cl ps m).2.1.val τ = (acc.val τ && conjEq ps τ)
  | acc, cl, [], m, τ, _ => by
      simp [eqFoldAux, conjEq]
  | acc, cl, (x, y) :: rest, m, τ, h => by
      simp only [eqFoldAux] at h ⊢
      have hIH := eqFoldAux_sound (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.1
        (cl ++ (eXnor x y m).1 ++ (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).1) rest
        (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.2 τ h
      rw [hIH]
      have hpre := eqFoldAux_prefix (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.1
        (cl ++ (eXnor x y m).1 ++ (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).1) rest
        (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.2 τ h
      rw [sat_append, sat_append] at hpre
      obtain ⟨⟨_, h1⟩, h2⟩ := hpre
      rw [eAnd_sound acc (eXnor x y m).2.1 (eXnor x y m).2.2 τ h2,
          eXnor_sound x y m τ h1]
      simp only [conjEq, Bool.and_assoc]

/-- **Item 2b — `eqFold` soundness.** -/
theorem eqFold_sound (ps : List (ELit × ELit)) (m : Nat) (τ : Assignment)
    (h : Sat (eqFold ps m).1 τ) : (eqFold ps m).2.1.val τ = conjEq ps τ := by
  have h' := eqFoldAux_sound (.ec true) [] ps m τ h
  show (eqFoldAux (.ec true) [] ps m).2.1.val τ = conjEq ps τ
  rw [h']
  simp

/-- If the conjunction of pairwise XNORs is `true`, every pair agrees. -/
theorem pairEq_of_conjEq : ∀ (ps : List (ELit × ELit)) (τ : Assignment),
    conjEq ps τ = true → ∀ p, p ∈ ps → p.1.val τ = p.2.val τ
  | [], _, _, p, hp => by simp at hp
  | q :: rest, τ, h, p, hp => by
      simp only [conjEq] at h
      obtain ⟨hq, hrest⟩ := (and_eq_true_iff (q.1.val τ == q.2.val τ) (conjEq rest τ)).mp h
      rcases List.mem_cons.mp hp with rfl | hp'
      · exact beq_iff_eq.mp hq
      · exact pairEq_of_conjEq rest τ hrest p hp'

/-- A `true` conjunction forces the two bit-lists equal, hence equal values. -/
theorem conjEq_bval {ps : List (ELit × ELit)} {τ : Assignment} (h : conjEq ps τ = true) :
    bval (ps.map (fun p => p.1.val τ)) = bval (ps.map (fun p => p.2.val τ)) := by
  have hpair := pairEq_of_conjEq ps τ h
  rw [show ps.map (fun p => p.1.val τ) = ps.map (fun p => p.2.val τ) from
    List.map_congr_left (fun p hp => hpair p hp)]

/-! ## 6f. `bval` bookkeeping: bounds, complement, and zip projection -/

theorem bit_not (b : Bool) : bit (!b) = 1 - bit b := by cases b <;> rfl

/-- A little-endian bit list never exceeds its width. -/
theorem bval_lt : ∀ (l : List Bool), bval l < 2 ^ l.length
  | [] => by simp [bval]
  | b :: bs => by
      have ih := bval_lt bs
      have hb : bit b ≤ 1 := by cases b <;> simp [bit]
      have hp : 0 < 2 ^ bs.length := Nat.two_pow_pos _
      rw [bval, List.length_cons, Nat.pow_succ, Nat.mul_comm (2 ^ bs.length) 2]
      omega

/-- Complementing every bit gives the `n`-bit complement of the value. -/
theorem bval_neg : ∀ (l : List Bool), bval (l.map (fun b => !b)) = 2 ^ l.length - 1 - bval l
  | [] => by simp [bval]
  | b :: bs => by
      have ih := bval_neg bs
      have hlt := bval_lt bs
      have hb : bit b ≤ 1 := by cases b <;> simp [bit]
      have hp : 0 < 2 ^ bs.length := Nat.two_pow_pos _
      simp only [List.map_cons, bval, ih, bit_not, List.length_cons]
      rw [Nat.pow_succ, Nat.mul_comm (2 ^ bs.length) 2]
      omega

/-- First projection of a zip, when both sides have equal length. -/
theorem bval_zip_fst : ∀ (la lb : List ELit) (τ : Assignment), la.length = lb.length →
    bval ((la.zip lb).map (fun p => p.1.val τ)) = bval (la.map (fun l => l.val τ))
  | [], [], _, _ => rfl
  | [], _ :: _, _, h => by simp at h
  | _ :: _, [], _, h => by simp at h
  | a :: as, b :: bs, τ, h => by
      have ih := bval_zip_fst as bs τ (by simpa using h)
      simp only [List.zip_cons_cons, List.map_cons, bval]
      rw [ih]

/-- Second projection of a zip, when both sides have equal length. -/
theorem bval_zip_snd : ∀ (la lb : List ELit) (τ : Assignment), la.length = lb.length →
    bval ((la.zip lb).map (fun p => p.2.val τ)) = bval (lb.map (fun l => l.val τ))
  | [], [], _, _ => rfl
  | [], _ :: _, _, h => by simp at h
  | _ :: _, [], _, h => by simp at h
  | a :: as, b :: bs, τ, h => by
      have ih := bval_zip_snd as bs τ (by simpa using h)
      simp only [List.zip_cons_cons, List.map_cons, bval]
      rw [ih]

/-- The sum-bit list of `addBits` has the same length as its input pair list. -/
theorem addBits_len (ps : List (ELit × ELit)) (c : ELit) (m : Nat) :
    (addBits ps c m).2.1.length = ps.length := by
  induction ps generalizing c m with
  | nil => rfl
  | cons p rest ih =>
      simp only [addBits, List.length_cons, ih]

/-- The bit list produced by `bits` has exactly the width `n`. -/
theorem bits_length (t : Term) :
    ∀ (n m : Nat), HasTy t (.bitvec n) → (bits t m).2.1.length = n := by
  induction t with
  | var w x => intro n m hty; cases hty; simp [bits]
  | const w v => intro n m hty; cases hty; simp [bits]
  | add w a b iha ihb =>
      intro n m hty
      cases hty with
      | add ha hb =>
          simp only [bits]
          rw [addBits_len, List.length_zip, iha w m ha, ihb w (bits a m).2.2 hb]
          simp
  | sub w a b iha ihb =>
      intro n m hty
      cases hty with
      | sub ha hb =>
          simp only [bits]
          rw [addBits_len, List.length_zip, List.length_map,
            iha w m ha, ihb w (bits a m).2.2 hb]
          simp
  | tru => intro n m hty; cases hty
  | fls => intro n m hty; cases hty
  | not u ihu => intro n m hty; cases hty
  | eq w a b iha ihb => intro n m hty; cases hty

/-! ## 6g. Word-level soundness of `bits`

  Under an assignment that agrees with `ρ` on the word variables, the bit literals
  produced by `bits` evaluate to the bits of the term's two's-complement value.
  `var`/`const` are leaf reads, `add` is the ripple carry, `sub` is `a + ¬b + 1`. -/

/-- **Item 5a — `bits` soundness.** -/
theorem bits_val (t : Term) :
    ∀ (n m : Nat) (τ : Assignment) (ρ : Nat → Nat) (v : Nat),
      WidthsOK t → HasTy t (.bitvec n) → agrees τ ρ → evalWord ρ t = some v →
      Sat (bits t m).1 τ → bval ((bits t m).2.1.map (fun l => l.val τ)) = v := by
  induction t with
  | var w x =>
      intro n m τ ρ v hw hty hag hev hsat
      cases hty
      simp only [WidthsOK] at hw
      obtain ⟨_, hw64⟩ := hw
      simp only [evalWord, Option.some.injEq] at hev
      rw [← hev]
      simp only [bits]
      rw [List.map_map]
      have key : (List.range w).map ((fun l => l.val τ) ∘ (fun i => ELit.ev (Lit.pos (vbit x i))))
          = bitsOf (ρ x) w := by
        unfold bitsOf
        apply List.map_congr_left
        intro i hi
        have hiw : i < w := List.mem_range.mp hi
        simp only [Function.comp_apply, ELit.val_ev, Lit.eval_pos]
        exact hag x i (by omega)
      rw [key]
      exact bval_bitsOf (ρ x) w
  | const w c =>
      intro n m τ ρ v hw hty hag hev hsat
      cases hty
      simp only [evalWord, Option.some.injEq] at hev
      rw [← hev]
      simp only [bits]
      rw [List.map_map]
      have key : (List.range w).map ((fun l => l.val τ) ∘ (fun i => ELit.ec (c.testBit i)))
          = bitsOf c w := by
        unfold bitsOf
        apply List.map_congr_left
        intro i _
        simp only [Function.comp_apply, ELit.val_ec]
      rw [key]
      exact bval_bitsOf c w
  | add w a b iha ihb =>
      intro n m τ ρ v hw hty hag hev hsat
      cases hty with
      | add ha hb =>
          simp only [WidthsOK] at hw
          obtain ⟨_, _, hwa, hwb⟩ := hw
          obtain ⟨va, hva⟩ := evalWord_some (ρ := ρ) a ha
          obtain ⟨vb, hvb⟩ := evalWord_some (ρ := ρ) b hb
          rw [evalWord, hva, hvb] at hev
          simp only [Option.some.injEq] at hev
          rw [← hev]
          simp only [bits] at hsat ⊢
          rw [sat_append, sat_append] at hsat
          obtain ⟨⟨hsa, hsb⟩, hsr⟩ := hsat
          have ha_val := iha w m τ ρ va hwa ha hag hva hsa
          have hb_val := ihb w (bits a m).2.2 τ ρ vb hwb hb hag hvb hsb
          have hla : (bits a m).2.1.length = w := bits_length a w m ha
          have hlb : (bits b (bits a m).2.2).2.1.length = w :=
            bits_length b w (bits a m).2.2 hb
          have hsum := addBits_sound ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
            (.ec false) (bits b (bits a m).2.2).2.2 τ hsr
          have hlz : ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1).length = w := by
            rw [List.length_zip, hla, hlb]; simp
          have hzip : (bits a m).2.1.length = (bits b (bits a m).2.2).2.1.length := by
            rw [hla, hlb]
          rw [bval_zip_fst _ _ τ hzip, bval_zip_snd _ _ τ hzip, ha_val, hb_val] at hsum
          obtain ⟨co, hco⟩ : ∃ co, (addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
            (.ec false) (bits b (bits a m).2.2).2.2).2.2.1.val τ = co := ⟨_, rfl⟩
          simp only [ELit.val_ec, bit_false, Nat.add_zero] at hsum
          -- hsum : bval sum + bit co * 2^ps.length = va + vb
          have hsum' : bval ((addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
              (.ec false) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ))
              + bit co * 2 ^ w = va + vb := by
            rw [hco] at hsum
            rw [hlz] at hsum
            simpa using hsum
          have hlen : ((addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
              (.ec false) (bits b (bits a m).2.2).2.2).2.1).length = w := by
            rw [addBits_len, List.length_zip, hla, hlb]; simp
          have hlt : bval ((addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
              (.ec false) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ)) < 2 ^ w := by
            have hh := bval_lt ((addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
              (.ec false) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ))
            rw [List.length_map, hlen] at hh
            exact hh
          calc bval ((addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
                (.ec false) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ))
              = bval ((addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
                (.ec false) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ)) % 2 ^ w :=
                  (Nat.mod_eq_of_lt hlt).symm
            _ = (bval ((addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1)
                (.ec false) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ))
                + bit co * 2 ^ w) % 2 ^ w := by rw [Nat.add_mul_mod_self_right]
            _ = (va + vb) % 2 ^ w := by rw [hsum']
  | sub w a b iha ihb =>
      intro n m τ ρ v hw hty hag hev hsat
      cases hty with
      | sub ha hb =>
          simp only [WidthsOK] at hw
          obtain ⟨_, _, hwa, hwb⟩ := hw
          obtain ⟨va, hva⟩ := evalWord_some (ρ := ρ) a ha
          obtain ⟨vb, hvb⟩ := evalWord_some (ρ := ρ) b hb
          rw [evalWord, hva, hvb] at hev
          simp only [Option.some.injEq] at hev
          rw [← hev]
          simp only [bits] at hsat ⊢
          rw [sat_append, sat_append] at hsat
          obtain ⟨⟨hsa, hsb⟩, hsr⟩ := hsat
          have ha_val := iha w m τ ρ va hwa ha hag hva hsa
          have hb_val := ihb w (bits a m).2.2 τ ρ vb hwb hb hag hvb hsb
          have hla : (bits a m).2.1.length = w := bits_length a w m ha
          have hlb : (bits b (bits a m).2.2).2.1.length = w :=
            bits_length b w (bits a m).2.2 hb
          have hlbn : ((bits b (bits a m).2.2).2.1.map ELit.neg).length = w := by
            rw [List.length_map, hlb]
          have hsum := addBits_sound ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
            (.ec true) (bits b (bits a m).2.2).2.2 τ hsr
          have hlz : ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg)).length = w := by
            rw [List.length_zip, hla, hlbn]; simp
          have hzip : (bits a m).2.1.length =
              ((bits b (bits a m).2.2).2.1.map ELit.neg).length := by rw [hla, hlbn]
          have hneg : bval (((bits b (bits a m).2.2).2.1.map (fun l => l.val τ)).map (fun b => !b))
              = 2 ^ w - 1 - vb := by
            rw [bval_neg, List.length_map, hlb, hb_val]
          have hmap : ((bits b (bits a m).2.2).2.1.map ELit.neg).map (fun l => l.val τ)
              = ((bits b (bits a m).2.2).2.1.map (fun l => l.val τ)).map (fun b => !b) := by
            rw [List.map_map, List.map_map]
            apply List.map_congr_left
            intro x _
            simp only [Function.comp_apply, ELit.val_neg]
          rw [bval_zip_fst _ _ τ hzip, bval_zip_snd _ _ τ hzip, ha_val, hmap, hneg,
            ELit.val_ec, bit_true] at hsum
          obtain ⟨co, hco⟩ : ∃ co, (addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
            (.ec true) (bits b (bits a m).2.2).2.2).2.2.1.val τ = co := ⟨_, rfl⟩
          have hvblt : vb < 2 ^ w := evalWord_lt (ρ := ρ) b hb vb hvb
          have hsum' : bval ((addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
              (.ec true) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ))
              + bit co * 2 ^ w = va + 2 ^ w - vb := by
            rw [hco] at hsum
            rw [hlz] at hsum
            omega
          have hlen : ((addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
              (.ec true) (bits b (bits a m).2.2).2.2).2.1).length = w := by
            rw [addBits_len, List.length_zip, hla, hlbn]; simp
          have hlt : bval ((addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
              (.ec true) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ)) < 2 ^ w := by
            have hh := bval_lt ((addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
              (.ec true) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ))
            rw [List.length_map, hlen] at hh
            exact hh
          calc bval ((addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
                (.ec true) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ))
              = bval ((addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
                (.ec true) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ)) % 2 ^ w :=
                  (Nat.mod_eq_of_lt hlt).symm
            _ = (bval ((addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg))
                (.ec true) (bits b (bits a m).2.2).2.2).2.1.map (fun l => l.val τ))
                + bit co * 2 ^ w) % 2 ^ w := by rw [Nat.add_mul_mod_self_right]
            _ = (va + 2 ^ w - vb) % 2 ^ w := by rw [hsum']
  | tru => intro n m τ ρ v hw hty; cases hty
  | fls => intro n m τ ρ v hw hty; cases hty
  | not u ihu => intro n m τ ρ v hw hty; cases hty
  | eq w a b iha ihb => intro n m τ ρ v hw hty; cases hty

/-! ## 6h. Equality helpers and term-level soundness

  `eq` compares two bit lists: the XNOR-AND chain is `true` exactly when the two
  lists have the same `2^n`-value. The helper lemmas below turn the `zip` pair
  equality into a statement about `bval`, which `bits_val` then evaluates. -/

/-- Two equal-length bit lists with equal `bval` are equal. -/
theorem bits_eq {l1 l2 : List Bool} (hlen : l1.length = l2.length)
    (h : bval l1 = bval l2) : l1 = l2 := by
  have h1 := bits_eq_of_bval l1 (bval l1) rfl
  have h2 := bits_eq_of_bval l2 (bval l2) rfl
  rw [h, hlen] at h1
  exact h1.trans h2.symm

/-- All zip pairs agree when the two value lists agree. -/
theorem zip_pairs_eq : ∀ (la lb : List ELit) (τ : Assignment),
    la.length = lb.length →
    la.map (fun l => l.val τ) = lb.map (fun l => l.val τ) →
    ∀ p ∈ la.zip lb, p.1.val τ = p.2.val τ
  | [], [], _, _, _, p, hp => by simp at hp
  | [], _ :: _, _, h, _, p, hp => by simp at h
  | _ :: _, [], _, h, _, p, hp => by simp at h
  | a :: as, b :: bs, τ, hlen, hmap, p, hp => by
      simp only [List.zip_cons_cons, List.map_cons] at hp hmap
      injection hmap with h1 h2
      rcases List.mem_cons.mp hp with rfl | hp'
      · exact h1
      · exact zip_pairs_eq as bs τ (by simpa using hlen) h2 p hp'

/-- If every pair agrees, the conjunction is `true`. -/
theorem conjEq_eq_true {ps : List (ELit × ELit)} {τ : Assignment}
    (h : ∀ p ∈ ps, p.1.val τ = p.2.val τ) : conjEq ps τ = true := by
  induction ps with
  | nil => rfl
  | cons q qs ih =>
      have hq : ((q.1.val τ == q.2.val τ) && conjEq qs τ) = true := by
        rw [and_eq_true_iff]
        refine ⟨?_, ih (fun p hp => h p (List.mem_cons.mpr (Or.inr hp)))⟩
        exact beq_iff_eq.mpr (h q (List.mem_cons.mpr (Or.inl rfl)))
      exact hq

/-- The `eq` chain is `true` exactly when the two bit lists have equal value. -/
theorem conjEq_zip_iff {la lb : List ELit} {τ : Assignment} (hlen : la.length = lb.length) :
    conjEq (la.zip lb) τ = true ↔
      bval (la.map (fun l => l.val τ)) = bval (lb.map (fun l => l.val τ)) := by
  constructor
  · intro h
    have h1 := conjEq_bval h
    rw [bval_zip_fst _ _ τ hlen, bval_zip_snd _ _ τ hlen] at h1
    exact h1
  · intro hb
    apply conjEq_eq_true
    have hlen' : (la.map (fun l => l.val τ)).length = (lb.map (fun l => l.val τ)).length := by
      rw [List.length_map, List.length_map, hlen]
    have hmap : la.map (fun l => l.val τ) = lb.map (fun l => l.val τ) := bits_eq hlen' hb
    exact zip_pairs_eq la lb τ hlen hmap

/-- A well-typed Boolean term evaluates to some `Bool`. -/
theorem evalBool_some (t : Term) :
    ∀ {ρ : Nat → Nat}, HasTy t .bool → ∃ b, evalBool ρ t = some b := by
  induction t with
  | tru => intro ρ _; exact ⟨true, rfl⟩
  | fls => intro ρ _; exact ⟨false, rfl⟩
  | not u ihu =>
      intro ρ hty
      cases hty with
      | not hb =>
          obtain ⟨bu, hbu⟩ := ihu (ρ := ρ) hb
          exact ⟨!bu, by simp only [evalBool, hbu]⟩
  | eq w a b iha ihb =>
      intro ρ hty
      cases hty with
      | eq ha hb =>
          obtain ⟨va, hva⟩ := evalWord_some (ρ := ρ) a ha
          obtain ⟨vb, hvb⟩ := evalWord_some (ρ := ρ) b hb
          exact ⟨decide (va = vb), by simp only [evalBool, hva, hvb]⟩
  | add _ _ _ _ _ => intro ρ hty; cases hty
  | sub _ _ _ _ _ => intro ρ hty; cases hty
  | var _ _ => intro ρ hty; cases hty
  | const _ _ => intro ρ hty; cases hty

/-- **Item 5b — `bool_lit` soundness.**  On every Boolean term the literal
    `bool_lit` produces carries the term's truth value. -/
theorem boolLit_sound (t : Term) :
    ∀ (m : Nat) (τ : Assignment) (ρ : Nat → Nat) (b : Bool),
      WidthsOK t → HasTy t .bool → agrees τ ρ → evalBool ρ t = some b →
      Sat (boolLit t m).1 τ → (boolLit t m).2.1.val τ = b := by
  induction t with
  | tru =>
      intro m τ ρ b hw hty hag hev hsat
      simp only [evalBool, Option.some.injEq] at hev
      simp only [boolLit, ELit.val_ec]
      rw [← hev]
  | fls =>
      intro m τ ρ b hw hty hag hev hsat
      simp only [evalBool, Option.some.injEq] at hev
      simp only [boolLit, ELit.val_ec]
      rw [← hev]
  | not u ihu =>
      intro m τ ρ b hw hty hag hev hsat
      cases hty with
      | not hb =>
          simp only [WidthsOK] at hw
          simp only [evalBool] at hev
          cases hu : evalBool ρ u with
          | none => rw [hu] at hev; exact absurd hev (by simp)
          | some bu =>
              rw [hu] at hev
              simp only [Option.some.injEq] at hev
              simp only [boolLit] at hsat ⊢
              rw [ELit.val_neg, ihu m τ ρ bu hw hb hag hu hsat, ← hev]
  | eq w a b0 iha ihb =>
      intro m τ ρ b hw hty hag hev hsat
      cases hty with
      | eq ha hb =>
          simp only [WidthsOK] at hw
          obtain ⟨_, _, hwa, hwb⟩ := hw
          obtain ⟨va, hva⟩ := evalWord_some (ρ := ρ) a ha
          obtain ⟨vb, hvb⟩ := evalWord_some (ρ := ρ) b0 hb
          rw [evalBool, hva, hvb] at hev
          simp only [Option.some.injEq] at hev
          simp only [boolLit] at hsat ⊢
          rw [sat_append, sat_append] at hsat
          obtain ⟨⟨hsa, hsb⟩, hsr⟩ := hsat
          have ha_val := bits_val a w m τ ρ va hwa ha hag hva hsa
          have hb_val := bits_val b0 w (bits a m).2.2 τ ρ vb hwb hb hag hvb hsb
          rw [eqFold_sound _ _ τ hsr]
          have hlen' : (bits a m).2.1.length =
              (bits b0 (bits a m).2.2).2.1.length := by
            rw [bits_length a w m ha, bits_length b0 w (bits a m).2.2 hb]
          have hiff := conjEq_zip_iff (la := (bits a m).2.1)
            (lb := (bits b0 (bits a m).2.2).2.1) (τ := τ) hlen'
          rw [ha_val, hb_val] at hiff
          rw [← hev]
          by_cases hP : va = vb
          · have : conjEq ((bits a m).2.1.zip (bits b0 (bits a m).2.2).2.1) τ = true :=
              hiff.mpr hP
            rw [this]
            exact (decide_eq_true hP).symm
          · have hfalse : conjEq ((bits a m).2.1.zip (bits b0 (bits a m).2.2).2.1) τ = false := by
              cases hc : conjEq ((bits a m).2.1.zip (bits b0 (bits a m).2.2).2.1) τ with
              | false => rfl
              | true => exact absurd (hiff.mp hc) hP
            rw [hfalse]; simp [hP]
  | add _ _ _ _ _ => intro m τ ρ b hw hty; cases hty
  | sub _ _ _ _ _ => intro m τ ρ b hw hty; cases hty
  | var _ _ => intro m τ ρ b hw hty; cases hty
  | const _ _ => intro m τ ρ b hw hty; cases hty

/-- **Item 5c — term-level soundness (full modelled fragment).**  If `P` is a
    well-typed Boolean term and `rustBlastNeg P` (which asserts `¬P`) is
    satisfiable under `τ` agreeing with `ρ`, then `P` is false under `ρ`. -/
theorem rustBlastNeg_sound {t : Term} {ρ : Nat → Nat} {τ : Assignment}
    (hty : HasTy t .bool) (hw : WidthsOK t) (hag : agrees τ ρ)
    (h : Sat (rustBlastNeg t) τ) :
    evalBool ρ t = some false := by
  obtain ⟨b, hev⟩ := evalBool_some t hty
  have hbl := boolLit_sound t 0 τ ρ b hw hty hag hev
  rw [hev]
  rw [rustBlastNeg, sat_append] at h
  obtain ⟨hsatbl, hassert⟩ := h
  have hblv := hbl hsatbl
  have hneg := assertLit_sat (boolLit t 0).2.1.neg τ hassert
  rw [ELit.val_neg, hblv] at hneg
  have hb : b = false := by cases b <;> simp_all
  rw [hb]

/-! ## 7. Extension lemmas and countermodel preservation (RV.14 / RV.15)

  The encoder turns a term into a conjunction of Tseitin gate definitions.  Every
  gate is satisfiable *given any values of its inputs* by setting its output
  variable; the job here is to package that as a countermodel: from
  `evalBool ρ t = some false` build `τ` with `agrees τ ρ` and `Sat (rustBlastNeg t) τ`.

  The key invariant is `Ext m τ τ₀` — `τ` agrees with `τ₀` on all *old* variables
  (`PrimVar m`: word bits, and gates with index `< m`).  A gate allocated at
  counter `m` is written with `override`, changing only `gvar m`, which is not old,
  so the invariant is preserved.  Later stages never touch old variables, so the
  `Sat`-support lemma `sat_ext` transports satisfiability forward. -/

/-! ### 7.1 Primitive ("old") variables -/

/-- `ELit` lifted primitive predicate: constants are trivially old. -/
def ELit.prim (k : Nat) : ELit → Prop
  | .ec _ => True
  | .ev v => PrimVar k v.var

@[simp] theorem prim_ec (k : Nat) (b : Bool) : (ELit.ec b).prim k := trivial

/-- Every word bit is a primitive ("old") variable at any counter (it is even). -/
theorem prim_vbit (k x i : Nat) : PrimVar k (vbit x i) := by
  left
  show vbit x i % 2 = 0
  unfold vbit
  exact Nat.mul_mod_right 2 (x * 64 + i)

/-- A gate below the counter is old. -/
theorem prim_gvar (k j : Nat) (h : j < k) : PrimVar k (gvar j) := by
  right
  show gvar j ≤ 2 * k
  unfold gvar
  omega

/-- The gate allocated *at* the counter is **not** old — this is what lets
    `override` extend the assignment without disturbing old variables. -/
theorem not_prim_gvar (k : Nat) : ¬ PrimVar k (gvar k) := by
  intro h
  have h2 : gvar k ≠ av k := prim_fresh (l := Lit.pos (gvar k)) h (Nat.le_refl k)
  exact h2 (by unfold gvar av; rfl)

/-- If `l` is old then overriding `gvar k` does not touch it. -/
theorem prim_lit_ne {k : Nat} {l : Lit} (h : PrimVar k l.var) : l.var ≠ gvar k := by
  have h2 : l.var ≠ av k := prim_fresh (l := l) h (Nat.le_refl k)
  intro hc
  exact h2 (hc.trans (by unfold gvar av; rfl))

/-- Negation preserves the primitive predicate. -/
theorem ELit.prim_neg (k : Nat) (l : ELit) (h : l.prim k) : l.neg.prim k := by
  cases l with
  | ec b => cases b <;> trivial
  | ev v =>
      show PrimVar k (v.not).var
      rw [Lit.var_not]
      exact h

/-- The primitive predicate is monotone in the counter. -/
theorem ELit.prim_mono {l : ELit} {k k' : Nat} (h : l.prim k) (hkk : k ≤ k') : l.prim k' := by
  cases l with
  | ec b => trivial
  | ev v => exact primVar_mono h hkk

/-- Evaluating an old literal is unchanged by overriding `gvar m` (`k ≤ m`). -/
theorem ELit.val_override {k m : Nat} {τ : Assignment} {l : ELit} (h : l.prim k)
    (hkm : k ≤ m) {b : Bool} : l.val (override τ (gvar m) b) = l.val τ := by
  cases l with
  | ec c => rfl
  | ev v =>
      simp only [ELit.val_ev]
      exact G1.eval_override τ (gvar m) b v (prim_lit_ne (primVar_mono h hkm))

/-! ### 7.2 The extension predicate -/

/-- `Ext m τ τ₀`: `τ` agrees with `τ₀` on every old variable `< m`. -/
def Ext (m : Nat) (τ τ₀ : Assignment) : Prop := ∀ v, PrimVar m v → τ v = τ₀ v

theorem ext_refl (m : Nat) (τ : Assignment) : Ext m τ τ := fun _ _ => rfl

theorem ext_mono {a b : Nat} (hab : a ≤ b) {τ τ₀ : Assignment} (h : Ext b τ τ₀) :
    Ext a τ τ₀ := fun v hv => h v (primVar_mono hv hab)

/-- Setting a fresh gate preserves the extension. -/
theorem ext_override {m : Nat} {τ : Assignment} (h : ¬ PrimVar m (gvar m)) (b : Bool) :
    Ext m (override τ (gvar m) b) τ := by
  intro v hv
  exact override_ne τ (gvar m) b (by intro hc; exact h (hc ▸ hv))

/-- Chaining two extensions across a range `a ≤ b`. -/
theorem ext_of_chain {a b : Nat} (hab : a ≤ b) {τ₁ τ₂ τ₃ : Assignment}
    (h1 : Ext a τ₂ τ₁) (h2 : Ext b τ₃ τ₂) : Ext a τ₃ τ₁ := by
  intro v hv
  rw [h2 v (primVar_mono hv hab), h1 v hv]

/-! ### 7.3 Satisfiability depends only on mentioned variables -/

/-- `Sat` is preserved under an extension that fixes every mentioned variable. -/
theorem sat_ext {F : Cnf} {k : Nat} {τ τ₀ : Assignment}
    (hF : ∀ C ∈ F, ∀ l ∈ C, PrimVar k l.var) (hext : Ext k τ τ₀) :
    Sat F τ₀ → Sat F τ :=
  fun h => (sat_congr F τ τ₀ k hF hext).mpr h

/-! ### 7.4 Gate clause satisfiability (the completeness half of each gate) -/

theorem andCl_sat_iff (x y : Lit) (m : Nat) (τ : Assignment) :
    Sat (andCl x y m) τ ↔ τ (gvar m) = (x.eval τ && y.eval τ) := by
  constructor
  · exact sat_andCl x y m τ
  · intro h
    simp only [andCl, Sat, CSat, or_false, and_true, Lit.eval_pos, Lit.eval_neg, Lit.eval_not]
    rw [h]
    cases hx : x.eval τ <;> cases hy : y.eval τ <;> simp_all

theorem xorCl_sat_iff (x y : Lit) (m : Nat) (τ : Assignment) :
    Sat (xorCl x y m) τ ↔ τ (gvar m) = (x.eval τ != y.eval τ) := by
  constructor
  · exact sat_xorCl x y m τ
  · intro h
    simp only [xorCl, Sat, CSat, or_false, and_true, Lit.eval_pos, Lit.eval_neg, Lit.eval_not]
    rw [h]
    cases hx : x.eval τ <;> cases hy : y.eval τ <;> simp_all

/-- Every literal of `andCl x y m` mentions only old variables (bound `k`). -/
theorem andCl_mentions {x y : Lit} {m k : Nat} (hx : PrimVar k x.var) (hy : PrimVar k y.var)
    (hg : PrimVar k (gvar m)) : ∀ C ∈ andCl x y m, ∀ l ∈ C, PrimVar k l.var := by
  intro C hC l hl
  simp only [andCl, List.mem_cons, List.mem_singleton, List.not_mem_nil, or_false] at hC
  rcases hC with rfl | rfl | rfl
  · simp only [List.mem_cons, List.mem_singleton, List.not_mem_nil, or_false] at hl
    rcases hl with rfl | rfl | rfl
    · simpa using hx
    · simpa using hy
    · simpa using hg
  · simp only [List.mem_cons, List.mem_singleton, List.not_mem_nil, or_false] at hl
    rcases hl with rfl | rfl
    · simpa using hx
    · simpa using hg
  · simp only [List.mem_cons, List.mem_singleton, List.not_mem_nil, or_false] at hl
    rcases hl with rfl | rfl
    · simpa using hy
    · simpa using hg

/-- Every literal of `xorCl x y m` mentions only old variables (bound `k`). -/
theorem xorCl_mentions {x y : Lit} {m k : Nat} (hx : PrimVar k x.var) (hy : PrimVar k y.var)
    (hg : PrimVar k (gvar m)) : ∀ C ∈ xorCl x y m, ∀ l ∈ C, PrimVar k l.var := by
  intro C hC l hl
  simp only [xorCl, List.mem_cons, List.mem_singleton, List.not_mem_nil, or_false] at hC
  rcases hC with rfl | rfl | rfl | rfl <;>
    (simp only [List.mem_cons, List.mem_singleton, List.not_mem_nil, or_false] at hl
     rcases hl with rfl | rfl | rfl <;>
       (first | simpa using hx | simpa using hy | simpa using hg))

/-- **Gate completeness: `and`.**  A satisfying extension exists. -/
theorem eAnd_sat {a b : ELit} {m : Nat} {τ : Assignment}
    (ha : a.prim m) (hb : b.prim m) :
    ∃ τ', Ext m τ' τ ∧ Sat (eAnd a b m).1 τ' ∧ (eAnd a b m).2.1.prim (eAnd a b m).2.2 := by
  cases a with
  | ec ca =>
      cases ca with
      | false => exact ⟨τ, ext_refl m τ, sat_nil τ, trivial⟩
      | true => exact ⟨τ, ext_refl m τ, sat_nil τ, hb⟩
  | ev x =>
      cases b with
      | ec cb =>
          cases cb with
          | false => exact ⟨τ, ext_refl m τ, sat_nil τ, trivial⟩
          | true => exact ⟨τ, ext_refl m τ, sat_nil τ, ha⟩
      | ev y =>
          refine ⟨override τ (gvar m) (x.eval τ && y.eval τ),
            ext_override (not_prim_gvar m) _, ?_, ?_⟩
          · show Sat (andCl x y m) (override τ (gvar m) (x.eval τ && y.eval τ))
            rw [andCl_sat_iff, override_same,
                G1.eval_override τ (gvar m) (x.eval τ && y.eval τ) x (prim_lit_ne ha),
                G1.eval_override τ (gvar m) (x.eval τ && y.eval τ) y (prim_lit_ne hb)]
          · show PrimVar (m + 1) (gvar m)
            exact prim_gvar (m + 1) m (Nat.lt_succ_self m)

/-- **Gate completeness: `xor`.** -/
theorem eXor_sat {a b : ELit} {m : Nat} {τ : Assignment}
    (ha : a.prim m) (hb : b.prim m) :
    ∃ τ', Ext m τ' τ ∧ Sat (eXor a b m).1 τ' ∧ (eXor a b m).2.1.prim (eXor a b m).2.2 := by
  cases a with
  | ec ca =>
      cases ca with
      | false => exact ⟨τ, ext_refl m τ, sat_nil τ, hb⟩
      | true => exact ⟨τ, ext_refl m τ, sat_nil τ, ELit.prim_neg m b hb⟩
  | ev x =>
      cases b with
      | ec cb =>
          cases cb with
          | false => exact ⟨τ, ext_refl m τ, sat_nil τ, ha⟩
          | true => exact ⟨τ, ext_refl m τ, sat_nil τ, ELit.prim_neg m (ELit.ev x) ha⟩
      | ev y =>
          refine ⟨override τ (gvar m) (x.eval τ != y.eval τ),
            ext_override (not_prim_gvar m) _, ?_, ?_⟩
          · show Sat (xorCl x y m) (override τ (gvar m) (x.eval τ != y.eval τ))
            rw [xorCl_sat_iff, override_same,
                G1.eval_override τ (gvar m) (x.eval τ != y.eval τ) x (prim_lit_ne ha),
                G1.eval_override τ (gvar m) (x.eval τ != y.eval τ) y (prim_lit_ne hb)]
          · show PrimVar (m + 1) (gvar m)
            exact prim_gvar (m + 1) m (Nat.lt_succ_self m)

/-- **Gate completeness: `xnor`.** -/
theorem eXnor_sat {a b : ELit} {m : Nat} {τ : Assignment}
    (ha : a.prim m) (hb : b.prim m) :
    ∃ τ', Ext m τ' τ ∧ Sat (eXnor a b m).1 τ' ∧ (eXnor a b m).2.1.prim (eXnor a b m).2.2 := by
  obtain ⟨τ', hext, hsat, hprim⟩ := eXor_sat (m := m) (τ := τ) ha hb
  exact ⟨τ', hext, hsat, ELit.prim_neg _ _ hprim⟩

/-- **Gate completeness: `or`.** -/
theorem eOr_sat {a b : ELit} {m : Nat} {τ : Assignment}
    (ha : a.prim m) (hb : b.prim m) :
    ∃ τ', Ext m τ' τ ∧ Sat (eOr a b m).1 τ' ∧ (eOr a b m).2.1.prim (eOr a b m).2.2 := by
  obtain ⟨τ', hext, hsat, hprim⟩ := eAnd_sat (m := m) (τ := τ) (a := a.neg) (b := b.neg)
    (ELit.prim_neg m a ha) (ELit.prim_neg m b hb)
  exact ⟨τ', hext, hsat, ELit.prim_neg _ _ hprim⟩

/-! ### 7.5 Counter monotonicity and clause mentions (for composition) -/

theorem eAnd_next (a b : ELit) (m : Nat) : m ≤ (eAnd a b m).2.2 := by
  cases a with
  | ec ca => cases ca <;> (simp only [eAnd]; omega)
  | ev x => cases b with
    | ec cb => cases cb <;> (simp only [eAnd]; omega)
    | ev y => (simp only [eAnd]; omega)

theorem eXor_next (a b : ELit) (m : Nat) : m ≤ (eXor a b m).2.2 := by
  cases a with
  | ec ca => cases ca <;> (simp only [eXor]; omega)
  | ev x => cases b with
    | ec cb => cases cb <;> (simp only [eXor]; omega)
    | ev y => (simp only [eXor]; omega)

theorem eXnor_next (a b : ELit) (m : Nat) : m ≤ (eXnor a b m).2.2 := by
  simp only [eXnor]
  exact eXor_next a b m

theorem eOr_next (a b : ELit) (m : Nat) : m ≤ (eOr a b m).2.2 := by
  simp only [eOr]
  exact eAnd_next a.neg b.neg m

/-- Clauses produced by `eAnd` mention only old variables (`k = finish`). -/
theorem eAnd_mentions {a b : ELit} {m : Nat} (ha : a.prim m) (hb : b.prim m) :
    ∀ C ∈ (eAnd a b m).1, ∀ l ∈ C, PrimVar (eAnd a b m).2.2 l.var := by
  cases a with
  | ec ca =>
      cases ca with
      | false => intro C hC; exact absurd hC (by simp [eAnd])
      | true => intro C hC; exact absurd hC (by simp [eAnd])
  | ev x =>
      cases b with
      | ec cb =>
          cases cb with
          | false => intro C hC; exact absurd hC (by simp [eAnd])
          | true => intro C hC; exact absurd hC (by simp [eAnd])
      | ev y =>
          intro C hC
          simp only [eAnd]
          exact andCl_mentions (primVar_mono ha (Nat.le_succ m))
            (primVar_mono hb (Nat.le_succ m))
            (prim_gvar (m + 1) m (Nat.lt_succ_self m)) C hC

/-- Clauses produced by `eXor` mention only old variables (`k = finish`). -/
theorem eXor_mentions {a b : ELit} {m : Nat} (ha : a.prim m) (hb : b.prim m) :
    ∀ C ∈ (eXor a b m).1, ∀ l ∈ C, PrimVar (eXor a b m).2.2 l.var := by
  cases a with
  | ec ca =>
      cases ca with
      | false => intro C hC; exact absurd hC (by simp [eXor])
      | true => intro C hC; exact absurd hC (by simp [eXor])
  | ev x =>
      cases b with
      | ec cb =>
          cases cb with
          | false => intro C hC; exact absurd hC (by simp [eXor])
          | true => intro C hC; exact absurd hC (by simp [eXor])
      | ev y =>
          intro C hC
          simp only [eXor]
          exact xorCl_mentions (primVar_mono ha (Nat.le_succ m))
            (primVar_mono hb (Nat.le_succ m))
            (prim_gvar (m + 1) m (Nat.lt_succ_self m)) C hC

/-- Clauses produced by `eOr` mention only old variables (`k = finish`). -/
theorem eOr_mentions {a b : ELit} {m : Nat} (ha : a.prim m) (hb : b.prim m) :
    ∀ C ∈ (eOr a b m).1, ∀ l ∈ C, PrimVar (eOr a b m).2.2 l.var := by
  simp only [eOr]
  exact eAnd_mentions (ELit.prim_neg m a ha) (ELit.prim_neg m b hb)

/-- Clauses produced by `eXnor` mention only old variables (`k = finish`). -/
theorem eXnor_mentions {a b : ELit} {m : Nat} (ha : a.prim m) (hb : b.prim m) :
    ∀ C ∈ (eXnor a b m).1, ∀ l ∈ C, PrimVar (eXnor a b m).2.2 l.var := by
  simp only [eXnor]
  exact eXor_mentions ha hb

/-! ### 7.6 Composing stages across disjoint increasing gate intervals -/

/-- Two encoder stages with disjoint increasing gate intervals compose: the
    first stage's clauses survive the second (via `sat_ext`), and extensions chain. -/
theorem sat_compose {F1 F2 : Cnf} {m m1 : Nat} {τ τ1 τ2 : Assignment}
    (hE1 : Ext m τ1 τ) (hS1 : Sat F1 τ1) (hE2 : Ext m1 τ2 τ1) (hS2 : Sat F2 τ2)
    (hm : m ≤ m1) (hM : ∀ C ∈ F1, ∀ l ∈ C, PrimVar m1 l.var) :
    Ext m τ2 τ ∧ Sat (F1 ++ F2) τ2 := by
  refine ⟨ext_of_chain hm hE1 hE2, ?_⟩
  rw [sat_append]
  exact ⟨sat_ext hM hE2 hS1, hS2⟩

/-- Mentions are preserved by clause-list concatenation. -/
theorem mentions_append {F G : Cnf} {k : Nat}
    (hF : ∀ C ∈ F, ∀ l ∈ C, PrimVar k l.var)
    (hG : ∀ C ∈ G, ∀ l ∈ C, PrimVar k l.var) :
    ∀ C ∈ F ++ G, ∀ l ∈ C, PrimVar k l.var := by
  intro C hC l hl
  rw [List.mem_append] at hC
  rcases hC with hC | hC
  · exact hF C hC l hl
  · exact hG C hC l hl

theorem eMaj_next (a b c : ELit) (m : Nat) : m ≤ (eMaj a b c m).2.2 := by
  have h1 : m ≤ (eXor a b (eAnd a b m).2.2).2.2 :=
    Nat.le_trans (eAnd_next a b m) (eXor_next a b (eAnd a b m).2.2)
  have h2 : m ≤ (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.2 :=
    Nat.le_trans h1 (eAnd_next c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2)
  simp only [eMaj]
  exact Nat.le_trans h2 (eOr_next (eAnd a b m).2.1
    (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.1
    (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.2)

/-- **Gate completeness: `majority`.**  Composes `and`, `xor`, `and`, `or`. -/
theorem eMaj_sat {a b c : ELit} {m : Nat} {τ : Assignment}
    (ha : a.prim m) (hb : b.prim m) (hc : c.prim m) :
    ∃ τ', Ext m τ' τ ∧ Sat (eMaj a b c m).1 τ' ∧ (eMaj a b c m).2.1.prim (eMaj a b c m).2.2 := by
  obtain ⟨τ1, hE1, hS1, hP1⟩ := eAnd_sat (m := m) (τ := τ) ha hb
  obtain ⟨τ2, hE2, hS2, hP2⟩ := eXor_sat (m := (eAnd a b m).2.2) (τ := τ1)
    (ELit.prim_mono ha (eAnd_next a b m)) (ELit.prim_mono hb (eAnd_next a b m))
  obtain ⟨τ3, hE3, hS3, hP3⟩ := eAnd_sat
    (m := (eXor a b (eAnd a b m).2.2).2.2) (τ := τ2)
    (a := c) (b := (eXor a b (eAnd a b m).2.2).2.1)
    (ELit.prim_mono hc (Nat.le_trans (eAnd_next a b m) (eXor_next a b (eAnd a b m).2.2))) hP2
  obtain ⟨τ4, hE4, hS4, hP4⟩ := eOr_sat
    (m := (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.2) (τ := τ3)
    (a := (eAnd a b m).2.1)
    (b := (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.1)
    (ELit.prim_mono hP1 (Nat.le_trans (eXor_next a b (eAnd a b m).2.2)
      (eAnd_next c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2))) hP3
  have hAB : (eAnd a b m).2.2 ≤ (eXor a b (eAnd a b m).2.2).2.2 :=
    eXor_next a b (eAnd a b m).2.2
  have hBC : (eXor a b (eAnd a b m).2.2).2.2 ≤
      (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.2 :=
    eAnd_next c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2
  have hmA : m ≤ (eAnd a b m).2.2 := eAnd_next a b m
  have hmB : m ≤ (eXor a b (eAnd a b m).2.2).2.2 := Nat.le_trans hmA hAB
  have hmC : m ≤ (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.2 :=
    Nat.le_trans hmB hBC
  refine ⟨τ4, ?_, ?_, ?_⟩
  · exact ext_of_chain hmC (ext_of_chain hmB (ext_of_chain hmA hE1 hE2) hE3) hE4
  · simp only [eMaj]
    rw [sat_append, sat_append, sat_append]
    refine ⟨⟨⟨?s1, ?s2⟩, ?s3⟩, ?s4⟩
    · exact sat_ext (eAnd_mentions ha hb)
        (ext_of_chain (Nat.le_trans hAB hBC) (ext_of_chain hAB hE2 hE3) hE4) hS1
    · exact sat_ext (eXor_mentions (ELit.prim_mono ha hmA) (ELit.prim_mono hb hmA))
        (ext_of_chain hBC hE3 hE4) hS2
    · exact sat_ext (eAnd_mentions (ELit.prim_mono hc hmB) hP2) hE4 hS3
    · exact hS4
  · exact hP4

/-! ### 7.7 Clause mentions are monotone in the counter -/

theorem mentions_mono {F : Cnf} {k k' : Nat}
    (h : ∀ C ∈ F, ∀ l ∈ C, PrimVar k l.var) (hkk : k ≤ k') :
    ∀ C ∈ F, ∀ l ∈ C, PrimVar k' l.var :=
  fun C hC l hl => primVar_mono (h C hC l hl) hkk

/-- Clauses produced by `eMaj` mention only old variables (`k = finish`). -/
theorem eMaj_mentions {a b c : ELit} {m : Nat} (ha : a.prim m) (hb : b.prim m) (hc : c.prim m) :
    ∀ C ∈ (eMaj a b c m).1, ∀ l ∈ C, PrimVar (eMaj a b c m).2.2 l.var := by
  obtain ⟨_, _, _, hP1⟩ := eAnd_sat (m := m) (τ := fun _ => false) ha hb
  obtain ⟨_, _, _, hP2⟩ := eXor_sat (m := (eAnd a b m).2.2) (τ := fun _ => false)
    (ELit.prim_mono ha (eAnd_next a b m)) (ELit.prim_mono hb (eAnd_next a b m))
  obtain ⟨_, _, _, hP3⟩ := eAnd_sat (m := (eXor a b (eAnd a b m).2.2).2.2) (τ := fun _ => false)
    (a := c) (b := (eXor a b (eAnd a b m).2.2).2.1)
    (ELit.prim_mono hc (Nat.le_trans (eAnd_next a b m) (eXor_next a b (eAnd a b m).2.2))) hP2
  have hAB : (eAnd a b m).2.2 ≤ (eXor a b (eAnd a b m).2.2).2.2 := eXor_next a b (eAnd a b m).2.2
  have hBC : (eXor a b (eAnd a b m).2.2).2.2 ≤
      (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.2 :=
    eAnd_next c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2
  have hCM : (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.2 ≤
      (eMaj a b c m).2.2 := by
    simp only [eMaj]
    exact eOr_next (eAnd a b m).2.1
      (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.1
      (eAnd c (eXor a b (eAnd a b m).2.2).2.1 (eXor a b (eAnd a b m).2.2).2.2).2.2
  simp only [eMaj]
  refine mentions_append (mentions_append (mentions_append ?_ ?_) ?_) ?_
  · exact mentions_mono (eAnd_mentions ha hb) (Nat.le_trans hAB (Nat.le_trans hBC hCM))
  · exact mentions_mono (eXor_mentions (ELit.prim_mono ha (eAnd_next a b m))
      (ELit.prim_mono hb (eAnd_next a b m))) (Nat.le_trans hBC hCM)
  · exact mentions_mono (eAnd_mentions
      (ELit.prim_mono hc (Nat.le_trans (eAnd_next a b m) (eXor_next a b (eAnd a b m).2.2))) hP2) hCM
  · exact eOr_mentions (ELit.prim_mono hP1 (Nat.le_trans hAB hBC)) hP3

/-- The `addBits` counter never decreases. -/
theorem addBits_next : ∀ (ps : List (ELit × ELit)) (c : ELit) (m : Nat),
    m ≤ (addBits ps c m).2.2.2
  | [], c, m => Nat.le_refl m
  | (x, y) :: rest, c, m => by
      have h1 : m ≤ (eXor x y m).2.2 := eXor_next x y m
      have h2 : m ≤ (eXor (eXor x y m).2.1 c (eXor x y m).2.2).2.2 :=
        Nat.le_trans h1 (eXor_next (eXor x y m).2.1 c (eXor x y m).2.2)
      have h3 : m ≤ (eMaj x y c (eXor (eXor x y m).2.1 c (eXor x y m).2.2).2.2).2.2 :=
        Nat.le_trans h2 (eMaj_next x y c (eXor (eXor x y m).2.1 c (eXor x y m).2.2).2.2)
      simp only [addBits]
      exact Nat.le_trans h3 (addBits_next rest _ _)

/-! ### 7.8 Countermodel completeness of the ripple-carry fold (`addBits`) -/

/-- **`addBits` countermodel completeness.**  From primitive inputs there is an
    extension satisfying the accumulated clauses, whose sum bits and carry-out are
    primitive at the finish, and whose clauses mention only old variables there. -/
theorem addBits_sat : ∀ (ps : List (ELit × ELit)) (carry : ELit) (m : Nat) (τ : Assignment),
    (∀ p ∈ ps, p.1.prim m ∧ p.2.prim m) → carry.prim m →
    ∃ τ', Ext m τ' τ ∧ Sat (addBits ps carry m).1 τ' ∧
      (∀ l ∈ (addBits ps carry m).2.1, l.prim (addBits ps carry m).2.2.2) ∧
      (addBits ps carry m).2.2.1.prim (addBits ps carry m).2.2.2 ∧
      (∀ C ∈ (addBits ps carry m).1, ∀ l ∈ C, PrimVar (addBits ps carry m).2.2.2 l.var)
  | [], carry, m, τ, _, hc => by
      refine ⟨τ, ext_refl m τ, sat_nil τ, ?_, hc, ?_⟩
      · simp [addBits]
      · simp [addBits]
  | (x, y) :: rest, carry, m, τ, hps, hc => by
      obtain ⟨hx, hy⟩ := hps (x, y) (List.mem_cons.mpr (Or.inl rfl))
      obtain ⟨τ1, hE1, hS1, hP1⟩ := eXor_sat (m := m) (τ := τ) hx hy
      obtain ⟨τ2, hE2, hS2, hP2⟩ := eXor_sat (m := (eXor x y m).2.2) (τ := τ1)
        hP1 (ELit.prim_mono hc (eXor_next x y m))
      have hmA : m ≤ (eXor x y m).2.2 := eXor_next x y m
      have hAB : (eXor x y m).2.2 ≤ (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2 :=
        eXor_next (eXor x y m).2.1 carry (eXor x y m).2.2
      have hmB : m ≤ (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2 := Nat.le_trans hmA hAB
      obtain ⟨τ3, hE3, hS3, hP3⟩ := eMaj_sat
        (m := (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2) (τ := τ2)
        (ELit.prim_mono hx hmB) (ELit.prim_mono hy hmB) (ELit.prim_mono hc hmB)
      have hBC : (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2 ≤
          (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.2 :=
        eMaj_next x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2
      have hmC : m ≤ (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.2 :=
        Nat.le_trans hmB hBC
      obtain ⟨τ4, hE4, hS4, hSum4, hCarry4, hMent4⟩ := addBits_sat rest
        (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.1
        (eMaj x y carry (eXor (eXor x y m).2.1 carry (eXor x y m).2.2).2.2).2.2
        τ3
        (fun p hp => ⟨ELit.prim_mono (hps p (List.mem_cons.mpr (Or.inr hp))).1 hmC,
                      ELit.prim_mono (hps p (List.mem_cons.mpr (Or.inr hp))).2 hmC⟩)
        hP3
      refine ⟨τ4, ?_, ?_, ?_, ?_, ?_⟩
      · exact ext_of_chain hmC (ext_of_chain hmB (ext_of_chain hmA hE1 hE2) hE3) hE4
      · simp only [addBits]
        rw [sat_append, sat_append, sat_append]
        refine ⟨⟨⟨?s1, ?s2⟩, ?s3⟩, ?s4⟩
        · exact sat_ext (eXor_mentions hx hy)
            (ext_of_chain (Nat.le_trans hAB hBC) (ext_of_chain hAB hE2 hE3) hE4) hS1
        · exact sat_ext (eXor_mentions hP1 (ELit.prim_mono hc (eXor_next x y m)))
            (ext_of_chain hBC hE3 hE4) hS2
        · exact sat_ext (eMaj_mentions (ELit.prim_mono hx hmB) (ELit.prim_mono hy hmB)
            (ELit.prim_mono hc hmB)) hE4 hS3
        · exact hS4
      · simp only [addBits]
        intro l hl
        rcases List.mem_cons.mp hl with rfl | hl'
        · exact ELit.prim_mono hP2 (Nat.le_trans hBC (addBits_next rest _ _))
        · exact hSum4 l hl'
      · simp only [addBits]
        exact hCarry4
      · simp only [addBits]
        refine mentions_append (mentions_append (mentions_append ?_ ?_) ?_) ?_
        · exact mentions_mono (eXor_mentions hx hy)
            (Nat.le_trans hAB (Nat.le_trans hBC (addBits_next rest _ _)))
        · exact mentions_mono (eXor_mentions hP1 (ELit.prim_mono hc (eXor_next x y m)))
            (Nat.le_trans hBC (addBits_next rest _ _))
        · exact mentions_mono (eMaj_mentions (ELit.prim_mono hx hmB) (ELit.prim_mono hy hmB)
            (ELit.prim_mono hc hmB)) (addBits_next rest _ _)
        · exact hMent4

/-! ### 7.9 Countermodel completeness of the equality fold (`eqFold`) -/

/-- **`eqFoldAux` countermodel completeness.**  Threads the accumulated clause list
    `cl` (satisfied by the incoming assignment, and primitive at the counter). -/
theorem eqFoldAux_sat : ∀ (acc : ELit) (cl : Cnf) (ps : List (ELit × ELit))
    (m : Nat) (τ : Assignment),
    acc.prim m → (∀ p ∈ ps, p.1.prim m ∧ p.2.prim m) →
    Sat cl τ → (∀ C ∈ cl, ∀ l ∈ C, PrimVar m l.var) →
    ∃ τ', Ext m τ' τ ∧ Sat (eqFoldAux acc cl ps m).1 τ' ∧
      (eqFoldAux acc cl ps m).2.1.prim (eqFoldAux acc cl ps m).2.2 ∧
      (∀ C ∈ (eqFoldAux acc cl ps m).1, ∀ l ∈ C, PrimVar (eqFoldAux acc cl ps m).2.2 l.var)
  | acc, cl, [], m, τ, hac, _, hSatCl, hMentCl =>
      ⟨τ, ext_refl m τ, hSatCl, hac, hMentCl⟩
  | acc, cl, (x, y) :: rest, m, τ, hac, hps, hSatCl, hMentCl => by
      obtain ⟨hx, hy⟩ := hps (x, y) (List.mem_cons.mpr (Or.inl rfl))
      obtain ⟨τ1, hE1, hS1, hP1⟩ := eXnor_sat (m := m) (τ := τ) hx hy
      have hmA : m ≤ (eXnor x y m).2.2 := eXnor_next x y m
      obtain ⟨τ2, hE2, hS2, hP2⟩ := eAnd_sat (m := (eXnor x y m).2.2) (τ := τ1)
        (ELit.prim_mono hac hmA) hP1
      have hAB : (eXnor x y m).2.2 ≤ (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.2 :=
        eAnd_next acc (eXnor x y m).2.1 (eXnor x y m).2.2
      have hmB : m ≤ (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.2 := Nat.le_trans hmA hAB
      have hSatCl2 : Sat cl τ2 := sat_ext hMentCl (ext_of_chain hmA hE1 hE2) hSatCl
      have hSat1_2 : Sat (eXnor x y m).1 τ2 := sat_ext (eXnor_mentions hx hy) hE2 hS1
      have hSatCl' : Sat (cl ++ (eXnor x y m).1 ++ (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).1) τ2 := by
        rw [sat_append, sat_append]
        exact ⟨⟨hSatCl2, hSat1_2⟩, hS2⟩
      have hMentCl' : ∀ C ∈ cl ++ (eXnor x y m).1 ++ (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).1,
          ∀ l ∈ C, PrimVar (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.2 l.var := by
        refine mentions_append (mentions_append ?_ ?_) ?_
        · exact mentions_mono hMentCl hmB
        · exact mentions_mono (eXnor_mentions hx hy) hAB
        · exact eAnd_mentions (ELit.prim_mono hac hmA) hP1
      obtain ⟨τ3, hE3, hS3, hP3, hMent3⟩ :=
        eqFoldAux_sat (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.1
          (cl ++ (eXnor x y m).1 ++ (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).1) rest
          (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.2 τ2 hP2
          (fun p hp => ⟨ELit.prim_mono (hps p (List.mem_cons.mpr (Or.inr hp))).1 hmB,
                        ELit.prim_mono (hps p (List.mem_cons.mpr (Or.inr hp))).2 hmB⟩)
          hSatCl' hMentCl'
      refine ⟨τ3, ?_, ?_, ?_, ?_⟩
      · exact ext_of_chain hmB (ext_of_chain hmA hE1 hE2) hE3
      · exact hS3
      · exact hP3
      · exact hMent3

/-- **`eqFold` countermodel completeness.** -/
theorem eqFold_sat (ps : List (ELit × ELit)) (m : Nat) (τ : Assignment)
    (hps : ∀ p ∈ ps, p.1.prim m ∧ p.2.prim m) :
    ∃ τ', Ext m τ' τ ∧ Sat (eqFold ps m).1 τ' ∧
      (eqFold ps m).2.1.prim (eqFold ps m).2.2 ∧
      (∀ C ∈ (eqFold ps m).1, ∀ l ∈ C, PrimVar (eqFold ps m).2.2 l.var) := by
  have h := eqFoldAux_sat (.ec true) [] ps m τ (trivial) hps (sat_nil τ)
    (fun C hC => absurd hC List.not_mem_nil)
  simpa only [eqFold] using h

/-! ### 7.10 Helpers for the word-level encoder -/

/-- A member of a zip projects to members of both lists. -/
theorem zip_mem : ∀ (la lb : List ELit) (p : ELit × ELit), p ∈ la.zip lb →
    p.1 ∈ la ∧ p.2 ∈ lb
  | [], _, _, h => by simp at h
  | _ :: _, [], _, h => by simp at h
  | a :: as, b :: bs, p, h => by
      simp only [List.zip_cons_cons, List.mem_cons] at h
      rcases h with rfl | h
      · exact ⟨List.mem_cons.mpr (Or.inl rfl), List.mem_cons.mpr (Or.inl rfl)⟩
      · obtain ⟨h1, h2⟩ := zip_mem as bs p h
        exact ⟨List.mem_cons.mpr (Or.inr h1), List.mem_cons.mpr (Or.inr h2)⟩

/-- The `bits` counter never decreases. -/
theorem bits_next (t : Term) (m : Nat) : m ≤ (bits t m).2.2 := by
  induction t generalizing m with
  | var n x => simp [bits]
  | const n v => simp [bits]
  | add n a b iha ihb =>
      simp only [bits]
      have h1 : m ≤ (bits a m).2.2 := iha m
      have h2 : (bits a m).2.2 ≤ (bits b (bits a m).2.2).2.2 := ihb (bits a m).2.2
      have h3 : (bits b (bits a m).2.2).2.2 ≤
          (addBits ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1) (.ec false)
            (bits b (bits a m).2.2).2.2).2.2.2 := addBits_next _ _ _
      exact Nat.le_trans (Nat.le_trans h1 h2) h3
  | sub n a b iha ihb =>
      simp only [bits]
      have h1 : m ≤ (bits a m).2.2 := iha m
      have h2 : (bits a m).2.2 ≤ (bits b (bits a m).2.2).2.2 := ihb (bits a m).2.2
      have h3 : (bits b (bits a m).2.2).2.2 ≤
          (addBits ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg)) (.ec true)
            (bits b (bits a m).2.2).2.2).2.2.2 := addBits_next _ _ _
      exact Nat.le_trans (Nat.le_trans h1 h2) h3
  | tru => simp [bits]
  | fls => simp [bits]
  | not u ihu => simp [bits]
  | eq n a b iha ihb => simp [bits]

/-! ### 7.11 Countermodel completeness of the word encoder (`bits`) -/

theorem bits_sat (t : Term) :
    ∀ (n m : Nat) (τ : Assignment), WidthsOK t → HasTy t (.bitvec n) →
    ∃ τ', Ext m τ' τ ∧ Sat (bits t m).1 τ' ∧
      (∀ l ∈ (bits t m).2.1, l.prim (bits t m).2.2) ∧
      (∀ C ∈ (bits t m).1, ∀ l ∈ C, PrimVar (bits t m).2.2 l.var) := by
  induction t with
  | var w x =>
      intro n m τ hw hty
      cases hty
      refine ⟨τ, ext_refl m τ, sat_nil τ, ?_, ?_⟩
      · simp only [bits]
        intro l hl
        rw [List.mem_map] at hl
        obtain ⟨i, _, rfl⟩ := hl
        exact prim_vbit m x i
      · simp only [bits]
        intro C hC
        exact absurd hC List.not_mem_nil
  | const w v =>
      intro n m τ hw hty
      cases hty
      refine ⟨τ, ext_refl m τ, sat_nil τ, ?_, ?_⟩
      · simp only [bits]
        intro l hl
        rw [List.mem_map] at hl
        obtain ⟨i, _, rfl⟩ := hl
        trivial
      · simp only [bits]
        intro C hC
        exact absurd hC List.not_mem_nil
  | add w a b iha ihb =>
      intro n m τ hw hty
      cases hty with
      | add ha hb =>
          simp only [WidthsOK] at hw
          obtain ⟨_, _, hwa, hwb⟩ := hw
          obtain ⟨τa, hEa, hSa, hPa, hMa⟩ := iha w m τ hwa ha
          obtain ⟨τb, hEb, hSb, hPb, hMb⟩ := ihb w (bits a m).2.2 τa hwb hb
          have hnextA : m ≤ (bits a m).2.2 := bits_next a m
          have hnextB : (bits a m).2.2 ≤ (bits b (bits a m).2.2).2.2 := bits_next b (bits a m).2.2
          have hSatA : Sat (bits a m).1 τb := sat_ext hMa hEb hSa
          have hzip : ∀ p ∈ (bits a m).2.1.zip (bits b (bits a m).2.2).2.1,
              p.1.prim (bits b (bits a m).2.2).2.2 ∧ p.2.prim (bits b (bits a m).2.2).2.2 := by
            intro p hp
            obtain ⟨h1, h2⟩ := zip_mem _ _ p hp
            exact ⟨ELit.prim_mono (hPa p.1 h1) hnextB, hPb p.2 h2⟩
          obtain ⟨τc, hEc, hSc, hSumc, hCarryc, hMentc⟩ := addBits_sat
            ((bits a m).2.1.zip (bits b (bits a m).2.2).2.1) (.ec false) (bits b (bits a m).2.2).2.2 τb
            hzip (prim_ec (bits b (bits a m).2.2).2.2 false)
          refine ⟨τc, ?_, ?_, ?_, ?_⟩
          · exact ext_of_chain (Nat.le_trans hnextA hnextB) (ext_of_chain hnextA hEa hEb) hEc
          · simp only [bits]
            rw [sat_append, sat_append]
            refine ⟨⟨?_, ?_⟩, ?_⟩
            · exact sat_ext hMa (ext_of_chain hnextB hEb hEc) hSa
            · exact sat_ext hMb hEc hSb
            · exact hSc
          · simp only [bits]
            exact hSumc
          · simp only [bits]
            refine mentions_append (mentions_append ?_ ?_) ?_
            · exact mentions_mono hMa (Nat.le_trans hnextB (addBits_next _ _ _))
            · exact mentions_mono hMb (addBits_next _ _ _)
            · exact hMentc
  | sub w a b iha ihb =>
      intro n m τ hw hty
      cases hty with
      | sub ha hb =>
          simp only [WidthsOK] at hw
          obtain ⟨_, _, hwa, hwb⟩ := hw
          obtain ⟨τa, hEa, hSa, hPa, hMa⟩ := iha w m τ hwa ha
          obtain ⟨τb, hEb, hSb, hPb, hMb⟩ := ihb w (bits a m).2.2 τa hwb hb
          have hnextA : m ≤ (bits a m).2.2 := bits_next a m
          have hnextB : (bits a m).2.2 ≤ (bits b (bits a m).2.2).2.2 := bits_next b (bits a m).2.2
          have hSatA : Sat (bits a m).1 τb := sat_ext hMa hEb hSa
          have hzip : ∀ p ∈ (bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg),
              p.1.prim (bits b (bits a m).2.2).2.2 ∧ p.2.prim (bits b (bits a m).2.2).2.2 := by
            intro p hp
            obtain ⟨h1, h2⟩ := zip_mem _ _ p hp
            obtain ⟨l, hl, hlp⟩ := List.mem_map.mp h2
            refine ⟨ELit.prim_mono (hPa p.1 h1) hnextB, ?_⟩
            rw [← hlp]
            exact ELit.prim_neg (bits b (bits a m).2.2).2.2 l (hPb l hl)
          obtain ⟨τc, hEc, hSc, hSumc, hCarryc, hMentc⟩ := addBits_sat
            ((bits a m).2.1.zip ((bits b (bits a m).2.2).2.1.map ELit.neg)) (.ec true)
            (bits b (bits a m).2.2).2.2 τb
            hzip (prim_ec (bits b (bits a m).2.2).2.2 true)
          refine ⟨τc, ?_, ?_, ?_, ?_⟩
          · exact ext_of_chain (Nat.le_trans hnextA hnextB) (ext_of_chain hnextA hEa hEb) hEc
          · simp only [bits]
            rw [sat_append, sat_append]
            refine ⟨⟨?_, ?_⟩, ?_⟩
            · exact sat_ext hMa (ext_of_chain hnextB hEb hEc) hSa
            · exact sat_ext hMb hEc hSb
            · exact hSc
          · simp only [bits]
            exact hSumc
          · simp only [bits]
            refine mentions_append (mentions_append ?_ ?_) ?_
            · exact mentions_mono hMa (Nat.le_trans hnextB (addBits_next _ _ _))
            · exact mentions_mono hMb (addBits_next _ _ _)
            · exact hMentc
  | tru => intro n m τ hw hty; cases hty
  | fls => intro n m τ hw hty; cases hty
  | not u ihu => intro n m τ hw hty; cases hty
  | eq w a b iha ihb => intro n m τ hw hty; cases hty

/-! ### 7.11b The `eqFold` counter never decreases -/

theorem eqFoldAux_next : ∀ (acc : ELit) (cl : Cnf) (ps : List (ELit × ELit)) (m : Nat),
    m ≤ (eqFoldAux acc cl ps m).2.2
  | _, _, [], m => Nat.le_refl m
  | acc, cl, (x, y) :: rest, m => by
      have h1 : m ≤ (eXnor x y m).2.2 := eXnor_next x y m
      have h2 : (eXnor x y m).2.2 ≤ (eAnd acc (eXnor x y m).2.1 (eXnor x y m).2.2).2.2 :=
        eAnd_next acc (eXnor x y m).2.1 (eXnor x y m).2.2
      simp only [eqFoldAux]
      exact Nat.le_trans (Nat.le_trans h1 h2) (eqFoldAux_next _ _ rest _)

theorem eqFold_next (ps : List (ELit × ELit)) (m : Nat) : m ≤ (eqFold ps m).2.2 := by
  simp only [eqFold]
  exact eqFoldAux_next _ _ ps m

/-! ### 7.12 Countermodel completeness of the propositional encoder (`boolLit`) -/

theorem boolLit_sat (t : Term) :
    ∀ (m : Nat) (τ : Assignment), WidthsOK t → HasTy t .bool →
    ∃ τ', Ext m τ' τ ∧ Sat (boolLit t m).1 τ' ∧
      (boolLit t m).2.1.prim (boolLit t m).2.2 ∧
      (∀ C ∈ (boolLit t m).1, ∀ l ∈ C, PrimVar (boolLit t m).2.2 l.var) := by
  induction t with
  | tru =>
      intro m τ hw hty
      exact ⟨τ, ext_refl m τ, sat_nil τ, prim_ec m true, by intro C hC; exact absurd hC List.not_mem_nil⟩
  | fls =>
      intro m τ hw hty
      exact ⟨τ, ext_refl m τ, sat_nil τ, prim_ec m false, by intro C hC; exact absurd hC List.not_mem_nil⟩
  | not u ihu =>
      intro m τ hw hty
      cases hty with
      | not hb =>
          simp only [WidthsOK] at hw
          obtain ⟨τu, hEu, hSu, hPu, hMu⟩ := ihu m τ hw hb
          refine ⟨τu, hEu, hSu, ?_, ?_⟩
          · simp only [boolLit]
            exact ELit.prim_neg _ _ hPu
          · simp only [boolLit]
            exact hMu
  | eq w a b0 iha ihb =>
      intro m τ hw hty
      cases hty with
      | eq ha hb =>
          simp only [WidthsOK] at hw
          obtain ⟨_, _, hwa, hwb⟩ := hw
          obtain ⟨τa, hEa, hSa, hPa, hMa⟩ := bits_sat a w m τ hwa ha
          obtain ⟨τb, hEb, hSb, hPb, hMb⟩ := bits_sat b0 w (bits a m).2.2 τa hwb hb
          have hnextA : m ≤ (bits a m).2.2 := bits_next a m
          have hnextB : (bits a m).2.2 ≤ (bits b0 (bits a m).2.2).2.2 := bits_next b0 (bits a m).2.2
          have hSatA : Sat (bits a m).1 τb := sat_ext hMa hEb hSa
          have hzip : ∀ p ∈ (bits a m).2.1.zip (bits b0 (bits a m).2.2).2.1,
              p.1.prim (bits b0 (bits a m).2.2).2.2 ∧ p.2.prim (bits b0 (bits a m).2.2).2.2 := by
            intro p hp
            obtain ⟨h1, h2⟩ := zip_mem _ _ p hp
            exact ⟨ELit.prim_mono (hPa p.1 h1) hnextB, hPb p.2 h2⟩
          obtain ⟨τc, hEc, hSc, hPc, hMc⟩ := eqFold_sat
            ((bits a m).2.1.zip (bits b0 (bits a m).2.2).2.1) (bits b0 (bits a m).2.2).2.2 τb hzip
          refine ⟨τc, ?_, ?_, ?_, ?_⟩
          · exact ext_of_chain (Nat.le_trans hnextA hnextB) (ext_of_chain hnextA hEa hEb) hEc
          · simp only [boolLit]
            rw [sat_append, sat_append]
            refine ⟨⟨?_, ?_⟩, ?_⟩
            · exact sat_ext hMa (ext_of_chain hnextB hEb hEc) hSa
            · exact sat_ext hMb hEc hSb
            · exact hSc
          · simp only [boolLit]
            exact hPc
          · simp only [boolLit]
            refine mentions_append (mentions_append ?_ ?_) ?_
            · exact mentions_mono hMa (Nat.le_trans hnextB (eqFold_next _ _))
            · exact mentions_mono hMb (eqFold_next _ _)
            · exact hMc
  | add _ _ _ _ _ => intro m τ hw hty; cases hty
  | sub _ _ _ _ _ => intro m τ hw hty; cases hty
  | var _ _ => intro m τ hw hty; cases hty
  | const _ _ => intro m τ hw hty; cases hty

/-! ### 7.13 Acceptance: countermodel preservation and validity (RV.15) -/

/-- `assertLit l.neg` is satisfied whenever `l` evaluates to `false`. -/
theorem assertLit_neg_sat (l : ELit) (τ : Assignment) (h : l.val τ = false) :
    Sat (assertLit l.neg) τ := by
  cases l with
  | ec b =>
      cases b with
      | false => exact sat_nil τ
      | true => simp [ELit.val_ec] at h
  | ev v =>
      simp only [ELit.val_ev] at h
      simp [assertLit, ELit.neg, Sat, CSat, Lit.eval_not, h]

/-- An explicit, constructive CNF assignment realising a valuation `ρ`: on the
    production variable `vbit x i` it stores bit `i` of `ρ x`, and `false`
    elsewhere.  (RV.23: this replaces the `Classical.choose` witness formerly
    used in `exists_agrees`.) -/
def wordAssign (ρ : Nat → Nat) (v : Nat) : Bool :=
  if v % 2 = 0 then (ρ ((v / 2) / 64)).testBit ((v / 2) % 64) else false

/-- **`wordAssign` agrees with `ρ`.**  Because `vbit x i = 2*(x*64+i)` is even
    and division by `2` then `64` recovers `(x, i)` for `i < 64`, the decoding
    returns `(ρ x).testBit i` at every `vbit x i` with `i < 64`. -/
theorem wordAssign_agrees (ρ : Nat → Nat) : agrees (wordAssign ρ) ρ := by
  intro x i hi
  unfold wordAssign vbit
  have heven : (2 * (x * 64 + i)) % 2 = 0 := by omega
  rw [if_pos heven]
  have hdiv : (2 * (x * 64 + i)) / 2 = x * 64 + i := by omega
  rw [hdiv]
  have hx : (x * 64 + i) / 64 = x := by omega
  have hi' : (x * 64 + i) % 64 = i := by omega
  rw [hx, hi']

/-- Any valuation `ρ` is realised by a **constructive** CNF assignment that
    agrees with it (RV.23: no `Classical.choice`). -/
theorem exists_agrees (ρ : Nat → Nat) : ∃ τ0 : Assignment, agrees τ0 ρ :=
  ⟨wordAssign ρ, wordAssign_agrees ρ⟩

/-- A proposition is valid when it is `true` under every valuation. -/
def Valid (t : Term) : Prop := ∀ ρ : Nat → Nat, evalBool ρ t = some true

/-- **Countermodel preservation (RV.15).**  If `P` evaluates to `false` under `ρ`,
    the encoder's CNF has a satisfying assignment agreeing with `ρ`.  (Its
    contrapositive is the acceptance theorem `rustBlastNeg_valid`.) -/
theorem rustBlastNeg_complete {t : Term} {ρ : Nat → Nat}
    (hty : HasTy t .bool) (hw : WidthsOK t) (hev : evalBool ρ t = some false) :
    ∃ τ, agrees τ ρ ∧ Sat (rustBlastNeg t) τ := by
  obtain ⟨τ0, hτ0⟩ := exists_agrees ρ
  obtain ⟨τ, hExt, hSat, _, _⟩ := boolLit_sat t 0 τ0 hw hty
  have hag : agrees τ ρ := by
    intro x i hi
    rw [hExt (vbit x i) (prim_vbit 0 x i), hτ0 x i hi]
  refine ⟨τ, hag, ?_⟩
  have hblv := boolLit_sound t 0 τ ρ false hw hty hag hev hSat
  rw [rustBlastNeg, sat_append]
  exact ⟨hSat, assertLit_neg_sat (boolLit t 0).2.1 τ hblv⟩

/-- **Acceptance (RV.15b).**  If the encoder's CNF is unsatisfiable, then `t` is
    valid.  (Contrapositive of `rustBlastNeg_complete` + totality of `evalBool`.) -/
theorem rustBlastNeg_valid {t : Term} (hty : HasTy t .bool) (hw : WidthsOK t)
    (hunsat : ¬ ∃ τ, Sat (rustBlastNeg t) τ) : Valid t := by
  intro ρ
  obtain ⟨b, hb⟩ := evalBool_some (ρ := ρ) t hty
  have hbf : b ≠ false := by
    intro hbf
    rw [hbf] at hb
    obtain ⟨τ, _, hSat⟩ := rustBlastNeg_complete hty hw hb
    exact hunsat ⟨τ, hSat⟩
  rw [hb]
  cases b with
  | false => exact absurd rfl hbf
  | true => rfl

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

/-! ### 9.1 New theorems (RV.4 continuation) -/

#check @Ale01b.bitsOf_determine
#check @Ale01b.bitsOf_congr
#check @Ale01b.addBits_sound
#check @Ale01b.eqFoldAux_sound
#check @Ale01b.eqFold_sound
#check @Ale01b.conjEq_zip_iff
#check @Ale01b.bval_lt
#check @Ale01b.bval_neg
#check @Ale01b.bits_eq
#check @Ale01b.addBits_len
#check @Ale01b.bits_length
#check @Ale01b.bits_val
#check @Ale01b.evalBool_some
#check @Ale01b.boolLit_sound
#check @Ale01b.rustBlastNeg_sound

#print axioms Ale01b.bitsOf_determine
#print axioms Ale01b.bitsOf_congr
#print axioms Ale01b.addBits_sound
#print axioms Ale01b.eqFoldAux_sound
#print axioms Ale01b.eqFold_sound
#print axioms Ale01b.conjEq_zip_iff
#print axioms Ale01b.bval_neg
#print axioms Ale01b.bits_eq
#print axioms Ale01b.bits_length
#print axioms Ale01b.bits_val
#print axioms Ale01b.evalBool_some
#print axioms Ale01b.boolLit_sound
#print axioms Ale01b.rustBlastNeg_sound

/-! ### 9.2 Critical-path round (RV.14 / RV.15): representation, extension lemmas, gates -/

#check @Ale01b.vbit_collision
#check @Ale01b.not_widthsOK_var65
#check @Ale01b.widthsOK_var64
#check @Ale01b.prim_vbit
#check @Ale01b.prim_gvar
#check @Ale01b.not_prim_gvar
#check @Ale01b.prim_lit_ne
#check @Ale01b.ELit.prim_neg
#check @Ale01b.ELit.prim_mono
#check @Ale01b.ELit.val_override
#check @Ale01b.Ext
#check @Ale01b.ext_refl
#check @Ale01b.ext_mono
#check @Ale01b.ext_override
#check @Ale01b.ext_of_chain
#check @Ale01b.sat_ext
#check @Ale01b.sat_compose
#check @Ale01b.mentions_append
#check @Ale01b.andCl_sat_iff
#check @Ale01b.xorCl_sat_iff
#check @Ale01b.andCl_mentions
#check @Ale01b.xorCl_mentions
#check @Ale01b.eAnd_next
#check @Ale01b.eXor_next
#check @Ale01b.eOr_next
#check @Ale01b.eMaj_next
#check @Ale01b.eAnd_mentions
#check @Ale01b.eXor_mentions
#check @Ale01b.eOr_mentions
#check @Ale01b.eAnd_sat
#check @Ale01b.eXor_sat
#check @Ale01b.eXnor_sat
#check @Ale01b.eOr_sat
#check @Ale01b.eMaj_sat

#print axioms Ale01b.vbit_collision
#print axioms Ale01b.not_widthsOK_var65
#print axioms Ale01b.prim_vbit
#print axioms Ale01b.prim_gvar
#print axioms Ale01b.not_prim_gvar
#print axioms Ale01b.prim_lit_ne
#print axioms Ale01b.ELit.prim_neg
#print axioms Ale01b.ELit.prim_mono
#print axioms Ale01b.ELit.val_override
#print axioms Ale01b.ext_refl
#print axioms Ale01b.ext_mono
#print axioms Ale01b.ext_override
#print axioms Ale01b.ext_of_chain
#print axioms Ale01b.sat_ext
#print axioms Ale01b.sat_compose
#print axioms Ale01b.mentions_append
#print axioms Ale01b.andCl_sat_iff
#print axioms Ale01b.xorCl_sat_iff
#print axioms Ale01b.andCl_mentions
#print axioms Ale01b.xorCl_mentions
#print axioms Ale01b.eAnd_next
#print axioms Ale01b.eXor_next
#print axioms Ale01b.eOr_next
#print axioms Ale01b.eMaj_next
#print axioms Ale01b.eAnd_mentions
#print axioms Ale01b.eXor_mentions
#print axioms Ale01b.eOr_mentions
#print axioms Ale01b.eAnd_sat
#print axioms Ale01b.eXor_sat
#print axioms Ale01b.eXnor_sat
#print axioms Ale01b.eOr_sat
#print axioms Ale01b.eMaj_sat

/-! ### 9.3 RV.15 completion: fold/word completeness and acceptance -/

#check @Ale01b.mentions_mono
#check @Ale01b.eMaj_mentions
#check @Ale01b.addBits_next
#check @Ale01b.addBits_sat
#check @Ale01b.eqFoldAux_next
#check @Ale01b.eqFold_next
#check @Ale01b.eqFoldAux_sat
#check @Ale01b.eqFold_sat
#check @Ale01b.zip_mem
#check @Ale01b.bits_next
#check @Ale01b.bits_sat
#check @Ale01b.boolLit_sat
#check @Ale01b.assertLit_neg_sat
#check @Ale01b.exists_agrees
#check @Ale01b.wordAssign
#check @Ale01b.wordAssign_agrees
#check @Ale01b.Valid
#check @Ale01b.rustBlastNeg_complete
#check @Ale01b.rustBlastNeg_valid

#print axioms Ale01b.mentions_mono
#print axioms Ale01b.eMaj_mentions
#print axioms Ale01b.addBits_next
#print axioms Ale01b.addBits_sat
#print axioms Ale01b.eqFoldAux_next
#print axioms Ale01b.eqFold_next
#print axioms Ale01b.eqFoldAux_sat
#print axioms Ale01b.eqFold_sat
#print axioms Ale01b.zip_mem
#print axioms Ale01b.bits_next
#print axioms Ale01b.bits_sat
#print axioms Ale01b.boolLit_sat
#print axioms Ale01b.assertLit_neg_sat
#print axioms Ale01b.exists_agrees
#print axioms Ale01b.wordAssign_agrees
#print axioms Ale01b.rustBlastNeg_complete
#print axioms Ale01b.rustBlastNeg_valid
