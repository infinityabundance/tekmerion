/-
  EvalRefinement.lean — formal model of the Rust native evaluator in
  `src/native/logic.rs` and its correspondence with `Tnps.eval`.

  This file addresses the arithmetic/structural part of the evaluator
  refinement named A11/N6 in `research/receipts/xcii627-rust-refinement.md`.

  Rust `Term::eval` / `eval_inner` / `eval_bits` (`src/native/logic.rs:311-360`)
  uses `u64` values, masks with `mask(value, width)` (`if width == 64 then value
  else value & ((1 << width) - 1)`), and wrapping `u64` addition/subtraction.
  The Lean model below represents u64 values by `Nat` values constrained to
  `< 2^64`, defines `maskRust`, `wrapAdd`, `wrapSub`, proves the required
  modular identities, and proves a structural theorem relating the model
  evaluator `evalR` to `Tnps.eval` (`Tnps.lean:85`) through `RTerm.toTnps`.

  What is NOT proved here: the executing Rust code is not extracted or
  interpreted, so the connection from the actual Rust functions to this model
  is an explicit modelling assumption (`RustEvalRefinesModel`), documented in
  the receipt `research/receipts/xcii696-rust-refinement-progress.md`; the
  model mirrors the Rust definitions line by line, and the arithmetic and
  structural obligations are discharged below using only the standard Lean
  kernel axioms (`propext`, `Quot.sound`).

  Lean 4 core only, no mathlib.  Import `Tnps` (and hence `G1`).
-/

import Tnps

namespace EvalRefinement

/-! ## 1. Mask and wrapping arithmetic -/

/-- The Rust `mask(value, width)` operation, over `Nat` values representing
    `u64`s (`0 <= value < 2^64`): identity at width 64, otherwise the low
    `width` bits (`value % 2^width`). -/
def maskRust (v w : Nat) : Nat :=
  if w = 64 then v else v % 2 ^ w

/-- Rust `u64::wrapping_add`, over `Nat` values. -/
def wrapAdd (a b : Nat) : Nat := (a + b) % 2 ^ 64

/-- Rust `u64::wrapping_sub`, over `Nat` values.  For `b < 2^64` the
    subtraction does not truncate before the modulus is taken. -/
def wrapSub (a b : Nat) : Nat := (a + 2 ^ 64 - b) % 2 ^ 64

/-- For every `u64`-range value and every width, the Rust mask is the Lean
    remainder `v % 2^w`. -/
theorem maskRust_eq_mod {v w : Nat} (hv : v < 2 ^ 64) :
    maskRust v w = v % 2 ^ w := by
  unfold maskRust
  by_cases h : w = 64
  · subst h
    simp [Nat.mod_eq_of_lt hv]
  · simp [h]

/-- Masking a `u64`-range value stays in `u64` range. -/
theorem maskRust_lt_64 {v w : Nat} (hv : v < 2 ^ 64) :
    maskRust v w < 2 ^ 64 := by
  unfold maskRust
  split
  · exact hv
  · exact Nat.lt_of_le_of_lt (Nat.mod_le _ _) hv

/-- Masking a `u64`-range value to width `w` yields a value below `2^w`. -/
theorem maskRust_lt_width {v w : Nat} (hv : v < 2 ^ 64) :
    maskRust v w < 2 ^ w := by
  rw [maskRust_eq_mod hv]
  exact Nat.mod_lt _ (Nat.pow_pos (by decide))

/-- Additive wrapping identity: for `n <= 64`,
    `mask((a + b) mod 2^64, n) = (a + b) mod 2^n`. -/
theorem maskRust_add (n a b : Nat) (hn64 : n ≤ 64) :
    maskRust (wrapAdd a b) n = (a + b) % 2 ^ n := by
  have hlt : wrapAdd a b < 2 ^ 64 := by
    unfold wrapAdd
    exact Nat.mod_lt _ (Nat.pow_pos (by decide))
  rw [maskRust_eq_mod hlt]
  unfold wrapAdd
  rw [Nat.mod_mod_of_dvd _ (Nat.pow_dvd_pow 2 hn64)]

/-- Subtractive wrapping identity: for `1 <= n <= 64` (in fact any `n <= 64`)
    and `b < 2^n`,
    `mask((a + 2^64 - b) mod 2^64, n) = (a + 2^n - b) mod 2^n`. -/
theorem maskRust_sub (n a b : Nat) (hn64 : n ≤ 64)
    (hb : b < 2 ^ n) :
    maskRust (wrapSub a b) n = (a + 2 ^ n - b) % 2 ^ n := by
  have h2pow : 0 < 2 ^ n := Nat.pow_pos (by decide)
  have h2n_le : 2 ^ n ≤ 2 ^ 64 :=
    Nat.pow_le_pow_right (by decide : 0 < 2) hn64
  have hlt : wrapSub a b < 2 ^ 64 := by
    unfold wrapSub
    exact Nat.mod_lt _ (Nat.pow_pos (by decide))
  have hb64 : b < 2 ^ 64 := Nat.lt_of_lt_of_le hb h2n_le
  have hle64 : b ≤ 2 ^ 64 := Nat.le_of_lt hb64
  have hlen : b ≤ 2 ^ n := Nat.le_of_lt hb
  have hdiv : 2 ^ 64 - 2 ^ n = 2 ^ n * (2 ^ (64 - n) - 1) := by
    have hsplit : 2 ^ 64 = 2 ^ n * 2 ^ (64 - n) := by
      rw [← Nat.pow_add, Nat.add_sub_of_le hn64]
    rw [hsplit, Nat.mul_sub_left_distrib, Nat.mul_one]
  have hkey : 2 ^ 64 - b = (2 ^ n - b) + (2 ^ 64 - 2 ^ n) := by
    omega
  have hsplit_sub :
      a + 2 ^ 64 - b = (a + 2 ^ n - b) + 2 ^ n * (2 ^ (64 - n) - 1) := by
    calc
      a + 2 ^ 64 - b = a + (2 ^ 64 - b) := Nat.add_sub_assoc hle64 a
      _ = a + ((2 ^ n - b) + (2 ^ 64 - 2 ^ n)) := by rw [hkey]
      _ = (a + (2 ^ n - b)) + (2 ^ 64 - 2 ^ n) := by rw [Nat.add_assoc]
      _ = (a + 2 ^ n - b) + (2 ^ 64 - 2 ^ n) := by
            rw [Nat.add_sub_assoc hlen a]
      _ = (a + 2 ^ n - b) + 2 ^ n * (2 ^ (64 - n) - 1) := by rw [hdiv]
  rw [maskRust_eq_mod hlt]
  unfold wrapSub
  rw [Nat.mod_mod_of_dvd _ (Nat.pow_dvd_pow 2 hn64)]
  rw [hsplit_sub, Nat.add_mul_mod_self_left]

/-- Masked additive identity (the form used by `Tnps.eval` for `add`). -/
theorem maskRust_add_mod (n a b : Nat) (hn64 : n ≤ 64) :
    maskRust (wrapAdd a b) n =
      ((a % 2 ^ n) + (b % 2 ^ n)) % 2 ^ n := by
  rw [maskRust_add n a b hn64, Nat.add_mod]

/-! ## 2. A faithful Lean model of the Rust `Term` evaluator -/

/-- Rust `enum Value` (`logic.rs:37-40`). -/
inductive RValue where
  | bool (b : Bool)
  | bits (v : Nat)
  deriving DecidableEq, Repr

/-- Rust `enum Term` (`logic.rs:44-70`), with variable names already mapped
    through `Ale04.nameNat` (`String -> Nat`).  Widths and constant values are
    `Nat` modelled values subject to `RValid`. -/
inductive RTerm where
  | bool (b : Bool)
  | not (t : RTerm)
  | eq (w : Nat) (l r : RTerm)
  | var (w : Nat) (x : Nat)
  | const (w : Nat) (v : Nat)
  | add (w : Nat) (l r : RTerm)
  | sub (w : Nat) (l r : RTerm)
  deriving DecidableEq, Repr

/-- Shallow sort, mirroring `Term::sort` (`logic.rs:155-163`). -/
def rsort : RTerm → Ty
  | .bool _ | .not _ | .eq _ _ _ => Ty.bool
  | .var w _ | .const w _ | .add w _ _ | .sub w _ _ => Ty.bitvec w

/-- Mirror of `Term::width` (`logic.rs:232-237`). -/
def rwidth? (t : RTerm) : Option Nat :=
  match rsort t with
  | Ty.bool => none
  | Ty.bitvec n => some n

/-- Mirror of `Term::validate` (`logic.rs:171-230`): well-sortedness with
    widths `1..64` and constants fitting their width. -/
inductive RValid : RTerm → Prop where
  | bool (b : Bool) : RValid (.bool b)
  | not {t : RTerm} : RValid t → rsort t = Ty.bool → RValid (.not t)
  | var {w x : Nat} : 1 ≤ w → w ≤ 64 → RValid (.var w x)
  | const {w v : Nat} : 1 ≤ w → w ≤ 64 → v < 2 ^ w → RValid (.const w v)
  | eq {w : Nat} {l r : RTerm} :
      1 ≤ w → w ≤ 64 → RValid l → RValid r →
      rsort l = Ty.bitvec w → rsort r = Ty.bitvec w →
      RValid (.eq w l r)
  | add {w : Nat} {l r : RTerm} :
      1 ≤ w → w ≤ 64 → RValid l → RValid r →
      rsort l = Ty.bitvec w → rsort r = Ty.bitvec w →
      RValid (.add w l r)
  | sub {w : Nat} {l r : RTerm} :
      1 ≤ w → w ≤ 64 → RValid l → RValid r →
      rsort l = Ty.bitvec w → rsort r = Ty.bitvec w →
      RValid (.sub w l r)

/-- Translation from the Rust term model to `Tnps.Term` (same seven
    constructors; variables are `nameNat`-encoded in the model). -/
def RTerm.toTnps : RTerm → Term
  | .bool true => .tru
  | .bool false => .fls
  | .not t => .not (RTerm.toTnps t)
  | .eq w l r => .eq w (RTerm.toTnps l) (RTerm.toTnps r)
  | .var w x => .var w x
  | .const w v => .const w v
  | .add w l r => .add w (RTerm.toTnps l) (RTerm.toTnps r)
  | .sub w l r => .sub w (RTerm.toTnps l) (RTerm.toTnps r)

/-- Translation of modelled values to `Tnps.Value`. -/
def RValue.toValue : RValue → Value
  | .bool b => .bool b
  | .bits v => .bits v

/-- Well-sorted modelled terms translate to well-typed `Tnps` terms. -/
theorem RValid.toHasType {t : RTerm} (h : RValid t) :
    HasType (RTerm.toTnps t) (rsort t) := by
  induction h with
  | bool b =>
      cases b with
      | true => exact HasType.tru
      | false => exact HasType.fls
  | not ht hsort iht =>
      rw [hsort] at iht
      exact HasType.not iht
  | var h1 h2 =>
      exact HasType.var _ h1 h2
  | const h1 h2 h3 =>
      exact HasType.const _ h1 h2 h3
  | eq h1 h2 hl hr hsl hsr ihl ihr =>
      have ihl' := ihl
      have ihr' := ihr
      rw [hsl] at ihl'
      rw [hsr] at ihr'
      exact HasType.eq ihl' ihr'
  | add h1 h2 hl hr hsl hsr ihl ihr =>
      have ihl' := ihl
      have ihr' := ihr
      rw [hsl] at ihl'
      rw [hsr] at ihr'
      exact HasType.add ihl' ihr'
  | sub h1 h2 hl hr hsl hsr ihl ihr =>
      have ihl' := ihl
      have ihr' := ihr
      rw [hsl] at ihl'
      rw [hsr] at ihr'
      exact HasType.sub ihl' ihr'

/-- A Rust environment (`BTreeMap<String, u64>`) represented after name
    encoding as a partial map on variable numbers. -/
abbrev REnv := Nat → Option Nat

/-- Environment agreement for the forward refinement direction (Rust result
    implies Lean result).  Each variable bound by Rust is a `u64`-range value
    equal to the Lean valuation. -/
def EnvMatches (env : REnv) (ρ : Nat → Nat) : Prop :=
  ∀ x v, env x = some v → v < 2 ^ 64 ∧ ρ x = v

/-- Environment agreement when every variable is bound (used for the converse
    direction). -/
def EnvMatchesTotal (env : REnv) (ρ : Nat → Nat) : Prop :=
  ∀ x, ∃ v, env x = some v ∧ v < 2 ^ 64 ∧ ρ x = v

mutual
/-- Model of `Term::eval_inner` (`logic.rs:316-350`) / `Term::eval`
    (`logic.rs:311-314`).  Errors (unbound variable, sort mismatch) become
    `none`. -/
def evalR (env : REnv) : RTerm → Option RValue
  | .bool b => some (.bool b)
  | .not t =>
      match evalR env t with
      | some (.bool b) => some (.bool (!b))
      | _ => none
  | .eq w l r =>
      match evalBits env w l, evalBits env w r with
      | some a, some b => some (.bool (decide (a = b)))
      | _, _ => none
  | .var w x =>
      match env x with
      | some v => some (.bits (maskRust v w))
      | none => none
  | .const w v => some (.bits (maskRust v w))
  | .add w l r =>
      match evalBits env w l, evalBits env w r with
      | some a, some b => some (.bits (maskRust (wrapAdd a b) w))
      | _, _ => none
  | .sub w l r =>
      match evalBits env w l, evalBits env w r with
      | some a, some b => some (.bits (maskRust (wrapSub a b) w))
      | _, _ => none

/-- Model of `Term::eval_bits` (`logic.rs:352-360`): evaluate, require a
    bit-vector value, then mask it to the requested width. -/
def evalBits (env : REnv) (w : Nat) (t : RTerm) : Option Nat :=
  match evalR env t with
  | some (.bits v) => some (maskRust v w)
  | _ => none
end

/-! ## 3. Structural correspondence with `Tnps.eval` -/

/-- A successful `evalBits` exposes the underlying `bits` result and its mask. -/
theorem evalBits_some (env : REnv) (w : Nat) (t : RTerm) (a : Nat)
    (h : evalBits env w t = some a) :
    ∃ v, evalR env t = some (.bits v) ∧ a = maskRust v w := by
  unfold evalBits at h
  cases ht : evalR env t with
  | none =>
      rw [ht] at h
      simp at h
  | some rv =>
      rw [ht] at h
      cases rv with
      | bool b =>
          simp at h
      | bits v =>
          simp only [Option.some.injEq] at h
          exact ⟨v, rfl, h.symm⟩

/-- A `Tnps` bit-vector evaluation result is below its width. -/
theorem eval_bits_lt {ρ : Nat → Nat} {t : Term} {w v : Nat}
    (ht : HasType t (.bitvec w)) (he : eval ρ t = some (.bits v)) :
    v < 2 ^ w := by
  obtain ⟨x, hx, hxlt⟩ := eval_bitvec ρ ht
  rw [he] at hx
  injection hx with hval
  injection hval with hv
  simpa [hv] using hxlt

/-- **A11 arithmetic/structural core (forward direction).**
    For every modelled well-typed Rust term `t`, environment `env`, and Lean
    valuation `ρ` agreeing on `env`'s bound variables, every successful Rust
    model evaluation matches `Tnps.eval` of the translated term at its sort:
    `evalR env t = some rv ⇒ eval ρ (toTnps t) = some (toValue rv)`. -/
theorem evalR_corresponds (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatches env ρ) {t : RTerm} (h : RValid t) :
    ∀ rv, evalR env t = some rv →
      eval ρ (RTerm.toTnps t) = some (RValue.toValue rv) := by
  induction h with
  | bool b =>
      intro rv hrv
      simp only [evalR, Option.some.injEq] at hrv
      rw [← hrv]
      cases b <;> simp [eval, RTerm.toTnps, RValue.toValue]
  | not ht hsort iht =>
      intro rv hrv
      -- Invert the `not` evaluation through the evaluation of `t`.
      cases htval : evalR env _ with
      | none =>
          rw [evalR, htval] at hrv
          simp at hrv
      | some tv =>
          cases tv with
          | bits v =>
              rw [evalR, htval] at hrv
              simp at hrv
          | bool b =>
              rw [evalR, htval] at hrv
              simp only [Option.some.injEq] at hrv
              have hT := iht (.bool b) htval
              rw [← hrv]
              simp [RTerm.toTnps, RValue.toValue, eval, hT]
  | var h1 h2 =>
      intro rv hrv
      cases he : env _ with
      | none =>
          rw [evalR, he] at hrv
          simp at hrv
      | some v =>
          rw [evalR, he] at hrv
          simp only [Option.some.injEq] at hrv
          obtain ⟨hv64, hρ⟩ := henv _ v he
          rw [← hrv]
          simp [RTerm.toTnps, RValue.toValue, eval, hρ, maskRust_eq_mod hv64]
  | const h1 h2 h3 =>
      intro rv hrv
      rw [evalR] at hrv
      simp only [Option.some.injEq] at hrv
      have hv64 := Nat.lt_of_lt_of_le h3
        (Nat.pow_le_pow_right (by decide : 0 < 2) h2)
      rw [← hrv]
      simp [RTerm.toTnps, RValue.toValue, eval, maskRust_eq_mod hv64]
  | eq h1 h2 hl hr hsl hsr ihl ihr =>
      intro rv hrv
      cases hlval : evalBits env _ _ with
      | none =>
          rw [evalR, hlval] at hrv
          simp at hrv
      | some a =>
          cases hrval : evalBits env _ _ with
          | none =>
              rw [evalR, hlval, hrval] at hrv
              simp at hrv
          | some b =>
              rw [evalR, hlval, hrval] at hrv
              simp only [Option.some.injEq] at hrv
              obtain ⟨va, hea, ha⟩ := evalBits_some env _ _ a hlval
              obtain ⟨vb, heb, hb⟩ := evalBits_some env _ _ b hrval
              have hTa := ihl (.bits va) hea
              have hTb := ihr (.bits vb) heb
              have htL := RValid.toHasType hl
              have htR := RValid.toHasType hr
              rw [hsl] at htL
              rw [hsr] at htR
              have hva_lt := eval_bits_lt htL hTa
              have hvb_lt := eval_bits_lt htR hTb
              have hva64 : va < 2 ^ 64 :=
                Nat.lt_of_lt_of_le hva_lt
                  (Nat.pow_le_pow_right (by decide : 0 < 2) h2)
              have hvb64 : vb < 2 ^ 64 :=
                Nat.lt_of_lt_of_le hvb_lt
                  (Nat.pow_le_pow_right (by decide : 0 < 2) h2)
              have ha_eq : a = va := by
                rw [ha, maskRust_eq_mod hva64, Nat.mod_eq_of_lt hva_lt]
              have hb_eq : b = vb := by
                rw [hb, maskRust_eq_mod hvb64, Nat.mod_eq_of_lt hvb_lt]
              rw [← hrv, ha_eq, hb_eq]
              simp [RTerm.toTnps, RValue.toValue, eval, hTa, hTb]
  | add h1 h2 hl hr hsl hsr ihl ihr =>
      intro rv hrv
      cases hlval : evalBits env _ _ with
      | none =>
          rw [evalR, hlval] at hrv
          simp at hrv
      | some a =>
          cases hrval : evalBits env _ _ with
          | none =>
              rw [evalR, hlval, hrval] at hrv
              simp at hrv
          | some b =>
              rw [evalR, hlval, hrval] at hrv
              simp only [Option.some.injEq] at hrv
              obtain ⟨va, hea, ha⟩ := evalBits_some env _ _ a hlval
              obtain ⟨vb, heb, hb⟩ := evalBits_some env _ _ b hrval
              have hTa := ihl (.bits va) hea
              have hTb := ihr (.bits vb) heb
              have htL := RValid.toHasType hl
              have htR := RValid.toHasType hr
              rw [hsl] at htL
              rw [hsr] at htR
              have hva_lt := eval_bits_lt htL hTa
              have hvb_lt := eval_bits_lt htR hTb
              have hva64 : va < 2 ^ 64 :=
                Nat.lt_of_lt_of_le hva_lt
                  (Nat.pow_le_pow_right (by decide : 0 < 2) h2)
              have hvb64 : vb < 2 ^ 64 :=
                Nat.lt_of_lt_of_le hvb_lt
                  (Nat.pow_le_pow_right (by decide : 0 < 2) h2)
              have ha_eq : a = va := by
                rw [ha, maskRust_eq_mod hva64, Nat.mod_eq_of_lt hva_lt]
              have hb_eq : b = vb := by
                rw [hb, maskRust_eq_mod hvb64, Nat.mod_eq_of_lt hvb_lt]
              rw [← hrv, ha_eq, hb_eq]
              simp [RTerm.toTnps, RValue.toValue, eval, hTa, hTb,
                maskRust_add _ _ _ h2]
  | sub h1 h2 hl hr hsl hsr ihl ihr =>
      intro rv hrv
      cases hlval : evalBits env _ _ with
      | none =>
          rw [evalR, hlval] at hrv
          simp at hrv
      | some a =>
          cases hrval : evalBits env _ _ with
          | none =>
              rw [evalR, hlval, hrval] at hrv
              simp at hrv
          | some b =>
              rw [evalR, hlval, hrval] at hrv
              simp only [Option.some.injEq] at hrv
              obtain ⟨va, hea, ha⟩ := evalBits_some env _ _ a hlval
              obtain ⟨vb, heb, hb⟩ := evalBits_some env _ _ b hrval
              have hTa := ihl (.bits va) hea
              have hTb := ihr (.bits vb) heb
              have htL := RValid.toHasType hl
              have htR := RValid.toHasType hr
              rw [hsl] at htL
              rw [hsr] at htR
              have hva_lt := eval_bits_lt htL hTa
              have hvb_lt := eval_bits_lt htR hTb
              have hva64 : va < 2 ^ 64 :=
                Nat.lt_of_lt_of_le hva_lt
                  (Nat.pow_le_pow_right (by decide : 0 < 2) h2)
              have hvb64 : vb < 2 ^ 64 :=
                Nat.lt_of_lt_of_le hvb_lt
                  (Nat.pow_le_pow_right (by decide : 0 < 2) h2)
              have ha_eq : a = va := by
                rw [ha, maskRust_eq_mod hva64, Nat.mod_eq_of_lt hva_lt]
              have hb_eq : b = vb := by
                rw [hb, maskRust_eq_mod hvb64, Nat.mod_eq_of_lt hvb_lt]
              rw [← hrv, ha_eq, hb_eq]
              simp only [RTerm.toTnps, RValue.toValue, eval, hTa, hTb]
              rw [maskRust_sub _ _ _ h2 hvb_lt]

/-- Translation of modelled values back to `Tnps.Value`. -/
def Value.toRValue : Value → RValue
  | .bool b => .bool b
  | .bits v => .bits v

/-- Total environment agreement implies the partial agreement relation. -/
theorem EnvMatchesTotal.toEnvMatches {env : REnv} {ρ : Nat → Nat}
    (h : EnvMatchesTotal env ρ) : EnvMatches env ρ := by
  intro x v hx
  obtain ⟨w, hw, hw64, hρ⟩ := h x
  rw [hx] at hw
  have hvw : v = w := by injection hw
  subst hvw
  exact ⟨hw64, hρ⟩

/-- Under a total environment, a well-typed modelled term always evaluates to a
    value of its own sort. -/
theorem evalR_some_sorted (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatchesTotal env ρ) {t : RTerm} (h : RValid t) :
    match rsort t with
    | Ty.bool => ∃ b, evalR env t = some (.bool b)
    | Ty.bitvec _ => ∃ v, evalR env t = some (.bits v) := by
  induction h with
  | bool b =>
      exact ⟨b, by simp [evalR]⟩
  | @not t ht hsort iht =>
      have iht' : ∃ b, evalR env t = some (.bool b) := by
        simpa [hsort] using iht
      obtain ⟨b, hb⟩ := iht'
      exact ⟨!b, by simp [evalR, hb]⟩
  | @var w x h1 h2 =>
      obtain ⟨v, hv, _, _⟩ := henv x
      exact ⟨maskRust v w, by simp [evalR, hv]⟩
  | @const w v h1 h2 h3 =>
      exact ⟨maskRust v w, by simp [evalR]⟩
  | @eq w l r h1 h2 hl hr hsl hsr ihl ihr =>
      have ihl' := by simpa [hsl] using ihl
      have ihr' := by simpa [hsr] using ihr
      obtain ⟨a, ha⟩ := ihl'
      obtain ⟨b, hb⟩ := ihr'
      refine ⟨decide (maskRust a w = maskRust b w), ?_⟩
      simp [evalR, evalBits, ha, hb]
  | @add w l r h1 h2 hl hr hsl hsr ihl ihr =>
      have ihl' := by simpa [hsl] using ihl
      have ihr' := by simpa [hsr] using ihr
      obtain ⟨a, ha⟩ := ihl'
      obtain ⟨b, hb⟩ := ihr'
      exact ⟨maskRust (wrapAdd (maskRust a w) (maskRust b w)) w,
        by simp [evalR, evalBits, ha, hb]⟩
  | @sub w l r h1 h2 hl hr hsl hsr ihl ihr =>
      have ihl' := by simpa [hsl] using ihl
      have ihr' := by simpa [hsr] using ihr
      obtain ⟨a, ha⟩ := ihl'
      obtain ⟨b, hb⟩ := ihr'
      exact ⟨maskRust (wrapSub (maskRust a w) (maskRust b w)) w,
        by simp [evalR, evalBits, ha, hb]⟩

/-- **A11 arithmetic/structural core (converse direction).**
    Under a total environment, every `Tnps.eval` result of a well-typed term is
    produced by the Rust model evaluator. -/
theorem Tnps_eval_to_evalR (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatchesTotal env ρ) {t : RTerm} (h : RValid t) :
    ∀ v, eval ρ (RTerm.toTnps t) = some v →
      evalR env t = some (Value.toRValue v) := by
  intro v hv
  have finish : ∀ rv, evalR env t = some rv →
      evalR env t = some (Value.toRValue v) := by
    intro rv hrv
    have hc := evalR_corresponds env ρ henv.toEnvMatches h rv hrv
    have hEq : RValue.toValue rv = v := by
      have hsome : some (RValue.toValue rv) = some v := by
        rw [← hc, hv]
      injection hsome with hinj
    have hinv : Value.toRValue (RValue.toValue rv) = rv := by
      cases rv <;> rfl
    rw [← hEq, hinv]
    exact hrv
  have hsome := evalR_some_sorted env ρ henv h
  generalize hty : rsort t = s at hsome
  cases s with
  | bool =>
      obtain ⟨b, hb⟩ := hsome
      exact finish (.bool b) hb
  | bitvec _ =>
      obtain ⟨v', hv'⟩ := hsome
      exact finish (.bits v') hv'

/-- Boolean validity corollary: if the Rust model evaluator returns `true` on
    a well-typed Boolean term, then `Tnps.eval` returns `some (.bool true)`. -/
theorem evalR_true_to_Tnps (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatches env ρ) {t : RTerm} (h : RValid t)
    (he : evalR env t = some (.bool true)) :
    eval ρ (RTerm.toTnps t) = some (.bool true) := by
  have hc := evalR_corresponds env ρ henv h (.bool true) he
  simpa [RValue.toValue] using hc

/-- **A11 model iff.**  For a well-typed term under a total environment, Rust
    model evaluation to `true` coincides with `Tnps.eval` to `true`. -/
theorem evalR_bool_true_iff (env : REnv) (ρ : Nat → Nat)
    (henv : EnvMatchesTotal env ρ) {t : RTerm} (h : RValid t) :
    evalR env t = some (.bool true) ↔
      eval ρ (RTerm.toTnps t) = some (.bool true) := by
  constructor
  · intro he
    exact evalR_true_to_Tnps env ρ henv.toEnvMatches h he
  · intro he
    have hc := Tnps_eval_to_evalR env ρ henv h (.bool true) he
    simpa [Value.toRValue] using hc

#print axioms maskRust_eq_mod
#print axioms maskRust_add
#print axioms maskRust_sub
#print axioms RValid.toHasType
#print axioms evalR_corresponds
#print axioms evalR_some_sorted
#print axioms Tnps_eval_to_evalR
#print axioms evalR_bool_true_iff

end EvalRefinement
