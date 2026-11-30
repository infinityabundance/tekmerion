/-
  G2More.lean — (P1)–(P4) of `research/08-TNPS-SEMANTICS.md` §1.7 for the
  **term** grammar (§1.1–§1.2) and the **DIMACS** grammar (§1.3).

  This file imports the LRAT parser development in `G2.lean` and reuses its
  token layer (`Str`, `renderNat`, `parseDec`, `joinOn`, `fieldsOn`, `parseAll`,
  `Pos`, `Lit`, `renderLit`, `parseLit`, …).  It does not modify `G2.lean`.

  THE TERM GRAMMAR (§1.1), matching `src/native/logic.rs`'s `Term::render`:

    term ::= "true" | "false" | "(" "not" SP term ")"
           | "(" tag SP width SP term SP term ")"     (tag ∈ eq/add/sub)
           | "(" "var" SP width SP name ")"
           | "(" "const" SP width SP literal ")"
    width ::= "bv" decimal        (decimal canonical, no leading zero)
    name  ::= name-start name-char*

  Rendering uses exactly one SP between tokens and no space before `)`.
  `Term::parse` is strict: it parses and then requires `render() == input`.  We
  model exactly that: a canonical-separator parser `parseLoose` followed by an
  equality check against `renderRaw` inside `parseTerm`.

  TYPED TARGET AND THE WIDTH BOUND.  The typed target is
  `TyTerm = { t : RawTerm // WellTyped t = true }`.  `WellTyped` requires:
  widths in `1..=64` (the Rust `check_width` bound — **modelled**, as a
  typed-target restriction, not as a separate overflow check), `const bvW v`
  with `v < 2^W` (for `W = 64`, any `Nat` below `2^64`, i.e. any `u64`), a
  grammar-valid `name`, and both operands of `eq`/`add`/`sub` to be `BitVec` of
  exactly the annotated width (§1.2 item 5, which `Term::parse` enforces by the
  re-render check).

  PROVED HERE (all completely, no `sorry`):
    * `parseTerm_sound` (P1), `parseTerm_render` (P2), `renderTerm_inj` (P3),
      `parseTerm_total` (P4), `parseTerm_det` (determinism).

  DIMACS (§1.3) is developed after the term grammar; see the section marker.

  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
  no `unsafe`, no `native_decide`.
-/

import G2

namespace G2More

open G2

/-! ## 1. Names -/

/-- A name-start character: `A..Z`, `a..z` or `_`. -/
def isNameStart (c : Char) : Bool :=
  decide (65 ≤ c.toNat ∧ c.toNat ≤ 90) ||
  decide (97 ≤ c.toNat ∧ c.toNat ≤ 122) ||
  decide (c = '_')

def isNameChar (c : Char) : Bool := isNameStart c || isDigitC c

def isName : Str → Bool
  | [] => false
  | c :: cs => isNameStart c && cs.all isNameChar

theorem isNameStart_spec {c : Char} (h : isNameStart c = true) :
    (65 ≤ c.toNat ∧ c.toNat ≤ 90) ∨ (97 ≤ c.toNat ∧ c.toNat ≤ 122) ∨
      c.toNat = 95 := by
  unfold isNameStart at h
  cases hA : decide (65 ≤ c.toNat ∧ c.toNat ≤ 90) with
  | true => exact Or.inl (of_decide_eq_true hA)
  | false =>
      cases hB : decide (97 ≤ c.toNat ∧ c.toNat ≤ 122) with
      | true => exact Or.inr (Or.inl (of_decide_eq_true hB))
      | false =>
          cases hC : decide (c = '_') with
          | false => rw [hA, hB, hC] at h; simp at h
          | true =>
              exact Or.inr (Or.inr (by
                have hc : c = '_' := of_decide_eq_true hC
                rw [hc]
                exact (by decide : ('_' : Char).toNat = 95)))

theorem isNameStart_ne_SP {c : Char} (h : isNameStart c = true) : c ≠ SP := by
  have hs := isNameStart_spec h
  have hsp : SP.toNat = 32 := by decide
  intro hc
  rw [hc, hsp] at hs
  omega

theorem isNameStart_ne_open {c : Char} (h : isNameStart c = true) : c ≠ '(' := by
  have hs := isNameStart_spec h
  have ho : ('(' : Char).toNat = 40 := by decide
  intro hc
  rw [hc, ho] at hs
  omega

theorem isNameStart_ne_close {c : Char} (h : isNameStart c = true) : c ≠ ')' := by
  have hs := isNameStart_spec h
  have hc0 : (')' : Char).toNat = 41 := by decide
  intro hc
  rw [hc, hc0] at hs
  omega

theorem isDigitC_ne_open {c : Char} (h : isDigitC c = true) : c ≠ '(' := by
  have ht := isDigitC_toNat h
  have ho : ('(' : Char).toNat = 40 := by decide
  intro hc
  rw [hc, ho] at ht
  omega

theorem isDigitC_ne_close {c : Char} (h : isDigitC c = true) : c ≠ ')' := by
  have ht := isDigitC_toNat h
  have hc0 : (')' : Char).toNat = 41 := by decide
  intro hc
  rw [hc, hc0] at ht
  omega

theorem isNameChar_ne_SP {c : Char} (h : isNameChar c = true) : c ≠ SP := by
  cases hs : isNameStart c with
  | false =>
      cases hd : isDigitC c with
      | false => rw [isNameChar, hs, hd] at h; simp at h
      | true => exact isDigitC_ne_SP hd
  | true => exact isNameStart_ne_SP hs

theorem isNameChar_ne_close {c : Char} (h : isNameChar c = true) : c ≠ ')' := by
  cases hs : isNameStart c with
  | false =>
      cases hd : isDigitC c with
      | false => rw [isNameChar, hs, hd] at h; simp at h
      | true => exact isDigitC_ne_close hd
  | true => exact isNameStart_ne_close hs

theorem isNameChar_ne_open {c : Char} (h : isNameChar c = true) : c ≠ '(' := by
  cases hs : isNameStart c with
  | false =>
      cases hd : isDigitC c with
      | false => rw [isNameChar, hs, hd] at h; simp at h
      | true => exact isDigitC_ne_open hd
  | true => exact isNameStart_ne_open hs

theorem isName_mem_ne_SP {s : Str} (h : isName s = true) : ∀ c ∈ s, c ≠ SP := by
  cases s with
  | nil => simp [isName] at h
  | cons c cs =>
      simp only [isName, Bool.and_eq_true] at h
      intro x hx
      rw [List.mem_cons] at hx
      rcases hx with rfl | hx
      · exact isNameStart_ne_SP h.1
      · exact isNameChar_ne_SP (List.all_eq_true.mp h.2 x hx)

theorem isName_mem_ne_close {s : Str} (h : isName s = true) :
    ∀ c ∈ s, c ≠ ')' := by
  cases s with
  | nil => simp [isName] at h
  | cons c cs =>
      simp only [isName, Bool.and_eq_true] at h
      intro x hx
      rw [List.mem_cons] at hx
      rcases hx with rfl | hx
      · exact isNameStart_ne_close h.1
      · exact isNameChar_ne_close (List.all_eq_true.mp h.2 x hx)

theorem isName_mem_ne_open {s : Str} (h : isName s = true) :
    ∀ c ∈ s, c ≠ '(' := by
  cases s with
  | nil => simp [isName] at h
  | cons c cs =>
      simp only [isName, Bool.and_eq_true] at h
      intro x hx
      rw [List.mem_cons] at hx
      rcases hx with rfl | hx
      · exact isNameStart_ne_open h.1
      · exact isNameChar_ne_open (List.all_eq_true.mp h.2 x hx)

theorem renderNat_mem_digit {n : Nat} {c : Char} (h : c ∈ renderNat n) :
    isDigitC c = true :=
  List.all_eq_true.mp (allDigits_renderNat n) c h

/-! ## 2. Splitting at a stop character -/

/-- Split at the first `stop`; the stop character is kept at the head of the
    second component, so the two components concatenate back to the input. -/
def takeUntil (stop : Char) : Str → Str × Str
  | [] => ([], [])
  | c :: cs =>
      if c = stop then ([], c :: cs)
      else
        match takeUntil stop cs with
        | (tok, rest) => (c :: tok, rest)

theorem takeUntil_split {stop : Char} :
    ∀ {s tok rest : Str}, takeUntil stop s = (tok, rest) → s = tok ++ rest := by
  intro s
  induction s with
  | nil =>
      intro tok rest h
      simp only [takeUntil] at h
      cases h
      rfl
  | cons c cs ih =>
      intro tok rest h
      simp only [takeUntil] at h
      by_cases hc : c = stop
      · rw [if_pos hc] at h
        cases h
        rfl
      · rw [if_neg hc] at h
        cases ht : takeUntil stop cs with
        | mk tok' rest' =>
            rw [ht] at h
            cases h
            rw [ih ht]
            rfl

theorem takeUntil_stop {stop : Char} :
    ∀ (tok rest : Str), (∀ c ∈ tok, c ≠ stop) →
      takeUntil stop (tok ++ stop :: rest) = (tok, stop :: rest) := by
  intro tok
  induction tok with
  | nil => intro rest _; simp [takeUntil]
  | cons c cs ih =>
      intro rest h
      have hc : c ≠ stop := h c (by simp)
      rw [List.cons_append]
      simp only [takeUntil, if_neg hc]
      rw [ih rest (fun x hx => h x (by simp [hx]))]

def renderBv (w : Nat) : Str := 'b' :: 'v' :: renderNat w

/-! ## 3. Raw terms and the well-typed target -/

inductive RawTerm where
  | tru
  | fls
  | not (t : RawTerm)
  | eq (w : Nat) (a b : RawTerm)
  | add (w : Nat) (a b : RawTerm)
  | sub (w : Nat) (a b : RawTerm)
  | var (w : Nat) (name : Str)
  | const (w : Nat) (value : Nat)
  deriving DecidableEq, Repr

def widthOf : RawTerm → Option Nat
  | .tru => none
  | .fls => none
  | .not _ => none
  | .eq _ _ _ => none
  | .add w _ _ => some w
  | .sub w _ _ => some w
  | .var w _ => some w
  | .const w _ => some w

/-- Well typing of the typed target: widths `1..=64`, `const bvW v` with
    `v < 2^W`, grammar-valid names, and `eq`/`add`/`sub` operands of the
    annotated width. -/
def WellTyped : RawTerm → Bool
  | .tru => true
  | .fls => true
  | .not t => WellTyped t && decide (widthOf t = none)
  | .eq w a b =>
      WellTyped a && WellTyped b && decide (widthOf a = some w) &&
      decide (widthOf b = some w) && decide (1 ≤ w) && decide (w ≤ 64)
  | .add w a b =>
      WellTyped a && WellTyped b && decide (widthOf a = some w) &&
      decide (widthOf b = some w) && decide (1 ≤ w) && decide (w ≤ 64)
  | .sub w a b =>
      WellTyped a && WellTyped b && decide (widthOf a = some w) &&
      decide (widthOf b = some w) && decide (1 ≤ w) && decide (w ≤ 64)
  | .var w name => isName name && decide (1 ≤ w) && decide (w ≤ 64)
  | .const w v => decide (1 ≤ w) && decide (w ≤ 64) && decide (v < 2 ^ w)

/-- Names are non-empty, `)`-free and space-free, so `takeUntil ')'` and the
    canonical-separator parser recover them exactly. -/
def GoodName (s : Str) : Prop :=
  s ≠ [] ∧ (∀ c ∈ s, c ≠ '(') ∧ (∀ c ∈ s, c ≠ ')') ∧ (∀ c ∈ s, c ≠ ' ')

def RawGood : RawTerm → Prop
  | .tru => True
  | .fls => True
  | .not t => RawGood t
  | .eq _ a b => RawGood a ∧ RawGood b
  | .add _ a b => RawGood a ∧ RawGood b
  | .sub _ a b => RawGood a ∧ RawGood b
  | .var _ name => GoodName name
  | .const _ _ => True

def renderRaw : RawTerm → Str
  | .tru => ['t', 'r', 'u', 'e']
  | .fls => ['f', 'a', 'l', 's', 'e']
  | .not t => '(' :: 'n' :: 'o' :: 't' :: ' ' :: (renderRaw t ++ [')'])
  | .eq w a b =>
      '(' :: 'e' :: 'q' :: ' ' ::
        (renderBv w ++ (' ' :: (renderRaw a ++ (' ' :: (renderRaw b ++ [')'])))))
  | .add w a b =>
      '(' :: 'a' :: 'd' :: 'd' :: ' ' ::
        (renderBv w ++ (' ' :: (renderRaw a ++ (' ' :: (renderRaw b ++ [')'])))))
  | .sub w a b =>
      '(' :: 's' :: 'u' :: 'b' :: ' ' ::
        (renderBv w ++ (' ' :: (renderRaw a ++ (' ' :: (renderRaw b ++ [')'])))))
  | .var w name =>
      '(' :: 'v' :: 'a' :: 'r' :: ' ' :: (renderBv w ++ (' ' :: (name ++ [')'])))
  | .const w v =>
      '(' :: 'c' :: 'o' :: 'n' :: 's' :: 't' :: ' ' ::
        (renderBv w ++ (' ' :: (renderNat v ++ [')'])))

/-! ## 4. The canonical-separator raw parser -/

def parseBvL : Str → Option (Nat × Str)
  | 'b' :: 'v' :: rest =>
      match takeUntil ' ' rest with
      | (tok, r) =>
          match parseDec tok with
          | some n => some (n, r)
          | none => none
  | _ => none

mutual
def parseBinF (mk : Nat → RawTerm → RawTerm → RawTerm) : Nat → Str → Option (RawTerm × Str)
  | 0, _ => none
  | n + 1, s =>
      match parseBvL s with
      | none => none
      | some (w, r1) =>
          match r1 with
          | ' ' :: r1' =>
              match parseLooseF n r1' with
              | none => none
              | some (a, r2) =>
                  match r2 with
                  | ' ' :: r2' =>
                      match parseLooseF n r2' with
                      | none => none
                      | some (b, r3) =>
                          match r3 with
                          | ')' :: r3' => some (mk w a b, r3')
                          | _ => none
                  | _ => none
          | _ => none

def parseLooseF : Nat → Str → Option (RawTerm × Str)
  | 0, _ => none
  | n + 1, s =>
      match s with
      | [] => none
      | 't' :: 'r' :: 'u' :: 'e' :: rest => some (.tru, rest)
      | 'f' :: 'a' :: 'l' :: 's' :: 'e' :: rest => some (.fls, rest)
      | '(' :: 'n' :: 'o' :: 't' :: ' ' :: rest0 =>
          match parseLooseF n rest0 with
          | none => none
          | some (t, r) =>
              match r with
              | ')' :: r' => some (.not t, r')
              | _ => none
      | '(' :: 'e' :: 'q' :: ' ' :: rest0 => parseBinF (fun w a b => .eq w a b) n rest0
      | '(' :: 'a' :: 'd' :: 'd' :: ' ' :: rest0 => parseBinF (fun w a b => .add w a b) n rest0
      | '(' :: 's' :: 'u' :: 'b' :: ' ' :: rest0 => parseBinF (fun w a b => .sub w a b) n rest0
      | '(' :: 'v' :: 'a' :: 'r' :: ' ' :: rest0 =>
          match parseBvL rest0 with
          | none => none
          | some (w, r1) =>
              match r1 with
              | ' ' :: r1' =>
                  match takeUntil ')' r1' with
                  | (name, r2) =>
                      match r2 with
                      | ')' :: r3 => some (.var w name, r3)
                      | _ => none
              | _ => none
      | '(' :: 'c' :: 'o' :: 'n' :: 's' :: 't' :: ' ' :: rest0 =>
          match parseBvL rest0 with
          | none => none
          | some (w, r1) =>
              match r1 with
              | ' ' :: r1' =>
                  match takeUntil ')' r1' with
                  | (tok, r2) =>
                      match parseDec tok with
                      | none => none
                      | some v =>
                          match r2 with
                          | ')' :: r3 => some (.const w v, r3)
                          | _ => none
              | _ => none
      | _ => none
end

/-- The raw parser (canonical separators only). -/
def parseLoose (s : Str) : Option (RawTerm × Str) := parseLooseF (s.length + 1) s

abbrev TyTerm := { t : RawTerm // WellTyped t = true }

def renderTerm (a : TyTerm) : Str := renderRaw a.val

/-- Canonical parser: parse, then require the input to be exactly the canonical
    rendering (the `render() == input` check of `Term::parse`). -/
def parseTerm (s : Str) : Option TyTerm :=
  match parseLoose s with
  | none => none
  | some (t, rest) =>
      match rest with
      | [] =>
          if h : WellTyped t = true then
            if renderRaw t = s then some ⟨t, h⟩ else none
          else none
      | _ => none

/-! ## 5. P2 for the raw parser -/

theorem takeUntil_SP_renderNat (w : Nat) (rest : Str) :
    takeUntil ' ' (renderNat w ++ ' ' :: rest) = (renderNat w, ' ' :: rest) :=
  takeUntil_stop (renderNat w) rest
    (fun _ hc => isDigitC_ne_SP (renderNat_mem_digit hc))

theorem takeUntil_close_renderNat (v : Nat) (rest : Str) :
    takeUntil ')' (renderNat v ++ ')' :: rest) = (renderNat v, ')' :: rest) :=
  takeUntil_stop (renderNat v) rest
    (fun _ hc => isDigitC_ne_close (renderNat_mem_digit hc))

theorem parseBvL_complete (w : Nat) (rest : Str) :
    parseBvL (renderBv w ++ ' ' :: rest) = some (w, ' ' :: rest) := by
  simp only [renderBv, List.cons_append]
  simp only [parseBvL]
  rw [takeUntil_SP_renderNat w rest]
  simp only [parseDec_renderNat]

theorem parseNotF_step (t : RawTerm) (rest : Str) (n : Nat)
    (hrec : parseLooseF n (renderRaw t ++ List.cons ')' rest)
              = some (t, List.cons ')' rest)) :
    parseLooseF (n + 1) (renderRaw (.not t) ++ rest) = some (.not t, rest) := by
  simp only [renderRaw, List.cons_append, List.append_assoc, List.nil_append]
  simp [parseLooseF]
  rw [hrec]
  rfl

theorem parseVarF_step (w : Nat) (name : Str) (rest : Str) (n : Nat)
    (hname : GoodName name) :
    parseLooseF (n + 1) (renderRaw (.var w name) ++ rest) = some (.var w name, rest) := by
  simp only [renderRaw, List.cons_append, List.append_assoc, List.nil_append]
  simp [parseLooseF]
  rw [parseBvL_complete]
  simp
  rw [takeUntil_stop name rest hname.2.2.1]
  rfl

theorem parseConstF_step (w : Nat) (v : Nat) (rest : Str) (n : Nat) :
    parseLooseF (n + 1) (renderRaw (.const w v) ++ rest) = some (.const w v, rest) := by
  simp only [renderRaw, List.cons_append, List.append_assoc, List.nil_append]
  simp [parseLooseF]
  rw [parseBvL_complete]
  simp
  rw [takeUntil_close_renderNat]
  simp
  rw [parseDec_renderNat]

theorem parseBinF_step (mk : Nat → RawTerm → RawTerm → RawTerm)
    (w : Nat) (a b : RawTerm) (rest : Str) (m : Nat)
    (hca : parseLooseF m (renderRaw a ++ List.cons ' ' (renderRaw b ++ List.cons ')' rest))
             = some (a, List.cons ' ' (renderRaw b ++ List.cons ')' rest)))
    (hcb : parseLooseF m (renderRaw b ++ List.cons ')' rest)
             = some (b, List.cons ')' rest)) :
    parseBinF mk (m + 1)
      (renderBv w ++ List.cons ' ' (renderRaw a ++ List.cons ' ' (renderRaw b ++ List.cons ')' rest)))
      = some (mk w a b, rest) := by
  simp only [parseBinF]
  rw [parseBvL_complete]
  simp
  rw [hca]
  simp
  rw [hcb]
  rfl

theorem parseLooseF_complete (t : RawTerm) :
    ∀ (rest : Str) (k : Nat), RawGood t →
      (renderRaw t ++ rest).length + 1 ≤ k →
      parseLooseF k (renderRaw t ++ rest) = some (t, rest) := by
  induction t with
  | tru =>
      intro rest k _ hb
      cases k with
      | zero => simp at hb
      | succ n => simp [renderRaw, parseLooseF]
  | fls =>
      intro rest k _ hb
      cases k with
      | zero => simp at hb
      | succ n => simp [renderRaw, parseLooseF]
  | not t ih =>
      intro rest k hg hb
      cases k with
      | zero => simp at hb
      | succ n =>
          have hb' : (renderRaw t ++ List.cons ')' rest).length + 1 ≤ n := by
            simp only [renderRaw, List.length_cons, List.length_append,
              List.length_nil] at hb
            simp only [List.length_cons, List.length_append, List.length_nil]
            omega
          exact parseNotF_step t rest n (ih (List.cons ')' rest) n hg hb')
  | eq w a b iha ihb =>
      intro rest k hg hb
      cases k with
      | zero => simp at hb
      | succ n =>
          cases n with
          | zero =>
              simp only [renderRaw, List.length_cons, List.length_append,
                List.length_nil, renderBv] at hb
              omega
          | succ m =>
              have hbs : (renderRaw a).length + (renderRaw b).length + rest.length
                    + (renderNat w).length + 8 ≤ m := by
                simp only [renderRaw, renderBv, List.length_cons, List.length_append,
                  List.length_nil] at hb
                omega
              have hba : (renderRaw a ++ List.cons ' ' (renderRaw b ++ List.cons ')' rest)).length + 1 ≤ m := by
                simp only [List.length_cons, List.length_append]
                omega
              have hbb : (renderRaw b ++ List.cons ')' rest).length + 1 ≤ m := by
                simp only [List.length_cons, List.length_append]
                omega
              have hca := iha (List.cons ' ' (renderRaw b ++ List.cons ')' rest)) m hg.1 hba
              have hcb := ihb (List.cons ')' rest) m hg.2 hbb
              simp only [renderRaw, List.cons_append, List.append_assoc, List.nil_append]
              simp [parseLooseF]
              exact parseBinF_step (fun w a b => .eq w a b) w a b rest m hca hcb
  | add w a b iha ihb =>
      intro rest k hg hb
      cases k with
      | zero => simp at hb
      | succ n =>
          cases n with
          | zero =>
              simp only [renderRaw, List.length_cons, List.length_append,
                List.length_nil, renderBv] at hb
              omega
          | succ m =>
              have hbs : (renderRaw a).length + (renderRaw b).length + rest.length
                    + (renderNat w).length + 8 ≤ m := by
                simp only [renderRaw, renderBv, List.length_cons, List.length_append,
                  List.length_nil] at hb
                omega
              have hba : (renderRaw a ++ List.cons ' ' (renderRaw b ++ List.cons ')' rest)).length + 1 ≤ m := by
                simp only [List.length_cons, List.length_append]
                omega
              have hbb : (renderRaw b ++ List.cons ')' rest).length + 1 ≤ m := by
                simp only [List.length_cons, List.length_append]
                omega
              have hca := iha (List.cons ' ' (renderRaw b ++ List.cons ')' rest)) m hg.1 hba
              have hcb := ihb (List.cons ')' rest) m hg.2 hbb
              simp only [renderRaw, List.cons_append, List.append_assoc, List.nil_append]
              simp [parseLooseF]
              exact parseBinF_step (fun w a b => .add w a b) w a b rest m hca hcb
  | sub w a b iha ihb =>
      intro rest k hg hb
      cases k with
      | zero => simp at hb
      | succ n =>
          cases n with
          | zero =>
              simp only [renderRaw, List.length_cons, List.length_append,
                List.length_nil, renderBv] at hb
              omega
          | succ m =>
              have hbs : (renderRaw a).length + (renderRaw b).length + rest.length
                    + (renderNat w).length + 8 ≤ m := by
                simp only [renderRaw, renderBv, List.length_cons, List.length_append,
                  List.length_nil] at hb
                omega
              have hba : (renderRaw a ++ List.cons ' ' (renderRaw b ++ List.cons ')' rest)).length + 1 ≤ m := by
                simp only [List.length_cons, List.length_append]
                omega
              have hbb : (renderRaw b ++ List.cons ')' rest).length + 1 ≤ m := by
                simp only [List.length_cons, List.length_append]
                omega
              have hca := iha (List.cons ' ' (renderRaw b ++ List.cons ')' rest)) m hg.1 hba
              have hcb := ihb (List.cons ')' rest) m hg.2 hbb
              simp only [renderRaw, List.cons_append, List.append_assoc, List.nil_append]
              simp [parseLooseF]
              exact parseBinF_step (fun w a b => .sub w a b) w a b rest m hca hcb
  | var w name =>
      intro rest k hg hb
      cases k with
      | zero => simp at hb
      | succ n => exact parseVarF_step w name rest n hg
  | const w v =>
      intro rest k _ hb
      cases k with
      | zero => simp at hb
      | succ n => exact parseConstF_step w v rest n

/-! ## 6. Well-typed terms are raw-good -/

theorem rawGood_of_wellTyped (t : RawTerm) (h : WellTyped t = true) : RawGood t := by
  induction t with
  | tru => trivial
  | fls => trivial
  | not t ih =>
      simp only [WellTyped, Bool.and_eq_true, and_assoc] at h
      exact ih h.1
  | eq w a b iha ihb =>
      simp only [WellTyped, Bool.and_eq_true, and_assoc] at h
      exact ⟨iha h.1, ihb h.2.1⟩
  | add w a b iha ihb =>
      simp only [WellTyped, Bool.and_eq_true, and_assoc] at h
      exact ⟨iha h.1, ihb h.2.1⟩
  | sub w a b iha ihb =>
      simp only [WellTyped, Bool.and_eq_true, and_assoc] at h
      exact ⟨iha h.1, ihb h.2.1⟩
  | var w name =>
      simp only [WellTyped, Bool.and_eq_true, and_assoc] at h
      have h1 : isName name = true := h.1
      cases name with
      | nil => simp [isName] at h1
      | cons c cs => exact ⟨by simp, isName_mem_ne_open h1, isName_mem_ne_close h1, isName_mem_ne_SP h1⟩
  | const w v => trivial

/-! ## 7. P1–P4 for canonical terms -/

/-- P1: an accepted term is its own canonical rendering. -/
theorem parseTerm_sound {s : Str} {a : TyTerm} (h : parseTerm s = some a) :
    renderTerm a = s := by
  unfold parseTerm at h
  cases hp : parseLoose s with
  | none =>
      rw [hp] at h
      simp at h
  | some p =>
      obtain ⟨t, rest⟩ := p
      rw [hp] at h
      dsimp only at h
      cases rest with
      | cons c cs => simp at h
      | nil =>
          by_cases hw : WellTyped t = true
          · rw [dif_pos hw] at h
            by_cases hb : renderRaw t = s
            · rw [if_pos hb] at h
              rw [Option.some.injEq] at h
              subst h
              exact hb
            · rw [if_neg hb] at h
              cases h
          · rw [dif_neg hw] at h
            cases h

/-- P2: every well-typed term re-parses. -/
theorem parseTerm_render (a : TyTerm) : parseTerm (renderTerm a) = some a := by
  cases a with
  | mk t hw =>
      have hgood : RawGood t := rawGood_of_wellTyped t hw
      have hlen : (renderRaw t ++ ([] : Str)).length + 1 ≤ (renderRaw t).length + 1 := by
        simp only [List.append_nil]
        omega
      have hparse : parseLoose (renderRaw t) = some (t, []) := by
        unfold parseLoose
        simpa [List.append_nil] using
          parseLooseF_complete t [] ((renderRaw t).length + 1) hgood hlen
      show parseTerm (renderRaw t) = some ⟨t, hw⟩
      unfold parseTerm
      rw [hparse]
      dsimp only
      rw [dif_pos hw]
      rw [if_pos rfl]

theorem parseTerm_det {s : Str} {a a' : TyTerm}
    (h : parseTerm s = some a) (h' : parseTerm s = some a') : a = a' :=
  Option.some.inj (h.symm.trans h')

/-- P3: the rendering is injective on well-typed terms. -/
theorem renderTerm_inj {a a' : TyTerm} (h : renderTerm a = renderTerm a') : a = a' := by
  have h1 := parseTerm_render a
  rw [h, parseTerm_render a'] at h1
  exact Option.some.inj h1.symm

/-- P4: rejection is exactly non-membership in the image of `renderTerm`. -/
theorem parseTerm_total (s : Str) :
    parseTerm s = none ↔ ¬ ∃ a, renderTerm a = s := by
  constructor
  · intro h ⟨a, ha⟩
    rw [← ha, parseTerm_render] at h
    exact absurd h (by simp)
  · intro h
    cases hp : parseTerm s with
    | none => rfl
    | some a => exact absurd ⟨a, parseTerm_sound hp⟩ h

/-! ## 8. Term rejection lemmas -/

/-- Parenthesis balance (`(` is `+1`, `)` is `-1`). -/
def balance : Str → Int
  | [] => 0
  | c :: cs => balance cs + (if c = '(' then 1 else if c = ')' then -1 else 0)

theorem balance_append (s u : Str) : balance (s ++ u) = balance s + balance u := by
  induction s with
  | nil => simp [balance]
  | cons c cs ih =>
      simp only [List.cons_append, balance, ih]
      omega

theorem balance_of_noParens {s : Str}
    (h : ∀ c ∈ s, c ≠ '(' ∧ c ≠ ')') : balance s = 0 := by
  induction s with
  | nil => rfl
  | cons c cs ih =>
      have hc := h c (by simp)
      have hcs : ∀ x ∈ cs, x ≠ '(' ∧ x ≠ ')' := fun x hx => h x (by simp [hx])
      simp only [balance, if_neg hc.1, if_neg hc.2, ih hcs]
      omega

theorem balance_of_all_digits {s : Str} (h : allDigits s = true) : balance s = 0 := by
  induction s with
  | nil => rfl
  | cons c cs ih =>
      simp only [allDigits, List.all_cons, Bool.and_eq_true] at h
      have h1 : c ≠ '(' := isDigitC_ne_open h.1
      have h2 : c ≠ ')' := isDigitC_ne_close h.1
      simp only [balance, if_neg h1, if_neg h2, ih h.2]
      omega

theorem balance_renderNat (n : Nat) : balance (renderNat n) = 0 :=
  balance_of_all_digits (allDigits_renderNat n)

theorem balance_renderBv (w : Nat) : balance (renderBv w) = 0 := by
  simp [renderBv, balance, balance_renderNat]

theorem renderRaw_balanced_good (t : RawTerm) (hg : RawGood t) :
    balance (renderRaw t) = 0 := by
  induction t with
  | tru => simp [renderRaw, balance]
  | fls => simp [renderRaw, balance]
  | not t ih => simp [renderRaw, balance, balance_append, ih hg]
  | eq w a b iha ihb =>
      simp [renderRaw, balance, balance_append, balance_renderBv, iha hg.1, ihb hg.2]
  | add w a b iha ihb =>
      simp [renderRaw, balance, balance_append, balance_renderBv, iha hg.1, ihb hg.2]
  | sub w a b iha ihb =>
      simp [renderRaw, balance, balance_append, balance_renderBv, iha hg.1, ihb hg.2]
  | var w name =>
      have hp : ∀ c ∈ name, c ≠ '(' ∧ c ≠ ')' :=
        fun c hc => ⟨hg.2.1 c hc, hg.2.2.1 c hc⟩
      simp [renderRaw, balance, balance_append, balance_renderBv,
        balance_of_noParens hp]
  | const w v =>
      simp [renderRaw, balance, balance_append, balance_renderBv, balance_renderNat]

theorem parseTerm_unbalanced {s : Str} (h : balance s ≠ 0) : parseTerm s = none := by
  cases hp : parseTerm s with
  | none => rfl
  | some a =>
      exfalso
      apply h
      have hs := parseTerm_sound hp
      rw [← hs]
      unfold renderTerm
      exact renderRaw_balanced_good a.val (rawGood_of_wellTyped a.val a.property)

theorem parseTerm_leading_SP (s : Str) : parseTerm (List.cons ' ' s) = none := by
  unfold parseTerm parseLoose
  simp [parseLooseF]

/-- Adding any non-empty suffix to a raw-good term's rendering is refused
    (trailing tokens, trailing whitespace, extra whitespace/separators). -/
theorem parseTerm_render_append_none {t : RawTerm} {u : Str}
    (hg : RawGood t) (hu : u ≠ []) : parseTerm (renderRaw t ++ u) = none := by
  have hp : parseLoose (renderRaw t ++ u) = some (t, u) := by
    unfold parseLoose
    exact parseLooseF_complete t u ((renderRaw t ++ u).length + 1) hg (by omega)
  unfold parseTerm
  rw [hp]
  cases u with
  | nil => exact absurd rfl hu
  | cons c cs => rfl

/-- A raw term that is not well typed is not accepted at its own rendering. -/
theorem parseTerm_render_not_wellTyped {t : RawTerm} (hg : RawGood t)
    (hw : WellTyped t = false) : parseTerm (renderRaw t) = none := by
  have hp : parseLoose (renderRaw t) = some (t, []) := by
    unfold parseLoose
    simpa using parseLooseF_complete t [] ((renderRaw t).length + 1) hg (by simp)
  unfold parseTerm
  rw [hp]
  dsimp only
  rw [dif_neg (by rw [hw]; simp)]

/-- Names are `1..=64`; a zero-width variable is refused. -/
theorem parseTerm_var_width_zero (name : Str) (hname : isName name = true) :
    parseTerm (renderRaw (.var 0 name)) = none := by
  apply parseTerm_render_not_wellTyped
  · cases name with
    | nil => simp [isName] at hname
    | cons c cs =>
        exact ⟨by simp, isName_mem_ne_open hname, isName_mem_ne_close hname,
          isName_mem_ne_SP hname⟩
  · simp [WellTyped]

/-- A width above `64` is refused. -/
theorem parseTerm_var_width_too_large (name : Str) (hname : isName name = true) :
    parseTerm (renderRaw (.var 65 name)) = none := by
  apply parseTerm_render_not_wellTyped
  · cases name with
    | nil => simp [isName] at hname
    | cons c cs =>
        exact ⟨by simp, isName_mem_ne_open hname, isName_mem_ne_close hname,
          isName_mem_ne_SP hname⟩
  · simp [WellTyped]

/-- `const bvW v` requires `v < 2^W`; an out-of-range constant is refused. -/
theorem parseTerm_const_out_of_range (w v : Nat) (h1 : 1 ≤ w) (h2 : w ≤ 64)
    (hv : 2 ^ w ≤ v) : parseTerm (renderRaw (.const w v)) = none := by
  apply parseTerm_render_not_wellTyped (t := .const w v) (hg := trivial)
  have hlt : ¬ v < 2 ^ w := by omega
  simp [WellTyped, h1, h2, hlt]

/-! ## 9. DIMACS (§1.3)

  `p cnf <n> <m>` NL, then `m` clause lines, each `lit (SP lit)* SP "0"` or
  `0` (the empty clause).  Exactly one SP between tokens, no SP before `0`
  beyond the separator, one final NL, no empty/comment lines, `|lit| ≤ n`,
  and exactly `m` clause lines.  A literal is `-?Pos`, so the magnitude is
  positive and `0` cannot occur inside a clause. -/

structure CnfRaw where
  numVars : Nat
  clauses : List (List Lit)

/-- Well-formedness of a DIMACS instance: every literal magnitude is at most
    the declared variable count. -/
def WellFormedCnf (c : CnfRaw) : Bool :=
  c.clauses.all (fun C => C.all (fun l => decide (l.mag.val ≤ c.numVars)))

abbrev TyCnf := { c : CnfRaw // WellFormedCnf c = true }

def renderHeaderBody (n m : Nat) : Str :=
  joinOn SP [['p'], ['c', 'n', 'f'], renderNat n, renderNat m]

def renderClauseBody (C : List Lit) : Str :=
  joinOn SP (C.map renderLit ++ [['0']])

def renderCnf (c : CnfRaw) : Str :=
  joinOn NL (renderHeaderBody c.numVars c.clauses.length :: c.clauses.map renderClauseBody)
    ++ [NL]

def parseHeaderBody (line : Str) : Option (Nat × Nat) :=
  match fieldsOn SP line with
  | some (a :: b :: nf :: mf :: []) =>
      match a, b with
      | ['p'], ['c', 'n', 'f'] =>
          match parseDec nf, parseDec mf with
          | some n, some m => some (n, m)
          | _, _ => none
      | _, _ => none
  | _ => none

def parseClauseBody (n : Nat) (line : Str) : Option (List Lit) :=
  match fieldsOn SP line with
  | none => none
  | some ts =>
      match ts.reverse with
      | [] => none
      | last :: revInit =>
          if last = ['0'] then
            match parseAll parseLit revInit.reverse with
            | none => none
            | some lits =>
                if lits.all (fun l => decide (l.mag.val ≤ n)) then some lits else none
          else none

def parseHeaderLoose (line : Str) : Option (Nat × Nat) :=
  match fieldsOn SP line with
  | some (a :: b :: rest) =>
      if a = ['p'] ∧ b = ['c', 'n', 'f'] then
        match parseAll parseDec rest with
        | some [n, m] => some (n, m)
        | _ => none
      else none
  | _ => none

def parseClauseLoose (line : Str) : Option (List Lit) :=
  match fieldsOn SP line with
  | none => none
  | some ts =>
      match ts.reverse with
      | [] => none
      | last :: revInit =>
          if last = ['0'] then parseAll parseLit revInit.reverse else none

def parseCnfLoose (s : Str) : Option CnfRaw :=
  match s.reverse with
  | [] => none
  | c :: bodyRev =>
      if c = NL then
        match fieldsOn NL bodyRev.reverse with
        | some (header :: lines) =>
            match parseHeaderLoose header with
            | some (n, m) =>
                match parseAll parseClauseLoose lines with
                | some css =>
                    if css.length = m then some ⟨n, css⟩ else none
                | none => none
            | none => none
        | _ => none
      else none

/-- Canonical DIMACS parser: loose parse, well-formedness, then the input must
    be exactly the canonical rendering (the `to_dimacs() == text` check of
    `Cnf::parse_dimacs`). -/
def parseCnf (s : Str) : Option TyCnf :=
  match parseCnfLoose s with
  | none => none
  | some c =>
      if h : WellFormedCnf c = true then
        if renderCnf c = s then some ⟨c, h⟩ else none
      else none

/-! ### Token facts -/

theorem sp_ne_p : ('p' : Char) ≠ SP := by decide
theorem sp_ne_c : ('c' : Char) ≠ SP := by decide
theorem sp_ne_n : ('n' : Char) ≠ SP := by decide
theorem sp_ne_f : ('f' : Char) ≠ SP := by decide
theorem sp_ne_0 : ('0' : Char) ≠ SP := by decide

theorem mem_four {α : Type} {a b c d x : α} (h : x ∈ [a, b, c, d]) :
    x = a ∨ x = b ∨ x = c ∨ x = d := by
  simp only [List.mem_cons, List.not_mem_nil, or_false] at h
  exact h

theorem headerTokens_ok (n m : Nat) :
    (∀ t ∈ [['p'], ['c', 'n', 'f'], renderNat n, renderNat m], t ≠ []) ∧
    (∀ t ∈ [['p'], ['c', 'n', 'f'], renderNat n, renderNat m], ∀ c ∈ t, c ≠ SP) := by
  constructor
  · intro t ht
    rcases mem_four ht with rfl | rfl | rfl | rfl
    · simp
    · simp
    · exact renderNat_ne_nil n
    · exact renderNat_ne_nil m
  · intro t ht c hc
    rcases mem_four ht with rfl | rfl | rfl | rfl
    · rw [List.mem_singleton] at hc
      subst hc; exact sp_ne_p
    · simp only [List.mem_cons, List.not_mem_nil, or_false] at hc
      rcases hc with rfl | rfl | rfl
      · exact sp_ne_c
      · exact sp_ne_n
      · exact sp_ne_f
    · exact isDigitC_ne_SP (renderNat_mem_digit hc)
    · exact isDigitC_ne_SP (renderNat_mem_digit hc)

theorem clauseTokens_ok (C : List Lit) :
    (∀ t ∈ C.map renderLit ++ [['0']], t ≠ []) ∧
    (∀ t ∈ C.map renderLit ++ [['0']], ∀ c ∈ t, c ≠ SP) := by
  constructor
  · intro t ht
    rw [List.mem_append] at ht
    rcases ht with ht | ht
    · obtain ⟨l, -, rfl⟩ := List.mem_map.mp ht
      exact renderLit_ne_nil l
    · rw [List.mem_singleton] at ht
      subst ht
      simp
  · intro t ht c hc
    rw [List.mem_append] at ht
    rcases ht with ht | ht
    · obtain ⟨l, -, rfl⟩ := List.mem_map.mp ht
      exact renderLit_noSP l c hc
    · rw [List.mem_singleton] at ht
      subst ht
      rw [List.mem_singleton] at hc
      subst hc
      exact sp_ne_0

theorem parseHeaderBody_render (n m : Nat) :
    parseHeaderBody (renderHeaderBody n m) = some (n, m) := by
  unfold parseHeaderBody renderHeaderBody
  rw [fieldsOn_joinOn (sep := SP) [['p'], ['c', 'n', 'f'], renderNat n, renderNat m]
    (headerTokens_ok n m).1 (headerTokens_ok n m).2 (by simp)]
  simp only [parseDec_renderNat]

theorem parseClauseBody_render (n : Nat) (C : List Lit)
    (h : ∀ l, l ∈ C → l.mag.val ≤ n) :
    parseClauseBody n (renderClauseBody C) = some C := by
  unfold parseClauseBody renderClauseBody
  rw [fieldsOn_joinOn (sep := SP) (C.map renderLit ++ [['0']])
    (clauseTokens_ok C).1 (clauseTokens_ok C).2 (by simp)]
  simp only [List.reverse_append, List.reverse_singleton, List.reverse_reverse,
    List.cons_append, List.nil_append, if_pos rfl,
    parseAll_render parseLit renderLit parseLit_renderLit]
  have hall : C.all (fun l => decide (l.mag.val ≤ n)) = true := by
    apply List.all_eq_true.mpr
    intro l hl
    exact decide_eq_true_eq.mpr (h l hl)
  rw [hall]
  rfl

theorem parseHeaderLoose_render (n m : Nat) :
    parseHeaderLoose (renderHeaderBody n m) = some (n, m) := by
  unfold parseHeaderLoose renderHeaderBody
  rw [fieldsOn_joinOn (sep := SP) [['p'], ['c', 'n', 'f'], renderNat n, renderNat m]
    (headerTokens_ok n m).1 (headerTokens_ok n m).2 (by simp)]
  simp [parseAll, parseDec_renderNat]

theorem parseClauseLoose_render (C : List Lit) :
    parseClauseLoose (renderClauseBody C) = some C := by
  unfold parseClauseLoose renderClauseBody
  rw [fieldsOn_joinOn (sep := SP) (C.map renderLit ++ [['0']])
    (clauseTokens_ok C).1 (clauseTokens_ok C).2 (by simp)]
  simp only [List.reverse_append, List.reverse_singleton, List.reverse_reverse,
    List.cons_append, List.nil_append, if_pos rfl,
    parseAll_render parseLit renderLit parseLit_renderLit]
  simp only [reduceIte]

theorem headerBody_ne_nil (n m : Nat) : renderHeaderBody n m ≠ [] := by
  unfold renderHeaderBody
  exact joinOn_ne_nil (headerTokens_ok n m).1 (by simp)

theorem clauseBody_ne_nil (C : List Lit) : renderClauseBody C ≠ [] := by
  unfold renderClauseBody
  exact joinOn_ne_nil (clauseTokens_ok C).1 (by simp)

theorem headerBody_noNL (n m : Nat) :
    ∀ ch ∈ renderHeaderBody n m, ch ≠ NL := by
  unfold renderHeaderBody
  apply joinOn_noNL SP (by decide)
  intro t ht ch hch
  rcases mem_four ht with rfl | rfl | rfl | rfl
  · rw [List.mem_singleton] at hch
    subst hch; decide
  · simp only [List.mem_cons, List.not_mem_nil, or_false] at hch
    rcases hch with rfl | rfl | rfl <;> decide
  · exact isDigitC_ne_NL (renderNat_mem_digit hch)
  · exact isDigitC_ne_NL (renderNat_mem_digit hch)

theorem clauseBody_noNL (C : List Lit) :
    ∀ ch ∈ renderClauseBody C, ch ≠ NL := by
  unfold renderClauseBody
  apply joinOn_noNL SP (by decide)
  intro t ht ch hch
  rw [List.mem_append] at ht
  rcases ht with ht | ht
  · obtain ⟨l, -, rfl⟩ := List.mem_map.mp ht
    exact renderLit_noNL l ch hch
  · rw [List.mem_singleton] at ht
    subst ht
    rw [List.mem_singleton] at hch
    subst hch
    decide

theorem lineBodies_ok (c : CnfRaw) :
    (∀ t ∈ renderHeaderBody c.numVars c.clauses.length :: c.clauses.map renderClauseBody,
        t ≠ []) ∧
    (∀ t ∈ renderHeaderBody c.numVars c.clauses.length :: c.clauses.map renderClauseBody,
        ∀ ch ∈ t, ch ≠ NL) := by
  constructor
  · intro t ht
    rw [List.mem_cons] at ht
    rcases ht with rfl | ht
    · exact headerBody_ne_nil _ _
    · obtain ⟨C, -, rfl⟩ := List.mem_map.mp ht
      exact clauseBody_ne_nil C
  · intro t ht ch hch
    rw [List.mem_cons] at ht
    rcases ht with rfl | ht
    · exact headerBody_noNL _ _ ch hch
    · obtain ⟨C, -, rfl⟩ := List.mem_map.mp ht
      exact clauseBody_noNL C ch hch

theorem parseCnfLoose_render (c : CnfRaw) :
    parseCnfLoose (renderCnf c) = some c := by
  cases c with
  | mk n cs =>
      unfold renderCnf parseCnfLoose
      rw [List.reverse_append, List.reverse_singleton]
      simp only [List.cons_append, List.nil_append, List.reverse_reverse]
      simp only [reduceIte]
      rw [fieldsOn_joinOn (sep := NL)
        (renderHeaderBody n cs.length :: cs.map renderClauseBody)
        (lineBodies_ok ⟨n, cs⟩).1 (lineBodies_ok ⟨n, cs⟩).2 (by simp)]
      dsimp only
      rw [parseHeaderLoose_render]
      dsimp only
      rw [parseAll_render parseClauseLoose renderClauseBody parseClauseLoose_render cs]
      dsimp only
      rw [if_pos rfl]

/-! ### P1–P4 for canonical DIMACS -/

theorem parseCnf_sound {s : Str} {a : TyCnf} (h : parseCnf s = some a) :
    renderCnf a.val = s := by
  unfold parseCnf at h
  cases hp : parseCnfLoose s with
  | none =>
      rw [hp] at h
      simp at h
  | some c =>
      rw [hp] at h
      dsimp only at h
      by_cases hw : WellFormedCnf c = true
      · rw [dif_pos hw] at h
        by_cases hb : renderCnf c = s
        · rw [if_pos hb] at h
          rw [Option.some.injEq] at h
          subst h
          exact hb
        · rw [if_neg hb] at h
          cases h
      · rw [dif_neg hw] at h
        cases h

theorem parseCnf_render (a : TyCnf) : parseCnf (renderCnf a.val) = some a := by
  cases a with
  | mk c hw =>
      have hp := parseCnfLoose_render c
      show parseCnf (renderCnf c) = some ⟨c, hw⟩
      unfold parseCnf
      rw [hp]
      dsimp only
      rw [dif_pos hw]
      rw [if_pos rfl]

theorem parseCnf_det {s : Str} {a a' : TyCnf}
    (h : parseCnf s = some a) (h' : parseCnf s = some a') : a = a' :=
  Option.some.inj (h.symm.trans h')

theorem renderCnf_inj {a a' : TyCnf} (h : renderCnf a.val = renderCnf a'.val) : a = a' := by
  have h1 := parseCnf_render a
  rw [h, parseCnf_render a'] at h1
  exact Option.some.inj h1.symm

theorem parseCnf_total (s : Str) :
    parseCnf s = none ↔ ¬ ∃ a : TyCnf, renderCnf a.val = s := by
  constructor
  · intro h ⟨a, ha⟩
    rw [← ha, parseCnf_render] at h
    exact absurd h (by simp)
  · intro h
    cases hp : parseCnf s with
    | none => rfl
    | some a => exact absurd ⟨a, parseCnf_sound hp⟩ h

/-! ### DIMACS rejection lemmas -/

theorem append_singleton_inj {t u : Str} {a b : Char}
    (h : t ++ [a] = u ++ [b]) : a = b := by
  have hh := congrArg List.reverse h
  simp only [List.reverse_append, List.reverse_singleton, List.cons_append,
    List.nil_append] at hh
  exact (List.cons.inj hh).1

theorem renderCnf_append_NL (c : CnfRaw) : ∃ t, renderCnf c = t ++ [NL] :=
  ⟨_, rfl⟩

/-- A DIMACS string not ending in `NL` is refused (missing final newline, or any
    trailing non-newline byte such as a trailing space). -/
theorem parseCnf_missing_NL (s : Str) (c : Char) (hc : c ≠ NL) :
    parseCnf (s ++ [c]) = none := by
  cases hp : parseCnf (s ++ [c]) with
  | none => rfl
  | some a =>
      exfalso
      have h := parseCnf_sound hp
      obtain ⟨t, ht⟩ := renderCnf_append_NL a.val
      rw [ht] at h
      exact hc (append_singleton_inj h).symm

theorem parseCnf_trailing_whitespace (s : Str) : parseCnf (s ++ [SP]) = none :=
  parseCnf_missing_NL s SP (by decide)

/-- A raw CNF that fails the literal-range check is not accepted at its own
    canonical rendering. -/
theorem parseCnf_render_not_wellFormed (c : CnfRaw) (hw : WellFormedCnf c = false) :
    parseCnf (renderCnf c) = none := by
  have hp := parseCnfLoose_render c
  unfold parseCnf
  rw [hp]
  dsimp only
  rw [dif_neg (by rw [hw]; simp)]

/-- A literal whose magnitude exceeds the declared variable count is refused. -/
theorem parseCnf_lit_out_of_range (n k : Nat) (hk : n < k) :
    parseCnf (renderCnf ⟨n, [[⟨false, ⟨k + 1, by omega⟩⟩]]⟩) = none := by
  apply parseCnf_render_not_wellFormed
  have hk' : ¬ k + 1 ≤ n := by omega
  simp [WellFormedCnf, hk']

/-- A header declaring `m` clauses followed by `cs` clause lines is refused when
    the counts disagree. -/
theorem parseCnfLoose_wrongCount (n m : Nat) (cs : List (List Lit))
    (hm : cs.length ≠ m) :
    parseCnfLoose (joinOn NL (renderHeaderBody n m :: cs.map renderClauseBody) ++ [NL])
      = none := by
  unfold parseCnfLoose
  rw [List.reverse_append, List.reverse_singleton]
  simp only [List.cons_append, List.nil_append, List.reverse_reverse, reduceIte]
  have hne : ∀ t ∈ renderHeaderBody n m :: cs.map renderClauseBody, t ≠ [] := by
    intro t ht
    rw [List.mem_cons] at ht
    rcases ht with rfl | ht
    · exact headerBody_ne_nil n m
    · obtain ⟨C, -, rfl⟩ := List.mem_map.mp ht
      exact clauseBody_ne_nil C
  have hno : ∀ t ∈ renderHeaderBody n m :: cs.map renderClauseBody,
      ∀ ch ∈ t, ch ≠ NL := by
    intro t ht ch hch
    rw [List.mem_cons] at ht
    rcases ht with rfl | ht
    · exact headerBody_noNL n m ch hch
    · obtain ⟨C, -, rfl⟩ := List.mem_map.mp ht
      exact clauseBody_noNL C ch hch
  rw [fieldsOn_joinOn (sep := NL) (renderHeaderBody n m :: cs.map renderClauseBody)
    hne hno (by simp)]
  dsimp only
  rw [parseHeaderLoose_render]
  dsimp only
  rw [parseAll_render parseClauseLoose renderClauseBody parseClauseLoose_render cs]
  dsimp only
  rw [if_neg hm]

/-! ### Literal-level integer refusals (reused from `G2.lean`)

  `parseClauseLoose` parses every literal with `parseLit`, which delegates to
  `parsePos`/`parseDec`.  Hence a `0` token inside a clause and a leading-zero
  integer are refused at that level. -/

theorem parseLit_zero : parseLit ['0'] = none := by
  unfold parseLit
  simp [parsePos_rejects_zero]

theorem parseLit_leading_zero (c : Char) (rest : Str) :
    parseLit ('0' :: c :: rest) = none := by
  unfold parseLit
  have h0 : ('0' : Char) ≠ '-' := by decide
  simp [h0, parsePos_rejects_leading_zero]

/-- A header whose first field is not `p` is refused. -/
theorem parseHeaderLoose_badFirst :
    parseHeaderLoose (joinOn SP [['q'], ['c', 'n', 'f'], ['1'], ['2']]) = none := by
  unfold parseHeaderLoose
  have hne : ∀ t ∈ [['q'], ['c', 'n', 'f'], ['1'], ['2']], t ≠ [] := by
    intro t ht
    rcases mem_four ht with rfl | rfl | rfl | rfl <;> simp
  have hno : ∀ t ∈ [['q'], ['c', 'n', 'f'], ['1'], ['2']],
      ∀ ch ∈ t, ch ≠ SP := by
    intro t ht ch hch
    rcases mem_four ht with rfl | rfl | rfl | rfl
    · rw [List.mem_singleton] at hch; subst hch; decide
    · simp only [List.mem_cons, List.not_mem_nil, or_false] at hch
      rcases hch with rfl | rfl | rfl <;> decide
    · rw [List.mem_singleton] at hch; subst hch; decide
    · rw [List.mem_singleton] at hch; subst hch; decide
  rw [fieldsOn_joinOn (sep := SP) [['q'], ['c', 'n', 'f'], ['1'], ['2']] hne hno (by simp)]
  simp

/-! ## Axiom audit (standard Lean core axioms only) -/

#print axioms parseTerm_sound
#print axioms parseTerm_render
#print axioms renderTerm_inj
#print axioms parseTerm_total
#print axioms parseTerm_det
#print axioms parseCnf_sound
#print axioms parseCnf_render
#print axioms renderCnf_inj
#print axioms parseCnf_total
#print axioms parseCnf_det
#print axioms parseTerm_unbalanced
#print axioms parseTerm_render_append_none
#print axioms parseTerm_var_width_zero
#print axioms parseTerm_var_width_too_large
#print axioms parseTerm_const_out_of_range
#print axioms parseCnf_missing_NL
#print axioms parseCnf_trailing_whitespace
#print axioms parseCnf_lit_out_of_range
#print axioms parseCnfLoose_wrongCount
#print axioms parseLit_zero
#print axioms parseLit_leading_zero
