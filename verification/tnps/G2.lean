/-
  G2.lean — (P1)–(P4) of `research/08-TNPS-SEMANTICS.md` §1.7 for a fragment of
  the LRAT reader (§1.4).

  WHAT THIS IS.  §1.7 reduces every decoder to four properties of a pair
  `(parse_A, render_A)`: soundness (P1: an accepted string is its own canonical
  rendering), completeness (P2: every target renders to an accepted string),
  injectivity (P3) and totality (P4: rejection is exactly non-membership in the
  image of `render_A`).  This file defines a *declarative* parser/renderer pair
  over `List Char` for an explicitly declared fragment of the LRAT reader and
  proves all four, plus determinism.

  THE FRAGMENT (declared boundary).  PROVED here, completely:

    * `dec_decimal` (P1–P4) — the canonical decimal token of §1.7: `"0"`, or a
      non-empty digit string with non-zero leading digit; value computed in
      `Nat`, so there is no wraparound.  `renderNat`/`parseDec` are total, and
      the file proves P1 (`parseDec_sound`), P2 (`parseDec_renderNat`), P3
      (`renderNat_inj`), P4 (`parseDec_total`) and determinism (`parseDec_det`).
      It also proves rejection of leading zeros, `+`, `-`, the empty string and
      non-digits.
    * `dec_hex` (P1–P4) — an even-length string of lowercase hex digits; the
      value is the list of payload bytes (`List (Fin 256)`).  The file proves
      P1 (`parseHex_sound`), P2 (`parseHex_renderHex`), P3 (`renderHex_inj`),
      P4 (`parseHex_total`) and determinism (`parseHex_det`), plus rejection of
      uppercase hex, odd length and non-hex characters.

  Item (3), proved here:

    * The single-`SP`/`NL` token layer.  `joinOn sep ts` intercalates one
      separator; `fieldsOn sep s` splits at single separators and rejects empty
      fields (hence leading, trailing and doubled separators).  Proved:
      `joinOn_fieldsOn` (P1), `fieldsOn_joinOn` (P2), `fieldsOn_det`
      (determinism) and `fieldsOn_noSep` (fields are separator-free).  The layer
      is generic in the separator; `SP` is used for records, `NL` for files.
    * LRAT records.  `Pos` is a positive canonical decimal and `Lit` is
      `-?Pos`.  `Record` has `add id lits hints` (rendering `id lits 0 hints 0`)
      and `del first rest` (rendering `d ids 0`).  Proved P1
      (`parseRecord_sound`), P2 (`parseRecord_render`), P3 (`renderRecord_inj`),
      P4 (`parseRecord_total`) and determinism (`parseRecord_det`).
    * LRAT files.  `File` is a non-empty list of records; `renderFile` joins the
      record bodies with `NL` and appends one final `NL`; `parseFile` requires
      the final `NL`, refuses empty lines, and parses every line.  Proved P1
      (`parseFile_sound`), P2 (`parseFile_renderFile`), P3 (`renderFile_inj`),
      P4 (`parseFile_total`) and determinism (`parseFile_det`).

  Grammatical refusals are separate lemmas: leading, trailing and doubled `SP`
  (`parseRecord_leading_SP`, `parseRecord_trailing_SP`,
  `parseRecord_double_SP`); missing final `NL` (`parseFile_missing_NL`); empty
  first line and empty interior line (`parseFile_body_leading_NL`,
  `parseFile_body_double_NL`); tokens after the terminator
  (`parseDel_rejects_extra`, `parseAdd_rejects_extra`); zero and leading-zero
  integers (`parsePos_rejects_zero`, `parsePos_rejects_leading_zero`, plus
  `parseDec_rejects_leading_zero`); uppercase and odd-length hex
  (`parseHex_rejects_uppercase`, `parseHex_rejects_odd`).

  Deliberately NOT covered by the proved fragment: the *semantic* checks of
  `lrat.rs`/§1.4 — clause-id freshness and ordering, deletion of present ids,
  literal range against `n_vars`, repeated/tautological literals, RUP/hint
  validity, the "no records after the empty clause" rule, and the CaDiCaL
  annotated-deletion form `<id> d <ids> 0`.  Ids, literal magnitudes and hints
  are typed as *positive* canonical decimals (`Pos`), so `0` is refused where
  `lrat.rs` refuses it, but no upper bound (`< 2^32`, `≤ n_vars`) is modelled.

  WHAT THIS IS NOT.  This is the *abstract* parse/render relation of §1.7, not
  the Rust implementation.  No refinement theorem `lrat.rs ⇔ G2` is stated;
  that is (G2)'s remaining half and belongs to G3.  See the receipt
  `research/receipts/xi-g3-parser-lemmas.md`.

  Lean 4 core only: no `import`, no Mathlib, no `lake`, no `sorry`, no `admit`,
  no `axiom`, no `unsafe`, no `native_decide`.
-/

namespace G2

/-! ## 0. Characters, spaces and the two utilities used throughout -/

/-- The alphabet: characters (ASCII is all that is ever used here). -/
abbrev Str := List Char

def SP : Char := ' '
def NL : Char := '\n'

/-! ### Snoc induction

  The renderers peel a number from the right (`n % 10`), so the round-trip
  proofs are natural by induction from the *right*.  Core Lean has no
  `reverseRecOn`, so we derive one from induction on `List.reverse`. -/

theorem snoc_induction {P : Str → Prop} (nil : P [])
    (snoc : ∀ (t : Str) (c : Char), P t → P (t ++ [c])) : ∀ s : Str, P s := by
  intro s
  have key : ∀ t : Str, P t.reverse := by
    intro t
    induction t with
    | nil => simpa using nil
    | cons a as ih =>
        rw [List.reverse_cons]
        exact snoc as.reverse a ih
  simpa using key s.reverse

/-! ## 1. Decimal digits: `dec_decimal` of §1.7 -/

def isDigitC (c : Char) : Bool := decide (48 ≤ c.toNat ∧ c.toNat ≤ 57)

def isNonzeroDigitC (c : Char) : Bool := decide (49 ≤ c.toNat ∧ c.toNat ≤ 57)

theorem isNonzeroDigitC_imp {c : Char} (h : isNonzeroDigitC c = true) :
    isDigitC c = true := by
  rw [isNonzeroDigitC, decide_eq_true_eq] at h
  rw [isDigitC, decide_eq_true_eq]
  omega

theorem isDigitC_toNat {c : Char} (h : isDigitC c = true) : 48 ≤ c.toNat ∧ c.toNat ≤ 57 := by
  rwa [isDigitC, decide_eq_true_eq] at h

theorem isNonzeroDigitC_toNat {c : Char} (h : isNonzeroDigitC c = true) :
    49 ≤ c.toNat ∧ c.toNat ≤ 57 := by
  rwa [isNonzeroDigitC, decide_eq_true_eq] at h

/-- The value of a decimal digit character (junk `0` off the digit range). -/
def digitVal (c : Char) : Nat := c.toNat - 48

theorem digitVal_le {c : Char} (h : isDigitC c = true) : digitVal c ≤ 9 := by
  have := isDigitC_toNat h
  unfold digitVal
  omega

theorem digitVal_pos {c : Char} (h : isNonzeroDigitC c = true) : 0 < digitVal c := by
  have := isNonzeroDigitC_toNat h
  unfold digitVal
  omega

/-- The decimal digit character with value `d` (junk `'0'` for `d ≥ 10`). -/
def digitChar : Nat → Char
  | 0 => '0'
  | 1 => '1'
  | 2 => '2'
  | 3 => '3'
  | 4 => '4'
  | 5 => '5'
  | 6 => '6'
  | 7 => '7'
  | 8 => '8'
  | 9 => '9'
  | _ => '0'

theorem digitChar_toNat : ∀ d : Nat, d < 10 → (digitChar d).toNat = 48 + d
  | 0, _ => rfl
  | 1, _ => rfl
  | 2, _ => rfl
  | 3, _ => rfl
  | 4, _ => rfl
  | 5, _ => rfl
  | 6, _ => rfl
  | 7, _ => rfl
  | 8, _ => rfl
  | 9, _ => rfl
  | n + 10, h => by omega

theorem digitVal_digitChar : ∀ d : Nat, d < 10 → digitVal (digitChar d) = d
  | 0, _ => rfl
  | 1, _ => rfl
  | 2, _ => rfl
  | 3, _ => rfl
  | 4, _ => rfl
  | 5, _ => rfl
  | 6, _ => rfl
  | 7, _ => rfl
  | 8, _ => rfl
  | 9, _ => rfl
  | n + 10, h => by omega

theorem isDigitC_digitChar : ∀ d : Nat, d < 10 → isDigitC (digitChar d) = true
  | 0, _ => by decide
  | 1, _ => by decide
  | 2, _ => by decide
  | 3, _ => by decide
  | 4, _ => by decide
  | 5, _ => by decide
  | 6, _ => by decide
  | 7, _ => by decide
  | 8, _ => by decide
  | 9, _ => by decide
  | n + 10, h => by omega

theorem isNonzeroDigitC_digitChar : ∀ d : Nat, 1 ≤ d → d < 10 →
    isNonzeroDigitC (digitChar d) = true
  | 0, h, _ => by omega
  | 1, _, _ => by decide
  | 2, _, _ => by decide
  | 3, _, _ => by decide
  | 4, _, _ => by decide
  | 5, _, _ => by decide
  | 6, _, _ => by decide
  | 7, _, _ => by decide
  | 8, _, _ => by decide
  | 9, _, _ => by decide
  | n + 10, _, h2 => by omega

/-- `digitChar` is a left inverse of `digitVal` on decimal digits. -/
theorem char_eq_of_toNat_eq {c d : Char} (h : c.toNat = d.toNat) : c = d := by
  apply Char.ext
  exact UInt32.toNat_inj.mp h

theorem digitChar_digitVal {c : Char} (h : isDigitC c = true) : digitChar (digitVal c) = c := by
  have hc := isDigitC_toNat h
  have h1 : (digitChar (digitVal c)).toNat = c.toNat := by
    rw [digitChar_toNat _ (by unfold digitVal; omega)]
    unfold digitVal
    omega
  exact char_eq_of_toNat_eq h1


/-! ### The value of a digit string -/

/-- Left-to-right digit value with a multiplier (private helper). -/
def digitsFrom : Str → Nat → Nat
  | [], acc => acc
  | c :: rest, acc => digitsFrom rest (acc * 10 + digitVal c)

/-- §1.7's value function: `Σ dᵢ · 10^(k−i)`, computed in `Nat`. -/
def digitsVal (s : Str) : Nat := digitsFrom s 0

theorem digitsFrom_nil (acc : Nat) : digitsFrom [] acc = acc := rfl

theorem digitsFrom_cons (c : Char) (rest : Str) (acc : Nat) :
    digitsFrom (c :: rest) acc = digitsFrom rest (acc * 10 + digitVal c) := rfl

theorem digitsFrom_append (s t : Str) (acc : Nat) :
    digitsFrom (s ++ t) acc = digitsFrom t (digitsFrom s acc) := by
  induction s generalizing acc with
  | nil => rfl
  | cons c rest ih =>
      rw [List.cons_append, digitsFrom_cons, ih]
      rfl

/-- `digitsFrom` never decreases its accumulator. -/
theorem digitsFrom_ge (s : Str) (acc : Nat) : acc ≤ digitsFrom s acc := by
  induction s generalizing acc with
  | nil => exact Nat.le_refl acc
  | cons c rest ih =>
      rw [digitsFrom_cons]
      have h1 : acc ≤ acc * 10 + digitVal c := by
        have h2 : acc ≤ acc * 10 := Nat.le_mul_of_pos_right acc (by decide)
        omega
      exact Nat.le_trans h1 (ih (acc * 10 + digitVal c))

/-- Appending one character multiplies by ten and adds the digit. -/
theorem digitsVal_snoc (s : Str) (c : Char) :
    digitsVal (s ++ [c]) = digitsVal s * 10 + digitVal c := by
  unfold digitsVal
  rw [digitsFrom_append, digitsFrom_cons, digitsFrom]

/-- A non-empty digit string with a non-zero leading digit has a positive value. -/
theorem digitsVal_cons_pos {c : Char} {rest : Str} (h : isNonzeroDigitC c = true) :
    0 < digitsVal (c :: rest) := by
  have h0 : 0 < digitVal c := digitVal_pos h
  have h1 : digitVal c ≤ digitsVal (c :: rest) := by
    unfold digitsVal
    rw [digitsFrom_cons]
    simpa only [Nat.zero_mul, Nat.zero_add] using digitsFrom_ge rest (0 * 10 + digitVal c)
  omega

theorem digitsVal_zero_char : digitsVal ['0'] = 0 := by decide

theorem digitsVal_single_digit {c : Char} (_h : isDigitC c = true) : digitsVal [c] = digitVal c := by
  unfold digitsVal
  rw [digitsFrom_cons, digitsFrom_nil, Nat.zero_mul, Nat.zero_add]

/-! ### Canonical decimals (§1.7: `"0"` or non-zero leading digit, then digits) -/

def allDigits (s : Str) : Bool := s.all isDigitC

theorem allDigits_append (s t : Str) : allDigits (s ++ t) = (allDigits s && allDigits t) :=
  List.all_append

theorem allDigits_single {c : Char} : allDigits [c] = isDigitC c := by
  simp [allDigits]

theorem allDigits_of_append_left {s t : Str} (h : allDigits (s ++ t) = true) :
    allDigits s = true := by
  rw [allDigits_append, Bool.and_eq_true] at h
  exact h.1

theorem allDigits_of_append_right {s t : Str} (h : allDigits (s ++ t) = true) :
    allDigits t = true := by
  rw [allDigits_append, Bool.and_eq_true] at h
  exact h.2

theorem allDigits_snoc_iff (s : Str) (c : Char) :
    allDigits (s ++ [c]) = true ↔ allDigits s = true ∧ isDigitC c = true := by
  rw [allDigits_append, allDigits_single, Bool.and_eq_true]

/-- The canonical-decimal recogniser. -/
def canonicalDec (s : Str) : Bool :=
  if s = ['0'] then true
  else
    match s with
    | [] => false
    | c :: rest => isNonzeroDigitC c && allDigits rest

theorem canonicalDec_nil : canonicalDec [] = false := by
  unfold canonicalDec
  simp

theorem canonicalDec_zero : canonicalDec ['0'] = true := by
  unfold canonicalDec
  simp

theorem canonicalDec_single {c : Char} :
    canonicalDec [c] = true ↔ c = '0' ∨ isNonzeroDigitC c = true := by
  unfold canonicalDec
  by_cases h : c = '0'
  · simp [h]
  · simp [h, allDigits]

theorem canonicalDec_cons_cons {b c : Char} {rest : Str} :
    canonicalDec (b :: c :: rest) = (isNonzeroDigitC b && allDigits (c :: rest)) := by
  unfold canonicalDec
  have h : (b :: c :: rest) ≠ ['0'] := by simp
  simp [h]

theorem canonicalDec_snoc {t : Str} {c : Char} (ht : t ≠ [])
    (h : canonicalDec (t ++ [c]) = true) :
    canonicalDec t = true ∧ isDigitC c = true := by
  cases t with
  | nil => exact absurd rfl ht
  | cons b rest =>
      rw [List.cons_append] at h
      cases rest with
      | nil =>
          rw [List.nil_append] at h
          rw [canonicalDec_cons_cons, Bool.and_eq_true] at h
          refine ⟨?_, ?_⟩
          · rw [canonicalDec_single]
            exact Or.inr h.1
          · rw [allDigits_single] at h
            exact h.2
      | cons d ds =>
          rw [List.cons_append] at h
          rw [canonicalDec_cons_cons, Bool.and_eq_true] at h
          have hrest := h.2
          rw [← List.cons_append] at hrest
          rw [allDigits_snoc_iff] at hrest
          refine ⟨?_, hrest.2⟩
          rw [canonicalDec_cons_cons, Bool.and_eq_true]
          exact ⟨h.1, hrest.1⟩

/-! ### The converse of `canonicalDec_snoc` -/

theorem allDigits_cons {c : Char} {s : Str} :
    allDigits (c :: s) = (isDigitC c && allDigits s) := by
  simp [allDigits]

theorem isNonzeroDigitC_zero : isNonzeroDigitC '0' = false := by decide

/-- A non-zero digit character is a digit.  (Alias kept for readability.) -/
theorem allDigits_of_all {s : Str} (h : allDigits s = true) : allDigits s = true := h

/-- Extend a canonical decimal by one digit, provided the prefix is not `"0"`. -/
theorem canonicalDec_snoc_of {t : Str} {c : Char} (ht : t ≠ [])
    (ht0 : t ≠ ['0']) (htc : canonicalDec t = true) (hc : isDigitC c = true) :
    canonicalDec (t ++ [c]) = true := by
  cases t with
  | nil => exact absurd rfl ht
  | cons b rest =>
      cases rest with
      | nil =>
          have hb0 : b ≠ '0' := by intro hb; exact ht0 (by rw [hb])
          have hb : isNonzeroDigitC b = true := by
            rw [canonicalDec_single] at htc
            rcases htc with h | h
            · exact absurd h hb0
            · exact h
          change canonicalDec (b :: c :: ([] : Str)) = true
          rw [canonicalDec_cons_cons, Bool.and_eq_true]
          exact ⟨hb, by rw [allDigits_single]; exact hc⟩
      | cons d ds =>
          rw [List.cons_append, List.cons_append, canonicalDec_cons_cons, Bool.and_eq_true]
          rw [canonicalDec_cons_cons, Bool.and_eq_true] at htc
          refine ⟨htc.1, ?_⟩
          rw [← List.cons_append, allDigits_snoc_iff]
          exact ⟨htc.2, hc⟩

/-! ### Rendering and parsing canonical decimals -/

/-- The canonical decimal rendering of `n` (no leading zeros). -/
def renderNat (n : Nat) : Str :=
  if n < 10 then [digitChar n] else renderNat (n / 10) ++ [digitChar (n % 10)]
termination_by n
decreasing_by
  exact Nat.div_lt_self (by omega) (by decide)

theorem renderNat_lt {n : Nat} (h : n < 10) : renderNat n = [digitChar n] := by
  rw [renderNat]
  simp [h]

theorem renderNat_ge {n : Nat} (h : ¬ n < 10) :
    renderNat n = renderNat (n / 10) ++ [digitChar (n % 10)] := by
  rw [renderNat]
  simp [h]

/-- `(v*10 + d) / 10 = v` for a digit `d < 10`. -/
theorem mul10_add_div (v d : Nat) (h : d < 10) : (v * 10 + d) / 10 = v := by
  have h1 : (d + v * 10) / 10 = d / 10 + v :=
    Nat.add_mul_div_right d v (by decide)
  rw [Nat.add_comm (v * 10) d, h1, Nat.div_eq_of_lt h, Nat.zero_add]

/-- `(v*10 + d) % 10 = d` for a digit `d < 10`. -/
theorem mul10_add_mod (v d : Nat) (h : d < 10) : (v * 10 + d) % 10 = d := by
  have h1 : (d + v * 10) % 10 = d % 10 := Nat.add_mul_mod_self_right d v 10
  rw [Nat.add_comm (v * 10) d, h1, Nat.mod_eq_of_lt h]

/-- `renderNat` is canonical, has the right value, and is never empty. -/
theorem renderNat_props (n : Nat) :
    canonicalDec (renderNat n) = true ∧ digitsVal (renderNat n) = n
      ∧ renderNat n ≠ [] := by
  induction n using Nat.strongRecOn with
  | _ n ih =>
      by_cases h : n < 10
      · rw [renderNat_lt h]
        refine ⟨?_, ?_, ?_⟩
        · rw [canonicalDec_single]
          rcases Nat.eq_zero_or_pos n with h0 | hp
          · exact Or.inl (by rw [h0]; rfl)
          · exact Or.inr (isNonzeroDigitC_digitChar n hp h)
        · rw [digitsVal_single_digit (isDigitC_digitChar n h), digitVal_digitChar n h]
        · simp
      · rw [renderNat_ge h]
        have hn10 : 10 ≤ n := by omega
        have hq_lt : n / 10 < n := Nat.div_lt_self (by omega) (by decide)
        have hr : n % 10 < 10 := Nat.mod_lt n (by decide)
        obtain ⟨ihc, ihv, ihne⟩ := ih (n / 10) hq_lt
        have hq0 : renderNat (n / 10) ≠ ['0'] := by
          intro hz
          have hq0v : n / 10 = 0 := by rw [← ihv, hz, digitsVal_zero_char]
          have hqpos : 0 < n / 10 := Nat.div_pos hn10 (by decide)
          omega
        refine ⟨?_, ?_, ?_⟩
        · exact canonicalDec_snoc_of ihne hq0 ihc (isDigitC_digitChar (n % 10) hr)
        · rw [digitsVal_snoc, ihv, digitVal_digitChar (n % 10) hr]
          have := Nat.div_add_mod n 10
          omega
        · simp

theorem renderNat_canonical (n : Nat) : canonicalDec (renderNat n) = true :=
  (renderNat_props n).1

theorem digitsVal_renderNat (n : Nat) : digitsVal (renderNat n) = n :=
  (renderNat_props n).2.1

theorem renderNat_ne_nil (n : Nat) : renderNat n ≠ [] :=
  (renderNat_props n).2.2

/-- `canonicalDec s` and `s ≠ "0"` imply a positive value. -/
theorem digitsVal_pos_of_canonical {s : Str} (hc : canonicalDec s = true)
    (hne : s ≠ []) (h0 : s ≠ ['0']) : 0 < digitsVal s := by
  cases s with
  | nil => exact absurd rfl hne
  | cons b rest =>
      cases rest with
      | nil =>
          have hb0 : b ≠ '0' := by intro hb; exact h0 (by rw [hb])
          have hb : isNonzeroDigitC b = true := by
            rw [canonicalDec_single] at hc
            rcases hc with h | h
            · exact absurd h hb0
            · exact h
          rw [digitsVal_single_digit (isNonzeroDigitC_imp hb)]
          exact digitVal_pos hb
      | cons d ds =>
          rw [canonicalDec_cons_cons, Bool.and_eq_true] at hc
          exact digitsVal_cons_pos hc.1

/-- P1 (decimal, core): the canonical rendering of the value recovers the string. -/
theorem renderNat_digitsVal_aux :
    ∀ s : Str, canonicalDec s = true → renderNat (digitsVal s) = s := by
  apply snoc_induction (P := fun s => canonicalDec s = true → renderNat (digitsVal s) = s)
  · intro h
    rw [canonicalDec_nil] at h
    exact absurd h (by decide)
  · intro t c ih h
    cases t with
    | nil =>
        rw [List.nil_append] at h ⊢
        rw [canonicalDec_single] at h
        rcases h with h0 | hn
        · rw [h0]
          rw [digitsVal_zero_char, renderNat_lt (by decide)]
          rfl
        · have hc2 : isDigitC c = true := isNonzeroDigitC_imp hn
          rw [digitsVal_single_digit hc2,
              renderNat_lt (by have h1 := digitVal_pos hn; have h2 := digitVal_le hc2; omega),
              digitChar_digitVal hc2]
    | cons b rest =>
        obtain ⟨htc, hdc⟩ := canonicalDec_snoc (t := b :: rest) (by simp) h
        have ihv : renderNat (digitsVal (b :: rest)) = b :: rest := ih htc
        have htne : (b :: rest) ≠ [] := by simp
        have ht0 : (b :: rest) ≠ ['0'] := by
          intro he
          rw [he] at h
          change canonicalDec ('0' :: c :: ([] : Str)) = true at h
          rw [canonicalDec_cons_cons, Bool.and_eq_true] at h
          rw [isNonzeroDigitC_zero] at h
          exact Bool.false_eq_true.mp h.1
        have hpos : 0 < digitsVal (b :: rest) :=
          digitsVal_pos_of_canonical htc htne ht0
        have hdv : digitVal c < 10 := by have := digitVal_le hdc; omega
        rw [digitsVal_snoc]
        rw [renderNat_ge (by omega)]
        rw [mul10_add_div (digitsVal (b :: rest)) (digitVal c) hdv,
            mul10_add_mod (digitsVal (b :: rest)) (digitVal c) hdv,
            ihv, digitChar_digitVal hdc]

theorem renderNat_digitsVal {s : Str} (hc : canonicalDec s = true) :
    renderNat (digitsVal s) = s := renderNat_digitsVal_aux s hc

/-- The decimal parser: accept exactly the canonical decimals. -/
def parseDec (s : Str) : Option Nat :=
  if canonicalDec s then some (digitsVal s) else none

/-- P2 (decimal): every natural number renders to an accepted canonical decimal. -/
theorem parseDec_renderNat (n : Nat) : parseDec (renderNat n) = some n := by
  unfold parseDec
  rw [if_pos (renderNat_canonical n), digitsVal_renderNat]

/-- P1 (decimal): an accepted string is its own canonical rendering. -/
theorem parseDec_sound {s : Str} {n : Nat} (h : parseDec s = some n) :
    renderNat n = s := by
  unfold parseDec at h
  split at h
  · rename_i hc
    rw [Option.some.injEq] at h
    rw [← h]
    exact renderNat_digitsVal hc
  · simp at h

/-- Determinism of the decimal parser. -/
theorem parseDec_det {s : Str} {n n' : Nat}
    (h : parseDec s = some n) (h' : parseDec s = some n') : n = n' := by
  rw [h] at h'
  exact (Option.some.injEq _ _).mp h'

/-- P3 (decimal): distinct naturals have distinct renderings. -/
theorem renderNat_inj {n m : Nat} (h : renderNat n = renderNat m) : n = m := by
  have h1 : digitsVal (renderNat n) = n := digitsVal_renderNat n
  rw [h, digitsVal_renderNat m] at h1
  exact h1.symm

/-- P4 (decimal): rejection is exactly non-membership in the image of `renderNat`. -/
theorem parseDec_total (s : Str) :
    parseDec s = none ↔ ¬ ∃ n, renderNat n = s := by
  constructor
  · intro h ⟨n, hn⟩
    rw [← hn, parseDec_renderNat] at h
    exact absurd h (by simp)
  · intro h
    cases hp : parseDec s with
    | none => rfl
    | some n => exact absurd ⟨n, parseDec_sound hp⟩ h

/-! ### Rejections required by §1.7 -/

/-- A decimal with a zero leading character and a non-empty tail is not canonical. -/
theorem canonicalDec_leading_zero {c : Char} {rest : Str} :
    canonicalDec ('0' :: c :: rest) = false := by
  rw [canonicalDec_cons_cons, isNonzeroDigitC_zero]
  rfl

/-- For `c ≠ '0'`, `canonicalDec` of a cons is the recogniser at the head. -/
theorem canonicalDec_cons {c : Char} {rest : Str} (hc0 : c ≠ '0') :
    canonicalDec (c :: rest) = (isNonzeroDigitC c && allDigits rest) := by
  cases rest with
  | nil =>
      unfold canonicalDec
      have hs : ([c] : Str) ≠ ['0'] := by
        intro he
        exact hc0 (by simpa using he)
      simp [hs, allDigits]
  | cons d ds => rw [canonicalDec_cons_cons]

/-- A decimal whose head is not a non-zero digit (and not `'0'`) is not canonical. -/
theorem canonicalDec_nonnz {c : Char} {rest : Str} (hc0 : c ≠ '0')
    (h : isNonzeroDigitC c = false) : canonicalDec (c :: rest) = false := by
  rw [canonicalDec_cons hc0, h]
  rfl

theorem parseDec_rejects_empty : parseDec ([] : Str) = none := by
  unfold parseDec; rw [canonicalDec_nil]; rfl

theorem parseDec_rejects_leading_zero (c : Char) (rest : Str) :
    parseDec ('0' :: c :: rest) = none := by
  unfold parseDec; rw [canonicalDec_leading_zero]; rfl

theorem isNonzeroDigitC_plus : isNonzeroDigitC '+' = false := by decide
theorem isNonzeroDigitC_minus : isNonzeroDigitC '-' = false := by decide
theorem isNonzeroDigitC_a : isNonzeroDigitC 'a' = false := by decide
theorem plus_ne_zero : ('+' : Char) ≠ '0' := by decide
theorem minus_ne_zero : ('-' : Char) ≠ '0' := by decide
theorem a_ne_zero : ('a' : Char) ≠ '0' := by decide

theorem parseDec_rejects_plus (rest : Str) : parseDec ('+' :: rest) = none := by
  unfold parseDec; rw [canonicalDec_nonnz plus_ne_zero isNonzeroDigitC_plus]; rfl

theorem parseDec_rejects_minus (rest : Str) : parseDec ('-' :: rest) = none := by
  unfold parseDec; rw [canonicalDec_nonnz minus_ne_zero isNonzeroDigitC_minus]; rfl

theorem parseDec_rejects_nondigit (rest : Str) : parseDec ('a' :: rest) = none := by
  unfold parseDec; rw [canonicalDec_nonnz a_ne_zero isNonzeroDigitC_a]; rfl

/-! ## 2. Hexadecimal: `dec_hex` of §1.7 -/

/-- Lowercase hex digit recogniser: `0-9` or `a-f`. -/
def isHexLower (c : Char) : Bool :=
  decide (48 ≤ c.toNat ∧ c.toNat ≤ 57 ∨ 97 ≤ c.toNat ∧ c.toNat ≤ 102)

theorem isHexLower_toNat {c : Char} (h : isHexLower c = true) :
    (48 ≤ c.toNat ∧ c.toNat ≤ 57) ∨ (97 ≤ c.toNat ∧ c.toNat ≤ 102) := by
  rw [isHexLower, decide_eq_true_eq] at h
  exact h

/-- The lowercase hex character of a nibble (junk `'0'` for `d ≥ 16`). -/
def hexChar : Nat → Char
  | 0 => '0'
  | 1 => '1'
  | 2 => '2'
  | 3 => '3'
  | 4 => '4'
  | 5 => '5'
  | 6 => '6'
  | 7 => '7'
  | 8 => '8'
  | 9 => '9'
  | 10 => 'a'
  | 11 => 'b'
  | 12 => 'c'
  | 13 => 'd'
  | 14 => 'e'
  | 15 => 'f'
  | _ => '0'

theorem hexChar_toNat : ∀ d : Nat, d < 16 →
    (hexChar d).toNat = (if d < 10 then 48 + d else 87 + d)
  | 0, _ => rfl
  | 1, _ => rfl
  | 2, _ => rfl
  | 3, _ => rfl
  | 4, _ => rfl
  | 5, _ => rfl
  | 6, _ => rfl
  | 7, _ => rfl
  | 8, _ => rfl
  | 9, _ => rfl
  | 10, _ => rfl
  | 11, _ => rfl
  | 12, _ => rfl
  | 13, _ => rfl
  | 14, _ => rfl
  | 15, _ => rfl
  | n + 16, h => by omega

theorem isHexLower_hexChar {d : Nat} (h : d < 16) : isHexLower (hexChar d) = true := by
  rw [isHexLower, decide_eq_true_eq]
  by_cases hd : d < 10
  · left
    rw [hexChar_toNat d h, if_pos hd]
    omega
  · right
    rw [hexChar_toNat d h, if_neg hd]
    omega

/-- The value of a lowercase hex digit character (junk `0` off the range). -/
def hexVal (c : Char) : Nat :=
  if isHexLower c = true then
    (if c.toNat ≤ 57 then c.toNat - 48 else c.toNat - 87)
  else 0

theorem hexVal_lt (c : Char) : hexVal c < 16 := by
  unfold hexVal
  by_cases h : isHexLower c = true
  · rw [if_pos h]
    have ht := isHexLower_toNat h
    by_cases hd : c.toNat ≤ 57
    · rw [if_pos hd]
      rcases ht with ⟨a, b⟩ | ⟨a, b⟩ <;> omega
    · rw [if_neg hd]
      rcases ht with ⟨a, b⟩ | ⟨a, b⟩ <;> omega
  · rw [if_neg h]
    omega

theorem hexVal_hexChar {d : Nat} (h : d < 16) : hexVal (hexChar d) = d := by
  unfold hexVal
  rw [if_pos (isHexLower_hexChar h)]
  by_cases hd : d < 10
  · rw [hexChar_toNat d h, if_pos hd, if_pos (by omega)]
    omega
  · rw [hexChar_toNat d h, if_neg hd, if_neg (by omega)]
    omega

/-- `hexChar` is a left inverse of `hexVal` on lowercase hex characters. -/
theorem hexChar_hexVal {c : Char} (h : isHexLower c = true) : hexChar (hexVal c) = c := by
  have hlt : hexVal c < 16 := hexVal_lt c
  have hv : hexVal c = (if c.toNat ≤ 57 then c.toNat - 48 else c.toNat - 87) := by
    unfold hexVal
    rw [if_pos h]
  apply char_eq_of_toNat_eq
  rw [hv] at hlt ⊢
  have ht := isHexLower_toNat h
  by_cases hd : c.toNat ≤ 57
  · rw [if_pos hd] at hlt ⊢
    rw [hexChar_toNat _ hlt, if_pos (by omega)]
    rcases ht with ⟨a, b⟩ | ⟨a, b⟩ <;> omega
  · rw [if_neg hd] at hlt ⊢
    rw [hexChar_toNat _ hlt, if_neg (by omega)]
    rcases ht with ⟨a, b⟩ | ⟨a, b⟩ <;> omega

/-- `(v*base + d) / base = v`. -/
theorem mul_base_add_div (base v d : Nat) (hb : 0 < base) (h : d < base) :
    (v * base + d) / base = v := by
  have h1 : (d + v * base) / base = d / base + v := Nat.add_mul_div_right d v hb
  rw [Nat.add_comm (v * base) d, h1, Nat.div_eq_of_lt h, Nat.zero_add]

/-- `(v*base + d) % base = d`. -/
theorem mul_base_add_mod (base v d : Nat) (h : d < base) :
    (v * base + d) % base = d := by
  have h1 : (d + v * base) % base = d % base := Nat.add_mul_mod_self_right d v base
  rw [Nat.add_comm (v * base) d, h1, Nat.mod_eq_of_lt h]

/-- Decode a fixed pair of hex characters into a byte. -/
def parseByteFix (c d : Char) : Option (Fin 256) :=
  match isHexLower c, isHexLower d with
  | true, true => some ⟨hexVal c * 16 + hexVal d, by
      have h1 := hexVal_lt c
      have h2 := hexVal_lt d
      omega⟩
  | _, _ => none

/-- The two lowercase hex characters of a byte. -/
def renderByte (b : Fin 256) : Str :=
  [hexChar (b.val / 16), hexChar (b.val % 16)]

theorem parseByteFix_hexChar (b : Fin 256) :
    parseByteFix (hexChar (b.val / 16)) (hexChar (b.val % 16)) = some b := by
  have hq : b.val / 16 < 16 := Nat.div_lt_of_lt_mul (by have := b.isLt; omega)
  have hr : b.val % 16 < 16 := Nat.mod_lt b.val (by decide)
  have hc : isHexLower (hexChar (b.val / 16)) = true := isHexLower_hexChar hq
  have hd : isHexLower (hexChar (b.val % 16)) = true := isHexLower_hexChar hr
  unfold parseByteFix
  rw [hc, hd]
  apply congrArg some
  apply Fin.ext
  change hexVal (hexChar (b.val / 16)) * 16 + hexVal (hexChar (b.val % 16)) = b.val
  rw [hexVal_hexChar hq, hexVal_hexChar hr]
  have hdm := Nat.div_add_mod b.val 16
  omega

theorem parseByteFix_sound {c d : Char} {b : Fin 256}
    (h : parseByteFix c d = some b) : renderByte b = [c, d] := by
  unfold parseByteFix at h
  split at h
  · rename_i hc hd
    rw [Option.some.injEq] at h
    subst h
    unfold renderByte
    rw [mul_base_add_div 16 (hexVal c) (hexVal d) (by decide) (hexVal_lt d),
        mul_base_add_mod 16 (hexVal c) (hexVal d) (hexVal_lt d),
        hexChar_hexVal hc, hexChar_hexVal hd]
  · simp at h

/-- The hex payload renderer: concatenated two-character bytes. -/
def renderHex : List (Fin 256) → Str
  | [] => []
  | b :: bs => renderByte b ++ renderHex bs

/-- The hex payload parser: a prefix of complete lowercase hex pairs. -/
def parseHex : Str → Option (List (Fin 256))
  | [] => some []
  | _ :: [] => none
  | c :: d :: rest =>
      match parseByteFix c d with
      | none => none
      | some b => Option.map (List.cons b) (parseHex rest)

theorem parseHex_renderHex_cons {b : Fin 256} {bs : List (Fin 256)}
    (ih : parseHex (renderHex bs) = some bs) :
    parseHex (renderHex (b :: bs)) = some (b :: bs) := by
  show parseHex (renderByte b ++ renderHex bs) = some (b :: bs)
  change parseHex (hexChar (b.val / 16) :: hexChar (b.val % 16) :: renderHex bs)
    = some (b :: bs)
  unfold parseHex
  rw [parseByteFix_hexChar b, ih]
  rfl

/-- P2 (hex): every payload renders to an accepted canonical hex string. -/
theorem parseHex_renderHex : ∀ bs : List (Fin 256), parseHex (renderHex bs) = some bs
  | [] => rfl
  | _b :: bs => parseHex_renderHex_cons (parseHex_renderHex bs)

/-- P1 (hex): an accepted string is its own canonical rendering. -/
theorem parseHex_sound : ∀ (s : Str) (bs : List (Fin 256)),
    parseHex s = some bs → renderHex bs = s
  | [], bs, h => by
      simp [parseHex] at h
      rw [h]
      rfl
  | _ :: [], bs, h => by
      simp [parseHex] at h
  | c :: d :: rest, bs, h => by
      cases hb : parseByteFix c d with
      | none =>
          unfold parseHex at h
          rw [hb] at h
          simp at h
      | some b =>
          unfold parseHex at h
          rw [hb] at h
          cases hr : parseHex rest with
          | none =>
              rw [hr] at h
              simp at h
          | some bs' =>
              rw [hr] at h
              simp only [Option.map_some, Option.some.injEq] at h
              have ih := parseHex_sound rest bs' hr
              have hbyte := parseByteFix_sound hb
              rw [← h, renderHex, hbyte, ih, List.cons_append, List.cons_append,
                  List.nil_append]

/-- Determinism of the hex parser. -/
theorem parseHex_det {s : Str} {bs bs' : List (Fin 256)}
    (h : parseHex s = some bs) (h' : parseHex s = some bs') : bs = bs' :=
  Option.some.inj (h.symm.trans h')

/-- P3 (hex): distinct payloads have distinct renderings. -/
theorem renderHex_inj {bs bs' : List (Fin 256)} (h : renderHex bs = renderHex bs') :
    bs = bs' := by
  have h1 := parseHex_renderHex bs
  rw [h, parseHex_renderHex bs'] at h1
  exact Option.some.inj h1.symm

/-- P4 (hex): rejection is exactly non-membership in the image of `renderHex`. -/
theorem parseHex_total (s : Str) :
    parseHex s = none ↔ ¬ ∃ bs, renderHex bs = s := by
  constructor
  · intro h ⟨bs, hbs⟩
    rw [← hbs, parseHex_renderHex] at h
    exact absurd h (by simp)
  · intro h
    cases hp : parseHex s with
    | none => rfl
    | some bs => exact absurd ⟨bs, parseHex_sound s bs hp⟩ h

/-! ### Rejections required by §1.7 -/

theorem parseHex_rejects_odd (c : Char) : parseHex [c] = none := rfl

theorem isHexLower_upper_A : isHexLower 'A' = false := by decide
theorem isHexLower_g : isHexLower 'g' = false := by decide

theorem parseHex_rejects_uppercase (rest : Str) :
    parseHex ('A' :: 'A' :: rest) = none := by
  unfold parseHex
  rw [show parseByteFix 'A' 'A' = none by decide]

theorem parseHex_rejects_nondigit (rest : Str) :
    parseHex ('g' :: '0' :: rest) = none := by
  unfold parseHex
  rw [show parseByteFix 'g' '0' = none by decide]

/-! ## 3. The single-`SP` field token layer (partial item (3); see the header) -/

/-- Intercalate a separator between fields. -/
def joinOn : Char → List Str → Str
  | _, [] => []
  | _, [t] => t
  | sep, t :: u :: us => t ++ sep :: joinOn sep (u :: us)

theorem joinOn_nil (sep : Char) : joinOn sep [] = [] := rfl

theorem joinOn_single (sep : Char) (t : Str) : joinOn sep [t] = t := rfl

theorem joinOn_cons_cons (sep : Char) (t u : Str) (us : List Str) :
    joinOn sep (t :: u :: us) = t ++ sep :: joinOn sep (u :: us) := rfl

/-- Split a string into fields at every `sep`, rejecting an empty field (which
    rules out leading, trailing and doubled separators). -/
def fieldsGo (sep : Char) : Str → Str → Option (List Str)
  | [], tok => if tok = [] then none else some [tok]
  | c :: rest, tok =>
      if c = sep then
        if tok = [] then none
        else match fieldsGo sep rest [] with
             | none => none
             | some ts => some (tok :: ts)
      else fieldsGo sep rest (tok ++ [c])

/-- The field splitter; the empty string is not a non-empty field list. -/
def fieldsOn (sep : Char) (s : Str) : Option (List Str) :=
  match s with
  | [] => none
  | _ => fieldsGo sep s []

theorem fieldsGo_ne_nil {sep : Char} {s tok : Str} {ts : List Str}
    (h : fieldsGo sep s tok = some ts) : ts ≠ [] := by
  induction s generalizing tok with
  | nil =>
      unfold fieldsGo at h
      by_cases htok : tok = []
      · rw [if_pos htok] at h
        simp at h
      · rw [if_neg htok] at h
        rw [Option.some.injEq] at h
        rw [← h]
        simp
  | cons c rest ih =>
      unfold fieldsGo at h
      by_cases hc : c = sep
      · rw [if_pos hc] at h
        by_cases htok : tok = []
        · rw [if_pos htok] at h
          simp at h
        · rw [if_neg htok] at h
          cases hf : fieldsGo sep rest [] with
          | none =>
              rw [hf] at h
              simp at h
          | some ts' =>
              rw [hf] at h
              rw [Option.some.injEq] at h
              rw [← h]
              simp
      · rw [if_neg hc] at h
        exact ih h

/-- Reconstruction: a successful split rejoins to the original string. -/
theorem fieldsGo_join {sep : Char} {s tok : Str} {ts : List Str}
    (h : fieldsGo sep s tok = some ts) : joinOn sep ts = tok ++ s := by
  revert ts
  induction s generalizing tok with
  | nil =>
      intro ts h
      unfold fieldsGo at h
      by_cases htok : tok = []
      · rw [if_pos htok] at h
        simp at h
      · rw [if_neg htok] at h
        rw [Option.some.injEq] at h
        rw [← h]
        rw [joinOn_single, List.append_nil]
  | cons c rest ih =>
      intro ts h
      unfold fieldsGo at h
      by_cases hc : c = sep
      · rw [if_pos hc] at h
        by_cases htok : tok = []
        · rw [if_pos htok] at h
          simp at h
        · rw [if_neg htok] at h
          cases hf : fieldsGo sep rest [] with
          | none =>
              rw [hf] at h
              simp at h
          | some ts' =>
              rw [hf] at h
              rw [Option.some.injEq] at h
              rw [← h]
              have ihj := ih (tok := []) (ts := ts') hf
              have hne := fieldsGo_ne_nil hf
              cases ts' with
              | nil => exact absurd rfl hne
              | cons u us =>
                  rw [joinOn_cons_cons, ihj]
                  simp [hc]
      · rw [if_neg hc] at h
        have ihj := ih (tok := tok ++ [c]) (ts := ts) h
        rw [ihj]
        rw [List.append_assoc]
        rfl

/-- P1 for the token layer: an accepted string is the join of its fields. -/
theorem joinOn_fieldsOn {sep : Char} {s : Str} {ts : List Str}
    (h : fieldsOn sep s = some ts) : joinOn sep ts = s := by
  unfold fieldsOn at h
  split at h
  · simp at h
  · simpa using fieldsGo_join h

theorem fieldsOn_det {sep : Char} {s : Str} {ts ts' : List Str}
    (h : fieldsOn sep s = some ts) (h' : fieldsOn sep s = some ts') : ts = ts' :=
  Option.some.inj (h.symm.trans h')

/-- Scanning a separator-free non-empty token yields exactly that token. -/
theorem fieldsGo_noSep (sep : Char) :
    ∀ (t tok : Str), (∀ c ∈ t, c ≠ sep) → (tok ≠ [] ∨ t ≠ []) →
    fieldsGo sep t tok = some [tok ++ t] := by
  intro t
  induction t with
  | nil =>
      intro tok ht hne
      unfold fieldsGo
      by_cases htok : tok = []
      · rw [if_pos htok]
        rcases hne with h | h
        · exact absurd htok h
        · exact absurd rfl h
      · rw [if_neg htok, List.append_nil]
  | cons c rest ih =>
      intro tok ht hne
      have hc : c ≠ sep := ht c (by simp)
      have ht' : ∀ x ∈ rest, x ≠ sep := fun x hx => ht x (by simp [hx])
      unfold fieldsGo
      rw [if_neg hc]
      rw [ih (tok ++ [c]) ht' (Or.inl (by simp))]
      rw [List.append_assoc]
      rfl

/-- Scanning `t ++ sep :: rest` with a separator-free `t`. -/
theorem fieldsGo_noSep_app_sep (sep : Char) :
    ∀ (t rest tok : Str), (∀ c ∈ t, c ≠ sep) → (tok ≠ [] ∨ t ≠ []) →
    fieldsGo sep (t ++ sep :: rest) tok =
      (match fieldsGo sep rest [] with
       | none => none
       | some ts => some ((tok ++ t) :: ts)) := by
  intro t
  induction t with
  | nil =>
      intro rest tok ht hne
      rcases hne with h | h
      · show fieldsGo sep (sep :: rest) tok =
          (match fieldsGo sep rest [] with
           | none => none
           | some ts => some ((tok ++ []) :: ts))
        conv =>
          lhs
          unfold fieldsGo
        rw [if_pos rfl]
        by_cases htok : tok = []
        · exact absurd htok h
        · rw [if_neg htok, List.append_nil]
      · exact absurd rfl h
  | cons c ds ih =>
      intro rest tok ht hne
      have hc : c ≠ sep := ht c (by simp)
      have ht' : ∀ x ∈ ds, x ≠ sep := fun x hx => ht x (by simp [hx])
      show fieldsGo sep (c :: (ds ++ sep :: rest)) tok =
        (match fieldsGo sep rest [] with
         | none => none
         | some ts => some ((tok ++ (c :: ds)) :: ts))
      conv =>
        lhs
        unfold fieldsGo
      rw [if_neg hc]
      rw [ih rest (tok ++ [c]) ht' (Or.inl (by simp))]
      cases hf : fieldsGo sep rest [] with
      | none => rfl
      | some ts =>
          change some (((tok ++ [c]) ++ ds) :: ts)
            = some ((tok ++ (c :: ds)) :: ts)
          rw [Option.some.injEq, List.append_assoc]
          rfl

/-- `joinOn` of a non-empty list of non-empty tokens is non-empty. -/
theorem joinOn_ne_nil {sep : Char} {ts : List Str}
    (hne : ∀ t ∈ ts, t ≠ []) (h : ts ≠ []) : joinOn sep ts ≠ [] := by
  cases ts with
  | nil => exact absurd rfl h
  | cons t ts =>
      cases ts with
      | nil =>
          have ht : t ≠ [] := hne t (by simp)
          rw [joinOn_single]
          exact ht
      | cons u us =>
          rw [joinOn_cons_cons]
          cases t with
          | nil => simp
          | cons c cs => simp

/-- P2 for the token layer: a canonical field list re-splits to itself. -/
theorem fieldsGo_noSep_app_sep_join (sep : Char) (ts : List Str)
    (hne : ∀ t ∈ ts, t ≠ []) (hno : ∀ t ∈ ts, ∀ c ∈ t, c ≠ sep) (h : ts ≠ []) :
    fieldsGo sep (joinOn sep ts) [] = some ts := by
  cases ts with
  | nil => exact absurd rfl h
  | cons t ts =>
      cases ts with
      | nil =>
          have htne : t ≠ [] := hne t (by simp)
          have htno : ∀ c ∈ t, c ≠ sep := hno t (by simp)
          show fieldsGo sep t [] = some [t]
          simpa using fieldsGo_noSep sep t [] htno (Or.inr htne)
      | cons u us =>
          have htne : t ≠ [] := hne t (by simp)
          have htno : ∀ c ∈ t, c ≠ sep := hno t (by simp)
          have hune : ∀ x ∈ u :: us, x ≠ [] := fun x hx => hne x (by simp [hx])
          have huno : ∀ x ∈ u :: us, ∀ c ∈ x, c ≠ sep := fun x hx => hno x (by simp [hx])
          have husne : (u :: us) ≠ [] := by simp
          have hrest : fieldsGo sep (joinOn sep (u :: us)) [] = some (u :: us) :=
            fieldsGo_noSep_app_sep_join sep (u :: us) hune huno husne
          rw [joinOn_cons_cons]
          rw [fieldsGo_noSep_app_sep sep t (joinOn sep (u :: us)) [] htno (Or.inr htne)]
          rw [hrest]
          simp

/-- P2 for the token layer: a canonical field list re-splits to itself. -/
theorem fieldsOn_joinOn {sep : Char} (ts : List Str)
    (hne : ∀ t ∈ ts, t ≠ []) (hno : ∀ t ∈ ts, ∀ c ∈ t, c ≠ sep) (h : ts ≠ []) :
    fieldsOn sep (joinOn sep ts) = some ts := by
  have hn := joinOn_ne_nil (sep := sep) hne h
  unfold fieldsOn
  split
  · rename_i hj
    exact absurd hj hn
  · exact fieldsGo_noSep_app_sep_join sep ts hne hno h

/-- Every field produced by the splitter is separator-free. -/
theorem fieldsGo_noSep_mem {sep : Char} :
    ∀ (s tok : Str) {ts : List Str}, (∀ c ∈ tok, c ≠ sep) →
    fieldsGo sep s tok = some ts → ∀ t ∈ ts, ∀ c ∈ t, c ≠ sep := by
  intro s
  induction s with
  | nil =>
      intro tok ts htok h t ht c hc
      unfold fieldsGo at h
      by_cases htok' : tok = []
      · rw [if_pos htok'] at h
        simp at h
      · rw [if_neg htok'] at h
        rw [Option.some.injEq] at h
        subst ts
        rw [List.mem_singleton] at ht
        subst ht
        exact htok c hc
  | cons ch rest ih =>
      intro tok ts htok h t ht c hc
      unfold fieldsGo at h
      by_cases hch : ch = sep
      · rw [if_pos hch] at h
        by_cases htok' : tok = []
        · rw [if_pos htok'] at h
          simp at h
        · rw [if_neg htok'] at h
          cases hf : fieldsGo sep rest [] with
          | none =>
              rw [hf] at h
              simp at h
          | some ts' =>
              rw [hf] at h
              rw [Option.some.injEq] at h
              subst ts
              rw [List.mem_cons] at ht
              rcases ht with rfl | ht'
              · exact htok c hc
              · exact ih (tok := []) (ts := ts') (by simp) hf t ht' c hc
      · rw [if_neg hch] at h
        apply ih (tok := tok ++ [ch]) (ts := ts) _ h t ht c hc
        intro x hx
        rw [List.mem_append] at hx
        rcases hx with hx | hx
        · exact htok x hx
        · rw [List.mem_singleton] at hx
          rw [hx]
          exact hch

/-- Every field of a successful split is separator-free. -/
theorem fieldsOn_noSep {sep : Char} {s : Str} {ts : List Str}
    (h : fieldsOn sep s = some ts) : ∀ t ∈ ts, ∀ c ∈ t, c ≠ sep := by
  unfold fieldsOn at h
  split at h
  · simp at h
  · exact fieldsGo_noSep_mem s [] (by intro ch hch; cases hch) h

/-! ## 4. Typed LRAT values: positive integers and literals -/

/-- A strictly positive natural number (canonical decimal with value `> 0`). -/
structure Pos where
  val : Nat
  pos : 0 < val
  deriving DecidableEq

def renderPos (p : Pos) : Str := renderNat p.val

def parsePos (s : Str) : Option Pos :=
  match parseDec s with
  | none => none
  | some n => if h : 0 < n then some ⟨n, h⟩ else none

theorem parsePos_renderPos (p : Pos) : parsePos (renderPos p) = some p := by
  unfold parsePos renderPos
  rw [parseDec_renderNat]
  change (if h : 0 < p.val then some ⟨p.val, h⟩ else none) = some p
  rw [dif_pos p.pos]

theorem parsePos_sound {s : Str} {p : Pos} (h : parsePos s = some p) :
    renderPos p = s := by
  unfold parsePos at h
  cases hd : parseDec s with
  | none =>
      rw [hd] at h
      simp at h
  | some n =>
      rw [hd] at h
      change (if h : 0 < n then some ⟨n, h⟩ else none) = some p at h
      by_cases hn : 0 < n
      · rw [dif_pos hn] at h
        rw [Option.some.injEq] at h
        rw [← h]
        change renderNat n = s
        exact parseDec_sound hd
      · rw [dif_neg hn] at h
        simp at h

theorem parsePos_det {s : Str} {p p' : Pos}
    (h : parsePos s = some p) (h' : parsePos s = some p') : p = p' :=
  Option.some.inj (h.symm.trans h')

theorem digitsVal_renderPos (p : Pos) : digitsVal (renderPos p) = p.val := by
  unfold renderPos
  exact digitsVal_renderNat p.val

theorem renderPos_ne_zero (p : Pos) : renderPos p ≠ ['0'] := by
  intro h
  have hv := digitsVal_renderPos p
  rw [h, digitsVal_zero_char] at hv
  have := p.pos
  omega

theorem renderPos_ne_nil (p : Pos) : renderPos p ≠ [] := by
  unfold renderPos
  exact renderNat_ne_nil p.val

/-- The canonical characters of a decimal are digits, hence are not `SP`. -/
theorem allDigits_of_canonical {s : Str} (h : canonicalDec s = true) :
    allDigits s = true := by
  cases s with
  | nil =>
      rw [canonicalDec_nil] at h
      exact absurd h (by decide)
  | cons c rest =>
      cases rest with
      | nil =>
          rw [canonicalDec_single] at h
          rcases h with h0 | hn
          · rw [h0, allDigits_single]
            exact isDigitC_digitChar 0 (by decide)
          · rw [allDigits_single]
            exact isNonzeroDigitC_imp hn
      | cons d ds =>
          rw [canonicalDec_cons_cons, Bool.and_eq_true] at h
          rw [allDigits_cons, Bool.and_eq_true]
          exact ⟨isNonzeroDigitC_imp h.1, h.2⟩

theorem allDigits_renderNat (n : Nat) : allDigits (renderNat n) = true :=
  allDigits_of_canonical (renderNat_canonical n)

theorem isDigitC_ne_SP {c : Char} (h : isDigitC c = true) : c ≠ SP := by
  have ht := isDigitC_toNat h
  have hsp : SP.toNat = 32 := by decide
  intro hc
  rw [hc] at ht
  omega

theorem isDigitC_ne_minus {c : Char} (h : isDigitC c = true) : c ≠ '-' := by
  have ht := isDigitC_toNat h
  have hm : ('-' : Char).toNat = 45 := by decide
  intro hc
  rw [hc] at ht
  omega

theorem isDigitC_ne_d {c : Char} (h : isDigitC c = true) : c ≠ 'd' := by
  have ht := isDigitC_toNat h
  have hd : ('d' : Char).toNat = 100 := by decide
  intro hc
  rw [hc] at ht
  omega

theorem isDigitC_of_canonical_head {c : Char} {rest : Str}
    (h : canonicalDec (c :: rest) = true) : isDigitC c = true := by
  cases rest with
  | nil =>
      rw [canonicalDec_single] at h
      rcases h with h0 | hn
      · rw [h0]
        exact isDigitC_digitChar 0 (by decide)
      · exact isNonzeroDigitC_imp hn
  | cons d ds =>
      rw [canonicalDec_cons_cons, Bool.and_eq_true] at h
      exact isNonzeroDigitC_imp h.1

theorem renderNat_head_digit {n : Nat} {c : Char} {rest : Str}
    (h : renderNat n = c :: rest) : isDigitC c = true := by
  apply isDigitC_of_canonical_head
  rw [← h]
  exact renderNat_canonical n

theorem renderPos_noSP (p : Pos) : ∀ c ∈ renderPos p, c ≠ SP := by
  intro c hc
  apply isDigitC_ne_SP
  apply (List.all_eq_true.mp (allDigits_renderNat p.val)) c
  change c ∈ renderNat p.val
  exact hc

theorem renderPos_ne_d (p : Pos) : renderPos p ≠ ['d'] := by
  intro h
  change renderNat p.val = ['d'] at h
  have hne := renderNat_ne_nil p.val
  cases hv : renderNat p.val with
  | nil => exact absurd hv hne
  | cons c rest =>
      rw [hv] at h
      have hd := renderNat_head_digit hv
      injection h with h1 h2
      exact isDigitC_ne_d hd h1

/-- A clause literal: optional `-`, then a positive canonical decimal. -/
structure Lit where
  neg : Bool
  mag : Pos
  deriving DecidableEq

def renderLit (l : Lit) : Str :=
  if l.neg then '-' :: renderPos l.mag else renderPos l.mag

def parseLit (s : Str) : Option Lit :=
  match s with
  | [] => none
  | c :: rest =>
      if c = '-' then
        match parsePos rest with
        | some p => some (⟨true, p⟩ : Lit)
        | none => none
      else
        match parsePos s with
        | some p => some (⟨false, p⟩ : Lit)
        | none => none

theorem parseLit_renderLit (l : Lit) : parseLit (renderLit l) = some l := by
  cases l with
  | mk neg mag =>
      cases neg with
      | false =>
          have hne := renderPos_ne_nil mag
          cases hv : renderPos mag with
          | nil => exact absurd hv hne
          | cons c rest =>
              have hd : isDigitC c = true := renderNat_head_digit (n := mag.val) hv
              have hc : c ≠ '-' := isDigitC_ne_minus hd
              have hpv : parsePos (c :: rest) = some mag := by
                rw [← hv]
                exact parsePos_renderPos mag
              unfold renderLit parseLit
              simp only [Bool.false_eq_true, if_false]
              rw [hv]
              change (if c = '-' then
                        (match parsePos rest with
                         | some p => some (⟨true, p⟩ : Lit)
                         | none => none)
                      else
                        (match parsePos (c :: rest) with
                         | some p => some (⟨false, p⟩ : Lit)
                         | none => none)) = some (⟨false, mag⟩ : Lit)
              rw [if_neg hc, hpv]
      | true =>
          unfold renderLit parseLit
          simp only [if_true]
          change (match '-' :: renderPos mag with
                  | [] => none
                  | c_1 :: rest_1 =>
                      if c_1 = '-' then
                        (match parsePos rest_1 with
                         | some p => some (⟨true, p⟩ : Lit)
                         | none => none)
                      else
                        (match parsePos ('-' :: renderPos mag) with
                         | some p => some (⟨false, p⟩ : Lit)
                         | none => none)) = some (⟨true, mag⟩ : Lit)
          change (if ('-' : Char) = '-' then
                    (match parsePos (renderPos mag) with
                     | some p => some (⟨true, p⟩ : Lit)
                     | none => none)
                  else
                    (match parsePos ('-' :: renderPos mag) with
                     | some p => some (⟨false, p⟩ : Lit)
                     | none => none)) = some (⟨true, mag⟩ : Lit)
          rw [if_pos rfl, parsePos_renderPos]

theorem parseLit_sound {s : Str} {l : Lit} (h : parseLit s = some l) :
    renderLit l = s := by
  cases s with
  | nil =>
      unfold parseLit at h
      simp at h
  | cons c rest =>
      unfold parseLit at h
      change (if c = '-' then
                (match parsePos rest with
                 | some p => some (⟨true, p⟩ : Lit)
                 | none => none)
              else
                (match parsePos (c :: rest) with
                 | some p => some (⟨false, p⟩ : Lit)
                 | none => none)) = some l at h
      by_cases hc : c = '-'
      · rw [if_pos hc] at h
        cases hp : parsePos rest with
        | none =>
            rw [hp] at h
            simp at h
        | some p =>
            rw [hp] at h
            rw [Option.some.injEq] at h
            rw [← h]
            unfold renderLit
            simp only [if_true]
            rw [parsePos_sound hp]
            simp [hc]
      · rw [if_neg hc] at h
        cases hp : parsePos (c :: rest) with
        | none =>
            rw [hp] at h
            simp at h
        | some p =>
            rw [hp] at h
            rw [Option.some.injEq] at h
            rw [← h]
            unfold renderLit
            simp only [Bool.false_eq_true, if_false]
            exact parsePos_sound hp

theorem parseLit_det {s : Str} {l l' : Lit}
    (h : parseLit s = some l) (h' : parseLit s = some l') : l = l' :=
  Option.some.inj (h.symm.trans h')

theorem renderLit_ne_zero (l : Lit) : renderLit l ≠ ['0'] := by
  cases l with
  | mk neg mag =>
      cases neg with
      | false =>
          simpa [renderLit] using renderPos_ne_zero mag
      | true =>
          intro h
          simp [renderLit] at h

theorem renderLit_noSP (l : Lit) : ∀ c ∈ renderLit l, c ≠ SP := by
  cases l with
  | mk neg mag =>
      cases neg with
      | false => simpa [renderLit] using renderPos_noSP mag
      | true =>
          intro c hc
          have h' : c ∈ ('-' :: renderPos mag) := by simpa [renderLit] using hc
          rw [List.mem_cons] at h'
          rcases h' with rfl | hmem
          · exact by decide
          · exact renderPos_noSP mag c hmem

/-- Parse a list of fields, all of which must decode with `p`. -/
def parseAll {α : Type} (p : Str → Option α) : List Str → Option (List α)
  | [] => some []
  | f :: fs =>
      match p f, parseAll p fs with
      | some a, some as => some (a :: as)
      | _, _ => none

theorem parseAll_render {α : Type} (p : Str → Option α) (f : α → Str)
    (h : ∀ a, p (f a) = some a) :
    ∀ xs : List α, parseAll p (xs.map f) = some xs
  | [] => rfl
  | a :: as => by
      rw [List.map_cons, parseAll.eq_2, h a, parseAll_render p f h as]

theorem parseAll_sound {α : Type} (p : Str → Option α) (f : α → Str)
    (h : ∀ s a, p s = some a → s = f a) :
    ∀ (fs : List Str) (as : List α), parseAll p fs = some as → fs = as.map f
  | [], as, hh => by
      rw [parseAll.eq_1, Option.some.injEq] at hh
      have : as = [] := hh.symm
      subst as
      rfl
  | f0 :: fs, as, hh => by
      rw [parseAll.eq_2] at hh
      cases hp : p f0 with
      | none =>
          rw [hp] at hh
          simp at hh
      | some a0 =>
          rw [hp] at hh
          cases hfs : parseAll p fs with
          | none =>
              rw [hfs] at hh
              simp at hh
          | some as0 =>
              rw [hfs] at hh
              rw [Option.some.injEq] at hh
              have h0 : f0 = f a0 := h f0 a0 hp
              have h1 := parseAll_sound p f h fs as0 hfs
              rw [← hh, h0, h1, List.map_cons]

theorem parseAll_det {α : Type} {p : Str → Option α} {fs : List Str} {as as' : List α}
    (h : parseAll p fs = some as) (h' : parseAll p fs = some as') : as = as' :=
  Option.some.inj (h.symm.trans h')

/-- Split fields at the first `"0"`; return the fields before it and after it. -/
def takeUntilZero : List Str → Option (List Str × List Str)
  | [] => none
  | f :: fs =>
      if f = ['0'] then some ([], fs)
      else
        match takeUntilZero fs with
        | none => none
        | some (ts, rest) => some (f :: ts, rest)

theorem takeUntilZero_render :
    ∀ (fs rest : List Str), (∀ f ∈ fs, f ≠ ['0']) →
    takeUntilZero (fs ++ ['0'] :: rest) = some (fs, rest)
  | [], rest, _ => by
      rw [List.nil_append, takeUntilZero.eq_2]
      simp
  | f :: fs, rest, h => by
      rw [List.cons_append, takeUntilZero.eq_2, if_neg (h f (by simp)),
          takeUntilZero_render fs rest (fun x hx => h x (by simp [hx]))]

theorem takeUntilZero_sound {fs : List Str} {ts rest : List Str}
    (h : takeUntilZero fs = some (ts, rest)) :
    fs = ts ++ ['0'] :: rest ∧ (∀ f ∈ ts, f ≠ ['0']) := by
  induction fs generalizing ts rest with
  | nil =>
      rw [takeUntilZero.eq_1] at h
      simp at h
  | cons f fs ih =>
      rw [takeUntilZero.eq_2] at h
      by_cases hf : f = ['0']
      · rw [if_pos hf] at h
        rw [Option.some.injEq] at h
        injection h with h1 h2
        subst ts
        subst rest
        refine ⟨?_, ?_⟩
        · rw [hf]
          rfl
        · intro x hx
          simp at hx
      · rw [if_neg hf] at h
        cases hrec : takeUntilZero fs with
        | none =>
            rw [hrec] at h
            simp at h
        | some p =>
            rw [hrec] at h
            obtain ⟨ts', rest'⟩ := p
            rw [Option.some.injEq] at h
            injection h with h1 h2
            subst ts
            subst rest
            obtain ⟨hrec1, hrec2⟩ := ih hrec
            refine ⟨?_, ?_⟩
            · rw [hrec1]
              rfl
            · intro x hx
              rw [List.mem_cons] at hx
              rcases hx with rfl | hx
              · exact hf
              · exact hrec2 x hx

theorem renderLit_ne_nil (l : Lit) : renderLit l ≠ [] := by
  cases l with
  | mk neg mag =>
      cases neg with
      | false => simpa [renderLit] using renderPos_ne_nil mag
      | true => simp [renderLit]

/-! ## 5. LRAT records: `d ids 0` and `id lits 0 hints 0` -/

inductive Record where
  | add (id : Pos) (lits : List Lit) (hints : List Pos)
  | del (first : Pos) (rest : List Pos)
  /-- CaDiCaL `--lrat` annotated deletion `<ann> d <id>* 0`: the annotation
      (erased for checking) and a non-empty list of deleted ids. -/
  | annDel (ann : Pos) (first : Pos) (rest : List Pos)
  deriving DecidableEq

/-- The `SP`-separated fields of a record, in canonical order. -/
def recordTokens : Record → List Str
  | Record.add id lits hints =>
      [renderPos id] ++ ((lits.map renderLit) ++
        ([['0']] ++ ((hints.map renderPos) ++ [['0']])))
  | Record.del first rest =>
      [['d']] ++ (((first :: rest).map renderPos) ++ [['0']])
  | Record.annDel ann first rest =>
      renderPos ann :: (['d'] :: (((first :: rest).map renderPos) ++ [['0']]))

def renderRecord (r : Record) : Str := joinOn SP (recordTokens r)

/-- A list of tokens is canonical: no empty field and no embedded `SP`. -/
def TokOK (ts : List Str) : Prop :=
  (∀ t ∈ ts, t ≠ []) ∧ (∀ t ∈ ts, ∀ c ∈ t, c ≠ SP)

theorem tokOK_singleton {t : Str} (hne : t ≠ []) (hno : ∀ c ∈ t, c ≠ SP) :
    TokOK [t] := by
  constructor
  · intro x hx
    rw [List.mem_singleton] at hx
    subst x
    exact hne
  · intro x hx c hc
    rw [List.mem_singleton] at hx
    subst x
    exact hno c hc

theorem tokOK_append {ts us : List Str} (h1 : TokOK ts) (h2 : TokOK us) :
    TokOK (ts ++ us) := by
  constructor
  · intro t ht
    rw [List.mem_append] at ht
    rcases ht with ht | ht
    · exact h1.1 t ht
    · exact h2.1 t ht
  · intro t ht c hc
    rw [List.mem_append] at ht
    rcases ht with ht | ht
    · exact h1.2 t ht c hc
    · exact h2.2 t ht c hc

theorem tokOK_map_renderPos (ps : List Pos) : TokOK (ps.map renderPos) := by
  constructor
  · intro t ht
    obtain ⟨p, -, rfl⟩ := List.mem_map.mp ht
    exact renderPos_ne_nil p
  · intro t ht c hc
    obtain ⟨p, -, rfl⟩ := List.mem_map.mp ht
    exact renderPos_noSP p c hc

theorem tokOK_map_renderLit (ls : List Lit) : TokOK (ls.map renderLit) := by
  constructor
  · intro t ht
    obtain ⟨l, -, rfl⟩ := List.mem_map.mp ht
    exact renderLit_ne_nil l
  · intro t ht c hc
    obtain ⟨l, -, rfl⟩ := List.mem_map.mp ht
    exact renderLit_noSP l c hc

theorem tokOK_zero : TokOK [['0']] :=
  tokOK_singleton (by simp) (by
    intro c hc
    rw [List.mem_singleton] at hc
    subst c
    exact by decide)

theorem tokOK_d : TokOK [['d']] :=
  tokOK_singleton (by simp) (by
    intro c hc
    rw [List.mem_singleton] at hc
    subst c
    exact by decide)

theorem recordTokens_ok (r : Record) : TokOK (recordTokens r) := by
  cases r with
  | add id lits hints =>
      rw [recordTokens]
      exact tokOK_append (tokOK_singleton (renderPos_ne_nil id) (renderPos_noSP id))
        (tokOK_append (tokOK_map_renderLit lits)
          (tokOK_append tokOK_zero
            (tokOK_append (tokOK_map_renderPos hints) tokOK_zero)))
  | del first rest =>
      rw [recordTokens]
      exact tokOK_append tokOK_d
        (tokOK_append (tokOK_map_renderPos (first :: rest)) tokOK_zero)
  | annDel ann first rest =>
      rw [recordTokens]
      exact tokOK_append (tokOK_singleton (renderPos_ne_nil ann) (renderPos_noSP ann))
        (tokOK_append tokOK_d
          (tokOK_append (tokOK_map_renderPos (first :: rest)) tokOK_zero))

theorem recordTokens_ne (r : Record) : recordTokens r ≠ [] := by
  cases r <;> simp [recordTokens]

theorem fieldsOn_renderRecord (r : Record) :
    fieldsOn SP (renderRecord r) = some (recordTokens r) :=
  fieldsOn_joinOn (sep := SP) (recordTokens r) (recordTokens_ok r).1 (recordTokens_ok r).2
    (recordTokens_ne r)

/-- Parse the fields after the leading `d` of a deletion. -/
def parseDel (fs : List Str) : Option Record :=
  match takeUntilZero fs with
  | none => none
  | some (idFields, after) =>
      if after = [] then
        if idFields = [] then none
        else
          match parseAll parsePos idFields with
          | some (first :: more) => some (Record.del first more)
          | _ => none
      else none

/-- Parse the fields after the leading id of an addition. -/
def parseAdd (idF : Str) (fs : List Str) : Option Record :=
  match parsePos idF with
  | none => none
  | some id =>
      match takeUntilZero fs with
      | none => none
      | some (litFields, afterLits) =>
          match takeUntilZero afterLits with
          | none => none
          | some (hintFields, afterHints) =>
              if afterHints = [] then
                match parseAll parseLit litFields, parseAll parsePos hintFields with
                | some lits, some hints => some (Record.add id lits hints)
                | _, _ => none
              else none

/-- Parse the fields after the leading annotation id of an annotated deletion
    `<ann> d <id>+ 0`.  The `d` must be the next field; the id list is parsed by
    `parseDel` (which refuses an empty list). -/
def parseAnnDel (annF : Str) (fs : List Str) : Option Record :=
  match fs with
  | d :: rest =>
      if d = ['d'] then
        match parsePos annF, parseDel rest with
        | some ann, some (Record.del first more) => some (Record.annDel ann first more)
        | _, _ => none
      else none
  | [] => none

/-- Dispatch on the fields after the leading id `f0`: an annotated deletion if
    the next field is `d`, otherwise an addition. -/
def parseAfterId (f0 : Str) : List Str → Option Record
  | f1 :: rest => if f1 = ['d'] then parseAnnDel f0 (f1 :: rest) else parseAdd f0 (f1 :: rest)
  | [] => parseAdd f0 []

def parseRecord (s : Str) : Option Record :=
  match fieldsOn SP s with
  | none => none
  | some fs =>
      match fs with
      | [] => none
      | f0 :: fret => if f0 = ['d'] then parseDel fret else parseAfterId f0 fret

/-- P2 for deletions. -/
theorem parseDel_render (first : Pos) (rest : List Pos) :
    parseDel (((first :: rest).map renderPos) ++ ['0'] :: []) =
      some (Record.del first rest) := by
  unfold parseDel
  rw [takeUntilZero_render ((first :: rest).map renderPos) [] (by
        intro f hf
        obtain ⟨p, -, rfl⟩ := List.mem_map.mp hf
        exact renderPos_ne_zero p)]
  change (if ([] : List Str) = [] then
            (if ((first :: rest).map renderPos) = [] then none
             else match parseAll parsePos ((first :: rest).map renderPos) with
                  | some (first' :: more) => some (Record.del first' more)
                  | _ => none)
          else none) = some (Record.del first rest)
  rw [if_pos rfl, if_neg (by simp : ((first :: rest).map renderPos) ≠ []),
      parseAll_render parsePos renderPos parsePos_renderPos (first :: rest)]

/-- P2 for additions. -/
theorem parseAdd_render (id : Pos) (lits : List Lit) (hints : List Pos) :
    parseAdd (renderPos id)
      ((lits.map renderLit) ++ ['0'] :: ((hints.map renderPos) ++ ['0'] :: [])) =
      some (Record.add id lits hints) := by
  unfold parseAdd
  rw [parsePos_renderPos]
  change (match takeUntilZero
            ((lits.map renderLit) ++ ['0'] :: ((hints.map renderPos) ++ ['0'] :: [])) with
          | none => none
          | some (litFields, afterLits) =>
              match takeUntilZero afterLits with
              | none => none
              | some (hintFields, afterHints) =>
                  if afterHints = [] then
                    match parseAll parseLit litFields, parseAll parsePos hintFields with
                    | some lits', some hints' => some (Record.add id lits' hints')
                    | _, _ => none
                  else none) = some (Record.add id lits hints)
  rw [takeUntilZero_render (lits.map renderLit) ((hints.map renderPos) ++ ['0'] :: []) (by
        intro f hf
        obtain ⟨l, -, rfl⟩ := List.mem_map.mp hf
        exact renderLit_ne_zero l)]
  change (match takeUntilZero ((hints.map renderPos) ++ ['0'] :: []) with
          | none => none
          | some (hintFields, afterHints) =>
              if afterHints = [] then
                match parseAll parseLit (lits.map renderLit), parseAll parsePos hintFields with
                | some lits', some hints' => some (Record.add id lits' hints')
                | _, _ => none
              else none) = some (Record.add id lits hints)
  rw [takeUntilZero_render (hints.map renderPos) [] (by
        intro f hf
        obtain ⟨p, -, rfl⟩ := List.mem_map.mp hf
        exact renderPos_ne_zero p)]
  change (if ([] : List Str) = [] then
            (match parseAll parseLit (lits.map renderLit),
                   parseAll parsePos (hints.map renderPos) with
             | some lits', some hints' => some (Record.add id lits' hints')
             | _, _ => none)
          else none) = some (Record.add id lits hints)
  rw [if_pos rfl, parseAll_render parseLit renderLit parseLit_renderLit lits,
      parseAll_render parsePos renderPos parsePos_renderPos hints]

/-- `renderLit` never equals the deletion marker `d`. -/
theorem renderLit_ne_d (l : Lit) : renderLit l ≠ ['d'] := by
  cases l with
  | mk neg mag =>
      cases neg with
      | false => simpa [renderLit] using renderPos_ne_d mag
      | true => simp [renderLit]

/-- P2 for annotated deletions. -/
theorem parseAnnDel_render (ann first : Pos) (rest : List Pos) :
    parseAnnDel (renderPos ann) (['d'] :: (((first :: rest).map renderPos) ++ [['0']])) =
      some (Record.annDel ann first rest) := by
  simp only [parseAnnDel]
  rw [if_pos trivial]
  simp only [parsePos_renderPos, parseDel_render]

/-- P2 for additions through `parseAfterId`. -/
theorem parseAfterId_render_add (id : Pos) (lits : List Lit) (hints : List Pos) :
    parseAfterId (renderPos id)
      ((lits.map renderLit) ++ ['0'] :: ((hints.map renderPos) ++ ['0'] :: [])) =
      some (Record.add id lits hints) := by
  cases lits with
  | nil =>
      simp only [List.map_nil, List.nil_append, parseAfterId]
      rw [if_neg (by decide : (['0'] : Str) ≠ ['d'])]
      exact parseAdd_render id [] hints
  | cons l ls =>
      simp only [List.map_cons, List.cons_append, parseAfterId]
      rw [if_neg (renderLit_ne_d l)]
      exact parseAdd_render id (l :: ls) hints

/-- P2 for annotated deletions through `parseAfterId`. -/
theorem parseAfterId_render_annDel (ann first : Pos) (rest : List Pos) :
    parseAfterId (renderPos ann) (['d'] :: (((first :: rest).map renderPos) ++ [['0']])) =
      some (Record.annDel ann first rest) := by
  simp only [parseAfterId]
  rw [if_pos trivial]
  exact parseAnnDel_render ann first rest

/-- P2 for records. -/
theorem parseRecord_render (r : Record) : parseRecord (renderRecord r) = some r := by
  cases r with
  | add id lits hints =>
      unfold parseRecord
      rw [fieldsOn_renderRecord]
      change (match recordTokens (Record.add id lits hints) with
              | [] => none
              | f0 :: fret => if f0 = ['d'] then parseDel fret else parseAfterId f0 fret)
             = some (Record.add id lits hints)
      change (if renderPos id = ['d'] then
                parseDel ((lits.map renderLit) ++ ['0'] ::
                  ((hints.map renderPos) ++ ['0'] :: []))
              else
                parseAfterId (renderPos id) ((lits.map renderLit) ++ ['0'] ::
                  ((hints.map renderPos) ++ ['0'] :: [])))
             = some (Record.add id lits hints)
      rw [if_neg (renderPos_ne_d id)]
      exact parseAfterId_render_add id lits hints
  | del first rest =>
      unfold parseRecord
      rw [fieldsOn_renderRecord]
      change (match recordTokens (Record.del first rest) with
              | [] => none
              | f0 :: fret => if f0 = ['d'] then parseDel fret else parseAfterId f0 fret)
             = some (Record.del first rest)
      change (if (['d'] : Str) = ['d'] then
                parseDel (((first :: rest).map renderPos) ++ ['0'] :: [])
              else
                parseAfterId (['d'] : Str) (((first :: rest).map renderPos) ++ ['0'] :: []))
             = some (Record.del first rest)
      rw [if_pos rfl]
      exact parseDel_render first rest
  | annDel ann first rest =>
      unfold parseRecord
      rw [fieldsOn_renderRecord]
      change (match recordTokens (Record.annDel ann first rest) with
              | [] => none
              | f0 :: fret => if f0 = ['d'] then parseDel fret else parseAfterId f0 fret)
             = some (Record.annDel ann first rest)
      change (if renderPos ann = ['d'] then
                parseDel (['d'] :: (((first :: rest).map renderPos) ++ ['0'] :: []))
              else
                parseAfterId (renderPos ann)
                  (['d'] :: (((first :: rest).map renderPos) ++ ['0'] :: [])))
             = some (Record.annDel ann first rest)
      rw [if_neg (renderPos_ne_d ann)]
      exact parseAfterId_render_annDel ann first rest

theorem parseRecord_det {s : Str} {r r' : Record}
    (h : parseRecord s = some r) (h' : parseRecord s = some r') : r = r' :=
  Option.some.inj (h.symm.trans h')

theorem renderRecord_inj {r r' : Record} (h : renderRecord r = renderRecord r') :
    r = r' := by
  have h1 := parseRecord_render r
  rw [h, parseRecord_render r'] at h1
  exact Option.some.inj h1.symm

/-- P1 for deletions. -/
theorem parseDel_sound {fs : List Str} {r : Record}
    (h : parseDel fs = some r) : joinOn SP (['d'] :: fs) = renderRecord r := by
  unfold parseDel at h
  cases hz : takeUntilZero fs with
  | none =>
      rw [hz] at h
      simp at h
  | some p =>
      rw [hz] at h
      obtain ⟨idFields, after⟩ := p
      change (if after = [] then
                (if idFields = [] then none
                 else match parseAll parsePos idFields with
                      | some (first :: more) => some (Record.del first more)
                      | _ => none)
              else none) = some r at h
      by_cases hafter : after = []
      · rw [if_pos hafter] at h
        by_cases hid : idFields = []
        · rw [if_pos hid] at h
          simp at h
        · rw [if_neg hid] at h
          cases hp : parseAll parsePos idFields with
          | none =>
              rw [hp] at h
              simp at h
          | some ids =>
              rw [hp] at h
              cases ids with
              | nil =>
                  simp at h
              | cons first more =>
                  rw [Option.some.injEq] at h
                  subst r
                  obtain ⟨hfs, -⟩ := takeUntilZero_sound hz
                  have hmap :=
                    parseAll_sound parsePos renderPos (fun s a hs => (parsePos_sound hs).symm) idFields
                      (first :: more) hp
                  rw [hfs, hafter, hmap]
                  simp [renderRecord, recordTokens]
      · rw [if_neg hafter] at h
        simp at h

/-- P1 for additions. -/
theorem parseAdd_sound {idF : Str} {fs : List Str} {r : Record}
    (h : parseAdd idF fs = some r) : joinOn SP (idF :: fs) = renderRecord r := by
  unfold parseAdd at h
  cases hp : parsePos idF with
  | none =>
      rw [hp] at h
      simp at h
  | some id =>
      rw [hp] at h
      change (match takeUntilZero fs with
              | none => none
              | some (litFields, afterLits) =>
                  match takeUntilZero afterLits with
                  | none => none
                  | some (hintFields, afterHints) =>
                      if afterHints = [] then
                        match parseAll parseLit litFields, parseAll parsePos hintFields with
                        | some lits, some hints => some (Record.add id lits hints)
                        | _, _ => none
                      else none) = some r at h
      cases hz1 : takeUntilZero fs with
      | none =>
          rw [hz1] at h
          simp at h
      | some p1 =>
          rw [hz1] at h
          obtain ⟨litFields, afterLits⟩ := p1
          change (match takeUntilZero afterLits with
                  | none => none
                  | some (hintFields, afterHints) =>
                      if afterHints = [] then
                        match parseAll parseLit litFields, parseAll parsePos hintFields with
                        | some lits, some hints => some (Record.add id lits hints)
                        | _, _ => none
                      else none) = some r at h
          cases hz2 : takeUntilZero afterLits with
          | none =>
              rw [hz2] at h
              simp at h
          | some p2 =>
              rw [hz2] at h
              obtain ⟨hintFields, afterHints⟩ := p2
              change (if afterHints = [] then
                        (match parseAll parseLit litFields, parseAll parsePos hintFields with
                         | some lits, some hints => some (Record.add id lits hints)
                         | _, _ => none)
                      else none) = some r at h
              by_cases ha : afterHints = []
              · rw [if_pos ha] at h
                cases hl : parseAll parseLit litFields with
                | none =>
                    rw [hl] at h
                    simp at h
                | some lits =>
                    rw [hl] at h
                    cases hh : parseAll parsePos hintFields with
                    | none =>
                        rw [hh] at h
                        simp at h
                    | some hints =>
                        rw [hh] at h
                        rw [Option.some.injEq] at h
                        subst r
                        obtain ⟨hfs1, -⟩ := takeUntilZero_sound hz1
                        obtain ⟨hafs, -⟩ := takeUntilZero_sound hz2
                        have hid : idF = renderPos id := (parsePos_sound hp).symm
                        have hlits :=
                          parseAll_sound parseLit renderLit (fun s a hs => (parseLit_sound hs).symm) litFields lits hl
                        have hhints :=
                          parseAll_sound parsePos renderPos (fun s a hs => (parsePos_sound hs).symm) hintFields hints hh
                        rw [hid, hfs1, hafs, ha, hlits, hhints]
                        simp [renderRecord, recordTokens]
              · rw [if_neg ha] at h
                simp at h

/-- An annotated deletion renders as its annotation, a space, then the plain
    deletion. -/
theorem renderRecord_annDel (ann first : Pos) (rest : List Pos) :
    renderRecord (.annDel ann first rest) =
      renderPos ann ++ [SP] ++ renderRecord (.del first rest) := by
  unfold renderRecord
  simp only [recordTokens]
  rw [joinOn_cons_cons]
  rw [List.append_assoc]
  rfl

/-- P1 for annotated deletions. -/
theorem parseAnnDel_sound {annF : Str} {fs : List Str} {r : Record}
    (h : parseAnnDel annF fs = some r) :
    joinOn SP (annF :: fs) = renderRecord r := by
  cases fs with
  | nil => simp [parseAnnDel] at h
  | cons d rest =>
      simp only [parseAnnDel] at h
      split at h
      · rename_i hd
        cases hp : parsePos annF with
        | none => rw [hp] at h; simp at h
        | some ann =>
            cases hq : parseDel rest with
            | none => rw [hp, hq] at h; simp at h
            | some r' =>
                rw [hp, hq] at h
                cases r' with
                | add a l hi => simp at h
                | annDel a f m => simp at h
                | del first more =>
                    rw [Option.some.injEq] at h
                    subst h
                    have ha : annF = renderPos ann := (parsePos_sound hp).symm
                    have hq' : joinOn SP (['d'] :: rest) = renderRecord (Record.del first more) :=
                      parseDel_sound hq
                    rw [hd, ha, renderRecord_annDel, ← hq', joinOn_cons_cons]
                    rw [List.append_assoc]
                    rfl
      · simp at h

/-- P1 for the annotation/id dispatch. -/
theorem parseAfterId_sound {f0 : Str} {fret : List Str} {r : Record}
    (h : parseAfterId f0 fret = some r) : joinOn SP (f0 :: fret) = renderRecord r := by
  cases fret with
  | nil =>
      simp only [parseAfterId] at h
      exact parseAdd_sound h
  | cons f1 rest =>
      simp only [parseAfterId] at h
      by_cases hd : f1 = ['d']
      · rw [if_pos hd] at h
        exact parseAnnDel_sound h
      · rw [if_neg hd] at h
        exact parseAdd_sound h

theorem parseRecord_sound {s : Str} {r : Record}
    (h : parseRecord s = some r) : renderRecord r = s := by
  unfold parseRecord at h
  cases hf : fieldsOn SP s with
  | none =>
      rw [hf] at h
      simp at h
  | some fs =>
      rw [hf] at h
      have hj := joinOn_fieldsOn hf
      cases fs with
      | nil =>
          simp at h
      | cons f0 fret =>
          change (if f0 = ['d'] then parseDel fret else parseAfterId f0 fret) = some r at h
          by_cases hd : f0 = ['d']
          · rw [if_pos hd] at h
            have hs := parseDel_sound h
            rw [← hj, hd]
            exact hs.symm
          · rw [if_neg hd] at h
            have hs := parseAfterId_sound h
            rw [← hj]
            exact hs.symm

theorem parseRecord_total (s : Str) :
    parseRecord s = none ↔ ¬ ∃ r, renderRecord r = s := by
  constructor
  · intro h ⟨r, hr⟩
    rw [← hr, parseRecord_render] at h
    exact absurd h (by simp)
  · intro h
    cases hp : parseRecord s with
    | none => rfl
    | some r => exact absurd ⟨r, parseRecord_sound hp⟩ h

/-! ## 6. LRAT files: a non-empty `record+` ending in one `NL` -/

def TokNoNL (ts : List Str) : Prop := ∀ t ∈ ts, ∀ c ∈ t, c ≠ NL

theorem isDigitC_ne_NL {c : Char} (h : isDigitC c = true) : c ≠ NL := by
  have ht := isDigitC_toNat h
  have hn : NL.toNat = 10 := by decide
  intro hc
  rw [hc] at ht
  omega

theorem renderPos_noNL (p : Pos) : ∀ c ∈ renderPos p, c ≠ NL := by
  intro c hc
  apply isDigitC_ne_NL
  apply (List.all_eq_true.mp (allDigits_renderNat p.val)) c
  change c ∈ renderNat p.val
  exact hc

theorem renderLit_noNL (l : Lit) : ∀ c ∈ renderLit l, c ≠ NL := by
  cases l with
  | mk neg mag =>
      cases neg with
      | false => simpa [renderLit] using renderPos_noNL mag
      | true =>
          intro c hc
          have h' : c ∈ ('-' :: renderPos mag) := by simpa [renderLit] using hc
          rw [List.mem_cons] at h'
          rcases h' with rfl | hmem
          · exact by decide
          · exact renderPos_noNL mag c hmem


 theorem tokNoNL_singleton {t : Str} (h : ∀ c ∈ t, c ≠ NL) : TokNoNL [t] := by
  intro x hx c hc
  rw [List.mem_singleton] at hx
  subst x
  exact h c hc

theorem tokNoNL_append {ts us : List Str} (h1 : TokNoNL ts) (h2 : TokNoNL us) :
    TokNoNL (ts ++ us) := by
  intro t ht c hc
  rw [List.mem_append] at ht
  rcases ht with ht | ht
  · exact h1 t ht c hc
  · exact h2 t ht c hc

theorem tokNoNL_map_renderPos (ps : List Pos) : TokNoNL (ps.map renderPos) := by
  intro t ht c hc
  obtain ⟨p, -, rfl⟩ := List.mem_map.mp ht
  exact renderPos_noNL p c hc

theorem tokNoNL_map_renderLit (ls : List Lit) : TokNoNL (ls.map renderLit) := by
  intro t ht c hc
  obtain ⟨l, -, rfl⟩ := List.mem_map.mp ht
  exact renderLit_noNL l c hc

theorem tokNoNL_zero : TokNoNL [['0']] := by
  intro t ht c hc
  rw [List.mem_singleton] at ht
  subst t
  rw [List.mem_singleton] at hc
  subst c
  exact by decide

theorem tokNoNL_d : TokNoNL [['d']] := by
  intro t ht c hc
  rw [List.mem_singleton] at ht
  subst t
  rw [List.mem_singleton] at hc
  subst c
  exact by decide

theorem recordTokens_noNL (r : Record) : TokNoNL (recordTokens r) := by
  cases r with
  | add id lits hints =>
      rw [recordTokens]
      exact tokNoNL_append (tokNoNL_singleton (renderPos_noNL id))
        (tokNoNL_append (tokNoNL_map_renderLit lits)
          (tokNoNL_append tokNoNL_zero
            (tokNoNL_append (tokNoNL_map_renderPos hints) tokNoNL_zero)))
  | del first rest =>
      rw [recordTokens]
      exact tokNoNL_append tokNoNL_d
        (tokNoNL_append (tokNoNL_map_renderPos (first :: rest)) tokNoNL_zero)
  | annDel ann first rest =>
      rw [recordTokens]
      exact tokNoNL_append (tokNoNL_singleton (renderPos_noNL ann))
        (tokNoNL_append tokNoNL_d
          (tokNoNL_append (tokNoNL_map_renderPos (first :: rest)) tokNoNL_zero))

theorem joinOn_noNL (sep : Char) (hsep : sep ≠ NL) :
    ∀ (ts : List Str), TokNoNL ts → ∀ c ∈ joinOn sep ts, c ≠ NL
  | [], _ => by
      intro c hc
      simp [joinOn] at hc
  | [t], ht => by
      intro c hc
      rw [joinOn_single] at hc
      exact ht t (by simp) c hc
  | t :: u :: us, ht => by
      intro c hc
      rw [joinOn_cons_cons, List.mem_append] at hc
      rcases hc with hc | hc
      · exact ht t (by simp) c hc
      · rw [List.mem_cons] at hc
        rcases hc with rfl | hc
        · exact hsep
        · exact joinOn_noNL sep hsep (u :: us)
            (by intro x hx; exact ht x (by simp [hx])) c hc

theorem renderRecord_noNL (r : Record) : ∀ c ∈ renderRecord r, c ≠ NL := by
  unfold renderRecord
  exact joinOn_noNL SP (by decide) (recordTokens r) (recordTokens_noNL r)

theorem renderRecord_ne_nil (r : Record) : renderRecord r ≠ [] := by
  unfold renderRecord
  exact joinOn_ne_nil (recordTokens_ok r).1 (recordTokens_ne r)

theorem fieldsOn_joinOn_NL (records : List Record) (hne : records ≠ []) :
    fieldsOn NL (joinOn NL (records.map renderRecord)) = some (records.map renderRecord) := by
  apply fieldsOn_joinOn (sep := NL)
  · intro t ht
    obtain ⟨r, -, rfl⟩ := List.mem_map.mp ht
    exact renderRecord_ne_nil r
  · intro t ht c hc
    obtain ⟨r, -, rfl⟩ := List.mem_map.mp ht
    exact renderRecord_noNL r c hc
  · intro h
    exact hne (List.map_eq_nil_iff.mp h)

structure File where
  records : List Record
  hne : records ≠ []

def renderFile (f : File) : Str :=
  joinOn NL (f.records.map renderRecord) ++ [NL]

def parseFile (s : Str) : Option File :=
  match s.reverse with
  | [] => none
  | c :: bodyRev =>
      if c = NL then
        match fieldsOn NL bodyRev.reverse with
        | none => none
        | some lines =>
            match parseAll parseRecord lines with
            | none => none
            | some rs =>
                match rs with
                | [] => none
                | r :: rest => some (⟨r :: rest, by simp⟩ : File)
      else none

/-- P2 for files. -/
theorem parseFile_renderFile (f : File) : parseFile (renderFile f) = some f := by
  cases f with
  | mk records hne =>
      cases records with
      | nil => exact absurd rfl hne
      | cons r rest =>
          unfold renderFile parseFile
          have hrev : (joinOn NL ((r :: rest).map renderRecord) ++ [NL]).reverse
              = NL :: (joinOn NL ((r :: rest).map renderRecord)).reverse := by
            rw [List.reverse_append, List.reverse_singleton]
            rfl
          rw [hrev]
          change (if NL = NL then
                    (match fieldsOn NL
                        ((joinOn NL ((r :: rest).map renderRecord)).reverse.reverse) with
                     | none => none
                     | some lines =>
                         match parseAll parseRecord lines with
                         | none => none
                         | some rs =>
                             match rs with
                             | [] => none
                             | r' :: rest' => some (⟨r' :: rest', by simp⟩ : File))
                  else none) = some (⟨r :: rest, hne⟩ : File)
          rw [if_pos rfl, List.reverse_reverse,
              fieldsOn_joinOn_NL (r :: rest) (by simp)]
          change (match parseAll parseRecord ((r :: rest).map renderRecord) with
                  | none => none
                  | some rs =>
                      match rs with
                      | [] => none
                      | r' :: rest' => some (⟨r' :: rest', by simp⟩ : File))
                 = some (⟨r :: rest, hne⟩ : File)
          rw [parseAll_render parseRecord renderRecord parseRecord_render (r :: rest)]

/-- P1 for files. -/
theorem parseFile_sound {s : Str} {f : File} (h : parseFile s = some f) :
    renderFile f = s := by
  unfold parseFile at h
  cases hr : s.reverse with
  | nil =>
      rw [hr] at h
      simp at h
  | cons c bodyRev =>
      rw [hr] at h
      change (if c = NL then
                (match fieldsOn NL bodyRev.reverse with
                 | none => none
                 | some lines =>
                     match parseAll parseRecord lines with
                     | none => none
                     | some rs =>
                         match rs with
                         | [] => none
                         | r :: rest => some (⟨r :: rest, by simp⟩ : File))
              else none) = some f at h
      by_cases hc : c = NL
      · rw [if_pos hc] at h
        cases hfl : fieldsOn NL bodyRev.reverse with
        | none =>
            rw [hfl] at h
            simp at h
        | some lines =>
            rw [hfl] at h
            change (match parseAll parseRecord lines with
                    | none => none
                    | some rs =>
                        match rs with
                        | [] => none
                        | r :: rest => some (⟨r :: rest, by simp⟩ : File)) = some f at h
            cases hpa : parseAll parseRecord lines with
            | none =>
                rw [hpa] at h
                simp at h
            | some rs =>
                rw [hpa] at h
                cases rs with
                | nil =>
                    change (none : Option File) = some f at h
                    simp at h
                | cons r rest =>
                    change (some (⟨r :: rest, by simp⟩ : File)) = some f at h
                    rw [Option.some.injEq] at h
                    subst f
                    have hj := joinOn_fieldsOn hfl
                    have hlines := parseAll_sound parseRecord renderRecord
                      (fun s a hs => (parseRecord_sound hs).symm) lines (r :: rest) hpa
                    rw [hlines] at hj
                    have hs : s = (c :: bodyRev).reverse := by
                      rw [← hr, List.reverse_reverse]
                    rw [renderFile, hs, List.reverse_cons, hc, hj]
      · rw [if_neg hc] at h
        simp at h

theorem parseFile_det {s : Str} {f f' : File}
    (h : parseFile s = some f) (h' : parseFile s = some f') : f = f' :=
  Option.some.inj (h.symm.trans h')

/-- P3 for files. -/
theorem renderFile_inj {f f' : File} (h : renderFile f = renderFile f') : f = f' := by
  have h1 := parseFile_renderFile f
  rw [h, parseFile_renderFile f'] at h1
  exact Option.some.inj h1.symm

/-- P4 for files, derived from P1, P2 and determinism. -/
theorem parseFile_total (s : Str) :
    parseFile s = none ↔ ¬ ∃ f, renderFile f = s := by
  constructor
  · intro h ⟨f, hf⟩
    rw [← hf, parseFile_renderFile] at h
    exact absurd h (by simp)
  · intro h
    cases hp : parseFile s with
    | none => rfl
    | some f => exact absurd ⟨f, parseFile_sound hp⟩ h

/-! ## 7. Grammatical rejection lemmas -/

/-- A string ending in the separator cannot be a field list. -/
theorem fieldsGo_append_sep_none (sep : Char) :
    ∀ (s tok : Str), fieldsGo sep (s ++ [sep]) tok = none := by
  intro s
  induction s with
  | nil =>
      intro tok
      rw [List.nil_append, fieldsGo.eq_2, if_pos rfl]
      by_cases htok : tok = []
      · rw [if_pos htok]
      · rw [if_neg htok, fieldsGo.eq_1]
        simp
  | cons c rest ih =>
      intro tok
      rw [List.cons_append, fieldsGo.eq_2]
      by_cases hc : c = sep
      · rw [if_pos hc]
        by_cases htok : tok = []
        · rw [if_pos htok]
        · rw [if_neg htok]
          simp [ih []]
      · rw [if_neg hc]
        exact ih (tok ++ [c])

/-- Two adjacent separators cannot be a field list. -/
theorem fieldsGo_double_sep_none (sep : Char) :
    ∀ (a b tok : Str), fieldsGo sep (a ++ sep :: sep :: b) tok = none := by
  intro a
  induction a with
  | nil =>
      intro b tok
      rw [List.nil_append, fieldsGo.eq_2, if_pos rfl]
      by_cases htok : tok = []
      · rw [if_pos htok]
      · rw [if_neg htok]
        have hz : fieldsGo sep (sep :: b) [] = none := by
          rw [fieldsGo.eq_2, if_pos rfl]
          simp
        simp [hz]
  | cons c rest ih =>
      intro b tok
      rw [List.cons_append, fieldsGo.eq_2]
      by_cases hc : c = sep
      · rw [if_pos hc]
        by_cases htok : tok = []
        · rw [if_pos htok]
        · rw [if_neg htok]
          simp [ih b []]
      · rw [if_neg hc]
        exact ih b (tok ++ [c])

theorem fieldsOn_cons_sep_none (sep : Char) (s : Str) :
    fieldsOn sep (sep :: s) = none := by
  unfold fieldsOn
  rw [fieldsGo.eq_2]
  simp

theorem fieldsOn_append_sep_none (sep : Char) (s : Str) :
    fieldsOn sep (s ++ [sep]) = none := by
  unfold fieldsOn
  split
  · rename_i h
    cases s with
    | nil => simp at h
    | cons c cs => simp at h
  · exact fieldsGo_append_sep_none sep s []

theorem fieldsOn_double_sep_none (sep : Char) (a b : Str) :
    fieldsOn sep (a ++ sep :: sep :: b) = none := by
  unfold fieldsOn
  split
  · rename_i h
    cases a <;> simp at h
  · exact fieldsGo_double_sep_none sep a b []

/-- A record line starting with `SP` is refused (leading separator). -/
theorem parseRecord_leading_SP (rest : Str) : parseRecord (SP :: rest) = none := by
  unfold parseRecord
  rw [fieldsOn_cons_sep_none]

/-- A record line ending with `SP` is refused (trailing separator). -/
theorem parseRecord_trailing_SP (s : Str) : parseRecord (s ++ [SP]) = none := by
  unfold parseRecord
  rw [fieldsOn_append_sep_none]

/-- A record line with two adjacent `SP` is refused (doubled separator). -/
theorem parseRecord_double_SP (a b : Str) :
    parseRecord (a ++ SP :: SP :: b) = none := by
  unfold parseRecord
  rw [fieldsOn_double_sep_none]

theorem parseFile_empty : parseFile [] = none := by
  unfold parseFile
  rfl

/-- A file whose last character is not `NL` is refused (missing final `NL`). -/
theorem parseFile_missing_NL (s : Str) (c : Char) (hc : c ≠ NL) :
    parseFile (s ++ [c]) = none := by
  unfold parseFile
  rw [show (s ++ [c]).reverse = c :: s.reverse from by
        rw [List.reverse_append, List.reverse_singleton]
        rfl]
  change (if c = NL then
            (match fieldsOn NL s.reverse.reverse with
             | none => none
             | some lines =>
                 match parseAll parseRecord lines with
                 | none => none
                 | some rs =>
                     match rs with
                     | [] => none
                     | r :: rest => some (⟨r :: rest, by simp⟩ : File))
          else none) = none
  rw [if_neg hc]

/-- An empty first line is refused. -/
theorem parseFile_body_leading_NL (body : Str) :
    parseFile ((NL :: body) ++ [NL]) = none := by
  unfold parseFile
  rw [show ((NL :: body) ++ [NL]).reverse = NL :: (NL :: body).reverse from by
        rw [List.reverse_append, List.reverse_singleton]
        rfl]
  change (if NL = NL then
            (match fieldsOn NL ((NL :: body).reverse).reverse with
             | none => none
             | some lines =>
                 match parseAll parseRecord lines with
                 | none => none
                 | some rs =>
                     match rs with
                     | [] => none
                     | r :: rest => some (⟨r :: rest, by simp⟩ : File))
          else none) = none
  rw [if_pos rfl, List.reverse_reverse, fieldsOn_cons_sep_none]

/-- An empty line (two adjacent `NL` inside the body) is refused. -/
theorem parseFile_body_double_NL (a b : Str) :
    parseFile ((a ++ NL :: NL :: b) ++ [NL]) = none := by
  unfold parseFile
  rw [show ((a ++ NL :: NL :: b) ++ [NL]).reverse
        = NL :: (a ++ NL :: NL :: b).reverse from by
        rw [List.reverse_append, List.reverse_singleton]
        rfl]
  change (if NL = NL then
            (match fieldsOn NL ((a ++ NL :: NL :: b).reverse).reverse with
             | none => none
             | some lines =>
                 match parseAll parseRecord lines with
                 | none => none
                 | some rs =>
                     match rs with
                     | [] => none
                     | r :: rest => some (⟨r :: rest, by simp⟩ : File))
          else none) = none
  rw [if_pos rfl, List.reverse_reverse, fieldsOn_double_sep_none]

/-- A positive integer may not be zero. -/
theorem parsePos_rejects_zero : parsePos ['0'] = none := by
  unfold parsePos
  have hz : renderNat 0 = ['0'] := by
    rw [renderNat_lt (by decide)]
    rfl
  have h0 : parseDec ['0'] = some 0 := by
    rw [← hz]
    exact parseDec_renderNat 0
  rw [h0]
  change (if h : 0 < 0 then some (⟨0, h⟩ : Pos) else none) = none
  rw [dif_neg (by omega)]

theorem parsePos_rejects_leading_zero (c : Char) (rest : Str) :
    parsePos ('0' :: c :: rest) = none := by
  unfold parsePos
  rw [parseDec_rejects_leading_zero]

/-- Extra tokens after the deletion terminator are refused. -/
theorem parseDel_rejects_extra (idsFs extra : List Str)
    (hz : ∀ f ∈ idsFs, f ≠ ['0']) (he : extra ≠ []) :
    parseDel (idsFs ++ ['0'] :: extra) = none := by
  unfold parseDel
  rw [takeUntilZero_render idsFs extra hz]
  change (if extra = [] then
            (if idsFs = [] then none
             else match parseAll parsePos idsFs with
                  | some (first :: more) => some (Record.del first more)
                  | _ => none)
          else none) = none
  rw [if_neg he]

/-- Extra tokens after the hint terminator are refused. -/
theorem parseAdd_rejects_extra (idF : Str) (litFs hintFs extra : List Str)
    (hz1 : ∀ f ∈ litFs, f ≠ ['0']) (hz2 : ∀ f ∈ hintFs, f ≠ ['0'])
    (he : extra ≠ []) :
    parseAdd idF (litFs ++ ['0'] :: (hintFs ++ ['0'] :: extra)) = none := by
  unfold parseAdd
  cases hp : parsePos idF with
  | none =>
      rfl
  | some id =>
      change (match takeUntilZero (litFs ++ ['0'] :: (hintFs ++ ['0'] :: extra)) with
              | none => none
              | some (litFields, afterLits) =>
                  match takeUntilZero afterLits with
                  | none => none
                  | some (hintFields, afterHints) =>
                      if afterHints = [] then
                        match parseAll parseLit litFields, parseAll parsePos hintFields with
                        | some lits, some hints => some (Record.add id lits hints)
                        | _, _ => none
                      else none) = none
      rw [takeUntilZero_render litFs (hintFs ++ ['0'] :: extra) hz1]
      change (match takeUntilZero (hintFs ++ ['0'] :: extra) with
              | none => none
              | some (hintFields, afterHints) =>
                  if afterHints = [] then
                    match parseAll parseLit litFs, parseAll parsePos hintFields with
                    | some lits, some hints => some (Record.add id lits hints)
                    | _, _ => none
                  else none) = none
      rw [takeUntilZero_render hintFs extra hz2]
      change (if extra = [] then
                (match parseAll parseLit litFs, parseAll parsePos hintFs with
                 | some lits, some hints => some (Record.add id lits hints)
                 | _, _ => none)
              else none) = none
      rw [if_neg he]

/-! ## 8. Production conformance for LRAT record sequences (RV.25)

  This is deliberately **separate** from the foundational RUP proof (`Ale02`):
  it records the *production* discipline of `src/native/lrat.rs` over the record
  grammar — identifier history, the CaDiCaL annotation rule, no reuse of a
  deleted id as an addition, and nothing after the empty-clause addition.  It
  says nothing about clause *content* (literal ranges, hint validity), which is
  the logical checker's job. -/

/-- Conformance state carried left-to-right over a record list. -/
structure CSt where
  /-- The greatest addition id seen so far (additions must strictly exceed it). -/
  maxId : Nat
  /-- The most recently added clause id (`some id`), for the annotation rule. -/
  lastAdded : Option Nat
  /-- Ids that have been deleted (an addition may not reuse one). -/
  deleted : List Nat

/-- `conformFrom st rs` is the production-conformance relation for `rs`,
    starting from state `st`. -/
def conformFrom : CSt → List Record → Prop
  | _, [] => True
  | st, r :: rs =>
      match r with
      | .add id lits hints =>
          st.maxId < id.val ∧ id.val ∉ st.deleted ∧
          (lits = [] → rs = []) ∧
          conformFrom { maxId := id.val, lastAdded := some id.val, deleted := st.deleted } rs
      | .del first rest =>
          (first :: rest).Nodup ∧
          conformFrom { st with deleted := (first :: rest).map Pos.val ++ st.deleted } rs
      | .annDel ann first rest =>
          st.lastAdded = some ann.val ∧
          (first :: rest).Nodup ∧
          conformFrom { st with deleted := (first :: rest).map Pos.val ++ st.deleted } rs

/-- `Conform rs`: `rs` is a production-conforming record sequence (starting from
    an empty history). -/
def Conform (rs : List Record) : Prop :=
  conformFrom { maxId := 0, lastAdded := none, deleted := [] } rs

/-- The executable mirror of `conformFrom`. -/
def conformFromB (st : CSt) : List Record → Bool
  | [] => true
  | r :: rs =>
      match r with
      | .add id lits hints =>
          decide (st.maxId < id.val) && decide (id.val ∉ st.deleted) &&
          decide (lits = [] → rs = []) &&
          conformFromB { maxId := id.val, lastAdded := some id.val, deleted := st.deleted } rs
      | .del first rest =>
          decide (first :: rest).Nodup &&
          conformFromB { st with deleted := (first :: rest).map Pos.val ++ st.deleted } rs
      | .annDel ann first rest =>
          decide (st.lastAdded = some ann.val) &&
          decide (first :: rest).Nodup &&
          conformFromB { st with deleted := (first :: rest).map Pos.val ++ st.deleted } rs

/-- The executable mirror of `Conform`. -/
def conformB (rs : List Record) : Bool :=
  conformFromB { maxId := 0, lastAdded := none, deleted := [] } rs

/-- **Decidability.**  `conformFromB` decides `conformFrom`. -/
theorem conformFromB_iff : ∀ (rs : List Record) (st : CSt),
    conformFromB st rs = true ↔ conformFrom st rs
  | [], st => by simp [conformFromB, conformFrom]
  | r :: rs, st => by
      cases r with
      | add id lits hints =>
          simp only [conformFromB, conformFrom, Bool.and_eq_true, decide_eq_true_eq]
          rw [conformFromB_iff rs _]
          simp only [and_assoc]
      | del first rest =>
          simp only [conformFromB, conformFrom, Bool.and_eq_true, decide_eq_true_eq]
          rw [conformFromB_iff rs _]
      | annDel ann first rest =>
          simp only [conformFromB, conformFrom, Bool.and_eq_true, decide_eq_true_eq]
          rw [conformFromB_iff rs _]
          simp only [and_assoc]

theorem conformB_iff (rs : List Record) : conformB rs = true ↔ Conform rs :=
  conformFromB_iff rs _

/-! ### 8b. Clause-count-relative conformance (RV.38) -/

/-- `ConformFor initial rs`: conformance starting with `maxId := initial`.
    The initial boundary is the number of CNF clauses (`lrat.rs:145` seeds
    `max_id = cnf.clauses().len()`), so the first addition must have `id > initial`. -/
def ConformFor (initial : Nat) (rs : List Record) : Prop :=
  conformFrom { maxId := initial, lastAdded := none, deleted := [] } rs

/-- Executable clause-count-relative conformance. -/
def conformForB (initial : Nat) (rs : List Record) : Bool :=
  conformFromB { maxId := initial, lastAdded := none, deleted := [] } rs

theorem conformForB_iff (initial : Nat) (rs : List Record) :
    conformForB initial rs = true ↔ ConformFor initial rs :=
  conformFromB_iff rs _

/-- The zero-based `Conform`/`conformB` are the special case `initial = 0`. -/
theorem conformForB_zero (rs : List Record) : conformForB 0 rs = conformB rs := rfl

theorem ConformFor_zero (rs : List Record) : ConformFor 0 rs = Conform rs := rfl

/-- The id carried by an addition record (if any). -/
def addId? : Record → Option Nat
  | .add id _ _ => some id.val
  | _ => none

/-- **Every added id is above the initial boundary.**  If conformance starts at
    `maxId := st.maxId`, every addition id in the sequence strictly exceeds
    `st.maxId` (the state only moves forward). -/
theorem conformFrom_add_ids_gt : ∀ (rs : List Record) (st : CSt),
    conformFrom st rs → ∀ r ∈ rs, ∀ id, addId? r = some id → st.maxId < id := by
  intro rs
  induction rs with
  | nil => intro st _ r hr; simp at hr
  | cons r0 rs ih =>
      intro st h r hr id hid
      cases r0 with
      | add id0 lits0 hints0 =>
          obtain ⟨hgt, _, _, hrest⟩ := h
          rcases List.mem_cons.mp hr with rfl | hr'
          · simp only [addId?, Option.some.injEq] at hid
            rw [← hid]; exact hgt
          · have h1 : id0.val < id := ih _ hrest r hr' id hid
            omega
      | del first rest =>
          obtain ⟨_, hrest⟩ := h
          rcases List.mem_cons.mp hr with rfl | hr'
          · simp [addId?] at hid
          · exact ih _ hrest r hr' id hid
      | annDel ann first rest =>
          obtain ⟨_, _, hrest⟩ := h
          rcases List.mem_cons.mp hr with rfl | hr'
          · simp [addId?] at hid
          · exact ih _ hrest r hr' id hid

/-- **`initial_ids_below`.**  For a sequence conforming from the clause count
    `initial`, every added id is `> initial`; hence an id allocated after the CNF
    cannot collide with an initial clause id `1..initial`. -/
theorem initial_ids_below (initial : Nat) (rs : List Record) (h : ConformFor initial rs) :
    ∀ r ∈ rs, ∀ id, addId? r = some id → initial < id := by
  intro r hr id hid
  exact conformFrom_add_ids_gt rs { maxId := initial, lastAdded := none, deleted := [] } h r hr id hid

/-! ## 9. Refusal and negative controls (RV.25) -/

/-- A fixed literal (positive 1) for the controls. -/
def cLit : Lit := ⟨false, ⟨1, by decide⟩⟩

/-! ### Grammar refusals for the annotated deletion -/

/-- `<id> d 0` (empty annotation list) is refused: `parseDel` requires an id. -/
theorem parse_annDel_empty_refused :
    parseRecord ['5', ' ', 'd', ' ', '0'] = none := by decide

/-- A leading-zero annotation id is non-canonical and refused. -/
theorem parse_annDel_leading_zero_refused :
    parseRecord ['0', '5', ' ', 'd', ' ', '1', ' ', '0'] = none := by decide

/-- A trailing space (empty final field) is refused. -/
theorem parse_annDel_trailing_space_refused :
    parseRecord ['5', ' ', 'd', ' ', '1', ' ', '0', ' '] = none := by decide

/-- A leading space (empty first field) is refused. -/
theorem parse_annDel_leading_space_refused :
    parseRecord [' ', '5', ' ', 'd', ' ', '1', ' ', '0'] = none := by decide

/-! ### Conformance negative controls (one per rule) -/

theorem annMismatch_not_conform :
    ¬ Conform [Record.add ⟨5, by decide⟩ [cLit] [],
               Record.annDel ⟨6, by decide⟩ ⟨1, by decide⟩ []] := by
  intro h
  have hb := (conformB_iff _).mpr h
  rw [show conformB [Record.add ⟨5, by decide⟩ [cLit] [],
        Record.annDel ⟨6, by decide⟩ ⟨1, by decide⟩ []] = false by decide] at hb
  exact Bool.noConfusion hb

theorem reuseDeleted_not_conform :
    ¬ Conform [Record.del ⟨3, by decide⟩ [],
               Record.add ⟨3, by decide⟩ [cLit] []] := by
  intro h
  have hb := (conformB_iff _).mpr h
  rw [show conformB [Record.del ⟨3, by decide⟩ [],
        Record.add ⟨3, by decide⟩ [cLit] []] = false by decide] at hb
  exact Bool.noConfusion hb

theorem dupAdditionId_not_conform :
    ¬ Conform [Record.add ⟨5, by decide⟩ [cLit] [],
               Record.add ⟨5, by decide⟩ [cLit] []] := by
  intro h
  have hb := (conformB_iff _).mpr h
  rw [show conformB [Record.add ⟨5, by decide⟩ [cLit] [],
        Record.add ⟨5, by decide⟩ [cLit] []] = false by decide] at hb
  exact Bool.noConfusion hb

theorem afterEmpty_not_conform :
    ¬ Conform [Record.add ⟨5, by decide⟩ [] [],
               Record.add ⟨6, by decide⟩ [cLit] []] := by
  intro h
  have hb := (conformB_iff _).mpr h
  rw [show conformB [Record.add ⟨5, by decide⟩ [] [],
        Record.add ⟨6, by decide⟩ [cLit] []] = false by decide] at hb
  exact Bool.noConfusion hb

theorem dupInAnnList_not_conform :
    ¬ Conform [Record.add ⟨5, by decide⟩ [cLit] [],
               Record.annDel ⟨5, by decide⟩ ⟨7, by decide⟩ [⟨7, by decide⟩]] := by
  intro h
  have hb := (conformB_iff _).mpr h
  rw [show conformB [Record.add ⟨5, by decide⟩ [cLit] [],
        Record.annDel ⟨5, by decide⟩ ⟨7, by decide⟩ [⟨7, by decide⟩]] = false by decide] at hb
  exact Bool.noConfusion hb

/-! ## RV.43 — Scalable (tail-recursive) parsers

  `parseHex`, `renderHex` and `fieldsGo` are the *specification*: they are the
  definitions the grammar theorems are proved about.  Two of them are
  structurally recursive with the recursion result wrapped (`Option.map`,
  `List.cons`), and `fieldsGo` accumulates its current token with
  `tok ++ [c]` (quadratic in a field's length).  On the committed fixtures the
  hex payload is a single 145,644-character field, so the specification
  implementations overflow the interpreter stack / take quadratic time.

  This section gives tail-recursive equivalents and proves them **equal to the
  specification on every input** (`parseHexFast_eq`, `renderHexFast_eq`,
  `fieldsFast_eq`).  The `@[csimp]` theorems at the end of the section then make
  the compiler emit the fast implementations (RV.46 — the proof is a
  prerequisite for the optimisation); the logical definitions are unchanged, so
  every existing theorem and every downstream proof still refers to the
  specification. -/

/-- Tail-recursive hex parser (reversed accumulator; two characters at a time). -/
def parseHexGo : Str → List (Fin 256) → Option (List (Fin 256))
  | [], acc => some acc.reverse
  | [_], _ => none
  | c :: d :: rest, acc =>
      match parseByteFix c d with
      | none => none
      | some b => parseHexGo rest (b :: acc)

/-- The scalable hex parser (runtime replacement for `parseHex`). -/
def parseHexFast (s : Str) : Option (List (Fin 256)) := parseHexGo s []

/-- The accumulator invariant for `parseHexGo`. -/
theorem parseHexGo_eq : ∀ (s : Str) (acc : List (Fin 256)),
    parseHexGo s acc = (parseHex s).map (fun bs => acc.reverse ++ bs)
  | [], acc => by simp [parseHexGo, parseHex]
  | [_], _ => by simp [parseHexGo, parseHex]
  | c :: d :: rest, acc => by
      rw [parseHexGo, parseHex]
      cases hb : parseByteFix c d with
      | none => rfl
      | some b =>
          dsimp only
          rw [parseHexGo_eq rest (b :: acc), Option.map_map]
          congr 1
          funext bs
          simp [Function.comp, List.reverse_cons, List.append_assoc]

/-- **RV.43 (hex).**  The tail-recursive parser equals the specification. -/
theorem parseHexFast_eq (s : Str) : parseHexFast s = parseHex s := by
  unfold parseHexFast
  rw [parseHexGo_eq]
  cases parseHex s with
  | none => rfl
  | some bs => simp

/-- Tail-recursive hex renderer (reversed-character accumulator). -/
def renderHexGo : List (Fin 256) → Str → Str
  | [], acc => acc.reverse
  | b :: bs, acc => renderHexGo bs ((renderByte b).reverse ++ acc)

/-- The scalable hex renderer (runtime replacement for `renderHex`). -/
def renderHexFast (bs : List (Fin 256)) : Str := renderHexGo bs []

/-- The accumulator invariant for `renderHexGo`. -/
theorem renderHexGo_eq : ∀ (bs : List (Fin 256)) (acc : Str),
    renderHexGo bs acc = acc.reverse ++ renderHex bs
  | [], acc => by simp [renderHexGo, renderHex]
  | b :: bs, acc => by
      rw [renderHexGo, renderHexGo_eq bs ((renderByte b).reverse ++ acc), renderHex]
      simp [List.reverse_append, List.reverse_reverse, List.append_assoc]

/-- **RV.43 (render).**  The tail-recursive renderer equals the specification. -/
theorem renderHexFast_eq (bs : List (Fin 256)) : renderHexFast bs = renderHex bs := by
  unfold renderHexFast
  rw [renderHexGo_eq]
  rfl

/-- Fully tail-recursive field splitter: `tokRev` accumulates the current token
    reversed and `accRev` accumulates the already-completed fields reversed, so
    **both** recursive calls are in tail position (the earlier version's
    separator branch consumed the recursive result).  Like `fieldsGo` it rejects
    empty fields (leading/trailing/doubled separators). -/
def fieldsGoFastAux (sep : Char) : Str → Str → List Str → Option (List Str)
  | [], tokRev, accRev => if tokRev = [] then none else some ((tokRev.reverse :: accRev).reverse)
  | c :: rest, tokRev, accRev =>
      if c = sep then
        if tokRev = [] then none
        else fieldsGoFastAux sep rest [] (tokRev.reverse :: accRev)
      else fieldsGoFastAux sep rest (c :: tokRev) accRev

/-- The accumulator invariant for `fieldsGoFastAux`: the token is reversed on
    emission and the completed-field accumulator is prepended to the remaining
    fields. -/
theorem fieldsGoFastAux_eq (sep : Char) : ∀ (s tokRev : Str) (accRev : List Str),
    fieldsGoFastAux sep s tokRev accRev
      = (fieldsGo sep s tokRev.reverse).map (fun ts => accRev.reverse ++ ts)
  | [], tokRev, accRev => by
      cases tokRev with
      | nil => rfl
      | cons x xs => simp [fieldsGoFastAux, fieldsGo, List.reverse_cons]
  | c :: rest, tokRev, accRev => by
      rw [fieldsGoFastAux, fieldsGo]
      by_cases hc : c = sep
      · simp only [if_pos hc]
        cases tokRev with
        | nil => rfl
        | cons x xs =>
            rw [if_neg (List.cons_ne_nil x xs)]
            rw [if_neg (by intro h; rw [List.reverse_eq_nil_iff] at h; exact List.cons_ne_nil x xs h)]
            rw [fieldsGoFastAux_eq sep rest [] ((x :: xs).reverse :: accRev)]
            cases hfs : fieldsGo sep rest [] <;> simp_all [List.reverse_cons, List.append_assoc]
      · simp only [if_neg hc]
        rw [fieldsGoFastAux_eq sep rest (c :: tokRev) accRev, List.reverse_cons]

/-- The two-accumulator splitter specialised to an empty completed-field
    accumulator (unchanged name and statement). -/
def fieldsGoFast (sep : Char) (s tokRev : Str) : Option (List Str) :=
  fieldsGoFastAux sep s tokRev []

/-- The scalable field splitter (runtime replacement for `fieldsOn`). -/
def fieldsFast (sep : Char) (s : Str) : Option (List Str) :=
  match s with
  | [] => none
  | _ => fieldsGoFast sep s []

/-- The accumulator invariant for `fieldsGoFast` (identical statement to before;
    now a corollary of `fieldsGoFastAux_eq` with an empty field accumulator). -/
theorem fieldsGoFast_eq (sep : Char) (s tokRev : Str) :
    fieldsGoFast sep s tokRev = fieldsGo sep s tokRev.reverse := by
  unfold fieldsGoFast
  rw [fieldsGoFastAux_eq]
  cases fieldsGo sep s tokRev.reverse <;> simp

/-- **RV.43 (fields).**  The tail-recursive splitter equals the specification. -/
theorem fieldsFast_eq (sep : Char) (s : Str) : fieldsFast sep s = fieldsOn sep s := by
  unfold fieldsFast fieldsOn
  cases s with
  | nil => rfl
  | cons c cs =>
      rw [fieldsGoFast_eq sep (c :: cs) ([] : Str)]
      rfl

/-! ### Runtime substitution via `@[csimp]` (RV.46)

  `@[csimp]` requires an **equality theorem** `f = fast` before the compiler
  substitutes `fast` for `f`, so the optimisation is a consequence of the proof
  rather than an unchecked annotation.  This replaces the former
  `implemented_by` attributes (which needed no theorem).  The logical
  definitions are unchanged, so every existing theorem and downstream proof
  still refers to the specification; only generated code calls the fast
  versions.  No axiom, no `unsafe`, no `native_decide` is introduced. -/

@[csimp] theorem parseHex_compiler_eq : @parseHex = @parseHexFast := by
  funext s; exact (parseHexFast_eq s).symm

@[csimp] theorem renderHex_compiler_eq : @renderHex = @renderHexFast := by
  funext bs; exact (renderHexFast_eq bs).symm

@[csimp] theorem fieldsOn_compiler_eq : @fieldsOn = @fieldsFast := by
  funext sep s; exact (fieldsFast_eq sep s).symm

#check @parseHex_compiler_eq
#check @renderHex_compiler_eq
#check @fieldsOn_compiler_eq

#check @parseHexFast_eq
#check @renderHexFast_eq
#check @fieldsFast_eq

end G2

/-! ## Self-checks (RV.25): grammar extension and conformance -/

#check @G2.parseAnnDel_render
#check @G2.parseAnnDel_sound
#check @G2.parseRecord_render
#check @G2.parseRecord_sound
#check @G2.parseRecord_total
#check @G2.conformFromB_iff
#check @G2.conformB_iff
#check @G2.annMismatch_not_conform
#check @G2.reuseDeleted_not_conform
#check @G2.dupAdditionId_not_conform
#check @G2.afterEmpty_not_conform
#check @G2.dupInAnnList_not_conform
#check @G2.parse_annDel_empty_refused
#check @G2.parse_annDel_leading_zero_refused
#check @G2.parse_annDel_trailing_space_refused
#check @G2.parse_annDel_leading_space_refused

#print axioms G2.parseRecord_total
#print axioms G2.conformB_iff
#print axioms G2.annMismatch_not_conform
#print axioms G2.reuseDeleted_not_conform
#print axioms G2.dupAdditionId_not_conform
#print axioms G2.afterEmpty_not_conform
#print axioms G2.dupInAnnList_not_conform
