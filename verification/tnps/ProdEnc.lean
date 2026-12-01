/-
  ProdEnc.lean — a faithful model of `src/native/bitblast.rs` (RV.40 / RV.45).

  This file transcribes the production Rust encoder **exactly**: the
  `(name, width)` interning map, the single `next` counter starting at `1`, the
  gate clause emission order, constant folding (constants never become
  variables), the ripple-carry adder, two's-complement subtraction, the XNOR-and
  equality chain, and the final `top.neg()` assertion.

  Structure:
  * `PLit` — a Rust `Lit` (`Var(i32)` / `Const(bool)`), where the signed integer
    literal is a `G1.Lit` (`.pos v` / `.neg v`);
  * `St` — the mutable state: `next : Nat`, interned source bits, and an
    emission-ordered clause list;
  * the gate functions `andL`/`xorL`/`orL`/`xnorL`/`majL` and the ripple-carry
    `addBitsL`, the equality `eqBitsL`, and `bitsL`/`boolLitL` — all returning
    the freshly emitted clauses (in order), the result literal and the updated
    state;
  * `enc : G1.Term → EncodedCNF` with `numVars = next - 1` (the Rust rule).

  The **empirical** half (byte agreement with the committed fixtures) is an
  `#eval` driver at the bottom; it is not a theorem and does not substitute for
  one.  The proven facts are: the structural `enc_det`, `enc_numVars`; the
  gate-level soundness directions `andL_sat`, `xorL_sat`; the completion-proof
  **invariant foundation** — `ExtBelow` (refl/mono/trans/override), `pval_ext`,
  `AgreesWithState` (+ `agreesWithState_init`), and the freshness-control theorem
  `andC_alias_no_extend`; and the **gate completeness** extensions
  `andL_extend`, `xorL_extend`, `orL_extend`, `xnorL_extend` (each with all the
  Rust folding branches `a = b`, `a = ¬b`, constant operands).  The remaining
  boundary is: `majL_extend` (the composed `or(and,and)` gate — needs the
  state-threading invariants `andL_next_ge`/result-var-below-next that are not yet
  mechanised), and the lift through `addBitsL`/`eqBitsL`/`bitsL`/`boolLitL` to
  `enc_complete`/`enc_valid`.  Those are **NOT proved here**; RV.40 is therefore
  **not closed** (semantics missing), even though the model reproduces both
  fixtures byte for byte.  See `research/receipts/rv40-exact-encoder.md` §12.

  Lean 4 core only: no `sorry`, no `admit`, no `axiom`, no `unsafe`, no
  `native_decide`.
-/

import G1
import G2More

namespace ProdEnc

open G1

/-! ## 1. Rust literals and the encoder state -/

/-- A Rust `Lit`: a signed CNF variable (`G1.Lit`) or a Boolean constant. -/
inductive PLit : Type where
  | pv (l : Lit)
  | pc (b : Bool)
deriving DecidableEq, Repr

namespace PLit

/-- `Lit::neg`. -/
def neg : PLit → PLit
  | .pv l => .pv l.not
  | .pc b => .pc (!b)

/-- `Lit::require_var` — only called on non-constant literals. -/
def reqVar : PLit → Lit
  | .pv l => l
  | .pc _ => Lit.pos 0

@[simp] theorem neg_pv (l : Lit) : (PLit.pv l).neg = .pv l.not := rfl
@[simp] theorem neg_pc (b : Bool) : (PLit.pc b).neg = .pc (!b) := rfl

end PLit

/-- The encoder's mutable state.  `vars` is the interning map from `(name, width)`
    to the word-variable's bit literals (Rust `Blaster::vars`), modelled as an
    association list; `next` is the fresh-variable counter (Rust `Blaster::next`,
    starting at `1`).  The emitted clauses are the return value of each function
    (kept in emission order), so the state itself only needs `next` and `vars`. -/
structure St where
  next : Nat
  vars : List ((Nat × Nat) × List Lit)

/-- The initial state: `next = 1`, empty interning map. -/
def initialSt : St := { next := 1, vars := [] }

/-- Look up the interned bits of `(name, width)`. -/
def lookupVar (x n : Nat) : List ((Nat × Nat) × List Lit) → Option (List Lit)
  | [] => none
  | ((x', n'), bits) :: rest => if x' = x ∧ n' = n then some bits else lookupVar x n rest

/-- Allocate `n` fresh variables (bits `0 … n-1`), in order, advancing `next`. -/
def allocBits (s : St) (n : Nat) : List Lit × St :=
  ((List.range n).map (fun i => Lit.pos (s.next + i)), { s with next := s.next + n })

/-! ## 2. Gate layer — transcriptions of `Blaster::{and,xor,xnor,or,majority}`

  Clause shapes and the **order in which they are emitted** follow the Rust
  exactly.  `xnor` is `xor` then negation of the result literal (Rust
  `self.xor(a,b).neg`), so it emits the four XOR clauses and returns the negated
  literal — it is *not* the 4-clause "xnor gate" (`G1.xnorC`), which would differ
  byte-for-byte.  `or` is `and(a.neg, b.neg)` then negation (Rust
  `self.and(a.neg, b.neg).neg`). -/

/-- `Blaster::and`. -/
def andL (a b : PLit) (s : St) : Cnf × PLit × St :=
  if a = b then ([], a, s)
  else if a = b.neg then ([], PLit.pc false, s)
  else
    match a, b with
    | .pc false, _ | _, .pc false => ([], PLit.pc false, s)
    | .pc true, x | x, .pc true => ([], x, s)
    | .pv x, .pv y => (andC x y s.next, PLit.pv (Lit.pos s.next), { s with next := s.next + 1 })

/-- `Blaster::xor`. -/
def xorL (a b : PLit) (s : St) : Cnf × PLit × St :=
  if a = b then ([], PLit.pc false, s)
  else if a = b.neg then ([], PLit.pc true, s)
  else
    match a, b with
    | .pc false, x | x, .pc false => ([], x, s)
    | .pc true, x | x, .pc true => ([], x.neg, s)
    | .pv x, .pv y => (xorC x y s.next, PLit.pv (Lit.pos s.next), { s with next := s.next + 1 })

/-- `Blaster::or` — `and(a.neg, b.neg)` then negation. -/
def orL (a b : PLit) (s : St) : Cnf × PLit × St :=
  let r := andL a.neg b.neg s
  (r.1, r.2.1.neg, r.2.2)

/-- `Blaster::xnor` — `xor(a, b)` then negation. -/
def xnorL (a b : PLit) (s : St) : Cnf × PLit × St :=
  let r := xorL a b s
  (r.1, r.2.1.neg, r.2.2)

/-- `Blaster::majority` — `or(and a b, and c (xor a b))`. -/
def majL (a b c : PLit) (s : St) : Cnf × PLit × St :=
  let r1 := andL a b s
  let r2 := xorL a b r1.2.2
  let r3 := andL c r2.2.1 r2.2.2
  let r4 := orL r1.2.1 r3.2.1 r3.2.2
  (r1.1 ++ r2.1 ++ r3.1 ++ r4.1, r4.2.1, r4.2.2)

/-! ## 3. Ripple-carry adder, equality chain, `bits`, `bool_lit` -/

/-- `Blaster::add_bits`: `s = x ⊕ y ⊕ c`, `c' = majority x y c`, LSB first. -/
def addBitsL : List (PLit × PLit) → PLit → St → Cnf × List PLit × PLit × St
  | [], carry, s => ([], [], carry, s)
  | (x, y) :: rest, carry, s =>
      let r1 := xorL x y s
      let r2 := xorL r1.2.1 carry r1.2.2
      let r3 := majL x y carry r2.2.2
      let rt := addBitsL rest r3.2.1 r3.2.2
      (r1.1 ++ r2.1 ++ r3.1 ++ rt.1, r2.2.1 :: rt.2.1, rt.2.2.1, rt.2.2.2)

/-- `Blaster::eq_bits`: left-to-right XNOR-and accumulation. -/
def eqBitsL : List (PLit × PLit) → PLit → St → Cnf × PLit × St
  | [], acc, s => ([], acc, s)
  | (x, y) :: rest, acc, s =>
      let r1 := xnorL x y s
      let r2 := andL acc r1.2.1 r1.2.2
      let rt := eqBitsL rest r2.2.1 r2.2.2
      (r1.1 ++ r2.1 ++ rt.1, rt.2.1, rt.2.2)

/-- `Blaster::bits`: the bit literals of a word term.  `var`-bits are interned
    on first use; `const` bits are folded constants. -/
def bitsL : Term → St → Cnf × List PLit × St
  | .var n x, s =>
      match lookupVar x n s.vars with
      | some bits => ([], bits.map PLit.pv, s)
      | none =>
          let r := allocBits s n
          let s' := { r.2 with vars := ((x, n), r.1) :: r.2.vars }
          ([], r.1.map PLit.pv, s')
  | .const n v, s => ([], (List.range n).map (fun i => PLit.pc (v.testBit i)), s)
  | .add n a b, s =>
      let r1 := bitsL a s
      let r2 := bitsL b r1.2.2
      let r3 := addBitsL (r1.2.1.zip r2.2.1) (PLit.pc false) r2.2.2
      (r1.1 ++ r2.1 ++ r3.1, r3.2.1, r3.2.2.2)
  | .sub n a b, s =>
      let r1 := bitsL a s
      let r2 := bitsL b r1.2.2
      let r3 := addBitsL (r1.2.1.zip (r2.2.1.map PLit.neg)) (PLit.pc true) r2.2.2
      (r1.1 ++ r2.1 ++ r3.1, r3.2.1, r3.2.2.2)
  | _, s => ([], [], s)

/-- `Blaster::bool_lit`. -/
def boolLitL : Term → St → Cnf × PLit × St
  | .tru, s => ([], PLit.pc true, s)
  | .fls, s => ([], PLit.pc false, s)
  | .not t, s =>
      let r := boolLitL t s
      (r.1, r.2.1.neg, r.2.2)
  | .eq n a b, s =>
      let r1 := bitsL a s
      let r2 := bitsL b r1.2.2
      let r3 := eqBitsL (r1.2.1.zip r2.2.1) (PLit.pc true) r2.2.2
      (r1.1 ++ r2.1 ++ r3.1, r3.2.1, r3.2.2)
  | _, s => ([], PLit.pc false, s)

/-! ## 4. `bitblast` and the encoded CNF (RV.45) -/

/-- The encoder's output: a variable count and a clause list. -/
structure EncodedCNF where
  numVars : Nat
  clauses : List Clause

/-- The final assertion of `¬top` (Rust `match top.neg() { … }`). -/
def assertNeg (top : PLit) : Cnf :=
  match top.neg with
  | .pc false => [[]]
  | .pc true => []
  | .pv l => [[l]]

/-- **`enc P`** — bit-blast `P` and assert its negation.  `numVars = next - 1`
    exactly as in `bitblast.rs`. -/
def enc (P : Term) : EncodedCNF :=
  let r := boolLitL P initialSt
  { numVars := r.2.2.next - 1, clauses := r.1 ++ assertNeg r.2.1 }

/-! ## 5. Canonical DIMACS rendering (matches `Cnf::to_dimacs`) -/

def litToString : Lit → String
  | .pos v => toString v
  | .neg v => "-" ++ toString v

def clauseToString (c : Clause) : String :=
  c.foldl (fun acc l => acc ++ litToString l ++ " ") "" ++ "0\n"

def toDimacs (e : EncodedCNF) : String :=
  "p cnf " ++ toString e.numVars ++ " " ++ toString e.clauses.length ++ "\n"
    ++ e.clauses.foldl (fun acc c => acc ++ clauseToString c) ""

/-! ## 6. Structural theorems -/

/-- Determinism: `enc` is a function, so a given term has a unique encoded CNF. -/
theorem enc_det (t : Term) {c c' : EncodedCNF} (h : enc t = c) (h' : enc t = c') : c = c' :=
  h.symm.trans h'

/-- The reported variable count is the Rust rule `next - 1`. -/
theorem enc_numVars (t : Term) : (enc t).numVars = (boolLitL t initialSt).2.2.next - 1 := rfl

/-! ## 6b. Gate-layer soundness (transcribed `Blaster::and`/`xor`)

  These are the exact truth conditions of the emitted gate clauses: under any
  satisfying assignment the result literal carries `a ∧ b` (resp. `a ⊕ b`).
  They are the soundness half of the two-direction gate correspondence; the
  completeness half (assignment extension) is not yet proved — see the receipt. -/

/-- The Boolean value of a Rust literal under a CNF assignment. -/
def pval (τ : Assignment) : PLit → Bool
  | .pv l => l.eval τ
  | .pc b => b

@[simp] theorem pval_pv (τ : Assignment) (l : Lit) : pval τ (.pv l) = l.eval τ := rfl
@[simp] theorem pval_pc (τ : Assignment) (b : Bool) : pval τ (.pc b) = b := rfl

@[simp] theorem pval_neg (τ : Assignment) (x : PLit) : pval τ x.neg = !(pval τ x) := by
  cases x with
  | pv l => simp [PLit.neg, pval, Lit.eval_not]
  | pc b => cases b <;> simp [PLit.neg, pval]

/-- `Blaster::and` soundness: a satisfying assignment makes the result literal
    carry `a ∧ b`. -/
theorem andL_sat (a b : PLit) (s : St) (τ : Assignment)
    (h : Sat (andL a b s).1 τ) : pval τ (andL a b s).2.1 = (pval τ a && pval τ b) := by
  unfold andL at h ⊢
  by_cases h1 : a = b
  · rw [if_pos h1] at h ⊢; subst h1; simp
  · rw [if_neg h1] at h ⊢
    by_cases h2 : a = b.neg
    · rw [if_pos h2] at h ⊢; subst h2; simp [pval_neg]
    · rw [if_neg h2] at h ⊢
      cases a with
      | pc ba => cases ba <;> (cases b with
        | pc bb => cases bb <;> simp_all [pval]
        | pv y => simp_all [pval])
      | pv x => cases b with
        | pc bb => cases bb <;> simp_all [pval]
        | pv y => exact (sat_andC x y s.next τ).mp h

/-- `Blaster::xor` soundness: a satisfying assignment makes the result literal
    carry `a ⊕ b`. -/
theorem xorL_sat (a b : PLit) (s : St) (τ : Assignment)
    (h : Sat (xorL a b s).1 τ) : pval τ (xorL a b s).2.1 = Bool.xor (pval τ a) (pval τ b) := by
  unfold xorL at h ⊢
  by_cases h1 : a = b
  · rw [if_pos h1] at h ⊢; subst h1; simp [Bool.xor]
  · rw [if_neg h1] at h ⊢
    by_cases h2 : a = b.neg
    · rw [if_pos h2] at h ⊢; subst h2; simp [pval_neg, Bool.xor]
    · rw [if_neg h2] at h ⊢
      cases a with
      | pc ba => cases ba <;> (cases b with
        | pc bb => cases bb <;> simp_all [pval, Bool.xor]
        | pv y => simp_all [pval, Bool.xor])
      | pv x => cases b with
        | pc bb => cases bb <;> simp_all [pval, Bool.xor]
        | pv y => exact (sat_xorC x y s.next τ).mp h

/-! ## 6c. Invariant foundation (RV.49)

  The completion (countermodel-preservation) proof threads a single assignment
  that assigns every variable `< next` and satisfies everything emitted so far.
  The two predicates below are its contract:
  * `ExtBelow k τ' τ` — the extended assignment agrees with the old one on every
    variable `< k` (so old values are preserved when a fresh gate is added);
  * `AgreesWithState s τ ρ` — relative to the **final interned map**, the CNF
    assignment `τ` carries the `i`-th bit of `ρ x` on each interned word bit.

  These are proved below, together with `pval_ext` (values are preserved under
  `ExtBelow`) and `agreesWithState_init`.  The gate-level *completeness* (the
  per-gate extension producing a satisfying assignment) and the lift through
  `addBitsL`/`eqBitsL`/`bitsL`/`boolLitL` to `enc_complete`/`enc_valid` are the
  declared boundary — see the receipt; they are **not** proved here. -/

/-- `ExtBelow k τ' τ`: `τ'` agrees with `τ` on every variable `< k`. -/
def ExtBelow (k : Nat) (τ' τ : Assignment) : Prop := ∀ v, v < k → τ' v = τ v

theorem extBelow_refl (k : Nat) (τ : Assignment) : ExtBelow k τ τ := fun _ _ => rfl

theorem extBelow_mono {k k' : Nat} (h : k' ≤ k) {τ' τ : Assignment}
    (e : ExtBelow k τ' τ) : ExtBelow k' τ' τ :=
  fun v hv => e v (Nat.lt_of_lt_of_le hv h)

theorem extBelow_trans {k : Nat} {τ₁ τ₂ τ₃ : Assignment}
    (h1 : ExtBelow k τ₂ τ₁) (h2 : ExtBelow k τ₃ τ₂) : ExtBelow k τ₃ τ₁ :=
  fun v hv => (h2 v hv).trans (h1 v hv)

/-- Overriding the variable `k` itself preserves agreement below `k`. -/
theorem extBelow_override {k : Nat} (τ : Assignment) (b : Bool) :
    ExtBelow k (override τ k b) τ :=
  fun v hv => override_ne τ k b (by omega)

/-- A literal below `k` evaluates the same under an `ExtBelow k` extension. -/
theorem lit_eval_ext {k : Nat} {τ' τ : Assignment} (h : ExtBelow k τ' τ)
    (l : Lit) (hl : l.var < k) : l.eval τ' = l.eval τ := by
  cases l with
  | pos v => simp only [Lit.eval_pos]; exact h v hl
  | neg v => simp only [Lit.eval_neg]; rw [h v hl]

/-- A Rust literal whose variables are all `< k`. -/
def VarsBelow (k : Nat) : PLit → Prop
  | .pv l => l.var < k
  | .pc _ => True

/-- The value of a below-`k` literal is preserved under an `ExtBelow k`
    extension. -/
theorem pval_ext {k : Nat} {τ' τ : Assignment} (h : ExtBelow k τ' τ)
    (l : PLit) (hl : VarsBelow k l) : pval τ' l = pval τ l := by
  cases l with
  | pc b => rfl
  | pv l => exact lit_eval_ext h l hl

/-- Agreement of a CNF assignment with the term valuation, **relative to the
    state's interning map**: each interned word bit carries the corresponding
    bit of `ρ x`. -/
def AgreesWithState (s : St) (τ : Assignment) (ρ : Nat → Nat) : Prop :=
  ∀ (x w : Nat) (bits : List Lit), lookupVar x w s.vars = some bits →
    ∀ (i : Nat) (l : Lit), bits[i]? = some l → l.eval τ = (ρ x).testBit i

/-- The initial (empty) interning map vacuously agrees with any `ρ`. -/
theorem agreesWithState_init (τ : Assignment) (ρ : Nat → Nat) :
    AgreesWithState initialSt τ ρ := by
  intro x w bits h
  simp [initialSt, lookupVar] at h

/-- **Freshness is load-bearing.**  If the `and` gate's output aliased one of
    its inputs (`v`), then for some valuation no extension preserving the old
    variables (`ExtBelow (v+1)`) can satisfy the gate.  Concretely, with
    `w < v`, `τ v = true`, `τ w = false`, `andC (pos v) (pos w) v` has no
    `ExtBelow (v+1)`-extension — the gate equation would force `true = false`.
    This is why the encoder's `next` counter must be strictly above every
    variable it has emitted. -/
theorem andC_alias_no_extend (v w : Nat) (τ : Assignment)
    (hwv : w < v) (hv : τ v = true) (hw : τ w = false) :
    ¬ ∃ τ' : Assignment, ExtBelow (v + 1) τ' τ ∧ Sat (andC (Lit.pos v) (Lit.pos w) v) τ' := by
  rintro ⟨τ', hext, hsat⟩
  have hv' : τ' v = true := by rw [hext v (by omega)]; exact hv
  have hw' : τ' w = false := by rw [hext w (by omega)]; exact hw
  have heq := (sat_andC (Lit.pos v) (Lit.pos w) v τ').mp hsat
  simp only [Lit.eval_pos] at heq
  rw [hv', hw'] at heq
  simp at heq

/-! ## 6d. Gate completeness — the per-gate extension lemmas (RV.49 cont.)

  For each gate, given that every input variable is below `s.next` (`VarsBelow`),
  there is an assignment `τ'` that agrees with `τ` on every old variable
  (`ExtBelow s.next`) and satisfies the freshly emitted clauses, with the result
  literal carrying the gate's Boolean function.  The folding branches of the
  Rust `and`/`xor` (`a = b`, `a = ¬b`, constant operands) emit nothing and return
  a value that already equals the function — the witness is `τ` itself.  The
  gate branch extends by `override τ s.next (...)` (`extBelow_override`), so the
  extension never disturbs an old variable. -/

/-- `x && x = x`. -/
theorem band_self (x : Bool) : (x && x) = x := by cases x <;> rfl

/-- `!x && x = false`. -/
theorem bnot_and (x : Bool) : (!x && x) = false := by cases x <;> rfl

/-- `VarsBelow` is monotone in the counter. -/
theorem VarsBelow_mono {k k' : Nat} (h : k ≤ k') {a : PLit} (ha : VarsBelow k a) :
    VarsBelow k' a := by
  cases a with
  | pc _ => trivial
  | pv l => exact Nat.lt_of_lt_of_le ha h

/-- Negation preserves `VarsBelow`. -/
theorem VarsBelow_neg {k : Nat} {a : PLit} (h : VarsBelow k a) : VarsBelow k a.neg := by
  cases a with
  | pc b => trivial
  | pv l =>
      show l.not.var < k
      rw [Lit.var_not]
      exact h

/-- **Gate completeness: `and`.**  There is a satisfying extension. -/
theorem andL_extend (a b : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (andL a b s).1 τ'
      ∧ pval τ' (andL a b s).2.1 = (pval τ' a && pval τ' b) := by
  unfold andL
  by_cases h1 : a = b
  · rw [if_pos h1]; subst h1
    exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp⟩
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; subst h2
      exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval_pc, pval_neg]⟩
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b with
          | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
          | pv y => exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
        | true => cases b with
          | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
          | pv y => exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
      | pv x => cases b with
        | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval]⟩
        | pv y =>
          have ha' : x.var < s.next := ha
          have hb' : y.var < s.next := hb
          refine ⟨override τ s.next (x.eval τ && y.eval τ), extBelow_override τ _, ?_, ?_⟩
          · rw [sat_andC, override_same, lit_eval_ext (extBelow_override τ _) x ha',
                lit_eval_ext (extBelow_override τ _) y hb']
          · simp only [pval_pv, Lit.eval_pos, override_same]
            rw [lit_eval_ext (extBelow_override τ _) x ha',
                lit_eval_ext (extBelow_override τ _) y hb']

/-- **Gate completeness: `xor`.** -/
theorem xorL_extend (a b : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (xorL a b s).1 τ'
      ∧ pval τ' (xorL a b s).2.1 = Bool.xor (pval τ' a) (pval τ' b) := by
  unfold xorL
  by_cases h1 : a = b
  · rw [if_pos h1]; subst h1
    exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
  · rw [if_neg h1]
    by_cases h2 : a = b.neg
    · rw [if_pos h2]; subst h2
      exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval_pc, pval_neg, Bool.xor]⟩
    · rw [if_neg h2]
      cases a with
      | pc ba => cases ba with
        | false => cases b with
          | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
          | pv y => exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
        | true => cases b with
          | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
          | pv y => exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
      | pv x => cases b with
        | pc bb => cases bb <;> exact ⟨τ, extBelow_refl _ _, by simp [Sat], by simp [pval, Bool.xor]⟩
        | pv y =>
          have ha' : x.var < s.next := ha
          have hb' : y.var < s.next := hb
          refine ⟨override τ s.next (Bool.xor (x.eval τ) (y.eval τ)), extBelow_override τ _, ?_, ?_⟩
          · rw [sat_xorC, override_same, lit_eval_ext (extBelow_override τ _) x ha',
                lit_eval_ext (extBelow_override τ _) y hb']
          · simp only [pval_pv, Lit.eval_pos, override_same]
            rw [lit_eval_ext (extBelow_override τ _) x ha',
                lit_eval_ext (extBelow_override τ _) y hb']

/-- **Gate completeness: `or`** (`or = and(a.neg,b.neg).neg`, so this is
    `andL_extend` under negation). -/
theorem orL_extend (a b : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (orL a b s).1 τ'
      ∧ pval τ' (orL a b s).2.1 = (pval τ' a || pval τ' b) := by
  unfold orL
  obtain ⟨τ', hext, hsat, hval⟩ :=
    andL_extend a.neg b.neg s τ (VarsBelow_neg ha) (VarsBelow_neg hb)
  exact ⟨τ', hext, hsat, by
    rw [pval_neg, hval, pval_neg, pval_neg]
    cases h1 : pval τ' a <;> cases h2 : pval τ' b <;> simp_all⟩

/-- **Gate completeness: `xnor`** (`xnor = xor(a,b).neg`). -/
theorem xnorL_extend (a b : PLit) (s : St) (τ : Assignment)
    (ha : VarsBelow s.next a) (hb : VarsBelow s.next b) :
    ∃ τ' : Assignment, ExtBelow s.next τ' τ ∧ Sat (xnorL a b s).1 τ'
      ∧ pval τ' (xnorL a b s).2.1 = (pval τ' a == pval τ' b) := by
  unfold xnorL
  obtain ⟨τ', hext, hsat, hval⟩ := xorL_extend a b s τ ha hb
  exact ⟨τ', hext, hsat, by
    rw [pval_neg, hval]
    cases h1 : pval τ' a <;> cases h2 : pval τ' b <;> simp_all [Bool.xor]⟩

end ProdEnc

/-! ## 7. Empirical half — byte agreement with the committed fixtures

  This is **not** a theorem.  It parses each certificate's proposition, encodes it
  with `enc`, and compares the canonical DIMACS and the clause list against the
  committed CNF blob.  A mismatch is reported (first differing clause), never
  "fixed" by adjusting the model or the fixture. -/

namespace ProdEnc

def u8ToFin (u : UInt8) : Fin 256 := ⟨u.toNat, u.toNat_lt⟩

def blobHex (content : String) (kind : String) : Option String :=
  ((content.splitOn "\n").filterMap (fun line =>
    match line.splitOn " " with
    | ["blob", k, _d, _n, hex] => if k == kind then some hex else none
    | _ => none)).head?

partial def namesOf : G2More.RawTerm → List G2.Str
  | .tru => []
  | .fls => []
  | .not t => namesOf t
  | .eq _ a b => namesOf a ++ namesOf b
  | .add _ a b => namesOf a ++ namesOf b
  | .sub _ a b => namesOf a ++ namesOf b
  | .var _ nm => [nm]
  | .const _ _ => []

def nameIdx (nm : G2.Str) : List G2.Str → Nat
  | [] => 0
  | y :: ys => if nm = y then 0 else 1 + nameIdx nm ys

def toG1 (nm : G2.Str → Nat) : G2More.RawTerm → G1.Term
  | .tru => .tru
  | .fls => .fls
  | .not t => .not (toG1 nm t)
  | .eq w a b => .eq w (toG1 nm a) (toG1 nm b)
  | .add w a b => .add w (toG1 nm a) (toG1 nm b)
  | .sub w a b => .sub w (toG1 nm a) (toG1 nm b)
  | .var w name => .var w (nm name)
  | .const w v => .const w v

def g2LitToG1 (l : G2.Lit) : G1.Lit :=
  if l.neg then G1.Lit.neg l.mag.val else G1.Lit.pos l.mag.val

def g2Clause (c : List G2.Lit) : G1.Clause := List.map g2LitToG1 c

def firstDiff : Nat → List G1.Clause → List G1.Clause →
    Option (Nat × Option G1.Clause × Option G1.Clause)
  | _, [], [] => none
  | i, [], (b :: _) => some (i, none, some b)
  | i, (a :: _), [] => some (i, some a, none)
  | i, (a :: as), (b :: bs) => if a = b then firstDiff (i + 1) as bs else some (i, some a, some b)

def propOf (c : G2More.RCert) : Option G2More.RawTerm :=
  c.steps.findSome? (fun s => match s.rule with
    | .bitblast _ _ => some s.concl.val.val
    | _ => none)

def report (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  match blobHex content "cnf", G2More.parseCertLoose content.toList with
  | some hex, some cert =>
    let bytes := (Sha256.bytesOfHex hex.toList).map u8ToFin
    let blobStr := String.ofList (bytes.map (fun b => Char.ofNat b.toNat))
    match G2More.parseCnf blobStr.toList, propOf cert with
    | some tyc, some raw =>
      let fclauses := tyc.val.clauses.map g2Clause
      let nm : G2.Str → Nat := fun s => nameIdx s (namesOf raw)
      let P := toG1 nm raw
      let e := enc P
      let dimacs := toDimacs e
      IO.println s!"{path}:"
      IO.println s!"  proposition = {repr raw}"
      IO.println s!"  model numVars={e.numVars} clauses={e.clauses.length}   fixture numVars={tyc.val.numVars} clauses={fclauses.length}"
      IO.println s!"  dimacs byte-equal = {dimacs == blobStr}"
      match firstDiff 0 e.clauses fclauses with
      | none => IO.println "  clauses: EQUAL (all clauses agree)"
      | some (i, m, f) =>
          IO.println s!"  FIRST DIFF at clause {i}:"
          IO.println s!"    model:   {m.map clauseToString}"
          IO.println s!"    fixture: {f.map clauseToString}"
    | _, _ => IO.println s!"{path}: CNF/prop parse failed"
  | _, _ => IO.println s!"{path}: blob/cert parse failed"

end ProdEnc

#eval ProdEnc.report "../../tests/fixtures/native/add_comm_8.cert"
#eval ProdEnc.report "../../tests/fixtures/native/sub_add_64.cert"

#check @ProdEnc.enc_det
#check @ProdEnc.enc_numVars

#check @ProdEnc.andL_sat
#check @ProdEnc.xorL_sat
#print axioms ProdEnc.enc_det
#print axioms ProdEnc.enc_numVars
#print axioms ProdEnc.andL_sat
#print axioms ProdEnc.xorL_sat

#check @ProdEnc.extBelow_override
#check @ProdEnc.pval_ext
#check @ProdEnc.agreesWithState_init
#check @ProdEnc.andC_alias_no_extend
#print axioms ProdEnc.extBelow_override
#print axioms ProdEnc.pval_ext
#print axioms ProdEnc.agreesWithState_init
#print axioms ProdEnc.andC_alias_no_extend

#check @ProdEnc.andL_extend
#check @ProdEnc.xorL_extend
#check @ProdEnc.orL_extend
#check @ProdEnc.xnorL_extend
#print axioms ProdEnc.andL_extend
#print axioms ProdEnc.xorL_extend
#print axioms ProdEnc.orL_extend
#print axioms ProdEnc.xnorL_extend
