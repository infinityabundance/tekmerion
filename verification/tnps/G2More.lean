/-
  G2More.lean — (P1)–(P4) of `research/08-TNPS-SEMANTICS.md` §1.7 for the
  **term** grammar (§1.1–§1.2), the **DIMACS** grammar (§1.3) and the
  **certificate** grammar (§1.5).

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

  CERTIFICATE (§1.5).  `TyCert = { c : RCert // WellFormedCert c = true }`
  models §1.5 rules 1–5 (theorem id exists, strictly ascending unique step
  ids, blobs sorted by `(kind, digest)` with `cnf < lrat` and unique digests,
  `digestBytes` (opaque/uninterpreted) relation, and the bitblast blob
  references).  Conclusions are `TyProp` (well-typed Boolean terms).  The magic
  line and a single final `end` are enforced by `parseCertLoose`, and
  `parseCert` additionally requires the input to equal `renderCert` byte for
  byte.  Proved: `parseCert_sound` (P1), `parseCert_render` (P2),
  `renderCert_inj` (P3), `parseCert_total` (P4) and `parseCert_det`.  The
  digest hash is not interpreted; see the receipt for the exact boundary and
  the refusal lemmas that are / are not instantiated.

  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
  no `unsafe`, no `native_decide`.
-/

import G2
import Sha256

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

theorem isNameStart_ne_NL {c : Char} (h : isNameStart c = true) : c ≠ NL := by
  have hs := isNameStart_spec h
  have hn : NL.toNat = 10 := by decide
  intro hc
  rw [hc, hn] at hs
  omega

theorem isNameChar_ne_NL {c : Char} (h : isNameChar c = true) : c ≠ NL := by
  cases hs : isNameStart c with
  | false =>
      cases hd : isDigitC c with
      | false => rw [isNameChar, hs, hd] at h; simp at h
      | true => exact isDigitC_ne_NL hd
  | true => exact isNameStart_ne_NL hs

theorem isName_mem_ne_NL {s : Str} (h : isName s = true) : ∀ c ∈ s, c ≠ NL := by
  cases s with
  | nil => simp [isName] at h
  | cons c cs =>
      simp only [isName, Bool.and_eq_true] at h
      intro x hx
      rw [List.mem_cons] at hx
      rcases hx with rfl | hx
      · exact isNameStart_ne_NL h.1
      · exact isNameChar_ne_NL (List.all_eq_true.mp h.2 x hx)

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
  s ≠ [] ∧ (∀ c ∈ s, c ≠ '(') ∧ (∀ c ∈ s, c ≠ ')') ∧
    (∀ c ∈ s, c ≠ ' ') ∧ (∀ c ∈ s, c ≠ NL)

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
      | cons c cs => exact ⟨by simp, isName_mem_ne_open h1, isName_mem_ne_close h1, isName_mem_ne_SP h1, isName_mem_ne_NL h1⟩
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
          isName_mem_ne_SP hname, isName_mem_ne_NL hname⟩
  · simp [WellTyped]

/-- A width above `64` is refused. -/
theorem parseTerm_var_width_too_large (name : Str) (hname : isName name = true) :
    parseTerm (renderRaw (.var 65 name)) = none := by
  apply parseTerm_render_not_wellTyped
  · cases name with
    | nil => simp [isName] at hname
    | cons c cs =>
        exact ⟨by simp, isName_mem_ne_open hname, isName_mem_ne_close hname,
          isName_mem_ne_SP hname, isName_mem_ne_NL hname⟩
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


/-! ## 10. No-newline helpers (used by the certificate grammar) -/

def noNL (s : Str) : Bool := s.all (fun c => decide (c ≠ NL))

theorem noNL_imp {s : Str} (h : noNL s = true) : ∀ c ∈ s, c ≠ NL :=
  fun c hc => of_decide_eq_true (List.all_eq_true.mp h c hc)

theorem renderNat_all (n : Nat) :
    List.all (renderNat n) (fun c => decide (c ≠ NL)) = true := by
  apply List.all_eq_true.mpr
  intro c hc
  exact decide_eq_true_eq.mpr (isDigitC_ne_NL (renderNat_mem_digit hc))

theorem renderNat_noNL (n : Nat) : noNL (renderNat n) = true := renderNat_all n

theorem isHexLower_ne_NL {c : Char} (h : isHexLower c = true) : c ≠ NL := by
  have hs := isHexLower_toNat h
  have hn : NL.toNat = 10 := by decide
  intro hc
  rw [hc, hn] at hs
  omega

theorem renderByte_all (b : Fin 256) :
    List.all (renderByte b) (fun c => decide (c ≠ NL)) = true := by
  unfold renderByte
  have hq : b.val / 16 < 16 := by have := b.isLt; omega
  have hr : b.val % 16 < 16 := Nat.mod_lt b.val (by decide)
  simp only [List.all_cons, List.all_nil]
  rw [show decide (hexChar (b.val / 16) ≠ NL) = true from
        decide_eq_true_eq.mpr (isHexLower_ne_NL (isHexLower_hexChar hq)),
      show decide (hexChar (b.val % 16) ≠ NL) = true from
        decide_eq_true_eq.mpr (isHexLower_ne_NL (isHexLower_hexChar hr))]
  rfl

theorem renderByte_noNL (b : Fin 256) : noNL (renderByte b) = true := renderByte_all b

theorem renderHex_all (bs : List (Fin 256)) :
    List.all (renderHex bs) (fun c => decide (c ≠ NL)) = true := by
  induction bs with
  | nil => rfl
  | cons b bs ih =>
      simp only [renderHex, List.all_append]
      rw [renderByte_all b, ih]
      rfl

theorem renderHex_noNL (bs : List (Fin 256)) : noNL (renderHex bs) = true := renderHex_all bs

theorem renderBv_all (w : Nat) :
    List.all (renderBv w) (fun c => decide (c ≠ NL)) = true := by
  simp only [renderBv, List.all_cons]
  rw [show decide ('b' ≠ NL) = true from by decide,
      show decide ('v' ≠ NL) = true from by decide, renderNat_all w]
  rfl

theorem renderBv_noNL (w : Nat) : noNL (renderBv w) = true := renderBv_all w

theorem renderRaw_all_good (t : RawTerm) (hg : RawGood t) :
    List.all (renderRaw t) (fun c => decide (c ≠ NL)) = true := by
  induction t with
  | tru => decide
  | fls => decide
  | not t ih =>
      simp only [renderRaw, List.all_cons, List.all_append]
      rw [ih hg]
      decide
  | eq w a b iha ihb =>
      simp only [renderRaw, List.all_cons, List.all_append]
      rw [renderBv_all w, iha hg.1, ihb hg.2]
      decide
  | add w a b iha ihb =>
      simp only [renderRaw, List.all_cons, List.all_append]
      rw [renderBv_all w, iha hg.1, ihb hg.2]
      decide
  | sub w a b iha ihb =>
      simp only [renderRaw, List.all_cons, List.all_append]
      rw [renderBv_all w, iha hg.1, ihb hg.2]
      decide
  | var w name =>
      have hn : List.all name (fun c => decide (c ≠ NL)) = true := by
        apply List.all_eq_true.mpr
        intro c hc
        exact decide_eq_true_eq.mpr (hg.2.2.2.2 c hc)
      simp only [renderRaw, List.all_cons, List.all_append]
      rw [renderBv_all w, hn]
      decide
  | const w v =>
      simp only [renderRaw, List.all_cons, List.all_append]
      rw [renderBv_all w, renderNat_all v]
      decide

theorem renderRaw_noNL_good (t : RawTerm) (hg : RawGood t) :
    noNL (renderRaw t) = true := renderRaw_all_good t hg

theorem renderRaw_noNL (t : RawTerm) (hg : RawGood t) : ∀ c ∈ renderRaw t, c ≠ NL :=
  noNL_imp (renderRaw_noNL_good t hg)

/-! ## 11. Certificate grammar (§1.5): data model and rendering -/

abbrev Bytes := List (Fin 256)

/-- A digest is 32 raw bytes (rendered as 64 lowercase hex characters). -/
abbrev Digest := { bs : Bytes // bs.length = 32 }

/-- Map a `Fin 256` payload byte to a `UInt8`. -/
def finToU8 (b : Fin 256) : UInt8 := UInt8.ofNat b.val

/-- Map a `UInt8` to a `Fin 256` payload byte. -/
def u8ToFin (u : UInt8) : Fin 256 := ⟨u.toNat, u.toNat_lt⟩

/-- `digestBytes` is the **production** domain-separated blob digest of
    `src/native/logic.rs:573` (`digest_bytes`): `Sha256.blobDigest` of the raw
    payload (`sha256 ("tekmerion/native/blob/v1" ++ [0] ++ u64_le(len) ++ payload)`).

    RV.21: this replaces the former `opaque` placeholder (32 zero bytes).  The
    hash was *uninterpreted* in every proof, so this is an executability fix,
    not a soundness change; `checkStr` can now compute real digests. -/
def digestBytes (bytes : Bytes) : Digest :=
  let d := Sha256.blobDigest (bytes.map finToU8)
  ⟨d.map u8ToFin, by rw [List.length_map]; exact Sha256.blobDigest_length _⟩

def magicLine : Str := "tekmerion-native-cert v1".toList
def theoremPrefix : Str := "theorem ".toList
def stepPrefix : Str := "step ".toList
def blobPrefix : Str := "blob ".toList
def endTok : Str := "end".toList
def reflTok : Str := "refl".toList
def symTok : Str := "sym".toList
def transTok : Str := "trans".toList
def congrTok : Str := "congr".toList
def bitblastTok : Str := "bitblast".toList
def hyphenTok : Str := "-".toList
def cnfTok : Str := "cnf".toList
def lratTok : Str := "lrat".toList

theorem token_ne_nil (s : Str) (h : s ≠ []) : s ≠ [] := h

theorem token_noNL (s : Str) (h : s.all (fun c => decide (c ≠ NL)) = true) :
    ∀ c ∈ s, c ≠ NL :=
  fun c hc => of_decide_eq_true (List.all_eq_true.mp h c hc)

theorem magic_ne_nil : magicLine ≠ [] := by decide
theorem magic_noNL : ∀ c ∈ magicLine, c ≠ NL := token_noNL _ (by decide)
theorem theoremPrefix_ne_nil : theoremPrefix ≠ [] := by decide
theorem theoremPrefix_noNL : ∀ c ∈ theoremPrefix, c ≠ NL := token_noNL _ (by decide)
theorem stepPrefix_ne_nil : stepPrefix ≠ [] := by decide
theorem stepPrefix_noNL : ∀ c ∈ stepPrefix, c ≠ NL := token_noNL _ (by decide)
theorem blobPrefix_ne_nil : blobPrefix ≠ [] := by decide
theorem blobPrefix_noNL : ∀ c ∈ blobPrefix, c ≠ NL := token_noNL _ (by decide)
theorem endTok_ne_nil : endTok ≠ [] := by decide
theorem endTok_noNL : ∀ c ∈ endTok, c ≠ NL := token_noNL _ (by decide)
theorem reflTok_ne_nil : reflTok ≠ [] := by decide
theorem reflTok_noNL : ∀ c ∈ reflTok, c ≠ NL := token_noNL _ (by decide)
theorem symTok_ne_nil : symTok ≠ [] := by decide
theorem symTok_noNL : ∀ c ∈ symTok, c ≠ NL := token_noNL _ (by decide)
theorem transTok_ne_nil : transTok ≠ [] := by decide
theorem transTok_noNL : ∀ c ∈ transTok, c ≠ NL := token_noNL _ (by decide)
theorem congrTok_ne_nil : congrTok ≠ [] := by decide
theorem congrTok_noNL : ∀ c ∈ congrTok, c ≠ NL := token_noNL _ (by decide)
theorem bitblastTok_ne_nil : bitblastTok ≠ [] := by decide
theorem bitblastTok_noNL : ∀ c ∈ bitblastTok, c ≠ NL := token_noNL _ (by decide)
theorem hyphenTok_ne_nil : hyphenTok ≠ [] := by decide
theorem hyphenTok_noNL : ∀ c ∈ hyphenTok, c ≠ NL := token_noNL _ (by decide)
theorem cnfTok_ne_nil : cnfTok ≠ [] := by decide
theorem cnfTok_noNL : ∀ c ∈ cnfTok, c ≠ NL := token_noNL _ (by decide)
theorem lratTok_ne_nil : lratTok ≠ [] := by decide
theorem lratTok_noNL : ∀ c ∈ lratTok, c ≠ NL := token_noNL _ (by decide)

theorem renderByte_length (b : Fin 256) : (renderByte b).length = 2 := by
  simp [renderByte]

theorem renderHex_length (bs : Bytes) : (renderHex bs).length = 2 * bs.length := by
  induction bs with
  | nil => rfl
  | cons b bs ih =>
      simp only [renderHex, List.length_append, renderByte_length, ih, List.length_cons]
      rw [Nat.mul_succ]
      omega

theorem renderHex_ne_nil {bs : Bytes} (h : bs ≠ []) : renderHex bs ≠ [] := by
  intro hnil
  have := congrArg List.length hnil
  rw [renderHex_length] at this
  have hz : 2 * bs.length = 0 := this
  have hlen : bs.length = 0 := (Nat.mul_eq_zero.mp hz).resolve_left (by decide)
  exact h (List.length_eq_zero_iff.mp hlen)

def renderDigest (d : Digest) : Str := renderHex d.val

theorem renderDigest_ne_nil (d : Digest) : renderDigest d ≠ [] := by
  apply renderHex_ne_nil
  intro h
  have := d.property
  rw [h] at this
  simp at this

theorem renderDigest_noNL (d : Digest) : ∀ c ∈ renderDigest d, c ≠ NL := by
  unfold renderDigest
  exact noNL_imp (renderHex_noNL d.val)

def parseDigest (s : Str) : Option Digest :=
  match parseHex s with
  | none => none
  | some bs => if h : bs.length = 32 then some ⟨bs, h⟩ else none

theorem parseDigest_renderDigest (d : Digest) : parseDigest (renderDigest d) = some d := by
  unfold parseDigest renderDigest
  rw [parseHex_renderHex]
  simp only
  rw [dif_pos d.property]

inductive BlobKind
  | cnf
  | lrat
  deriving DecidableEq, Repr

def kindRank : BlobKind → Nat
  | .cnf => 0
  | .lrat => 1

def kindName : BlobKind → Str
  | .cnf => cnfTok
  | .lrat => lratTok

inductive Rule where
  | refl
  | sym (premise : Nat)
  | trans (first second : Nat)
  | congr (premise : Nat)
  | bitblast (cnf lrat : Digest)
  deriving DecidableEq

abbrev TyProp := { t : TyTerm // widthOf t.val = none }

structure RStep where
  id : Nat
  rule : Rule
  concl : TyProp
  deriving DecidableEq

structure RBlob where
  kind : BlobKind
  digest : Digest
  bytes : Bytes
  deriving DecidableEq

structure RCert where
  thm : Nat
  steps : List RStep
  blobs : List RBlob
  deriving DecidableEq

def renderRuleTail : Rule → Str
  | .refl => reflTok ++ ' ' :: hyphenTok
  | .sym p => symTok ++ ' ' :: renderNat p
  | .trans p q => transTok ++ ' ' :: (renderNat p ++ ' ' :: renderNat q)
  | .congr p => congrTok ++ ' ' :: renderNat p
  | .bitblast c d => bitblastTok ++ ' ' :: (renderDigest c ++ ' ' :: renderDigest d)

def renderStepBody (s : RStep) : Str :=
  renderNat s.id ++ ' ' :: (renderRuleTail s.rule ++ ' ' :: renderRaw s.concl.val.val)

def renderStepLine (s : RStep) : Str := stepPrefix ++ renderStepBody s

def renderBlobBody (b : RBlob) : Str :=
  kindName b.kind ++ ' ' ::
    (renderDigest b.digest ++ ' ' :: (renderNat b.bytes.length ++ ' ' :: renderHex b.bytes))

def renderBlobLine (b : RBlob) : Str := blobPrefix ++ renderBlobBody b

def certLines (c : RCert) : List Str :=
  magicLine ::
    (theoremPrefix ++ renderNat c.thm) ::
      (c.steps.map renderStepLine ++ c.blobs.map renderBlobLine ++ [endTok])

def renderCert (c : RCert) : Str := joinOn NL (certLines c) ++ [NL]

/-! ## 12. Certificate well-formedness (§1.5 canonical rules 1–5) -/

def stepIDs (ss : List RStep) : List Nat := ss.map (fun s => s.id)

def ascending : List Nat → Bool
  | [] => true
  | a :: rest =>
      match rest with
      | [] => true
      | b :: rest' => decide (a < b) && ascending (b :: rest')

def bytesLt : Bytes → Bytes → Bool
  | [], [] => false
  | [], _ => true
  | _ :: _, [] => false
  | a :: as, b :: bs =>
      if a < b then true else if b < a then false else bytesLt as bs

def digestLt (a b : Digest) : Bool := bytesLt a.val b.val

def blobKeyLt (a b : RBlob) : Bool :=
  if kindRank a.kind < kindRank b.kind then true
  else if kindRank b.kind < kindRank a.kind then false
  else digestLt a.digest b.digest

def blobSorted : List RBlob → Bool
  | [] => true
  | a :: rest =>
      match rest with
      | [] => true
      | b :: rest' => blobKeyLt a b && blobSorted (b :: rest')

def stepRefs : List RStep → List (BlobKind × Digest)
  | [] => []
  | s :: ss =>
      (match s.rule with
       | .bitblast c d => [(BlobKind.cnf, c), (BlobKind.lrat, d)]
       | _ => []) ++ stepRefs ss

def refHasBlob (blobs : List RBlob) (kd : BlobKind × Digest) : Bool :=
  blobs.any (fun b => decide (b.digest = kd.2 ∧ b.kind = kd.1))

def blobIsReferenced (refs : List (BlobKind × Digest)) (b : RBlob) : Bool :=
  refs.any (fun kd => decide (b.digest = kd.2 ∧ b.kind = kd.1))

/-- The certificate canonical-form checks of §1.5 rules 1–5 (the magic line and
    `end` placement are enforced by the parser).  `digestBytes` is
    uninterpreted: the check is recorded but no hash property is used. -/
def WellFormedCert (c : RCert) : Bool :=
  decide (c.steps.any (fun s => decide (s.id = c.thm)))
  && ascending (stepIDs c.steps)
  && blobSorted c.blobs
  && decide ((c.blobs.map (fun b => b.digest)).Nodup)
  && c.blobs.all (fun b => decide (b.digest = digestBytes b.bytes))
  && (stepRefs c.steps).all (fun kd => refHasBlob c.blobs kd)
  && c.blobs.all (fun b => blobIsReferenced (stepRefs c.steps) b)

/-! ## 13. Certificate line parsing -/

theorem renderNat_noSP (n : Nat) : ∀ c ∈ renderNat n, c ≠ SP :=
  fun c hc => isDigitC_ne_SP (renderNat_mem_digit hc)

theorem tok_noSP (s : Str) (h : s.all (fun c => decide (c ≠ SP)) = true) :
    ∀ c ∈ s, c ≠ SP :=
  fun c hc => of_decide_eq_true (List.all_eq_true.mp h c hc)

theorem reflTok_noSP : ∀ c ∈ reflTok, c ≠ SP := tok_noSP _ (by decide)
theorem symTok_noSP : ∀ c ∈ symTok, c ≠ SP := tok_noSP _ (by decide)
theorem transTok_noSP : ∀ c ∈ transTok, c ≠ SP := tok_noSP _ (by decide)
theorem congrTok_noSP : ∀ c ∈ congrTok, c ≠ SP := tok_noSP _ (by decide)
theorem bitblastTok_noSP : ∀ c ∈ bitblastTok, c ≠ SP := tok_noSP _ (by decide)
theorem hyphenTok_noSP : ∀ c ∈ hyphenTok, c ≠ SP := tok_noSP _ (by decide)
theorem cnfTok_noSP : ∀ c ∈ cnfTok, c ≠ SP := tok_noSP _ (by decide)
theorem lratTok_noSP : ∀ c ∈ lratTok, c ≠ SP := tok_noSP _ (by decide)

def stripPrefixStr : Str → Str → Option Str
  | [], s => some s
  | c :: cs, s =>
      match s with
      | d :: ds => if c = d then stripPrefixStr cs ds else none
      | [] => none

theorem stripPrefixStr_append : ∀ (p s : Str), stripPrefixStr p (p ++ s) = some s
  | [], s => rfl
  | c :: cs, s => by
      simp only [List.cons_append, stripPrefixStr]
      exact stripPrefixStr_append cs s

def takeField (s : Str) : Option (Str × Str) :=
  match takeUntil ' ' s with
  | ([], _) => none
  | (tok, rest) =>
      match rest with
      | [] => some (tok, [])
      | ' ' :: r => some (tok, r)
      | _ => none

theorem takeField_append (tok rest : Str) (hne : tok ≠ [])
    (hno : ∀ c ∈ tok, c ≠ ' ') :
    takeField (tok ++ ' ' :: rest) = some (tok, rest) := by
  unfold takeField
  rw [takeUntil_stop tok rest hno]
  cases tok with
  | nil => exact absurd rfl hne
  | cons c cs => rfl

def mkTyProp (t : TyTerm) : Option TyProp :=
  if h : widthOf t.val = none then some ⟨t, h⟩ else none

theorem mkTyProp_some (t : TyTerm) (h : widthOf t.val = none) :
    mkTyProp t = some ⟨t, h⟩ := by
  unfold mkTyProp
  rw [dif_pos h]

theorem mkTyProp_self (q : TyProp) : mkTyProp q.val = some q := by
  rw [mkTyProp_some q.val q.property]

def parseStepBody (body : Str) : Option RStep :=
  match takeField body with
  | none => none
  | some (idTok, rest1) =>
      match parseDec idTok with
      | none => none
      | some id =>
          match takeField rest1 with
          | none => none
          | some (ruleTok, rest2) =>
              if ruleTok = reflTok then
                match takeField rest2 with
                | none => none
                | some (p, rest3) =>
                    if p = hyphenTok then
                      match parseTerm rest3 with
                      | none => none
                      | some t => Option.map (fun q => ⟨id, .refl, q⟩) (mkTyProp t)
                    else none
              else if ruleTok = symTok then
                match takeField rest2 with
                | none => none
                | some (pTok, rest3) =>
                    match parseDec pTok with
                    | none => none
                    | some p =>
                        match parseTerm rest3 with
                        | none => none
                        | some t => Option.map (fun q => ⟨id, .sym p, q⟩) (mkTyProp t)
              else if ruleTok = transTok then
                match takeField rest2 with
                | none => none
                | some (pTok, rest3) =>
                    match parseDec pTok with
                    | none => none
                    | some p =>
                        match takeField rest3 with
                        | none => none
                        | some (qTok, rest4) =>
                            match parseDec qTok with
                            | none => none
                            | some q =>
                                match parseTerm rest4 with
                                | none => none
                                | some t =>
                                    Option.map (fun qt => ⟨id, .trans p q, qt⟩) (mkTyProp t)
              else if ruleTok = congrTok then
                match takeField rest2 with
                | none => none
                | some (pTok, rest3) =>
                    match parseDec pTok with
                    | none => none
                    | some p =>
                        match parseTerm rest3 with
                        | none => none
                        | some t => Option.map (fun q => ⟨id, .congr p, q⟩) (mkTyProp t)
              else if ruleTok = bitblastTok then
                match takeField rest2 with
                | none => none
                | some (cTok, rest3) =>
                    match parseDigest cTok with
                    | none => none
                    | some c =>
                        match takeField rest3 with
                        | none => none
                        | some (dTok, rest4) =>
                            match parseDigest dTok with
                            | none => none
                            | some d =>
                                match parseTerm rest4 with
                                | none => none
                                | some t =>
                                    Option.map (fun qt => ⟨id, .bitblast c d, qt⟩)
                                      (mkTyProp t)
              else none

theorem isHexLower_ne_SP {c : Char} (h : isHexLower c = true) : c ≠ SP := by
  have hs := isHexLower_toNat h
  have hsp : SP.toNat = 32 := by decide
  intro hc
  rw [hc, hsp] at hs
  omega

theorem renderByte_noSP (b : Fin 256) : ∀ c ∈ renderByte b, c ≠ SP := by
  intro c hc
  unfold renderByte at hc
  have hq : b.val / 16 < 16 := by have := b.isLt; omega
  have hr : b.val % 16 < 16 := Nat.mod_lt b.val (by decide)
  rw [List.mem_cons] at hc
  rcases hc with rfl | hc
  · exact isHexLower_ne_SP (isHexLower_hexChar hq)
  · rw [List.mem_cons] at hc
    rcases hc with rfl | hc
    · exact isHexLower_ne_SP (isHexLower_hexChar hr)
    · exact absurd hc (List.not_mem_nil)

theorem renderHex_noSP (bs : Bytes) : ∀ c ∈ renderHex bs, c ≠ SP := by
  induction bs with
  | nil => intro c hc; exact absurd hc List.not_mem_nil
  | cons b bs ih =>
      intro c hc
      rw [renderHex, List.mem_append] at hc
      rcases hc with hc | hc
      · exact renderByte_noSP b c hc
      · exact ih c hc

theorem renderDigest_noSP (d : Digest) : ∀ c ∈ renderDigest d, c ≠ SP := by
  unfold renderDigest
  exact renderHex_noSP d.val

theorem parseTerm_render_raw (t : TyTerm) : parseTerm (renderRaw t.val) = some t :=
  parseTerm_render t

theorem parseStepBody_render (s : RStep) : parseStepBody (renderStepBody s) = some s := by
  obtain ⟨id, rule, concl⟩ := s
  cases rule with
  | refl =>
      simp only [renderStepBody, renderRuleTail, List.cons_append, List.append_assoc]
      unfold parseStepBody
      rw [takeField_append (renderNat id)
        (reflTok ++ ' ' :: (hyphenTok ++ ' ' :: renderRaw concl.val.val))
        (renderNat_ne_nil id) (renderNat_noSP id)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [takeField_append reflTok (hyphenTok ++ ' ' :: renderRaw concl.val.val)
        reflTok_ne_nil reflTok_noSP]
      dsimp only
      rw [takeField_append hyphenTok (renderRaw concl.val.val) hyphenTok_ne_nil hyphenTok_noSP]
      dsimp only
      rw [parseTerm_render_raw concl.val]
      dsimp only
      rw [mkTyProp_self concl]
      rfl
  | sym p =>
      simp only [renderStepBody, renderRuleTail, List.cons_append, List.append_assoc]
      unfold parseStepBody
      rw [takeField_append (renderNat id)
        (symTok ++ ' ' :: (renderNat p ++ ' ' :: renderRaw concl.val.val))
        (renderNat_ne_nil id) (renderNat_noSP id)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [takeField_append symTok (renderNat p ++ ' ' :: renderRaw concl.val.val)
        symTok_ne_nil symTok_noSP]
      dsimp only
      rw [takeField_append (renderNat p) (renderRaw concl.val.val)
        (renderNat_ne_nil p) (renderNat_noSP p)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [parseTerm_render_raw concl.val]
      dsimp only
      rw [mkTyProp_self concl]
      rfl
  | trans p q =>
      simp only [renderStepBody, renderRuleTail, List.cons_append, List.append_assoc]
      unfold parseStepBody
      rw [takeField_append (renderNat id)
        (transTok ++ ' ' :: (renderNat p ++ ' ' :: (renderNat q ++ ' ' :: renderRaw concl.val.val)))
        (renderNat_ne_nil id) (renderNat_noSP id)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [takeField_append transTok
        (renderNat p ++ ' ' :: (renderNat q ++ ' ' :: renderRaw concl.val.val))
        transTok_ne_nil transTok_noSP]
      dsimp only
      rw [takeField_append (renderNat p)
        (renderNat q ++ ' ' :: renderRaw concl.val.val)
        (renderNat_ne_nil p) (renderNat_noSP p)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [takeField_append (renderNat q) (renderRaw concl.val.val)
        (renderNat_ne_nil q) (renderNat_noSP q)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [parseTerm_render_raw concl.val]
      dsimp only
      rw [mkTyProp_self concl]
      rfl
  | congr p =>
      simp only [renderStepBody, renderRuleTail, List.cons_append, List.append_assoc]
      unfold parseStepBody
      rw [takeField_append (renderNat id)
        (congrTok ++ ' ' :: (renderNat p ++ ' ' :: renderRaw concl.val.val))
        (renderNat_ne_nil id) (renderNat_noSP id)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [takeField_append congrTok (renderNat p ++ ' ' :: renderRaw concl.val.val)
        congrTok_ne_nil congrTok_noSP]
      dsimp only
      rw [takeField_append (renderNat p) (renderRaw concl.val.val)
        (renderNat_ne_nil p) (renderNat_noSP p)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [parseTerm_render_raw concl.val]
      dsimp only
      rw [mkTyProp_self concl]
      rfl
  | bitblast c d =>
      simp only [renderStepBody, renderRuleTail, List.cons_append, List.append_assoc]
      unfold parseStepBody
      rw [takeField_append (renderNat id)
        (bitblastTok ++ ' ' :: (renderDigest c ++ ' ' :: (renderDigest d ++ ' ' :: renderRaw concl.val.val)))
        (renderNat_ne_nil id) (renderNat_noSP id)]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [takeField_append bitblastTok
        (renderDigest c ++ ' ' :: (renderDigest d ++ ' ' :: renderRaw concl.val.val))
        bitblastTok_ne_nil bitblastTok_noSP]
      dsimp only
      rw [takeField_append (renderDigest c)
        (renderDigest d ++ ' ' :: renderRaw concl.val.val)
        (renderDigest_ne_nil c) (renderDigest_noSP c)]
      dsimp only
      rw [parseDigest_renderDigest]
      dsimp only
      rw [takeField_append (renderDigest d) (renderRaw concl.val.val)
        (renderDigest_ne_nil d) (renderDigest_noSP d)]
      dsimp only
      rw [parseDigest_renderDigest]
      dsimp only
      rw [parseTerm_render_raw concl.val]
      dsimp only
      rw [mkTyProp_self concl]
      rfl

def parseBlobRest (kind : BlobKind) (s : Str) : Option RBlob :=
  match takeField s with
  | none => none
  | some (dTok, rest2) =>
      match parseDigest dTok with
      | none => none
      | some d =>
          match takeField rest2 with
          | none => none
          | some (lenTok, hexStr) =>
              match parseDec lenTok with
              | none => none
              | some len =>
                  match parseHex hexStr with
                  | none => none
                  | some bytes =>
                      if bytes.length = len then some ⟨kind, d, bytes⟩ else none

def parseBlobBody (body : Str) : Option RBlob :=
  match takeField body with
  | none => none
  | some (kindTok, rest) =>
      if kindTok = cnfTok then parseBlobRest .cnf rest
      else if kindTok = lratTok then parseBlobRest .lrat rest
      else none

theorem parseBlobBody_render_cnf (d : Digest) (bytes : Bytes) :
    parseBlobBody (renderBlobBody ⟨.cnf, d, bytes⟩) = some ⟨.cnf, d, bytes⟩ := by
  simp only [renderBlobBody, kindName, List.cons_append, List.append_assoc]
  unfold parseBlobBody
  rw [takeField_append cnfTok
    (renderDigest d ++ ' ' :: (renderNat bytes.length ++ ' ' :: renderHex bytes))
    cnfTok_ne_nil cnfTok_noSP]
  dsimp only
  unfold parseBlobRest
  rw [takeField_append (renderDigest d)
    (renderNat bytes.length ++ ' ' :: renderHex bytes)
    (renderDigest_ne_nil d) (renderDigest_noSP d)]
  dsimp only
  rw [parseDigest_renderDigest]
  dsimp only
  rw [takeField_append (renderNat bytes.length) (renderHex bytes)
    (renderNat_ne_nil bytes.length) (renderNat_noSP bytes.length)]
  dsimp only
  rw [parseDec_renderNat]
  dsimp only
  rw [parseHex_renderHex]
  dsimp only
  rw [if_pos rfl]
  simp

theorem parseBlobBody_render_lrat (d : Digest) (bytes : Bytes) :
    parseBlobBody (renderBlobBody ⟨.lrat, d, bytes⟩) = some ⟨.lrat, d, bytes⟩ := by
  simp only [renderBlobBody, kindName, List.cons_append, List.append_assoc]
  unfold parseBlobBody
  rw [takeField_append lratTok
    (renderDigest d ++ ' ' :: (renderNat bytes.length ++ ' ' :: renderHex bytes))
    lratTok_ne_nil lratTok_noSP]
  dsimp only
  unfold parseBlobRest
  rw [takeField_append (renderDigest d)
    (renderNat bytes.length ++ ' ' :: renderHex bytes)
    (renderDigest_ne_nil d) (renderDigest_noSP d)]
  dsimp only
  rw [parseDigest_renderDigest]
  dsimp only
  rw [takeField_append (renderNat bytes.length) (renderHex bytes)
    (renderNat_ne_nil bytes.length) (renderNat_noSP bytes.length)]
  dsimp only
  rw [parseDec_renderNat]
  dsimp only
  rw [parseHex_renderHex]
  dsimp only
  rw [if_pos rfl]
  simp
  decide

theorem parseBlobBody_render (b : RBlob) : parseBlobBody (renderBlobBody b) = some b := by
  obtain ⟨kind, d, bytes⟩ := b
  cases kind with
  | cnf => exact parseBlobBody_render_cnf d bytes
  | lrat => exact parseBlobBody_render_lrat d bytes

def parseSteps : List Str → Option (List RStep × List Str)
  | [] => some ([], [])
  | line :: rest =>
      match stripPrefixStr stepPrefix line with
      | none => some ([], line :: rest)
      | some body =>
          match parseStepBody body with
          | none => none
          | some s =>
              match parseSteps rest with
              | none => none
              | some (ss, r) => some (s :: ss, r)

def parseBlobs : List Str → Option (List RBlob × List Str)
  | [] => some ([], [])
  | line :: rest =>
      match stripPrefixStr blobPrefix line with
      | none => some ([], line :: rest)
      | some body =>
          match parseBlobBody body with
          | none => none
          | some b =>
              match parseBlobs rest with
              | none => none
              | some (bs, r) => some (b :: bs, r)

def parseRecords (lines : List Str) : Option (List RStep × List RBlob) :=
  match parseSteps lines with
  | none => none
  | some (ss, rest1) =>
      match parseBlobs rest1 with
      | none => none
      | some (bs, rest2) =>
          if rest2 = [endTok] then some (ss, bs) else none


def NoPrefix (p : Str) (lines : List Str) : Prop :=
  ∀ l ∈ lines, stripPrefixStr p l = none

theorem stripPrefix_not_mem {p l : Str} {c d : Char} (hp : p = c :: p') (hl : l = d :: l')
    (hcd : c ≠ d) : stripPrefixStr p l = none := by
  subst hp; subst hl
  simp only [stripPrefixStr]
  rw [if_neg hcd]

theorem stripPrefix_step_blobLine (b : RBlob) :
    stripPrefixStr stepPrefix (renderBlobLine b) = none := by
  obtain ⟨kind, d, bytes⟩ := b
  cases kind <;>
    simp [stepPrefix, blobPrefix, renderBlobLine, renderBlobBody, kindName,
      stripPrefixStr]

theorem stripPrefix_step_endTok : stripPrefixStr stepPrefix endTok = none := by
  simp [stepPrefix, endTok, stripPrefixStr]

theorem stripPrefix_blob_endTok : stripPrefixStr blobPrefix endTok = none := by
  simp [blobPrefix, endTok, stripPrefixStr]

theorem noPrefix_step_blobs (bs : List RBlob) :
    NoPrefix stepPrefix (bs.map renderBlobLine ++ [endTok]) := by
  intro l hl
  rw [List.mem_append] at hl
  rcases hl with hl | hl
  · obtain ⟨b, -, rfl⟩ := List.mem_map.mp hl
    exact stripPrefix_step_blobLine b
  · rw [List.mem_singleton] at hl
    subst hl
    exact stripPrefix_step_endTok

theorem noPrefix_blob_end : NoPrefix blobPrefix [endTok] := by
  intro l hl
  rw [List.mem_singleton] at hl
  subst hl
  exact stripPrefix_blob_endTok

theorem parseSteps_render : ∀ (ss : List RStep) (more : List Str),
    NoPrefix stepPrefix more → parseSteps (ss.map renderStepLine ++ more) = some (ss, more)
  | [], more, h => by
      cases more with
      | nil => rfl
      | cons line rest =>
          have hnone := h line (by simp)
          simp only [List.map_nil, List.nil_append]
          unfold parseSteps
          rw [hnone]
  | s :: ss, more, h => by
      simp only [List.map_cons, List.cons_append, renderStepLine]
      unfold parseSteps
      rw [stripPrefixStr_append]
      dsimp only
      rw [parseStepBody_render]
      dsimp only
      rw [parseSteps_render ss more (fun l hl => h l (by simp [hl]))]

theorem parseBlobs_render : ∀ (bs : List RBlob) (more : List Str),
    NoPrefix blobPrefix more → parseBlobs (bs.map renderBlobLine ++ more) = some (bs, more)
  | [], more, h => by
      cases more with
      | nil => rfl
      | cons line rest =>
          have hnone := h line (by simp)
          simp only [List.map_nil, List.nil_append]
          unfold parseBlobs
          rw [hnone]
  | b :: bs, more, h => by
      simp only [List.map_cons, List.cons_append, renderBlobLine]
      unfold parseBlobs
      rw [stripPrefixStr_append]
      dsimp only
      rw [parseBlobBody_render]
      dsimp only
      rw [parseBlobs_render bs more (fun l hl => h l (by simp [hl]))]

theorem parseRecords_render (ss : List RStep) (bs : List RBlob) :
    parseRecords (ss.map renderStepLine ++ bs.map renderBlobLine ++ [endTok])
      = some (ss, bs) := by
  rw [List.append_assoc]
  unfold parseRecords
  rw [parseSteps_render ss (bs.map renderBlobLine ++ [endTok]) (noPrefix_step_blobs bs)]
  dsimp only
  rw [parseBlobs_render bs [endTok] noPrefix_blob_end]
  dsimp only
  rw [if_pos rfl]

theorem magic_all : noNL magicLine = true := by decide
theorem theoremPrefix_all : noNL theoremPrefix = true := by decide
theorem stepPrefix_all : noNL stepPrefix = true := by decide
theorem blobPrefix_all : noNL blobPrefix = true := by decide
theorem endTok_all : noNL endTok = true := by decide
theorem reflTok_all : noNL reflTok = true := by decide
theorem symTok_all : noNL symTok = true := by decide
theorem transTok_all : noNL transTok = true := by decide
theorem congrTok_all : noNL congrTok = true := by decide
theorem bitblastTok_all : noNL bitblastTok = true := by decide
theorem hyphenTok_all : noNL hyphenTok = true := by decide
theorem cnfTok_all : noNL cnfTok = true := by decide
theorem lratTok_all : noNL lratTok = true := by decide

theorem renderDigest_all (d : Digest) : noNL (renderDigest d) = true :=
  renderHex_noNL d.val

theorem append_ne_nil_left {a b : Str} (h : a ≠ []) : a ++ b ≠ [] := by
  cases a with
  | nil => exact absurd rfl h
  | cons c cs => simp


theorem renderRuleTail_noNL (r : Rule) : ∀ c ∈ renderRuleTail r, c ≠ NL := by
  cases r with
  | refl =>
      intro c hc
      rw [renderRuleTail, List.mem_append] at hc
      rcases hc with h | h
      · exact reflTok_noNL c h
      · rw [List.mem_cons] at h
        rcases h with rfl | h
        · decide
        · exact hyphenTok_noNL c h
  | sym p =>
      intro c hc
      rw [renderRuleTail, List.mem_append] at hc
      rcases hc with h | h
      · exact symTok_noNL c h
      · rw [List.mem_cons] at h
        rcases h with rfl | h
        · decide
        · exact noNL_imp (renderNat_all p) c h
  | trans p q =>
      intro c hc
      rw [renderRuleTail, List.mem_append] at hc
      rcases hc with h | h
      · exact transTok_noNL c h
      · rw [List.mem_cons] at h
        rcases h with rfl | h
        · decide
        · rw [List.mem_append] at h
          rcases h with h | h
          · exact noNL_imp (renderNat_all p) c h
          · rw [List.mem_cons] at h
            rcases h with rfl | h
            · decide
            · exact noNL_imp (renderNat_all q) c h
  | congr p =>
      intro c hc
      rw [renderRuleTail, List.mem_append] at hc
      rcases hc with h | h
      · exact congrTok_noNL c h
      · rw [List.mem_cons] at h
        rcases h with rfl | h
        · decide
        · exact noNL_imp (renderNat_all p) c h
  | bitblast c d =>
      intro ch hc
      rw [renderRuleTail, List.mem_append] at hc
      rcases hc with h | h
      · exact bitblastTok_noNL ch h
      · rw [List.mem_cons] at h
        rcases h with rfl | h
        · decide
        · rw [List.mem_append] at h
          rcases h with h | h
          · exact renderDigest_noNL c ch h
          · rw [List.mem_cons] at h
            rcases h with rfl | h
            · decide
            · exact renderDigest_noNL d ch h

theorem renderStepBody_noNL (s : RStep) : ∀ c ∈ renderStepBody s, c ≠ NL := by
  obtain ⟨id, rule, concl⟩ := s
  have hg : RawGood concl.val.val := rawGood_of_wellTyped _ concl.val.property
  intro c hc
  rw [renderStepBody, List.mem_append] at hc
  rcases hc with h | h
  · exact noNL_imp (renderNat_all id) c h
  · rw [List.mem_cons] at h
    rcases h with rfl | h
    · decide
    · rw [List.mem_append] at h
      rcases h with h | h
      · exact renderRuleTail_noNL rule c h
      · rw [List.mem_cons] at h
        rcases h with rfl | h
        · decide
        · exact renderRaw_noNL concl.val.val hg c h

theorem renderStepLine_noNL (s : RStep) : ∀ c ∈ renderStepLine s, c ≠ NL := by
  intro c hc
  rw [renderStepLine, List.mem_append] at hc
  rcases hc with h | h
  · exact stepPrefix_noNL c h
  · exact renderStepBody_noNL s c h

theorem renderRuleTail_ne_nil (r : Rule) : renderRuleTail r ≠ [] := by
  cases r <;>
    simp [renderRuleTail, reflTok, symTok, transTok, congrTok, bitblastTok,
      append_ne_nil_left]

theorem renderStepBody_ne_nil (s : RStep) : renderStepBody s ≠ [] := by
  unfold renderStepBody
  cases hv : renderNat s.id with
  | nil => exact absurd hv (renderNat_ne_nil s.id)
  | cons c cs => simp

theorem renderStepLine_ne_nil (s : RStep) : renderStepLine s ≠ [] :=
  append_ne_nil_left stepPrefix_ne_nil

theorem renderBlobBody_ne_nil (b : RBlob) : renderBlobBody b ≠ [] := by
  obtain ⟨kind, d, bytes⟩ := b
  cases kind <;> simp [renderBlobBody, kindName, append_ne_nil_left]

theorem renderBlobLine_ne_nil (b : RBlob) : renderBlobLine b ≠ [] :=
  append_ne_nil_left blobPrefix_ne_nil

theorem theoremLine_ne_nil (c : RCert) : theoremPrefix ++ renderNat c.thm ≠ [] :=
  append_ne_nil_left theoremPrefix_ne_nil

theorem renderBlobBody_noNL (b : RBlob) : ∀ c ∈ renderBlobBody b, c ≠ NL := by
  obtain ⟨kind, d, bytes⟩ := b
  cases kind with
  | cnf =>
      intro c hc
      unfold renderBlobBody kindName at hc
      rw [List.mem_append] at hc
      rcases hc with h | h
      · exact cnfTok_noNL c h
      · rw [List.mem_cons] at h
        rcases h with rfl | h
        · decide
        · rw [List.mem_append] at h
          rcases h with h | h
          · exact renderDigest_noNL d c h
          · rw [List.mem_cons] at h
            rcases h with rfl | h
            · decide
            · rw [List.mem_append] at h
              rcases h with h | h
              · exact noNL_imp (renderNat_all bytes.length) c h
              · rw [List.mem_cons] at h
                rcases h with rfl | h
                · decide
                · exact noNL_imp (renderHex_noNL bytes) c h
  | lrat =>
      intro c hc
      unfold renderBlobBody kindName at hc
      rw [List.mem_append] at hc
      rcases hc with h | h
      · exact lratTok_noNL c h
      · rw [List.mem_cons] at h
        rcases h with rfl | h
        · decide
        · rw [List.mem_append] at h
          rcases h with h | h
          · exact renderDigest_noNL d c h
          · rw [List.mem_cons] at h
            rcases h with rfl | h
            · decide
            · rw [List.mem_append] at h
              rcases h with h | h
              · exact noNL_imp (renderNat_all bytes.length) c h
              · rw [List.mem_cons] at h
                rcases h with rfl | h
                · decide
                · exact noNL_imp (renderHex_noNL bytes) c h

theorem renderBlobLine_noNL (b : RBlob) : ∀ c ∈ renderBlobLine b, c ≠ NL := by
  intro c hc
  rw [renderBlobLine, List.mem_append] at hc
  rcases hc with h | h
  · exact blobPrefix_noNL c h
  · exact renderBlobBody_noNL b c h

theorem theoremLine_noNL (c : RCert) :
    ∀ ch ∈ theoremPrefix ++ renderNat c.thm, ch ≠ NL := by
  intro ch hch
  rw [List.mem_append] at hch
  rcases hch with h | h
  · exact theoremPrefix_noNL ch h
  · exact noNL_imp (renderNat_all c.thm) ch h

theorem certLines_ne (c : RCert) : ∀ t ∈ certLines c, t ≠ [] := by
  intro t ht
  rw [certLines, List.mem_cons] at ht
  rcases ht with rfl | ht
  · exact magic_ne_nil
  · rw [List.mem_cons] at ht
    rcases ht with rfl | ht
    · exact theoremLine_ne_nil c
    · rw [List.mem_append] at ht
      rcases ht with ht | ht
      · rw [List.mem_append] at ht
        rcases ht with ht | ht
        · obtain ⟨s, -, rfl⟩ := List.mem_map.mp ht
          exact renderStepLine_ne_nil s
        · obtain ⟨b, -, rfl⟩ := List.mem_map.mp ht
          exact renderBlobLine_ne_nil b
      · rw [List.mem_singleton] at ht
        subst ht
        exact endTok_ne_nil

theorem certLines_noNL (c : RCert) : ∀ t ∈ certLines c, ∀ ch ∈ t, ch ≠ NL := by
  intro t ht
  rw [certLines, List.mem_cons] at ht
  rcases ht with rfl | ht
  · exact magic_noNL
  · rw [List.mem_cons] at ht
    rcases ht with rfl | ht
    · exact theoremLine_noNL c
    · rw [List.mem_append] at ht
      rcases ht with ht | ht
      · rw [List.mem_append] at ht
        rcases ht with ht | ht
        · obtain ⟨s, -, rfl⟩ := List.mem_map.mp ht
          exact renderStepLine_noNL s
        · obtain ⟨b, -, rfl⟩ := List.mem_map.mp ht
          exact renderBlobLine_noNL b
      · rw [List.mem_singleton] at ht
        subst ht
        exact endTok_noNL

abbrev TyCert := { c : RCert // WellFormedCert c = true }

/-! ### RV.43b — tail-recursive canonicality equality

  `parseCert` finishes by testing `renderCert c = s` on two whole `Str`s.  The
  decidable equality on `List Char` recurses once per character and is **not**
  tail-recursive; on `tests/fixtures/native/sub_add_64.cert` (231,932 chars) it
  overflows the interpreter.  The tail-recursive `strEqFast` below (recursive
  call in the tail position of `&&`) is proved equal to `=` on **every** input,
  so using it in `parseCert` keeps the accepted language unchanged. -/

/-- Tail-recursive string equality (structurally recursive on the first
    argument; the recursive call is in the tail position of `&&`). -/
def strEqFast : Str → Str → Bool
  | [], [] => true
  | a :: as, b :: bs => decide (a = b) && strEqFast as bs
  | [], _ :: _ => false
  | _ :: _, [] => false

/-- **RV.43b.**  The tail-recursive equality agrees with `=` on every input. -/
theorem strEqFast_eq : ∀ (a b : Str), strEqFast a b = true ↔ a = b
  | [], [] => by simp [strEqFast]
  | [], _ :: _ => by simp [strEqFast]
  | _ :: _, [] => by simp [strEqFast]
  | x :: xs, y :: ys => by
      simp only [strEqFast, Bool.and_eq_true, decide_eq_true_eq, List.cons.injEq]
      constructor
      · rintro ⟨h1, h2⟩; exact ⟨h1, (strEqFast_eq xs ys).mp h2⟩
      · rintro ⟨h1, h2⟩; exact ⟨h1, (strEqFast_eq xs ys).mpr h2⟩

def parseCertLoose (s : Str) : Option RCert :=
  match s.reverse with
  | [] => none
  | c :: bodyRev =>
      if c = NL then
        match fieldsOn NL bodyRev.reverse with
        | some (magic :: thmLine :: rest) =>
            if magic = magicLine then
              match stripPrefixStr theoremPrefix thmLine with
              | none => none
              | some idStr =>
                  match parseDec idStr with
                  | none => none
                  | some tid =>
                      match parseRecords rest with
                      | none => none
                      | some (ss, bs) => some ⟨tid, ss, bs⟩
            else none
        | _ => none
      else none

def parseCert (s : Str) : Option TyCert :=
  match parseCertLoose s with
  | none => none
  | some c =>
      if h : WellFormedCert c = true then
        if strEqFast (renderCert c) s = true then some ⟨c, h⟩ else none
      else none

theorem parseCertLoose_render (c : RCert) : parseCertLoose (renderCert c) = some c := by
  cases c with
  | mk tid ss bs =>
      unfold renderCert parseCertLoose
      rw [List.reverse_append, List.reverse_singleton]
      simp only [List.cons_append, List.nil_append, List.reverse_reverse]
      simp only [reduceIte]
      rw [fieldsOn_joinOn (sep := NL) (certLines ⟨tid, ss, bs⟩)
        (certLines_ne ⟨tid, ss, bs⟩) (certLines_noNL ⟨tid, ss, bs⟩)
        (by simp [certLines])]
      simp only [certLines]
      simp only [reduceIte]
      rw [stripPrefixStr_append]
      dsimp only
      rw [parseDec_renderNat]
      dsimp only
      rw [parseRecords_render]

theorem parseCert_sound {s : Str} {a : TyCert} (h : parseCert s = some a) :
    renderCert a.val = s := by
  unfold parseCert at h
  cases hp : parseCertLoose s with
  | none =>
      rw [hp] at h
      simp at h
  | some c =>
      rw [hp] at h
      dsimp only at h
      by_cases hw : WellFormedCert c = true
      · rw [dif_pos hw] at h
        by_cases hb : strEqFast (renderCert c) s = true
        · rw [if_pos hb] at h
          rw [Option.some.injEq] at h
          subst h
          exact (strEqFast_eq _ _).mp hb
        · rw [if_neg hb] at h
          cases h
      · rw [dif_neg hw] at h
        cases h

theorem parseCert_render (a : TyCert) : parseCert (renderCert a.val) = some a := by
  cases a with
  | mk c hw =>
      have hp := parseCertLoose_render c
      show parseCert (renderCert c) = some ⟨c, hw⟩
      unfold parseCert
      rw [hp]
      dsimp only
      rw [dif_pos hw]
      rw [if_pos ((strEqFast_eq _ _).mpr rfl)]

theorem parseCert_det {s : Str} {a a' : TyCert}
    (h : parseCert s = some a) (h' : parseCert s = some a') : a = a' :=
  Option.some.inj (h.symm.trans h')

theorem renderCert_inj {a a' : TyCert} (h : renderCert a.val = renderCert a'.val) : a = a' := by
  have h1 := parseCert_render a
  rw [h, parseCert_render a'] at h1
  exact Option.some.inj h1.symm

theorem parseCert_total (s : Str) :
    parseCert s = none ↔ ¬ ∃ a : TyCert, renderCert a.val = s := by
  constructor
  · intro h ⟨a, ha⟩
    rw [← ha, parseCert_render] at h
    exact absurd h (by simp)
  · intro h
    cases hp : parseCert s with
    | none => rfl
    | some a => exact absurd ⟨a, parseCert_sound hp⟩ h

/-! ## 14. Certificate rejection lemmas -/

theorem renderCert_append_NL (c : RCert) : ∃ t, renderCert c = t ++ [NL] :=
  ⟨_, rfl⟩

theorem parseCert_missing_NL (s : Str) (c : Char) (hc : c ≠ NL) :
    parseCert (s ++ [c]) = none := by
  cases hp : parseCert (s ++ [c]) with
  | none => rfl
  | some a =>
      exfalso
      have h := parseCert_sound hp
      obtain ⟨t, ht⟩ := renderCert_append_NL a.val
      rw [ht] at h
      exact hc (append_singleton_inj h).symm

theorem parseCert_trailing_whitespace (s : Str) : parseCert (s ++ [SP]) = none :=
  parseCert_missing_NL s SP (by decide)

theorem parseCert_render_not_wellFormed (c : RCert) (hw : WellFormedCert c = false) :
    parseCert (renderCert c) = none := by
  have hp := parseCertLoose_render c
  unfold parseCert
  rw [hp]
  dsimp only
  rw [dif_neg (by rw [hw]; simp)]

/-- A wrong magic line is refused. -/
theorem parseCertLoose_wrongMagic (m thm : Str) (rest : List Str)
    (hm : m ≠ magicLine)
    (hne : ∀ t ∈ m :: thm :: rest, t ≠ [])
    (hno : ∀ t ∈ m :: thm :: rest, ∀ c ∈ t, c ≠ NL) :
    parseCertLoose (joinOn NL (m :: thm :: rest) ++ [NL]) = none := by
  unfold parseCertLoose
  rw [List.reverse_append, List.reverse_singleton]
  simp only [List.cons_append, List.nil_append, List.reverse_reverse, reduceIte]
  rw [fieldsOn_joinOn (sep := NL) (m :: thm :: rest) hne hno (by simp)]
  dsimp only
  simp only [if_neg hm]

def conclTru : TyProp := ⟨⟨.tru, rfl⟩, rfl⟩

def reflStep (i : Nat) : RStep := ⟨i, Rule.refl, conclTru⟩

theorem wf_not_ascending :
    WellFormedCert ⟨2, [reflStep 2, reflStep 1], []⟩ = false := by decide

theorem wf_duplicate_id :
    WellFormedCert ⟨1, [reflStep 1, reflStep 1], []⟩ = false := by decide

theorem wf_missing_theorem :
    WellFormedCert ⟨3, [reflStep 1], []⟩ = false := by decide

def digestZero : Digest := ⟨List.replicate 32 0, by simp⟩

def digestOne : Digest := ⟨(1 : Fin 256) :: List.replicate 31 0, by simp⟩

def blobCnf (d : Digest) : RBlob := ⟨.cnf, d, []⟩

theorem blobSort_one_zero : blobSorted [blobCnf digestOne, blobCnf digestZero] = false := by
  decide

theorem wf_unsorted_blobs :
    WellFormedCert ⟨1, [reflStep 1], [blobCnf digestOne, blobCnf digestZero]⟩ = false := by
  unfold WellFormedCert
  rw [blobSort_one_zero]
  simp

theorem parseCert_not_ascending :
    parseCert (renderCert ⟨2, [reflStep 2, reflStep 1], []⟩) = none :=
  parseCert_render_not_wellFormed _ wf_not_ascending

theorem parseCert_duplicate_id :
    parseCert (renderCert ⟨1, [reflStep 1, reflStep 1], []⟩) = none :=
  parseCert_render_not_wellFormed _ wf_duplicate_id

theorem parseCert_missing_theorem :
    parseCert (renderCert ⟨3, [reflStep 1], []⟩) = none :=
  parseCert_render_not_wellFormed _ wf_missing_theorem

theorem parseCert_unsorted_blobs :
    parseCert (renderCert ⟨1, [reflStep 1], [blobCnf digestOne, blobCnf digestZero]⟩) = none :=
  parseCert_render_not_wellFormed _ wf_unsorted_blobs

theorem parseDigest_rejects_short {s : Str} {bs : Bytes}
    (hp : parseHex s = some bs) (h : bs.length ≠ 32) : parseDigest s = none := by
  unfold parseDigest
  rw [hp]
  exact dif_neg h

theorem parseDigest_rejects_odd (c : Char) : parseDigest [c] = none := by
  unfold parseDigest
  rw [parseHex_rejects_odd]

theorem parseDigest_rejects_uppercase (rest : Str) :
    parseDigest ('A' :: 'A' :: rest) = none := by
  unfold parseDigest
  rw [parseHex_rejects_uppercase]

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
#print axioms parseCert_sound
#print axioms parseCert_render
#print axioms renderCert_inj
#print axioms parseCert_total
#print axioms parseCert_det
#print axioms parseCertLoose_render
#print axioms parseCert_missing_NL
#print axioms parseCert_trailing_whitespace
#print axioms parseCert_render_not_wellFormed
#print axioms parseCertLoose_wrongMagic
#print axioms parseCert_not_ascending
#print axioms parseCert_duplicate_id
#print axioms parseCert_missing_theorem
#print axioms parseCert_unsorted_blobs
#print axioms parseDigest_rejects_short
#print axioms parseDigest_rejects_odd
#print axioms parseDigest_rejects_uppercase

/-! ## RV.25 execution driver: parse the committed LRAT payloads -/

/-- One byte as a character (the LRAT payloads are ASCII). -/
def u8ToChar (b : UInt8) : Char := Char.ofNat b.toNat

/-- The hex payload of the (single) `blob lrat …` line in a certificate. -/
def lratHexes (content : String) : List String :=
  (content.splitOn "\n").filterMap (fun line =>
    match line.splitOn " " with
    | ["blob", "lrat", _d, _n, hex] => some hex
    | _ => none)

/-- Parse the certificate's LRAT blob, run the grammar and conformance check, and
    report counts. -/
def reportLrat (path : String) : IO Unit := do
  let content ← IO.FS.readFile path
  match lratHexes content with
  | [] => IO.println s!"{path}: NO LRAT BLOB"
  | hex :: _ =>
      let bytes := Sha256.bytesOfHex hex.toList
      let text : G2.Str := bytes.map u8ToChar
      match G2.parseFile text with
      | none => IO.println s!"{path}: PARSE FAILED ({bytes.length} bytes)"
      | some f =>
          let rs := f.records
          let cnt (p : G2.Record → Bool) := (rs.filter p).length
          IO.println s!"{path}: records={rs.length} adds={cnt (fun r => match r with | .add .. => true | _ => false)} annDel={cnt (fun r => match r with | .annDel .. => true | _ => false)} del={cnt (fun r => match r with | .del .. => true | _ => false)} conform={G2.conformB rs}"

#eval reportLrat "../../tests/fixtures/native/add_comm_8.cert"
#eval reportLrat "../../tests/fixtures/native/sub_add_64.cert"
