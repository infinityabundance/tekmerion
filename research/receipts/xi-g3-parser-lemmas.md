# XI.G.3 / G2 — (P1)–(P4) for the LRAT reader fragment

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch / HEAD at start: `staging` / `d9c593d` (no commits, no branch changes)
- File proved: `verification/tnps/G2.lean`
- Toolchains: pinned `leanprover--lean4---v4.29.1` (silent, exit 0) and default
  Lean 4.36.0 (exit 0, deprecation warnings only). `G1.lean` → `G1.olean` →
  `Tnps.lean` still exits 0 on the pinned toolchain.
- Representation: `Str := List Char` (ASCII); `SP = ' '`, `NL = '\n'`.

## 1. Fragment boundary

**All three items of the XI.G.3 brief are proved, completely:**

1. `dec_decimal` — P1–P4, determinism, and the required rejections (leading
   zeros, `+`, `-`, empty, non-digits). Values in `Nat`, no wraparound.
2. `dec_hex` — P1–P4, determinism, and rejection of uppercase, odd length and
   non-hex. Value type `List (Fin 256)` (payload bytes); `""` is the empty
   payload.
3. The LRAT record/file layer — the single-`SP` token discipline, positive
   canonical integers, literals, the addition record `id lits 0 hints 0`, the
   deletion record `d ids 0`, and the non-empty `record+` file rule ending in
   one `NL`. P1–P4 plus determinism for records and for files.

Every theorem stated is fully proved: there is no `sorry`, `admit`, `axiom`,
`unsafe` or `native_decide` in any proof.

**Deliberately out of scope** (semantic, not grammatical; see §6): clause-id
freshness/ordering, deletion of present ids, literal range against `n_vars`,
repeated/tautological literals, RUP/hint validity, the "no records after the
empty clause" rule, and the CaDiCaL annotated-deletion form
`<id> d <ids> 0`.

## 2. Fragment table: Rust construct → model → status

| Rust construct (`src/native/lrat.rs`) | Model in `G2.lean` | Status |
|---|---|---|
| `token` (single `SP`, empty field refused) | `fieldsGo`/`fieldsOn`/`joinOn` | P1/P2, determinism, fields separator-free |
| `canonical_digits`, `parse_u64` | `canonicalDec`, `parseDec`, `renderNat`, `Pos` | P1–P4, determinism, leading-zero/zero refusals |
| `parse_i64` literal part (`-?` nonzero) | `Lit`, `parseLit`, `renderLit` | P1/P2, determinism |
| `parse_hints` non-negative | `Pos` hints | typed (negatives and `0` unrepresentable) |
| addition `id lits 0 hints 0` | `Record.add`, `parseAdd`, `recordTokens` | P1–P4, determinism |
| deletion `d ids 0` | `Record.del`, `parseDel`, `recordTokens` | P1–P4, determinism |
| line loop: final `NL`, split on `NL`, empty line refused | `File`, `parseFile`, `renderFile` | P1–P4, determinism; empty line / missing `NL` refusals |
| `dec_hex` (certificate blobs) | `parseHex`, `renderHex` | P1–P4, determinism, rejections |
| semantic checks (RUP, ids, ranges, ordering) | — | NOT PROVED (declared out of scope) |

## 3. Theorem signatures (verbatim)

### 3.1 `dec_decimal`

```lean
def renderNat (n : Nat) : Str

def parseDec (s : Str) : Option Nat :=
  if canonicalDec s then some (digitsVal s) else none

theorem renderNat_canonical (n : Nat) : canonicalDec (renderNat n) = true
theorem digitsVal_renderNat (n : Nat) : digitsVal (renderNat n) = n
theorem renderNat_digitsVal {s : Str} (hc : canonicalDec s = true) :
    renderNat (digitsVal s) = s

theorem parseDec_renderNat (n : Nat) : parseDec (renderNat n) = some n
theorem parseDec_sound {s : Str} {n : Nat} (h : parseDec s = some n) :
    renderNat n = s
theorem parseDec_det {s : Str} {n n' : Nat}
    (h : parseDec s = some n) (h' : parseDec s = some n') : n = n'
theorem renderNat_inj {n m : Nat} (h : renderNat n = renderNat m) : n = m
theorem parseDec_total (s : Str) :
    parseDec s = none ↔ ¬ ∃ n, renderNat n = s
```

Rejections:
```lean
theorem parseDec_rejects_empty : parseDec ([] : Str) = none
theorem parseDec_rejects_leading_zero (c : Char) (rest : Str) :
    parseDec ('0' :: c :: rest) = none
theorem parseDec_rejects_plus (rest : Str) : parseDec ('+' :: rest) = none
theorem parseDec_rejects_minus (rest : Str) : parseDec ('-' :: rest) = none
theorem parseDec_rejects_nondigit (rest : Str) : parseDec ('a' :: rest) = none
```

### 3.2 `dec_hex`

```lean
def isHexLower (c : Char) : Bool
def hexChar : Nat → Char
def hexVal (c : Char) : Nat
def parseByteFix (c d : Char) : Option (Fin 256)
def renderByte (b : Fin 256) : Str
def renderHex : List (Fin 256) → Str
def parseHex : Str → Option (List (Fin 256))

theorem parseHex_renderHex : ∀ bs : List (Fin 256), parseHex (renderHex bs) = some bs
theorem parseHex_sound : ∀ (s : Str) (bs : List (Fin 256)),
    parseHex s = some bs → renderHex bs = s
theorem parseHex_det {s : Str} {bs bs' : List (Fin 256)}
    (h : parseHex s = some bs) (h' : parseHex s = some bs') : bs = bs'
theorem renderHex_inj {bs bs' : List (Fin 256)} (h : renderHex bs = renderHex bs') :
    bs = bs'
theorem parseHex_total (s : Str) :
    parseHex s = none ↔ ¬ ∃ bs, renderHex bs = s

theorem parseHex_rejects_odd (c : Char) : parseHex [c] = none
theorem parseHex_rejects_uppercase (rest : Str) :
    parseHex ('A' :: 'A' :: rest) = none
theorem parseHex_rejects_nondigit (rest : Str) :
    parseHex ('g' :: '0' :: rest) = none
```

### 3.3 Token layer

```lean
def joinOn : Char → List Str → Str
def fieldsGo (sep : Char) : Str → Str → Option (List Str)
def fieldsOn (sep : Char) (s : Str) : Option (List Str)

theorem joinOn_fieldsOn {sep : Char} {s : Str} {ts : List Str}
    (h : fieldsOn sep s = some ts) : joinOn sep ts = s
theorem fieldsOn_joinOn {sep : Char} (ts : List Str)
    (hne : ∀ t ∈ ts, t ≠ []) (hno : ∀ t ∈ ts, ∀ c ∈ t, c ≠ sep) (h : ts ≠ []) :
    fieldsOn sep (joinOn sep ts) = some ts
theorem fieldsOn_det {sep : Char} {s : Str} {ts ts' : List Str}
    (h : fieldsOn sep s = some ts) (h' : fieldsOn sep s = some ts') : ts = ts'
theorem fieldsOn_noSep {sep : Char} {s : Str} {ts : List Str}
    (h : fieldsOn sep s = some ts) : ∀ t ∈ ts, ∀ c ∈ t, c ≠ sep
```

### 3.4 Positive integers and literals

```lean
structure Pos where
  val : Nat
  pos : 0 < val

def renderPos (p : Pos) : Str := renderNat p.val
def parsePos (s : Str) : Option Pos

theorem parsePos_renderPos (p : Pos) : parsePos (renderPos p) = some p
theorem parsePos_sound {s : Str} {p : Pos} (h : parsePos s = some p) :
    renderPos p = s
theorem parsePos_det {s : Str} {p p' : Pos}
    (h : parsePos s = some p) (h' : parsePos s = some p') : p = p'

structure Lit where
  neg : Bool
  mag : Pos

def renderLit (l : Lit) : Str
def parseLit (s : Str) : Option Lit

theorem parseLit_renderLit (l : Lit) : parseLit (renderLit l) = some l
theorem parseLit_sound {s : Str} {l : Lit} (h : parseLit s = some l) :
    renderLit l = s
theorem parseLit_det {s : Str} {l l' : Lit}
    (h : parseLit s = some l) (h' : parseLit s = some l') : l = l'

def parseAll {α : Type} (p : Str → Option α) : List Str → Option (List α)
theorem parseAll_render {α : Type} (p : Str → Option α) (f : α → Str)
    (h : ∀ a, p (f a) = some a) :
    ∀ xs : List α, parseAll p (xs.map f) = some xs
theorem parseAll_sound {α : Type} (p : Str → Option α) (f : α → Str)
    (h : ∀ s a, p s = some a → s = f a) :
    ∀ (fs : List Str) (as : List α), parseAll p fs = some as → fs = as.map f
theorem parseAll_det {α : Type} {p : Str → Option α} {fs : List Str} {as as' : List α}
    (h : parseAll p fs = some as) (h' : parseAll p fs = some as') : as = as'

def takeUntilZero : List Str → Option (List Str × List Str)
theorem takeUntilZero_render :
    ∀ (fs rest : List Str), (∀ f ∈ fs, f ≠ ['0']) →
    takeUntilZero (fs ++ ['0'] :: rest) = some (fs, rest)
theorem takeUntilZero_sound {fs : List Str} {ts rest : List Str}
    (h : takeUntilZero fs = some (ts, rest)) :
    fs = ts ++ ['0'] :: rest ∧ (∀ f ∈ ts, f ≠ ['0'])
```

### 3.5 Records

```lean
inductive Record where
  | add (id : Pos) (lits : List Lit) (hints : List Pos)
  | del (first : Pos) (rest : List Pos)

def recordTokens : Record → List Str
def renderRecord (r : Record) : Str := joinOn SP (recordTokens r)
def parseDel (fs : List Str) : Option Record
def parseAdd (idF : Str) (fs : List Str) : Option Record
def parseRecord (s : Str) : Option Record

theorem parseRecord_render (r : Record) : parseRecord (renderRecord r) = some r
theorem parseRecord_sound {s : Str} {r : Record}
    (h : parseRecord s = some r) : renderRecord r = s
theorem parseRecord_det {s : Str} {r r' : Record}
    (h : parseRecord s = some r) (h' : parseRecord s = some r') : r = r'
theorem renderRecord_inj {r r' : Record} (h : renderRecord r = renderRecord r') :
    r = r'
theorem parseRecord_total (s : Str) :
    parseRecord s = none ↔ ¬ ∃ r, renderRecord r = s
```

### 3.6 Files

```lean
structure File where
  records : List Record
  hne : records ≠ []

def renderFile (f : File) : Str :=
  joinOn NL (f.records.map renderRecord) ++ [NL]
def parseFile (s : Str) : Option File

theorem parseFile_renderFile (f : File) : parseFile (renderFile f) = some f
theorem parseFile_sound {s : Str} {f : File} (h : parseFile s = some f) :
    renderFile f = s
theorem parseFile_det {s : Str} {f f' : File}
    (h : parseFile s = some f) (h' : parseFile s = some f') : f = f'
theorem renderFile_inj {f f' : File} (h : renderFile f = renderFile f') : f = f'
theorem parseFile_total (s : Str) :
    parseFile s = none ↔ ¬ ∃ f, renderFile f = s
```

### 3.7 Grammatical refusals

```lean
theorem parseRecord_leading_SP (rest : Str) : parseRecord (SP :: rest) = none
theorem parseRecord_trailing_SP (s : Str) : parseRecord (s ++ [SP]) = none
theorem parseRecord_double_SP (a b : Str) :
    parseRecord (a ++ SP :: SP :: b) = none

theorem parseFile_empty : parseFile [] = none
theorem parseFile_missing_NL (s : Str) (c : Char) (hc : c ≠ NL) :
    parseFile (s ++ [c]) = none
theorem parseFile_body_leading_NL (body : Str) :
    parseFile ((NL :: body) ++ [NL]) = none
theorem parseFile_body_double_NL (a b : Str) :
    parseFile ((a ++ NL :: NL :: b) ++ [NL]) = none

theorem parsePos_rejects_zero : parsePos ['0'] = none
theorem parsePos_rejects_leading_zero (c : Char) (rest : Str) :
    parsePos ('0' :: c :: rest) = none

theorem parseDel_rejects_extra (idsFs extra : List Str)
    (hz : ∀ f ∈ idsFs, f ≠ ['0']) (he : extra ≠ []) :
    parseDel (idsFs ++ ['0'] :: extra) = none
theorem parseAdd_rejects_extra (idF : Str) (litFs hintFs extra : List Str)
    (hz1 : ∀ f ∈ litFs, f ≠ ['0']) (hz2 : ∀ f ∈ hintFs, f ≠ ['0'])
    (he : extra ≠ []) :
    parseAdd idF (litFs ++ ['0'] :: (hintFs ++ ['0'] :: extra)) = none
```

## 4. Proof mechanism

- **P2** is by structural induction over the rendered value. For records,
  `fieldsOn_renderRecord` reduces completeness to `fieldsOn_joinOn`; the token
  list is proved non-empty and separator-free (`recordTokens_ok`). The field
  list is split by `takeUntilZero_render`, and each value list is decoded by
  `parseAll_render` from `parsePos_renderPos` / `parseLit_renderLit`.
- **P1** uses the token reconstruction `joinOn_fieldsOn`, the split
  reconstruction `takeUntilZero_sound`, and the value round trips
  (`parseAll_sound` with `parsePos_sound` / `parseLit_sound`), assembling
  `renderRecord r = s`.
- Files: `parseFile` reverses the input; if the last character is `NL`, it
  strips it and splits the body at `NL` with `fieldsOn`. P2 uses
  `fieldsOn_joinOn` and `parseAll_render`; P1 uses `joinOn_fieldsOn`,
  `parseAll_sound` and the reverse lemmas (`List.reverse_cons`,
  `List.reverse_reverse`).
- **P3** follows from P1/P2 in every layer (parse the common rendering twice and
  inject `some`). It is stated literally as `..._inj`, not assumed.
- **P4** is derived from P1 + P2 + determinism; the determinism lemmas are
  stated separately (`parseDec_det`, `parseHex_det`, `fieldsOn_det`,
  `parsePos_det`, `parseLit_det`, `parseAll_det`, `parseRecord_det`,
  `parseFile_det`).
- **Character injectivity.** Lean 4.29.1 lacks `Char.toNat_inj`, so the file
  proves `char_eq_of_toNat_eq` from `Char.ext` and `UInt32.toNat_inj`.
- No Mathlib, no `lake`, no `import`, no network; Lean 4 core only.

## 5. Verbatim verification

### 5.1 Pinned toolchain — `lean --version`

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

### 5.2 Pinned toolchain — `lean G2.lean`

```
```

(No output; exit status 0.)

### 5.3 Default toolchain — `lean --version`

```
Lean (version 4.36.0, x86_64-unknown-linux-gnu, commit 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9, Release)
```

### 5.4 Default toolchain — `lean G2.lean`

Exit status 0. The output is deprecation warnings only (`if_pos`/`if_neg`,
`dif_pos`/`dif_neg`, `if_true`/`if_false` renamed in 4.36). There are no errors
and no warnings about proof content. Full verbatim output:

```
G2.lean:526:6: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:667:27: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:670:27: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:682:8: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:685:10: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:687:10: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:689:8: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:694:6: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:696:27: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:696:38: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:698:27: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:698:38: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:706:8: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:711:8: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:711:8: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:712:29: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:714:8: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:714:8: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:715:29: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:910:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:912:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:919:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:921:14: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:923:14: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:933:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:945:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:947:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:955:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:957:14: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:959:14: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:975:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1003:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1007:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1013:10: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1037:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1040:14: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1053:10: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1127:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1129:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1139:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1141:14: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1143:14: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1156:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1192:6: warning: `dif_pos` has been deprecated: Use `dite_eq_left` instead

Hint: Replace the deprecated name:
  d̵i̵f̵_̵p̵o̵s̵d̲i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1205:12: warning: `dif_pos` has been deprecated: Use `dite_eq_left` instead

Hint: Replace the deprecated name:
  d̵i̵f̵_̵p̵o̵s̵d̲i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1210:12: warning: `dif_neg` has been deprecated: Use `dite_eq_right` instead

Hint: Replace the deprecated name:
  d̵i̵f̵_̵n̵e̵g̵d̲i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1351:45: warning: `if_false` has been deprecated: Use `ite_false` instead

Hint: Replace the deprecated name:
  i̵f̵_̵f̵a̵l̵s̵e̵i̲t̲e̲_̲f̲a̲l̲s̲e̲
G2.lean:1361:18: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1364:21: warning: `if_true` has been deprecated: Use `ite_true` instead

Hint: Replace the deprecated name:
  i̵f̵_̵t̵r̵u̵e̵i̲t̲e̲_̲t̲r̲u̲e̲
G2.lean:1384:14: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1403:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1413:23: warning: `if_true` has been deprecated: Use `ite_true` instead

Hint: Replace the deprecated name:
  i̵f̵_̵t̵r̵u̵e̵i̲t̲e̲_̲t̲r̲u̲e̲
G2.lean:1416:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1426:43: warning: `if_false` has been deprecated: Use `ite_false` instead

Hint: Replace the deprecated name:
  i̵f̵_̵f̵a̵l̵s̵e̵i̲t̲e̲_̲f̲a̲l̲s̲e̲
G2.lean:1519:48: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1532:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1542:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1723:6: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1723:18: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1767:6: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1787:10: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1801:10: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1832:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1834:14: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1836:14: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1855:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1907:20: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1931:20: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:1951:16: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:1955:16: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2144:14: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2177:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2211:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2245:42: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2247:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2248:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2254:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2256:14: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2257:14: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2259:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2269:42: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2271:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2272:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2274:29: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2281:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2283:14: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2284:14: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2286:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2351:6: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2371:6: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2392:6: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead

Hint: Replace the deprecated name:
  i̵f̵_̵p̵o̵s̵i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
G2.lean:2405:6: warning: `dif_neg` has been deprecated: Use `dite_eq_right` instead

Hint: Replace the deprecated name:
  d̵i̵f̵_̵n̵e̵g̵d̲i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2424:6: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
G2.lean:2462:10: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead

Hint: Replace the deprecated name:
  i̵f̵_̵n̵e̵g̵i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
```

### 5.5 `sorry` scan

Command:

```
grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' G2.lean
```

Output (the two matches are the file-header comment listing the forbidden
tactics; **no match is in a proof**):

```
70:  Lean 4 core only: no `import`, no Mathlib, no `lake`, no `sorry`, no `admit`,
71:  no `axiom`, no `unsafe`, no `native_decide`.
```

### 5.6 Existing files not broken

`lean -o G1.olean G1.lean` (pinned 4.29.1): exit status 0. Tail:

```
'G1.encW_sound' depends on axioms: [propext, Quot.sound]
'G1.encW_complete' depends on axioms: [propext, Quot.sound]
'G1.encB_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encB_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blast_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
```

`LEAN_PATH=. lean Tnps.lean` (pinned 4.29.1): exit status 0. Tail:

```
'rup_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.accepted_models' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.refutation_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.blast_sound_derived' depends on axioms: [propext, Classical.choice, Quot.sound]
@Cert.theorem1 : ∀ {ss : List Cert.Step} {root : Cert.Step}, Cert.Checked (ss ++ [root]) → Valid root.conclusion
@Cert.checked_sound : ∀ {ss : List Cert.Step},
  Cert.Checked ss → ∀ (s : Cert.Step), s ∈ ss → HasType s.conclusion Ty.bool ∧ Valid s.conclusion
```

The `#print axioms` output lists only Lean core axioms (`propext`,
`Classical.choice`, `Quot.sound`). The generated `G1.olean` was deleted; no
`.olean`/`.ilean` is left in the tree.

## 6. What this does NOT establish

**(a) No refinement to the Rust decoder.** `G2.lean` is the abstract
parse/render relation of §1.7 over `List Char`. It is not a model of
`src/native/lrat.rs`: `token`, `parse_ids`, `parse_literals`, `parse_hints`,
`parse_u64`, `parse_i64` and the line loop in `check` are not transcribed, and
no theorem of the form "Rust accepts iff `G2.parse` accepts" is stated. That
refinement is G3. In particular the Rust tokeniser/parsers return a remainder
and can accept some non-canonical spacing that the canonical `fieldsOn` here
refuses; and `parse_ids` would accept `d 0` (empty id list) whereas §1.4's
grammar and our `Record.del first rest` require at least one id. The model is
the canonical language, not the Rust accept set.

**(b) Grammar coverage vs omitted semantic checks.** Covered: single-`SP`
fields, positive canonical integers, `-?` nonzero literals, non-negative
hints, `id lits 0 hints 0`, `d ids 0`, the non-empty `record+` file rule, the
final `NL`, and the grammatical refusals in §3.7. **Omitted:** clause-id
freshness and strict ordering, deletion of present/undeleted ids, literal range
against `n_vars`, rejection of repeated/tautological literals, RUP/hint
validity, the "no records after the empty clause" rule, and the CaDiCaL
annotated-deletion form `<id> d <ids> 0`. The empty clause itself is
representable (`Record.add id [] []`), but no global rule constrains what may
follow it.

**(c) P4 and determinism.** Both are stated as theorems (see §3). P4 is proved
from P1+P2+determinism in each layer; the determinism lemmas are separate.

**(d) Assumptions and bounds.** No upper bound is modelled: widths (`1..=64`),
ids/hints (`< 2^32`) and DIMACS literals (`≤ n_vars`) are not enforced. The
only constraints on ids/hints/literal magnitudes are the `Pos` positivity that
matches the Rust refusals of `0` and `-0`. The only logical assumptions are
Lean's core axioms; `#print axioms` above shows only `propext`,
`Classical.choice` and `Quot.sound`.

**(e) Byte-level identity.** The representation is Unicode `Char`, not raw
`UInt8`; only ASCII is ever produced or accepted. A byte-for-byte
correspondence with the Rust `&str` decoder is not proved.

**(f) Records after the empty clause / file-global properties** are not
modelled, as noted in (b).

## 7. Final `git status --short`

```
?? research/receipts/xi-g3-parser-lemmas.md
?? verification/tnps/G2.lean
```

---

## 8. ALE.03 continuation: Term and DIMACS grammars (`G2More.lean`)

**Status of the earlier claims.** Sections 1–7 above are unchanged and still
refer to `verification/tnps/G2.lean` (the LRAT fragment). The earlier note that
"widths `1..=64` … are not enforced" applied to that LRAT grammar only; the new
file below *does* model the width bound for terms.

**New file.** `verification/tnps/G2More.lean` — `import G2`, no new
dependencies, core Lean only. `G2.lean` is not modified.

### 8.1 Term grammar (§1.1–§1.2), models `Term::render` / `Term::parse`

```
term ::= "true" | "false" | "(" "not" SP term ")"
       | "(" tag SP width SP term SP term ")"     (tag = eq | add | sub)
       | "(" "var" SP width SP name ")"
       | "(" "const" SP width SP literal ")"
width ::= "bv" decimal
name  ::= name-start name-char*
```

Rendering matches `src/native/logic.rs`: one SP between tokens, no space
before `)`, `bvN` width token, `const` value in canonical decimal. Parsing is
the Rust discipline: a canonical-separator parser (`parseLoose`) followed by the
`render() == input` check (`parseTerm`).

**Typed target.** `TyTerm = { t : RawTerm // WellTyped t = true }`.
`WellTyped` models, as a typed-target restriction:

* widths in `1..=64` (the `check_width` bound) — **modelled**;
* `const bvW v` with `v < 2^W` (for `W = 64`, `v < 2^64`, i.e. any `u64`);
* a grammar-valid name;
* both operands of `eq`/`add`/`sub` are `BitVec` of exactly the annotated
  width (§1.2 item 5).

**Proved (§1.7 P1–P4).** Verbatim `#check`:

```
@parseTerm_sound : ∀ {s : G2.Str} {a : TyTerm}, parseTerm s = some a → renderTerm a = s
parseTerm_render : ∀ (a : TyTerm), parseTerm (renderTerm a) = some a
@renderTerm_inj : ∀ {a a' : TyTerm}, renderTerm a = renderTerm a' → a = a'
parseTerm_total : ∀ (s : G2.Str), parseTerm s = none ↔ ¬∃ a, renderTerm a = s
@parseTerm_det : ∀ {s : G2.Str} {a a' : TyTerm}, parseTerm s = some a → parseTerm s = some a' → a = a'
```

**Term refusal lemmas proved.**

```
@parseTerm_unbalanced : ∀ {s : G2.Str}, balance s ≠ 0 → parseTerm s = none
@parseTerm_render_append_none : ∀ {t : RawTerm} {u : G2.Str}, RawGood t → u ≠ [] → parseTerm (renderRaw t ++ u) = none
parseTerm_var_width_zero : ∀ (name : G2.Str), isName name = true → parseTerm (renderRaw (RawTerm.var 0 name)) = none
parseTerm_var_width_too_large : ∀ (name : G2.Str),
  isName name = true → parseTerm (renderRaw (RawTerm.var 65 name)) = none
parseTerm_const_out_of_range : ∀ (w v : Nat),
  1 ≤ w → w ≤ 64 → 2 ^ w ≤ v → parseTerm (renderRaw (RawTerm.const w v)) = none
```

* unbalanced parentheses — `parseTerm_unbalanced` (via a `balance` function and
  `renderRaw_balanced_good`);
* trailing tokens / trailing whitespace / extra separators —
  `parseTerm_render_append_none` (any non-empty suffix of a rendering is
  refused);
* leading space — `parseTerm_leading_SP`;
* width outside `1..=64` — `parseTerm_var_width_zero`,
  `parseTerm_var_width_too_large` (the bound is modelled);
* out-of-range `const` — `parseTerm_const_out_of_range`;
* non-canonical integer — `parseDec_rejects_leading_zero`,
  `parseDec_rejects_plus`, `parseDec_rejects_minus`,
  `parseDec_rejects_nondigit` (inherited from `G2.lean`; the width/value tokens
  are `parseDec` tokens).

**Not instantiated as separate concrete theorems** (they are consequences of P1,
but no named lemma is stated): unknown constructor and wrong arity. Any accepted
string equals `renderRaw t` (P1), and `renderRaw` emits only `true`, `false`,
`not`, `eq`, `add`, `sub`, `var`, `const` with the fixed arities, so all other
tags/arities are outside the image; P4 then refuses them. This is a modelling
statement, not a separately named rejection theorem.

### 8.2 DIMACS (§1.3), models `Cnf::to_dimacs` / `parse_dimacs`

```
dimacs ::= "p cnf " decimal SP decimal NL clause*
clause ::= "0" NL | lit (SP lit)* SP "0" NL
lit    ::= "-"? nonzero digit*
```

Rendering matches `src/native/bitblast.rs`: `p cnf n m\n`, literals separated by
one SP and followed by ` 0\n`, empty clause as `0\n`, final `NL`. Parsing is the
`parse_dimacs` discipline: a loose parser (`parseCnfLoose`), a well-formedness
check (`WellFormedCnf`: every `|lit| ≤ n`), and the `to_dimacs() == text`
equality check (`parseCnf`).

**Typed target.** `TyCnf = { c : CnfRaw // WellFormedCnf c = true }`, where
`CnfRaw` stores `numVars` and the clause list and `WellFormedCnf` checks the
literal range. The header clause count is checked by `parseCnfLoose`.

**Proved (§1.7 P1–P4).** Verbatim `#check`:

```
@parseCnf_sound : ∀ {s : G2.Str} {a : TyCnf}, parseCnf s = some a → renderCnf a.val = s
parseCnf_render : ∀ (a : TyCnf), parseCnf (renderCnf a.val) = some a
@renderCnf_inj : ∀ {a a' : TyCnf}, renderCnf a.val = renderCnf a'.val → a = a'
parseCnf_total : ∀ (s : G2.Str), parseCnf s = none ↔ ¬∃ a, renderCnf a.val = s
@parseCnf_det : ∀ {s : G2.Str} {a a' : TyCnf}, parseCnf s = some a → parseCnf s = some a' → a = a'
```

**DIMACS refusal lemmas proved.**

```
parseCnf_missing_NL : ∀ (s : G2.Str) (c : Char), c ≠ G2.NL → parseCnf (s ++ [c]) = none
parseCnf_trailing_whitespace : ∀ (s : G2.Str), parseCnf (s ++ [G2.SP]) = none
parseCnf_render_not_wellFormed : ∀ (c : CnfRaw), WellFormedCnf c = false → parseCnf (renderCnf c) = none
parseCnf_lit_out_of_range : ∀ (n k : Nat), n < k → parseCnf (renderCnf ⟨n, [[⟨false, ⟨k+1, ⋯⟩⟩]]⟩) = none
parseCnfLoose_wrongCount : ∀ (n m : Nat) (cs : List (List G2.Lit)), cs.length ≠ m →
    parseCnfLoose (joinOn G2.NL (renderHeaderBody n m :: List.map renderClauseBody cs) ++ [G2.NL]) = none
parseLit_zero : G2.parseLit ['0'] = none
parseLit_leading_zero : ∀ (c : Char) (rest : G2.Str), G2.parseLit ('0' :: c :: rest) = none
parseHeaderLoose_badFirst : parseHeaderLoose (joinOn G2.SP [['q'], ['c','n','f'], ['1'], ['2']]) = none
```

* missing final newline — `parseCnf_missing_NL`;
* trailing whitespace — `parseCnf_trailing_whitespace`;
* `|lit| > n` — `parseCnf_lit_out_of_range` (general form
  `parseCnf_render_not_wellFormed`);
* wrong clause count — `parseCnfLoose_wrongCount`;
* bad header — `parseHeaderLoose_badFirst` (a wrong first header field; other
  malformed headers are refused by `parseHeaderLoose` but are not separately
  instantiated);
* `0` inside a clause — `parseLit_zero`: the clause parser parses every
  pre-terminator field with `parseLit`, and the terminator must be the last
  field `['0']`;
* leading-zero integers — `parseLit_leading_zero`, plus the inherited
  `parseDec_rejects_leading_zero`.

### 8.3 Coverage table

| artefact | P1 | P2 | P3 | P4 | determinism |
|---|---|---|---|---|---|
| Term (§1.1–§1.2) | `parseTerm_sound` | `parseTerm_render` | `renderTerm_inj` | `parseTerm_total` | `parseTerm_det` |
| DIMACS (§1.3) | `parseCnf_sound` | `parseCnf_render` | `renderCnf_inj` | `parseCnf_total` | `parseCnf_det` |
| LRAT file (§1.4) | `G2.parseFile_sound` | `G2.parseFile_renderFile` | `G2.renderFile_inj` | `G2.parseFile_total` | `G2.parseFile_det` |

### 8.4 Verbatim outputs

```
$ ~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean --version
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)

$ lean -o G1.olean G1.lean          → exit=0
$ lean -o G2.olean G2.lean          → exit=0
$ LEAN_PATH=. lean G2More.lean      → exit=0
```

`#print axioms` for every P1–P4 and refusal theorem (only `propext`,
`Classical.choice`, `Quot.sound` or nothing):

```
'G2More.parseTerm_sound' depends on axioms: [propext, Quot.sound]
'G2More.parseTerm_render' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.renderTerm_inj' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseTerm_total' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseTerm_det' depends on axioms: [propext, Quot.sound]
'G2More.parseCnf_sound' depends on axioms: [propext, Quot.sound]
'G2More.parseCnf_render' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.renderCnf_inj' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCnf_total' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCnf_det' depends on axioms: [propext, Quot.sound]
'G2More.parseTerm_unbalanced' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseTerm_render_append_none' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseTerm_var_width_zero' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseTerm_var_width_too_large' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseTerm_const_out_of_range' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCnf_missing_NL' depends on axioms: [propext, Quot.sound]
'G2More.parseCnf_trailing_whitespace' depends on axioms: [propext, Quot.sound]
'G2More.parseCnf_lit_out_of_range' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCnfLoose_wrongCount' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseLit_zero' depends on axioms: [propext, Quot.sound]
'G2More.parseLit_leading_zero' depends on axioms: [propext]
```

`sorry` scan (matches are the header comment only):

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' G2More.lean
32:  PROVED HERE (all completely, no `sorry`):
38:  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
39:  no `unsafe`, no `native_decide`.
```

`git status --short`:

```
?? verification/tnps/G2More.lean
 M research/receipts/xi-g3-parser-lemmas.md
```

### 8.5 What this does NOT establish

1. **No Rust refinement.** Neither `Term::parse` nor `Cnf::parse_dimacs` is
   proved to implement these relations. The correspondence is the abstract
   canonical language of §1.1–§1.3 and §1.7; the Rust link is G3/ALE.09.
   No byte-level identity is proved (the representation is `List Char`, ASCII
   only).
2. **Certificate grammar (§1.5) is not covered.** `G2More.lean` does not model
   `magic`, `theorem`, `step`, `blob`, `end`, or the digest/hex fields. The
   `G2.lean` LRAT file grammar (§1.4) is the only certificate-adjacent grammar
   proved.
3. **Certificate/LRAT semantic checks remain out of scope**, as stated in §7:
   clause-id freshness/ordering, deletion of present ids, RUP/hint validity,
   "no records after the empty clause", annotated deletions.
4. **Not every refusal is individually instantiated.** Unknown constructor and
   wrong arity for terms, and malformed-header variants other than a wrong first
   field, are consequences of the strict `parse → render → compare` design
   (P1/P4) rather than separately named theorems.
5. **Bounds.** Term widths (`1..=64`) and `const` range are modelled in the typed
   target. DIMACS `|lit| ≤ n` is modelled in `WellFormedCnf`; no `u32`/`usize`
   overflow bound is modelled for `n` or `m` (they are `Nat`), and a header
   count is compared as a `Nat`.

---

## 9. ALE.03 completion: certificate grammar (§1.5) in `G2More.lean`

**File.** `verification/tnps/G2More.lean` (`import G2`; `G2.lean` unmodified).
Build: `lean -o G1.olean G1.lean`, `lean -o G2.olean G2.lean`,
`LEAN_PATH=. lean G2More.lean`; all exit 0.

### 9.1 Model

`Bytes = List (Fin 256)`, `Digest = { bs : Bytes // bs.length = 32 }`
(rendered as 64 lowercase hex characters). `digestBytes : Bytes → Digest` is
declared `opaque` with a dummy body: it is used only in the well-formedness
predicate and **no property of it is used anywhere**; the hash relation is
therefore modelled *uninterpreted* (no axioms are added, and it is absent from
every `#print axioms` line).

Records (`RCert`, `RStep`, `RBlob`, `Rule`):

* `Step` is `⟨id, rule, concl⟩` with `rule ∈ {refl, sym p, trans p q, congr p,
  bitblast cnfDigest lratDigest}` and `concl : TyProp` (a well-typed Boolean term,
  i.e. `TyTerm` with `widthOf = none`) — conclusion typing is intrinsic.
* `Blob` is `⟨kind, digest, bytes⟩`; `Certificate` is `⟨theorem, steps, blobs⟩`.

`WellFormedCert` (Bool) enforces §1.5 rules 1–5:

1. `theorem` names an existing step id;
2. step ids strictly ascending (hence unique);
3. blobs sorted by `(kind, digest)` with `cnf < lrat`;
4. blob digests unique, and each declared digest equals
   `digestBytes bytes` (uninterpreted hash);
5. every bitblast-referenced digest has a blob of the matching kind, and every
   blob is referenced by at least one step.

The magic line and `end` placement are enforced by `parseCertLoose`: first line
must equal `magicLine`, the theorem line must start with `theorem `, records run
until exactly one `end` which must be the last line, and the whole input must
equal the canonical rendering (`renderText == input`, rule 8).

### 9.2 Theorem signatures (verbatim `#check`)

```
parseCert : G2.Str → Option TyCert
renderCert : RCert → G2.Str
TyCert : Type
WellFormedCert : RCert → Bool
@parseCert_sound : ∀ {s : G2.Str} {a : TyCert}, parseCert s = some a → renderCert a.val = s
parseCert_render : ∀ (a : TyCert), parseCert (renderCert a.val) = some a
@renderCert_inj : ∀ {a a' : TyCert}, renderCert a.val = renderCert a'.val → a = a'
parseCert_total : ∀ (s : G2.Str), parseCert s = none ↔ ¬∃ a, renderCert a.val = s
@parseCert_det : ∀ {s : G2.Str} {a a' : TyCert}, parseCert s = some a → parseCert s = some a' → a = a'
```

Line/record round-trips (all proved):

```
parseStepBody_render : ∀ (s : RStep), parseStepBody (renderStepBody s) = some s
parseBlobBody_render : ∀ (b : RBlob), parseBlobBody (renderBlobBody b) = some b
parseRecords_render : ∀ (ss : List RStep) (bs : List RBlob),
  parseRecords (List.map renderStepLine ss ++ List.map renderBlobLine bs ++ [endTok]) = some (ss, bs)
```

### 9.3 Refusals proved

```
parseCert_missing_NL : ∀ (s : G2.Str) (c : Char), c ≠ G2.NL → parseCert (s ++ [c]) = none
parseCert_trailing_whitespace : ∀ (s : G2.Str), parseCert (s ++ [G2.SP]) = none
parseCert_render_not_wellFormed : ∀ (c : RCert), WellFormedCert c = false → parseCert (renderCert c) = none
parseCertLoose_wrongMagic : ∀ (m thm : G2.Str) (rest : List G2.Str),
  m ≠ magicLine → (∀ t ∈ m :: thm :: rest, t ≠ []) →
  (∀ t ∈ m :: thm :: rest, ∀ c ∈ t, c ≠ G2.NL) →
  parseCertLoose (G2.joinOn G2.NL (m :: thm :: rest) ++ [G2.NL]) = none
parseCert_not_ascending : parseCert (renderCert { thm := 2, steps := [reflStep 2, reflStep 1], blobs := [] }) = none
parseCert_duplicate_id : parseCert (renderCert { thm := 1, steps := [reflStep 1, reflStep 1], blobs := [] }) = none
parseCert_missing_theorem : parseCert (renderCert { thm := 3, steps := [reflStep 1], blobs := [] }) = none
parseCert_unsorted_blobs : parseCert
    (renderCert { thm := 1, steps := [reflStep 1], blobs := [blobCnf digestOne, blobCnf digestZero] }) = none
@parseDigest_rejects_short : ∀ {s : G2.Str} {bs : Bytes},
  G2.parseHex s = some bs → List.length bs ≠ 32 → parseDigest s = none
parseDigest_rejects_odd : ∀ (c : Char), parseDigest [c] = none
parseDigest_rejects_uppercase : ∀ (rest : G2.Str), parseDigest ('A' :: 'A' :: rest) = none
```

Mapping to the requested refusals: missing final newline and trailing
whitespace are covered generally; wrong magic is general; non-ascending /
duplicate step id / missing theorem / unsorted blobs are the concrete instances
above, all via the general `parseCert_render_not_wellFormed`; malformed hex is
covered at the digest level (odd length, uppercase, wrong length).

**Not instantiated as separate theorems (declared gaps):**

* a *second* `end` / bytes after `end`: rejected by `parseCertLoose` (it
  requires the post-record remainder to be exactly `[endTok]`), but no separate
  named refusal lemma is stated;
* unknown rule and wrong premise count: rejected by `parseStepBody` (the rule
  word selects a fixed number of fields; unknown rules fall through to `none`),
  but not separately instantiated;
* blob kind/digest mismatch: covered by `WellFormedCert`'s reference checks and
  hence by `parseCert_render_not_wellFormed`, but not instantiated with concrete
  data;
* leading-zero / bad numbers at the certificate level: `parseDec` rejects them
  (inherited from `G2.lean`), not separately instantiated for certificates.

### 9.4 Coverage table (all four artefacts)

| artefact | P1 | P2 | P3 | P4 | determinism |
|---|---|---|---|---|---|
| Term (§1.1–§1.2) | `parseTerm_sound` | `parseTerm_render` | `renderTerm_inj` | `parseTerm_total` | `parseTerm_det` |
| DIMACS (§1.3) | `parseCnf_sound` | `parseCnf_render` | `renderCnf_inj` | `parseCnf_total` | `parseCnf_det` |
| LRAT file (§1.4) | `G2.parseFile_sound` | `G2.parseFile_renderFile` | `G2.renderFile_inj` | `G2.parseFile_total` | `G2.parseFile_det` |
| Certificate (§1.5) | `parseCert_sound` | `parseCert_render` | `renderCert_inj` | `parseCert_total` | `parseCert_det` |

### 9.5 Verbatim outputs

```
$ ~/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean --version
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)

$ lean -o G1.olean G1.lean          → exit=0
$ lean -o G2.olean G2.lean          → exit=0
$ LEAN_PATH=. lean G2More.lean      → exit=0
```

`#print axioms` for the certificate P1–P4 and the refusal theorems (only
`propext`, `Classical.choice`, `Quot.sound`; no hash axiom appears):

```
'G2More.parseCert_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_render' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.renderCert_inj' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_total' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_det' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCertLoose_render' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_missing_NL' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_trailing_whitespace' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_render_not_wellFormed' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCertLoose_wrongMagic' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_not_ascending' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_duplicate_id' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_missing_theorem' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseCert_unsorted_blobs' depends on axioms: [propext, Classical.choice, Quot.sound]
'G2More.parseDigest_rejects_short' depends on axioms: [propext, Quot.sound]
'G2More.parseDigest_rejects_odd' depends on axioms: [propext, Quot.sound]
'G2More.parseDigest_rejects_uppercase' depends on axioms: [propext, Quot.sound]
```

(Earlier sections' Term/DIMACS lines are unchanged and still list only core
axioms.)

`sorry` scan (matches are the header comment only):

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' G2More.lean
32:  PROVED HERE (all completely, no `sorry`):
38:  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
39:  no `unsafe`, no `native_decide`.
```

`git status --short`:

```
 M research/receipts/xi-g3-parser-lemmas.md
 M verification/tnps/G2More.lean
```

### 9.6 Remaining boundary

1. **No Rust refinement.** `Certificate::parse`/`render` in
   `src/native/cert.rs` is not proved to implement this relation; that is
   ALE.09. The correspondence is the abstract canonical language of §1.5/§1.7.
2. **Hashing is uninterpreted.** `digestBytes` is an `opaque` placeholder with
   no axioms and no properties used; the check "declared digest equals
   `digest_bytes(payload)`" is recorded structurally only. No SHA-256 property
   is proved.
3. **The §1.5 rule 7 typing** is intrinsic to `TyProp` (well-typed Boolean
   conclusions); the §8 acyclicity/forward-reference graph and the existence of
   premise ids are *not* modelled (only rule arity and the theorem-id existence
   are).
4. **Refusal gaps** as listed in §9.3 (second `end`/bytes after `end`, unknown
   rule, wrong premise count, kind/digest mismatch instance, certificate-level
   bad numbers are enforced by the parser but not instantiated as named
   theorems).
5. **Byte-level identity** with the Rust `&str` decoder is not proved; the
   representation is `List Char` restricted to ASCII.
