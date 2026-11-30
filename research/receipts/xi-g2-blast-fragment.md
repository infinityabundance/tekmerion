# Receipt — XI.G.2 / G1: bit-blaster equivalence (M1 + M2 + M3a + M3b; M4 open)

- **Date:** 2026-11-30
- **Branch:** `staging`.  HEAD is `e39bab7` (the earlier M1+M2+M5 state, committed
  by the orchestrator between delegation turns).  This task did **not** commit,
  branch, push, or touch any file outside the two named below.
- **Artefacts (this task):**
  - `verification/tnps/G1.lean` (1568 lines) — extended with M3a and M3b.
  - `research/receipts/xi-g2-blast-fragment.md` (this file).
- **Toolchain:** Lean core only — no Mathlib, no `lake`, no network, no `sorry`,
  no `admit`, no `axiom`, no `unsafe`, no `native_decide`.
- **Verdict:** **M1, M2, M3a and M3b are fully machine-checked. M4 (the
  term-level `blast : Term → Cnf` composition) is NOT DONE.**  Stopping after
  M3b is the outcome the brief explicitly permits ("If M4 cannot be completed
  cleanly, stop after M3b and declare M4 NOT DONE").

> Toolchain note: `/home/one/.elan/bin/lean` (the binary the brief names) reports
> **4.36.0**.  The pinned `…/leanprover--lean4---v4.29.1/bin/lean` is also
> present.  `G1.lean` compiles with **both**, exit 0, same axiom audit (verified
> below).  One proof step (`bval_testBit_mod`) was written with an explicit
> `show` so that it beta-reduces identically under both versions.

---

## 1. The fragment actually proved

`G1.lean` is a self-contained (no `import`) model of `src/native/bitblast.rs`
for the term grammar of `src/native/logic.rs` / `Tnps.lean` Part 1:

```
Boolean terms:  tru | fls | not | eq n a b
word terms:     var n x | const n v | add n a b | sub n a b
```

* **M1 — gate layer.**  AND, XOR, XNOR (bit equality), ITE/mux, 3-input
  majority as clause sets; `sat_*` is an exact iff (soundness) and `extend_*`
  is the one-variable extension (completeness).
* **M2 — equality.**  `blastEq`: `n` XNOR gates into a binary AND chain,
  asserted true; `blastEq_equiv` is the two-direction correspondence under
  `Agrees`.
* **M3a — ripple-carry addition.**  `addGates` emits, per bit, `u = x⊕y`
  (XOR gate at `av k`), `s = u⊕c` (XOR at `av (k+1)`), `c' = maj(x,y,c)`
  (majority at `av (k+2)`), threading `c'` as the next carry-in; the carry
  auxiliary variables and the discarded carry-out literal are both specified.
  - **soundness:** `addGates_sat` — any satisfying assignment gives, at each
    sum literal, `sumb` of the input bits, and at each carry literal and the
    carry-out `carryb` (with the carry-in supplied as a hypothesis).
  - **completeness:** `addGo_facts` — the computed witness `addGo` satisfies the
    CNF and realises all those values.  The witness uses the freshness/override
    lemma **`sat_congr`** (below) together with `addStep_agree`/`addStep_avk*`.
  - **arithmetic:** `bval` (bit-vector → `Nat`), `ripple_val` (the numeric
    ripple identity), `sumb_testBit`, `bval_sumb`, `bval_testBit` give
    `sumb … false i = ((x+y)%2^n).testBit i` for `i<n`.
  - **word level:** `blastAdd_sound` / `blastAdd_complete`: the sum literals are
    exactly the bits of `(σ x + σ y) % 2^n`.
* **M3b — two's-complement subtraction.**  `blastSub` is **`a + ¬b + 1`**:
  the second operand's literals are negated (`Lit.not`, free, as in Rust) and
  the carry-in is pinned **true**.  `blastSub_sound` / `blastSub_complete` show
  the result bits are the bits of `((σ x % 2^n) + 2^n - (σ y % 2^n)) % 2^n`,
  which is exactly `Tnps.eval`'s `sub` (`(x + 2^n - y) % 2^n`) applied to the
  masked operand values.
* **M5 — naming.**  `encWord n x i = 2·pr n (pr x i)` injective; disjoint from
  `av k = 2k+1`.

### The requested freshness / override lemma

`sat_congr` is the general "setting a variable absent from the CNF does not
change satisfaction" lemma (stated with the `PrimVar` freshness predicate rather
than a per-formula literal scan):

```lean
def PrimVar (k m : Nat) : Prop := m % 2 = 0 ∨ m ≤ 2 * k
def Prim (k : Nat) (l : Lit) : Prop := PrimVar k l.var

theorem sat_congr (F : Cnf) (β α : Assignment) (k : Nat)
    (hF : ∀ C ∈ F, ∀ l ∈ C, PrimVar k l.var) (hag : ∀ m, PrimVar k m → β m = α m) :
    Sat F β ↔ Sat F α
```

It rests on `csat_congr` / `eval_congr` (already had `eval_override`,
`override_ne`).  `bitGates_prim` proves every clause literal of a bit's gates is
`PrimVar (k+3)`, and `addGo_agree` proves the recursive witness agrees with the
step assignment on all such variables, so the earlier gates survive the later
overrides.

---

## 2. Exact theorem statements (verbatim Lean signatures)

Core arithmetic of the ripple:

```lean
def bval (f : Nat → Bool) : Nat → Nat
  | 0 => 0
  | n + 1 => bval f n + b2n (f n) * 2 ^ n

def carryb (xa ya : Nat → Bool) (c0 : Bool) : Nat → Bool
  | 0 => c0
  | i + 1 => majb (xa i) (ya i) (carryb xa ya c0 i)

def sumb (xa ya : Nat → Bool) (c0 : Bool) (i : Nat) : Bool :=
  Bool.xor (Bool.xor (xa i) (ya i)) (carryb xa ya c0 i)

theorem ripple_val (xa ya : Nat → Bool) (c0 : Bool) :
    ∀ n, bval (sumb xa ya c0) n + b2n (carryb xa ya c0 n) * 2 ^ n
      = bval xa n + bval ya n + b2n c0
```

The encoder and its two-direction correspondence (M3a), at the bit level:

```lean
def addGates : Nat → Nat → (Nat → Lit) → (Nat → Lit) → Lit → Cnf
  | 0, _, _, _, _ => []
  | n + 1, k, xa, ya, c =>
      bitGates k xa ya c
        ++ addGates n (k + 3) (fun j => xa (j + 1)) (fun j => ya (j + 1))
            (Lit.pos (av (k + 2)))

theorem addGates_sat (n : Nat) : ∀ (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment),
    Sat (addGates n k xa ya c) α →
    (∀ i, i < n → (addSum k i).eval α
        = sumb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) i)
      ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i))).eval α
        = Bool.xor ((xa i).eval α) ((ya i).eval α))
      ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i + 2))).eval α
        = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) (i + 1))
      ∧ (addCarryOut n k c).eval α
        = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) n

theorem addGo_facts (n : Nat) :
    ∀ (k : Nat) (xa ya : Nat → Lit) (c : Lit) (α : Assignment),
      (∀ j, Prim k (xa j)) → (∀ j, Prim k (ya j)) → Prim k c →
      Sat (addGates n k xa ya c) (addGo n k xa ya c α)
        ∧ (∀ i, i < n → (addSum k i).eval (addGo n k xa ya c α)
          = sumb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) i)
        ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i))).eval (addGo n k xa ya c α)
          = Bool.xor ((xa i).eval α) ((ya i).eval α))
        ∧ (∀ i, i < n → (Lit.pos (av (k + 3 * i + 2))).eval (addGo n k xa ya c α)
          = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) (i + 1))
        ∧ (addCarryOut n k c).eval (addGo n k xa ya c α)
          = carryb (fun j => (xa j).eval α) (fun j => (ya j).eval α) (c.eval α) n
```

Word-level addition (M3a):

```lean
def blastAdd (n k x y : Nat) : Cnf :=
  [[Lit.pos (av k)]] ++ addGates n (k + 1) (varBits n x) (varBits n y) (Lit.neg (av k))

def blastSum (k i : Nat) : Lit := addSum (k + 1) i

theorem blastAdd_sound (n k x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastAdd n k x y) τ) :
    ∀ i, i < n → (blastSum k i).eval τ = ((σ x + σ y) % 2 ^ n).testBit i

theorem blastAdd_complete (n k x y : Nat) (σ : Nat → Nat) :
    ∃ τ, Sat (blastAdd n k x y) τ ∧ Agrees τ σ
      ∧ ∀ i, i < n → (blastSum k i).eval τ = ((σ x + σ y) % 2 ^ n).testBit i
```

Subtraction as `a + ¬b + 1` and its two's-complement statement (M3b):

```lean
def blastSub (n k x y : Nat) : Cnf :=
  [[Lit.neg (av k)]]
    ++ addGates n (k + 1) (varBits n x) (fun j => (varBits n y j).not) (Lit.neg (av k))

theorem blastSub_sound (n k x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastSub n k x y) τ) :
    ∀ i, i < n → (blastSum k i).eval τ
      = (((σ x % 2 ^ n) + 2 ^ n - (σ y % 2 ^ n)) % 2 ^ n).testBit i

theorem blastSub_complete (n k x y : Nat) (σ : Nat → Nat) :
    ∃ τ, Sat (blastSub n k x y) τ ∧ Agrees τ σ
      ∧ ∀ i, i < n → (blastSum k i).eval τ
        = (((σ x % 2 ^ n) + 2 ^ n - (σ y % 2 ^ n)) % 2 ^ n).testBit i
```

The bit-level glue to arithmetic:

```lean
theorem sumb_testBit (n x y i : Nat) (hi : i < n) :
    sumb (fun j => (x % 2 ^ n).testBit j) (fun j => (y % 2 ^ n).testBit j) false i
      = ((x + y) % 2 ^ n).testBit i

theorem sumbSub_testBit (n x y i : Nat) (hi : i < n) :
    sumb (fun j => (x % 2 ^ n).testBit j) (fun j => !((y % 2 ^ n).testBit j)) true i
      = (((x % 2 ^ n) + 2 ^ n - (y % 2 ^ n)) % 2 ^ n).testBit i
```

M1, M2, M5 are unchanged from the previous receipt; the gate iff `sat_*`, the
extension `extend_*`, `blastEq_equiv`, `blastEq_sound`, `blastEq_complete`,
`encWord_inj`, `encWord_ne_av` are as before.

Non-vacuity is checked by compile-time `example`s: `blastAdd`/`blastSub` are
satisfiable at width 2, a `0+0` sum low bit is forced `false`, a true equality
is satisfiable and a false one (under `σ = id`) is not, and the AND gate cannot
have a true output with a false input.

---

## 3. Verbatim verification output

### 3.1 Version

```
$ /home/one/.elan/bin/lean --version
Lean (version 4.36.0, x86_64-unknown-linux-gnu, commit 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9, Release)
```

### 3.2 Compile `G1.lean` (the specified binary)

```
$ cd verification/tnps
$ /home/one/.elan/bin/lean G1.lean
'G1.encWord_inj' depends on axioms: [propext, Quot.sound]
'G1.sat_andC' depends on axioms: [propext]
'G1.sat_xorC' depends on axioms: [propext]
'G1.sat_xnorC' depends on axioms: [propext]
'G1.sat_muxC' depends on axioms: [propext]
'G1.sat_majC' depends on axioms: [propext]
'G1.extend_andC' depends on axioms: [propext]
'G1.blastEq_sound' depends on axioms: [propext, Quot.sound]
'G1.blastEq_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blastEq_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.addGates_sat' depends on axioms: [propext, Quot.sound]
'G1.addGo_facts' depends on axioms: [propext, Quot.sound]
'G1.blastAdd_sound' depends on axioms: [propext, Quot.sound]
'G1.blastAdd_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blastSub_sound' depends on axioms: [propext, Quot.sound]
'G1.blastSub_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
EXIT_STATUS=0
```

No errors, no warnings.  The sixteen lines are the file's trailing `#print
axioms` audit.  Every entry lists only `propext`, `Quot.sound` and (for the four
completeness theorems, via `wordAssign`/`Classical.choose`) `Classical.choice`.
No `sorryAx`, no custom axiom.

### 3.3 `sorry` / `admit` / `axiom` / `unsafe` / `native_decide` scan

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' G1.lean
5:  imports nothing (no Mathlib, no `lake`, no network), contains no `sorry`, no
6:  `admit`, no `axiom` declaration, no `unsafe`, and no `native_decide`.
GREP_EXIT=0
```

Both hits are prose in the file header.  There is no occurrence of those tokens
in any proof, definition, or command.

### 3.4 Pinned 4.29.1 toolchain (cross-check)

```
$ /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean G1.lean
... (same sixteen axiom lines as 3.2) ...
EXIT_STATUS=0
```

No `error`, no `sorryAx` (grep count 0).  Before an explicit `show` was added to
`bval_testBit_mod`, 4.29.1 reported one `rewrite`-pattern error there (it did not
beta-reduce the lambda application before `rw [Nat.testBit_mod_two_pow]`); the
file is now written to elaborate identically on both.

### 3.5 Existing file still compiles

```
$ /home/one/.elan/bin/lean Tnps.lean
EXIT_STATUS=0
... (tail)
'hasConflict_sound' depends on axioms: [propext]
'propagate_no_conflict' depends on axioms: [propext]
'rup_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.accepted_models' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.refutation_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
```

Under the pinned 4.29.1 binary `Tnps.lean` compiles with **0 warnings**, exit 0,
same six lines.  `G1.lean` does not import or modify `Tnps.lean`.

### 3.6 Artefacts and git

- `lean G1.lean` (no `-o`) produced no `.olean`/`.ilean`; `ls | grep -E 'olean|ilean'` → none.
- `.gitignore` does **not** contain an `olean`/`ilean` pattern (checked; **not**
  edited, per the brief).  Latent trap: a future `lean -o` / `lake build` would
  leave untracked artefacts.
- `git --no-optional-locks status --short` (this task modifies both tracked
  files; the M1+M2+M5 state was committed externally as `e39bab7`):

```
 M research/receipts/xi-g2-blast-fragment.md
 M verification/tnps/G1.lean
```

---

## 4. Rust encoder construct → status

| `bitblast.rs` construct | Status | Where / note |
|---|---|---|
| AND, XOR, XNOR, ITE/mux, majority gates | **proved** | `sat_*` (iff / soundness) and `extend_*` (completeness) |
| `eq` (`eq_bits`: XNOR chain conjoined) | **proved** | `blastEq_equiv` |
| `add` (ripple: `xy=xor`, `s=xor(xy,c)`, `c'=majority`) | **proved** | `addGates_sat` (soundness, incl. carry vars & carry-out) and `addGo_facts` (completeness); word level `blastAdd_sound`/`blastAdd_complete` |
| `sub` (`a + ¬b + 1`) | **proved** | `blastSub_sound`/`blastSub_complete`; exact two's-complement statement in §2 |
| `const` folding / pins | **not modelled** | M4 not done; a constant would be pinned by unit clauses |
| `var` memoisation by `(name,width)` | naming discipline **proved** (M5); traversal sharing only used at word level (M3) | M4 composition not done |
| top-level "assert the negation" | **shape proved positively** | `blastEq`/`blastAdd`/`blastSub` assert the proposition true; Rust asserts its negation (differ by one literal) |

---

## 5. What this does NOT establish

**(a) M4 is open.**  There is no `blast : Term → Cnf` defined or proved here,
and therefore no term-level equivalence theorem over `tru, fls, not, eq, add,
sub, var, const`.  The M3 theorems are stated for **word variables** (`varBits n
x`), not for arbitrary subterm bit families; composing them into a mutual
recursion with the `Agrees` invariant is the remaining work.  The primitive
pieces M4 needs are proved: `addGates`/`addGo` accept arbitrary `Nat → Lit`
operand families, `sat_congr`/`Prim` handle the freshness bookkeeping, and
`blastEq`'s XNOR+AND pattern is proved (though its current statement is word
variable-specific).  Consequently `Cert.blast` in `Tnps.lean` remains `opaque`
and `blast_sound` remains a hypothesis there.

**(b) No connection to the Rust executable (G3).**  Nothing says that
`src/native/bitblast.rs` computes these CNFs, that the compiled binary is
correct, or that `Cnf::to_dimacs` renders them.  G3 is untouched.  There is also
no mechanical link to `Tnps.lean`: `G1.lean` does not import it (to avoid
committing `.olean` artefacts), so agreement with `Tnps.eval` is by inspection
of the arithmetic (the M3b statement is literally `Tnps`'s `sub` semantics on
the masked operand values).

**(c) The Lean encoders are faithful models only up to the clause sets being
argued to match.**  Deliberate deviations (also in the file header):

1. **No constant folding**; (for M4, not present here) constants would be pinned
   to fresh variables with unit clauses.
2. **Majority is one 6-clause Tseitin gate**, not Rust's four-binary-gate
   composition `or(and(a,b), and(c, xor(a,b)))`; `majb` is that Boolean function.
3. **Three gates per ripple bit** (`xor`, `xor`, `maj`) at three consecutive odd
   variables `av k, av(k+1), av(k+2)`, counter `+3` per bit; Rust allocates in
   canonical traversal order and derives majority from more gates.
4. **Carry-in is a pinned literal** (`[av k]` forced true, `¬av k` is *false* for
   `add`; `[¬av k]` forced true, `¬av k` is *true* for `sub`), whereas Rust uses
   `Const(false)`/`Const(true)`.
5. **Own variable numbering** (`encWord` even, `av` odd); byte-level numbering of
   `bitblast.rs` is not reproduced.  Clause order/literal order differ.
6. **`CSat`/`Sat` are recursive definitions over clause lists**; the
   `Cnf { num_vars, clauses }` header, `num_vars`, the `i32::MAX` / 4,000,000
   caps, and DIMACS rendering are not modelled.
7. **Assertion polarity**: the CNFs here assert the proposition true; Rust asserts
   its negation (UNSAT = valid).  They differ by the sign of the top literal.

**No literal byte-level correspondence with `bitblast.rs` is proved.**

**(d) Width bounds and assumptions.**  `logic.rs` enforces `1 ≤ width ≤ 64`.
The M5 injectivity proof and **all** M2/M3 theorems make **no width bound**:
they hold for every `n ≥ 0` (the M3 number `2^n`, the ripple over `n` bits, and
the statements for every `n`).  This is stronger than `1..=64`, so the Rust bound
is not assumed.  The only logical assumptions are Lean's standard axioms
`propext`, `Quot.sound`, and `Classical.choice` (the last only through the
noncomputable completeness witnesses `wordAssign`, which decodes a variable
number back to its `(width,name,bit)` triple using `encWord_inj`).

---

## 6. Why M4 was not completed

M4 is a mutual structural recursion over the term grammar producing, for a
Boolean term, a single literal asserted true, and for a word term a bit family,
while threading the assignment and proving the `Agrees`-relative equivalence.
The obstacles are bookkeeping, not mathematics:

- M2's completeness is stated for word variables with the "all auxiliary
  variables true" witness; generalising it to arbitrary subterm bit families
  needs the same `Prim`/`sat_congr` machinery used for M3, plus a chain
  completeness for the XNOR/AND layer.
- The composition must interleave the encoders' counters/ranges so that each
  sub-encoder's clauses avoid the next one's fresh variables; `sat_congr` is the
  instrument, but each case (`not`, `eq`, `add`, `sub`, nested) needs its own
  range bookkeeping.
- The Boolean `tru`/`fls`/`not` and the `const` pins still need their small
  soundness/completeness lemmas.

Given the brief's explicit fallback ("stop after M3b"), the file stops at M3b
with M4 declared `NOT DONE` rather than stated with weakened hypotheses.

**Summary: G1 is discharged for the gate layer, equality, ripple-carry addition
(including carry variables) and two's-complement subtraction, for all widths.
Term-level composition (M4) and executable refinement (G3) remain open.**
