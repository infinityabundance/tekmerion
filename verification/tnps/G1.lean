/-
  G1.lean — the bit-blaster equivalence (trusted-base gap G1), for a fragment.

  This file is a self-contained Lean 4.29+ **core-only** development.  It
  imports nothing (no Mathlib, no `lake`, no network), contains no `sorry`, no
  `admit`, no `axiom` declaration, no `unsafe`, and no `native_decide`.

  WHAT IS PROVED HERE (and what is not)
  -------------------------------------
  The target is the encoder in `src/native/bitblast.rs` for the term grammar of
  `src/native/logic.rs` (`verification/tnps/Tnps.lean` Part 1):

    Boolean terms:  tru | fls | not | eq n a b
    word terms:     var n x | const n v | add n a b | sub n a b

  This file discharges, completely and machine-checked:

    M1  the Tseitin gate layer: AND, XOR, XNOR (equality of two bits),
        ITE/mux and 3-input majority.  For each gate `sat_*` is an iff, hence
        the soundness direction (any satisfying CNF assignment makes the gate
        output equal the Boolean function of its inputs), and `extend_*` is the
        completeness direction (every assignment to the inputs extends to a
        satisfying CNF assignment with the output correct).
    M2  `blastEq`: equality of two width-`n` bit-vectors — `n` XNOR gates whose
        outputs feed a binary AND chain, with the accumulator asserted true.
        `blastEq_equiv`, `blastEq_sound`, `blastEq_complete` are the
        two-direction correspondence against the width-modular value semantics
        (`σ x % 2^n = σ y % 2^n`), under the explicit agreement relation
        `Agrees`.
    M5  the width/identifier/bit naming function `encWord`, proved injective
        (`encWord_inj`) and disjoint from the auxiliary gate namespace `av`
        (`encWord_ne_av`).

  **M3 and M4 are NOT DONE.**  The ripple-carry addition encoder (including the
  carry auxiliary variables), two's-complement subtraction as `a + ¬b + 1`, and
  the composition into a single `blast : Term → Cnf` over
  `tru, fls, not, eq, add, sub, var, const` are not defined and not stated in
  this file.  No theorem below mentions them.  The boundary is restated in the
  `NOT DONE` block near the end and in
  `research/receipts/xi-g2-blast-fragment.md`.

  WIDTH BOUND (M5 caveat).  `src/native/logic.rs` (`check_width`) enforces
  `1 ≤ width ≤ 64`.  The injectivity proof and the equality theorem in this
  file make **no width assumption at all**: `encWord_inj` holds for every
  `n`, and `blastEq_equiv` holds for every `n ≥ 0` (the `n = 0` case is the
  vacuous equality).  This is strictly stronger than the `1..=64` the Rust code
  enforces, so the Rust bound is not assumed anywhere.  Concretely, the Rust
  encoder names a bit by `(width, name, bit index)`; `encWord` is exactly that
  naming function, and its injectivity is what guarantees that distinct bits of
  distinct `(width, name)` pairs receive distinct CNF variables — without it the
  completeness witness `wordAssign` (which decodes a variable number back to its
  `(width, name, bit)` triple) would not be well defined.

  MODELLING DEVIATIONS from `bitblast.rs` (deliberate; argued in the receipt):
    * constants are not folded during gate construction; a `const` occurrence is
      encoded as fresh variables pinned by unit clauses.  Consequently no gate
      ever sees a constant operand (as in Rust), but the clause set is not the
      Rust clause set.
    * `majority` is modelled as one 6-clause Tseitin gate, whereas Rust builds
      `or(and(a,b), and(c, xor(a,b)))` from binary gates.
    * the equality accumulator is a binary AND chain seeded at a variable pinned
      to true (`av n`), whereas Rust seeds it at `Const(true)`.
    * `blastEq` asserts the equality proposition *positively* (the final
      accumulator is forced true); `bitblast.rs`'s `bitblast` asserts its
      negation, so that UNSAT means valid.  The two forms differ by one literal;
      we prove the positive form.
    * variable numbering is this model's own (`encWord` even, `av` odd); the
      byte-level variable numbering of `bitblast.rs` is not reproduced.
    * the emitted CNF is a list of clauses over `Nat`-indexed literals; the
      `Cnf { num_vars, clauses }` header and the DIMACS rendering are not
      modelled.
    * the term grammar and evaluator of `Tnps.lean` are not imported (to keep
      this file free of build artefacts); `blastEq_equiv` is stated against a
      valuation `σ : Nat → Nat` and `Nat.testBit`, which is the same
      width-modular semantics for the equality fragment.  A formal identity with
      `Tnps.eval` is not proved.
-/

namespace G1

/-! ## Part 0 — literals, clauses, CNF and satisfaction -/

/-- A DIMACS-style literal.  The Rust encoder uses `i32` with a sign; here the
    polarity is a constructor and the variable is a `Nat`.  `Lit.var` and
    `Lit.not` realise the `|l|` / `-l` operations. -/
inductive Lit : Type where
  | pos (v : Nat)
  | neg (v : Nat)
deriving DecidableEq, Repr

namespace Lit

/-- Truth of a literal under a total CNF assignment `α : Nat → Bool`. -/
def eval (α : Nat → Bool) : Lit → Bool
  | .pos v => α v
  | .neg v => !α v

/-- The underlying CNF variable. -/
def var : Lit → Nat
  | .pos v => v
  | .neg v => v

/-- Literal negation. -/
def not : Lit → Lit
  | .pos v => .neg v
  | .neg v => .pos v

@[simp] theorem eval_pos (α : Nat → Bool) (v : Nat) : (pos v).eval α = α v := rfl
@[simp] theorem eval_neg (α : Nat → Bool) (v : Nat) : (neg v).eval α = !α v := rfl
@[simp] theorem eval_not (α : Nat → Bool) (l : Lit) : (l.not).eval α = !(l.eval α) := by
  cases l <;> simp [not, eval]
@[simp] theorem var_not (l : Lit) : l.not.var = l.var := by cases l <;> rfl
@[simp] theorem not_not (l : Lit) : l.not.not = l := by cases l <;> rfl

end Lit

abbrev Clause := List Lit
abbrev Cnf := List Clause
/-- A total CNF assignment. -/
abbrev Assignment := Nat → Bool

/-- A clause is satisfied when one of its literals is true.  Written
    recursively, so that the clause lists of the gate encodings reduce
    definitionally. -/
def CSat : Clause → Assignment → Prop
  | [], _ => False
  | l :: C, α => l.eval α = true ∨ CSat C α

/-- A CNF is satisfied when every clause is satisfied. -/
def Sat : Cnf → Assignment → Prop
  | [], _ => True
  | C :: F, α => CSat C α ∧ Sat F α

/-- Satisfiability of a CNF. -/
def Satis (F : Cnf) : Prop := ∃ α, Sat F α

theorem sat_nil (α : Assignment) : Sat [] α := trivial

/-- `CSat` as the usual existential over the clause. -/
theorem csat_exists (C : Clause) (α : Assignment) :
    CSat C α ↔ ∃ l, l ∈ C ∧ l.eval α = true := by
  induction C with
  | nil => simp [CSat]
  | cons l C ih =>
      simp only [CSat, List.mem_cons]
      constructor
      · rintro (h | h)
        · exact ⟨l, Or.inl rfl, h⟩
        · obtain ⟨x, hx, hv⟩ := ih.mp h
          exact ⟨x, Or.inr hx, hv⟩
      · rintro ⟨x, hx, hv⟩
        rcases hx with rfl | hx
        · exact Or.inl hv
        · exact Or.inr (ih.mpr ⟨x, hx, hv⟩)

/-- `Sat` as the usual universal over the clause list. -/
theorem sat_forall (F : Cnf) (α : Assignment) :
    Sat F α ↔ ∀ C, C ∈ F → CSat C α := by
  induction F with
  | nil => simp [Sat]
  | cons C F ih =>
      simp only [Sat, List.mem_cons]
      constructor
      · rintro ⟨h1, h2⟩ D (rfl | hD)
        · exact h1
        · exact ih.mp h2 D hD
      · intro h
        exact ⟨h C (Or.inl rfl), ih.mpr (fun D hD => h D (Or.inr hD))⟩

/-- Every clause of `F` is satisfied.  (The `C ∈ F → CSat C α` reading.) -/
theorem sat_mem {F : Cnf} {α : Assignment} {C : Clause} (h : Sat F α) (hm : C ∈ F) :
    CSat C α :=
  (sat_forall F α).mp h C hm

/-- Satisfaction of an appended CNF splits. -/
theorem sat_append (F G : Cnf) (α : Assignment) : Sat (F ++ G) α ↔ Sat F α ∧ Sat G α := by
  induction F with
  | nil => simp [Sat]
  | cons D F ih =>
      simp only [Sat, List.cons_append, ih]
      constructor
      · rintro ⟨h1, h2, h3⟩
        exact ⟨⟨h1, h2⟩, h3⟩
      · rintro ⟨⟨h1, h2⟩, h3⟩
        exact ⟨h1, h2, h3⟩

/-! ## Part 1 (M5) — width-indexed variable names, injective

  The Rust encoder names a bit of a word variable by `(width, name, bit index)`.
  Here the naming function `encWord` is a triple pairing into `Nat`, and it is
  **injective** (`encWord_inj`).  Auxiliary gate variables live in a disjoint
  (odd) namespace `av`, so a fresh gate variable can never collide with a
  word bit (`encWord_ne_av`).  The proof holds for *every* width `n`, not only
  `1 ≤ n ≤ 64`, which is strictly stronger than the bound the Rust code
  enforces. -/

/-- Cantor-style pairing with the triangular number doubled so that no division
    appears: `pr a b = (a+b)(a+b+1) + 2a`.  For `s = a+b`, `pr a b` lies in
    `[s(s+1), s(s+1)+2s]`, and the next block starts at `(s+1)(s+2) = s(s+1)+2s+2`. -/
def pr (a b : Nat) : Nat := (a + b) * (a + b + 1) + 2 * a

def prT (s : Nat) : Nat := s * (s + 1)

theorem prT_succ (s : Nat) : prT (s + 1) = prT s + 2 * s + 2 := by
  unfold prT
  rw [Nat.mul_succ, Nat.succ_mul]
  omega

theorem pr_eq (a b : Nat) : pr a b = prT (a + b) + 2 * a := rfl

theorem pr_ge (a b : Nat) : prT (a + b) ≤ pr a b := by
  rw [pr_eq]; omega

theorem pr_lt (a b : Nat) : pr a b < prT (a + b + 1) := by
  rw [pr_eq, prT_succ]
  have h : a ≤ a + b := Nat.le_add_right a b
  omega

theorem prT_mono {s t : Nat} (h : s ≤ t) : prT s ≤ prT t := by
  unfold prT
  exact Nat.mul_le_mul h (Nat.succ_le_succ h)

/-- `pr` is injective. -/
theorem pr_inj {a b a' b' : Nat} (h : pr a b = pr a' b') : a = a' ∧ b = b' := by
  have hs : a + b = a' + b' := by
    rcases Nat.lt_trichotomy (a + b) (a' + b') with hlt | heq | hgt
    · exfalso
      have hle : a + b + 1 ≤ a' + b' := hlt
      have hm := prT_mono hle
      have h1 := pr_lt a b
      have h2 := pr_ge a' b'
      omega
    · exact heq
    · exfalso
      have hle : a' + b' + 1 ≤ a + b := hgt
      have hm := prT_mono hle
      have h1 := pr_lt a' b'
      have h2 := pr_ge a b
      omega
  have ha : a = a' := by
    rw [pr_eq, pr_eq] at h
    rw [hs] at h
    omega
  have hb : b = b' := by omega
  exact ⟨ha, hb⟩

/-- Triple pairing: `(n, x, i) ↦ pr n (pr x i)`. -/
def pr3 (n x i : Nat) : Nat := pr n (pr x i)

theorem pr3_inj {n x i n' x' i' : Nat} (h : pr3 n x i = pr3 n' x' i') :
    n = n' ∧ x = x' ∧ i = i' := by
  unfold pr3 at h
  obtain ⟨h1, h2⟩ := pr_inj h
  obtain ⟨h2', h3⟩ := pr_inj h2
  exact ⟨h1, h2', h3⟩

/-- The CNF variable naming function for a bit of a word variable:
    `encWord width name bit`.  Always even (see `encWord_even`). -/
def encWord (n x i : Nat) : Nat := 2 * pr3 n x i

/-- The auxiliary (Tseitin gate output) variable namespace.  Always odd. -/
def av (k : Nat) : Nat := 2 * k + 1

theorem encWord_even (n x i : Nat) : encWord n x i = 2 * pr3 n x i := rfl

/-- **M5: the naming function is injective.**  Distinct `(width, name, bit)`
    triples name distinct CNF variables. -/
theorem encWord_inj {n x i n' x' i' : Nat} (h : encWord n x i = encWord n' x' i') :
    n = n' ∧ x = x' ∧ i = i' := by
  unfold encWord at h
  have h' : pr3 n x i = pr3 n' x' i' := by omega
  exact pr3_inj h'

/-- A word bit never collides with an auxiliary variable. -/
theorem encWord_ne_av (n x i k : Nat) : encWord n x i ≠ av k := by
  unfold encWord av
  omega

/-- The bit literals of a word variable occurrence at width `n`. -/
def varBits (n x : Nat) : Nat → Lit := fun i => Lit.pos (encWord n x i)

/-- Agreement between a CNF assignment `τ` and a term valuation `σ : Nat → Nat`:
    the CNF variable for bit `i` of word variable `x` at width `n` carries the
    `i`-th bit of `σ x` masked to `n` bits. -/
def Agrees (τ : Assignment) (σ : Nat → Nat) : Prop :=
  ∀ (n x i : Nat), τ (encWord n x i) = (σ x % 2 ^ n).testBit i

/-! ## Part 2 (M1) — the Tseitin gate layer

  Each gate is a clause set over variable `v` and literal inputs.  `sat_*` is
  the exact truth condition of the gate; `extend_*` is the extension
  (completeness) property.  All `sat_*` statements are *iff*, hence they give
  both the soundness direction (a satisfying assignment forces the output
  equation) and the "output equation implies satisfaction" direction. -/

/-- `v ↔ a ∧ b`. -/
def andC (a b : Lit) (v : Nat) : Cnf :=
  [[a.not, b.not, .pos v], [a, .neg v], [b, .neg v]]

/-- `v ↔ a ⊕ b`. -/
def xorC (a b : Lit) (v : Nat) : Cnf :=
  [[a.not, b.not, .neg v], [a, b, .neg v], [a, b.not, .pos v], [a.not, b, .pos v]]

/-- `v ↔ ¬(a ⊕ b)`. -/
def xnorC (a b : Lit) (v : Nat) : Cnf :=
  [[a.not, b.not, .pos v], [a, b, .pos v], [a, b.not, .neg v], [a.not, b, .neg v]]

/-- `v ↔ if c then t else e`. -/
def muxC (c t e : Lit) (v : Nat) : Cnf :=
  [[c.not, t.not, .pos v], [c.not, t, .neg v], [c, e.not, .pos v], [c, e, .neg v]]

/-- `v ↔ majority(a,b,c)`, the Rust `or(and(a,b), and(c, xor(a,b)))` function. -/
def majC (a b c : Lit) (v : Nat) : Cnf :=
  [[a.not, b.not, .pos v], [a.not, c.not, .pos v], [b.not, c.not, .pos v],
   [.neg v, a, b], [.neg v, a, c], [.neg v, b, c]]

/-- Boolean majority, defined exactly as `bitblast.rs`'
    `or(and(a,b), and(c, xor(a,b)))`. -/
def majb (a b c : Bool) : Bool := (a && b) || (c && Bool.xor a b)

theorem sat_andC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (andC a b v) α ↔ α v = (a.eval α && b.eval α) := by
  simp only [andC, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, _⟩
    cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all
  · intro h
    refine ⟨?_, ?_, ?_, trivial⟩ <;>
      (cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all)

theorem sat_xorC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (xorC a b v) α ↔ α v = Bool.xor (a.eval α) (b.eval α) := by
  simp only [xorC, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, h4, _⟩
    cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all [Bool.xor]
  · intro h
    refine ⟨?_, ?_, ?_, ?_, trivial⟩ <;>
      (cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all [Bool.xor])

theorem sat_xnorC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (xnorC a b v) α ↔ α v = !(Bool.xor (a.eval α) (b.eval α)) := by
  simp only [xnorC, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, h4, _⟩
    cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all [Bool.xor]
  · intro h
    refine ⟨?_, ?_, ?_, ?_, trivial⟩ <;>
      (cases ha : a.eval α <;> cases hb : b.eval α <;> cases hv : α v <;> simp_all [Bool.xor])

theorem sat_muxC (c t e : Lit) (v : Nat) (α : Assignment) :
    Sat (muxC c t e v) α ↔ α v = (if c.eval α = true then t.eval α else e.eval α) := by
  simp only [muxC, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, h4, _⟩
    cases hc : c.eval α <;> cases ht : t.eval α <;> cases he : e.eval α <;> cases hv : α v <;>
      simp_all
  · intro h
    refine ⟨?_, ?_, ?_, ?_, trivial⟩ <;>
      (cases hc : c.eval α <;> cases ht : t.eval α <;> cases he : e.eval α <;> cases hv : α v <;>
        simp_all)

theorem sat_majC (a b c : Lit) (v : Nat) (α : Assignment) :
    Sat (majC a b c v) α ↔ α v = majb (a.eval α) (b.eval α) (c.eval α) := by
  simp only [majC, majb, Sat, CSat]
  constructor
  · rintro ⟨h1, h2, h3, h4, h5, h6, _⟩
    cases ha : a.eval α <;> cases hb : b.eval α <;> cases hc : c.eval α <;> cases hv : α v <;>
      simp_all [Bool.xor]
  · intro h
    refine ⟨?_, ?_, ?_, ?_, ?_, ?_, trivial⟩ <;>
      (cases ha : a.eval α <;> cases hb : b.eval α <;> cases hc : c.eval α <;> cases hv : α v <;>
        simp_all [Bool.xor])

/-! ### Completeness (extension) for each gate -/

/-- `α` with variable `v` overwritten by `b`. -/
def override (α : Assignment) (v : Nat) (b : Bool) : Assignment :=
  fun m => if m = v then b else α m

@[simp] theorem override_same (α : Assignment) (v : Nat) (b : Bool) : override α v b v = b := by
  simp [override]

theorem override_ne (α : Assignment) (v : Nat) (b : Bool) {m : Nat} (h : m ≠ v) :
    override α v b m = α m := by
  simp [override, h]

/-- Overwriting the variable of a literal that does not use it changes nothing. -/
theorem eval_override (α : Assignment) (v : Nat) (b : Bool) (l : Lit) (h : l.var ≠ v) :
    l.eval (override α v b) = l.eval α := by
  cases l with
  | pos w => simp [Lit.var] at h; simp [override, h]
  | neg w => simp [Lit.var] at h; simp [override, h]

theorem extend_andC (a b : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) :
    Sat (andC a b v) (override α v (a.eval α && b.eval α)) ∧
      override α v (a.eval α && b.eval α) v = (a.eval α && b.eval α) ∧
      (∀ m, m ≠ v → override α v (a.eval α && b.eval α) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_andC, eval_override _ _ _ a ha, eval_override _ _ _ b hb, override_same]
  · intro m hm
    exact override_ne _ _ _ hm

theorem extend_xorC (a b : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) :
    Sat (xorC a b v) (override α v (Bool.xor (a.eval α) (b.eval α))) ∧
      override α v (Bool.xor (a.eval α) (b.eval α)) v = Bool.xor (a.eval α) (b.eval α) ∧
      (∀ m, m ≠ v → override α v (Bool.xor (a.eval α) (b.eval α)) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_xorC, eval_override _ _ _ a ha, eval_override _ _ _ b hb, override_same]
  · intro m hm
    exact override_ne _ _ _ hm

theorem extend_xnorC (a b : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) :
    Sat (xnorC a b v) (override α v (!(Bool.xor (a.eval α) (b.eval α)))) ∧
      override α v (!(Bool.xor (a.eval α) (b.eval α))) v = !(Bool.xor (a.eval α) (b.eval α)) ∧
      (∀ m, m ≠ v → override α v (!(Bool.xor (a.eval α) (b.eval α))) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_xnorC, eval_override _ _ _ a ha, eval_override _ _ _ b hb, override_same]
  · intro m hm
    exact override_ne _ _ _ hm

theorem extend_muxC (c t e : Lit) (v : Nat) (α : Assignment)
    (hc : c.var ≠ v) (ht : t.var ≠ v) (he : e.var ≠ v) :
    Sat (muxC c t e v) (override α v (if c.eval α = true then t.eval α else e.eval α)) ∧
      override α v (if c.eval α = true then t.eval α else e.eval α) v
        = (if c.eval α = true then t.eval α else e.eval α) ∧
      (∀ m, m ≠ v → override α v (if c.eval α = true then t.eval α else e.eval α) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_muxC, eval_override _ _ _ c hc, eval_override _ _ _ t ht, eval_override _ _ _ e he,
      override_same]
  · intro m hm
    exact override_ne _ _ _ hm

theorem extend_majC (a b c : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) (hc : c.var ≠ v) :
    Sat (majC a b c v) (override α v (majb (a.eval α) (b.eval α) (c.eval α))) ∧
      override α v (majb (a.eval α) (b.eval α) (c.eval α)) v
        = majb (a.eval α) (b.eval α) (c.eval α) ∧
      (∀ m, m ≠ v → override α v (majb (a.eval α) (b.eval α) (c.eval α)) m = α m) := by
  refine ⟨?_, override_same _ _ _, ?_⟩
  · rw [sat_majC, eval_override _ _ _ a ha, eval_override _ _ _ b hb, eval_override _ _ _ c hc,
      override_same]
  · intro m hm
    exact override_ne _ _ _ hm

/-! ## Part 3 (M2) — equality of two width-`n` bit-vectors

  `blastEq n x y` is `n` XNOR gates (variables `av 0 … av (n-1)`) whose outputs
  feed a binary AND chain (seed `av n` pinned true, gates at `av (n+1) …`),
  and the final accumulator is asserted true.  The top-level unit clause makes
  the CNF satisfiable exactly when all bits agree. -/

/-- `n` XNOR gates over the bit pairs `(a (off+j), b (off+j))`, outputs at
    `av (k+j)`. -/
def eqGates : Nat → Nat → Nat → (Nat → Lit) → (Nat → Lit) → Cnf
  | 0, _, _, _, _ => []
  | n + 1, off, k, a, b => xnorC (a off) (b off) (av k) ++ eqGates n (off + 1) (k + 1) a b

/-- The XNOR output literals at `av k … av (k+n-1)`. -/
def eqLits : Nat → Nat → List Lit
  | 0, _ => []
  | n + 1, k => Lit.pos (av k) :: eqLits n (k + 1)

/-- The clauses of the binary AND chain over `ls`, starting at counter `k`. -/
def andFold (acc : Lit) : List Lit → Nat → Cnf
  | [], _ => []
  | l :: ls, k => andC acc l (av k) ++ andFold (Lit.pos (av k)) ls (k + 1)

/-- The accumulator literal of the chain (kept as a separate recursion so that
    the specification talks about the same fold). -/
def andFoldLit (acc : Lit) : List Lit → Nat → Lit
  | [], _ => acc
  | _ :: ls, k => andFoldLit (Lit.pos (av k)) ls (k + 1)

/-- The equality CNF for two word variables at width `n`, asserted true.  It is
    split into named parts so that the decomposition lemmas read cleanly. -/
def blastEqA (n x y : Nat) : Cnf := eqGates n 0 0 (varBits n x) (varBits n y)

def blastEqB (n : Nat) : Cnf := [[Lit.pos (av n)]]

def blastEqC (n : Nat) : Cnf := andFold (Lit.pos (av n)) (eqLits n 0) (n + 1)

def blastEqD (n : Nat) : Cnf := [[andFoldLit (Lit.pos (av n)) (eqLits n 0) (n + 1)]]

def blastEq (n x y : Nat) : Cnf := blastEqA n x y ++ blastEqB n ++ blastEqC n ++ blastEqD n

/-- Soundness decomposition of `eqGates`: a satisfying assignment makes each
    XNOR output equal the XNOR of the corresponding input bits. -/
theorem eqGates_sat (n off k : Nat) (a b : Nat → Lit) (α : Assignment)
    (h : Sat (eqGates n off k a b) α) :
    ∀ j, j < n → α (av (k + j)) = !(Bool.xor ((a (off + j)).eval α) ((b (off + j)).eval α)) := by
  induction n generalizing off k with
  | zero => intro j hj; omega
  | succ m ih =>
      intro j hj
      simp only [eqGates] at h
      obtain ⟨h1, h2⟩ := (sat_append _ _ _).mp h
      have hx : α (av k) = !(Bool.xor ((a off).eval α) ((b off).eval α)) :=
        (sat_xnorC (a off) (b off) (av k) α).mp h1
      cases j with
      | zero => simpa using hx
      | succ j' =>
          have := ih (off + 1) (k + 1) h2 j' (by omega)
          simpa [Nat.add_assoc, Nat.add_comm, Nat.add_left_comm] using this

/-- The XNOR output literal at index `j < n` belongs to `eqLits n k`. -/
theorem mem_eqLits (n k j : Nat) (h : j < n) : Lit.pos (av (k + j)) ∈ eqLits n k := by
  induction n generalizing k j with
  | zero => omega
  | succ m ih =>
      cases j with
      | zero => simp [eqLits]
      | succ j' =>
          simp only [eqLits, List.mem_cons]
          right
          have h1 := ih (k + 1) j' (by omega)
          have hk : k + (j' + 1) = (k + 1) + j' := by omega
          rw [hk]
          exact h1

/-- Soundness of the AND chain: the final accumulator is the conjunction of
    the seed with all list elements. -/
theorem andFold_sat (acc : Lit) (ls : List Lit) (k : Nat) (α : Assignment)
    (h : Sat (andFold acc ls k) α) :
    (andFoldLit acc ls k).eval α = (acc.eval α && ls.all (Lit.eval α)) := by
  induction ls generalizing acc k with
  | nil => simp [andFoldLit]
  | cons l ls ih =>
      simp only [andFold, andFoldLit] at h ⊢
      obtain ⟨h1, h2⟩ := (sat_append _ _ _).mp h
      have hg : α (av k) = (acc.eval α && l.eval α) := (sat_andC acc l (av k) α).mp h1
      have hir := ih (Lit.pos (av k)) (k + 1) h2
      rw [hir, Lit.eval_pos, hg, List.all_cons, Bool.and_assoc]

/-- Completeness of the AND chain when the witness has every auxiliary variable
    set to `true` (the witness used in `blastEq_equiv`). -/
theorem andFold_true (acc : Lit) (ls : List Lit) (k : Nat) (α : Assignment)
    (hav : ∀ j, α (av j) = true) (ha : acc.eval α = true)
    (hl : ∀ l, l ∈ ls → l.eval α = true) :
    Sat (andFold acc ls k) α ∧ (andFoldLit acc ls k).eval α = true := by
  induction ls generalizing acc k with
  | nil =>
      refine ⟨trivial, ?_⟩
      simpa [andFoldLit] using ha
  | cons l ls ih =>
      simp only [andFold, andFoldLit]
      have hgate : Sat (andC acc l (av k)) α := by
        rw [sat_andC, hav k, ha, hl l (List.mem_cons_self)]
        rfl
      obtain ⟨hs, he⟩ := ih (Lit.pos (av k)) (k + 1) (by simpa using hav k)
        (fun l' hl' => hl l' (List.mem_cons_of_mem _ hl'))
      exact ⟨(sat_append _ _ _).mpr ⟨hgate, hs⟩, he⟩

/-! ### M2 — the equivalence theorem for `blastEq` -/

/-- `Bool.xor` is `false` only on equal inputs. -/
theorem xor_false_eq {a b : Bool} (h : Bool.xor a b = false) : a = b := by
  cases a <;> cases b <;> simp [Bool.xor] at h ⊢

/-- If two numbers below `2^n` have equal bits at every position `< n`, they are
    equal. -/
theorem masked_eq_of_bits (n x y : Nat)
    (h : ∀ i, i < n → (x % 2 ^ n).testBit i = (y % 2 ^ n).testBit i) :
    x % 2 ^ n = y % 2 ^ n := by
  apply Nat.eq_of_testBit_eq
  intro j
  by_cases hj : j < n
  · exact h j hj
  · have hle : 2 ^ n ≤ 2 ^ j := Nat.pow_le_pow_right (by decide) (by omega)
    have hx : x % 2 ^ n < 2 ^ j :=
      Nat.lt_of_lt_of_le (Nat.mod_lt _ (Nat.two_pow_pos n)) hle
    have hy : y % 2 ^ n < 2 ^ j :=
      Nat.lt_of_lt_of_le (Nat.mod_lt _ (Nat.two_pow_pos n)) hle
    rw [Nat.testBit_lt_two_pow hx, Nat.testBit_lt_two_pow hy]

/-- Soundness of `blastEq`: any satisfying, `σ`-agreeing assignment implies the
    two word values are equal modulo `2^n`. -/
theorem blastEq_sound (n x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastEq n x y) τ) :
    σ x % 2 ^ n = σ y % 2 ^ n := by
  unfold blastEq at h
  have h1 := (sat_append (blastEqA n x y ++ blastEqB n ++ blastEqC n) (blastEqD n) τ).mp h
  have h2 := (sat_append (blastEqA n x y ++ blastEqB n) (blastEqC n) τ).mp h1.1
  have h3 := (sat_append (blastEqA n x y) (blastEqB n) τ).mp h2.1
  simp only [blastEqA, blastEqB, blastEqC, blastEqD] at h3 h2 h1
  have hseedval : (Lit.pos (av n)).eval τ = true := by
    have hh := h3.2
    simpa [Sat, CSat] using hh
  have hfinal : (andFoldLit (Lit.pos (av n)) (eqLits n 0) (n + 1)).eval τ = true := by
    have hh := h1.2
    simpa [Sat, CSat] using hh
  have hchainval := andFold_sat (Lit.pos (av n)) (eqLits n 0) (n + 1) τ h2.2
  have hall : (eqLits n 0).all (Lit.eval τ) = true := by
    rw [hchainval, hseedval] at hfinal
    simpa using hfinal
  have hxnorval : ∀ j, j < n → τ (av j) = true := by
    intro j hj
    have htrue := (List.all_eq_true).mp hall _ (mem_eqLits n 0 j hj)
    simpa using htrue
  have hbits : ∀ j, j < n → (σ x % 2 ^ n).testBit j = (σ y % 2 ^ n).testBit j := by
    intro j hj
    have hx := eqGates_sat n 0 0 (varBits n x) (varBits n y) τ h3.1 j hj
    simp only [Nat.zero_add] at hx
    rw [hxnorval j hj] at hx
    have hxor : Bool.xor ((varBits n x j).eval τ) ((varBits n y j).eval τ) = false := by
      cases hh : Bool.xor ((varBits n x j).eval τ) ((varBits n y j).eval τ)
      · rfl
      · simp [hh] at hx
    have hxy := xor_false_eq hxor
    simp only [varBits, Lit.eval_pos] at hxy
    rw [hagree n x j, hagree n y j] at hxy
    exact hxy
  exact masked_eq_of_bits n (σ x) (σ y) hbits

/-- The canonical bit assignment of `σ`: it agrees with `σ` on every word bit
    (`wordAssign_agree`) and is `true` on every auxiliary variable
    (`wordAssign_av`).  Defined noncomputably because it decodes the naming
    function; the proof only needs injectivity of `encWord`. -/
noncomputable def wordAssign (σ : Nat → Nat) : Assignment := by
  classical
  exact fun m =>
    if h : ∃ p : Nat × Nat × Nat, encWord p.1 p.2.1 p.2.2 = m then
      (σ (Classical.choose h).2.1 % 2 ^ (Classical.choose h).1).testBit (Classical.choose h).2.2
    else true

theorem wordAssign_agree (σ : Nat → Nat) (n x i : Nat) :
    wordAssign σ (encWord n x i) = (σ x % 2 ^ n).testBit i := by
  unfold wordAssign
  split
  · rename_i h
    obtain ⟨h1, h2, h3⟩ := encWord_inj (Classical.choose_spec h)
    rw [h1, h2, h3]
  · rename_i h
    exact (False.elim (h ⟨(n, x, i), rfl⟩))

theorem wordAssign_av (σ : Nat → Nat) (j : Nat) : wordAssign σ (av j) = true := by
  unfold wordAssign
  split
  · rename_i h
    obtain ⟨p, hp⟩ := h
    exact False.elim (encWord_ne_av p.1 p.2.1 p.2.2 j hp)
  · rfl

/-- Completeness of the XNOR layer: when all bit pairs agree and the witness has
    every auxiliary variable `true`, the XNOR gates are satisfied. -/
theorem eqGates_complete (n off k : Nat) (a b : Nat → Lit) (α : Assignment)
    (hav : ∀ j, α (av j) = true)
    (hbits : ∀ j, j < n → (a (off + j)).eval α = (b (off + j)).eval α) :
    Sat (eqGates n off k a b) α := by
  induction n generalizing off k with
  | zero => simp [eqGates, Sat]
  | succ m ih =>
      simp only [eqGates]
      rw [sat_append]
      refine ⟨?_, ?_⟩
      · rw [sat_xnorC, hav k]
        have hb0 : (b (off + 0)).eval α = (a (off + 0)).eval α :=
          (hbits 0 (by omega)).symm
        simp only [Nat.add_zero] at hb0
        rw [hb0]
        cases (a off).eval α <;> simp [Bool.xor]
      · apply ih (off + 1) (k + 1)
        intro j hj
        have hh := hbits (j + 1) (by omega)
        have he : off + (j + 1) = (off + 1) + j := by omega
        rw [he] at hh
        exact hh

/-- Every element of `eqLits n k` is true when all auxiliary variables are. -/
theorem eqLits_true (n k : Nat) (α : Assignment) (hav : ∀ j, α (av j) = true) :
    ∀ l, l ∈ eqLits n k → l.eval α = true := by
  induction n generalizing k with
  | zero => intro l hl; simp [eqLits] at hl
  | succ m ih =>
      intro l hl
      simp only [eqLits, List.mem_cons] at hl
      rcases hl with rfl | hl
      · simpa using hav k
      · exact ih (k + 1) l hl

/-- Completeness of `blastEq`: equal word values yield a satisfying,
    `σ`-agreeing assignment. -/
theorem blastEq_complete (n x y : Nat) (σ : Nat → Nat)
    (h : σ x % 2 ^ n = σ y % 2 ^ n) :
    ∃ τ, Sat (blastEq n x y) τ ∧ Agrees τ σ := by
  refine ⟨wordAssign σ, ?_, wordAssign_agree σ⟩
  unfold blastEq
  have hbits : ∀ j, j < n →
      (varBits n x (0 + j)).eval (wordAssign σ) =
        (varBits n y (0 + j)).eval (wordAssign σ) := by
    intro j hj
    simp only [varBits, Lit.eval_pos, Nat.zero_add]
    rw [wordAssign_agree, wordAssign_agree, h]
  have hx := eqGates_complete n 0 0 (varBits n x) (varBits n y) (wordAssign σ)
    (wordAssign_av σ) hbits
  have hseed : Sat [[Lit.pos (av n)]] (wordAssign σ) := by
    show CSat [Lit.pos (av n)] (wordAssign σ) ∧ Sat [] (wordAssign σ)
    exact ⟨Or.inl (by simpa using wordAssign_av σ n), trivial⟩
  have hchain := (andFold_true (Lit.pos (av n)) (eqLits n 0) (n + 1) (wordAssign σ)
    (wordAssign_av σ) (by simpa using wordAssign_av σ n)
    (eqLits_true n 0 (wordAssign σ) (wordAssign_av σ))).1
  have hfinal : Sat [[andFoldLit (Lit.pos (av n)) (eqLits n 0) (n + 1)]] (wordAssign σ) := by
    show CSat [andFoldLit (Lit.pos (av n)) (eqLits n 0) (n + 1)] (wordAssign σ) ∧
      Sat [] (wordAssign σ)
    exact ⟨Or.inl (andFold_true (Lit.pos (av n)) (eqLits n 0) (n + 1) (wordAssign σ)
      (wordAssign_av σ) (by simpa using wordAssign_av σ n)
      (eqLits_true n 0 (wordAssign σ) (wordAssign_av σ))).2, trivial⟩
  exact (sat_append (blastEqA n x y ++ blastEqB n ++ blastEqC n) (blastEqD n) (wordAssign σ)).mpr
    ⟨(sat_append (blastEqA n x y ++ blastEqB n) (blastEqC n) (wordAssign σ)).mpr
      ⟨(sat_append (blastEqA n x y) (blastEqB n) (wordAssign σ)).mpr ⟨hx, hseed⟩, hchain⟩,
     hfinal⟩

/-- **M2 — equality.**  `blastEq` is satisfiable under a `σ`-agreeing assignment
    exactly when the two width-`n` word values agree.  Both directions are
    proved: `blastEq_sound` and `blastEq_complete`. -/
theorem blastEq_equiv (n x y : Nat) (σ : Nat → Nat) :
    (∃ τ, Sat (blastEq n x y) τ ∧ Agrees τ σ) ↔ σ x % 2 ^ n = σ y % 2 ^ n := by
  constructor
  · rintro ⟨τ, hsat, hagree⟩
    exact blastEq_sound n x y σ τ hagree hsat
  · exact blastEq_complete n x y σ

/-! ### Non-vacuity checks (compile-time `example`s, not named theorems) -/

/-- A true equality yields a satisfiable CNF (the encoder is not vacuously
    unsatisfiable). -/
example : ∃ τ : Assignment, Sat (blastEq 1 0 0) τ ∧ Agrees τ (fun _ => 0) :=
  (blastEq_equiv 1 0 0 (fun _ => 0)).mpr (by simp)

/-- A false equality is not satisfiable under a valuation that separates the two
    variables (`σ = id` gives `0` and `1`), so `blastEq_equiv` is not vacuous. -/
example : ¬ ∃ τ : Assignment, Sat (blastEq 1 0 1) τ ∧ Agrees τ (fun m => m) := by
  intro h
  have hh := (blastEq_equiv 1 0 1 (fun m => m)).mp h
  simp at hh

/-- The AND gate is not vacuous: forcing the output true while an input is false
    has no satisfying assignment. -/
example : ¬ Sat (andC (Lit.pos 0) (Lit.pos 1) 2) (fun m => m == 2) := by
  intro h
  have hh := (sat_andC (Lit.pos 0) (Lit.pos 1) 2 (fun m => m == 2)).mp h
  simp [Lit.eval] at hh

/-! ## NOT DONE

  M3 (ripple-carry addition and two's-complement subtraction) and M4 (the
  composition into `blast : Term → Cnf` over `tru, fls, not, eq, add, sub, var,
  const`) are **not** proved here.  Nothing below states them.  See
  `research/receipts/xi-g2-blast-fragment.md` for the boundary and for what a
  proof of M3/M4 would still owe.
-/

end G1

/-! ## Axiom audit (standard Lean core axioms only) -/

#print axioms G1.encWord_inj
#print axioms G1.sat_andC
#print axioms G1.sat_xorC
#print axioms G1.sat_xnorC
#print axioms G1.sat_muxC
#print axioms G1.sat_majC
#print axioms G1.extend_andC
#print axioms G1.blastEq_sound
#print axioms G1.blastEq_complete
#print axioms G1.blastEq_equiv
