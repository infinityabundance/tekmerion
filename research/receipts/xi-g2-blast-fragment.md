# Receipt — XI.G.2 / G1: bit-blaster equivalence for the equality fragment

- **Date:** 2026-11-30
- **Branch:** `staging` (HEAD `d230930`, not moved, not committed, not pushed)
- **Artefacts (new):**
  - `verification/tnps/G1.lean` (769 lines)
  - `research/receipts/xi-g2-blast-fragment.md` (this file)
- **Toolchain:** Lean core only — no Mathlib, no `lake`, no network, no `sorry`,
  no `admit`, no `axiom` declaration, no `unsafe`, no `native_decide`.
- **Verdict:** **M1 (gate layer), M2 (equality) and M5 (name injectivity) are
  fully machine-checked. M3 (ripple-carry add / two's-complement sub) and M4
  (composition into `blast : Term → Cnf`) are NOT DONE.** Nothing in `G1.lean`
  states M3 or M4. This is the graceful-degradation outcome permitted by the
  brief ("It is acceptable to deliver M1+M2 only").

> Toolchain note: the brief said Lean 4.29.1 is at `/home/one/.elan/bin/lean`.
> That binary actually reports **4.36.0** (verbatim below). The file was compiled
> with both the default binary and the pinned 4.29.1 toolchain binary; both exit
> 0 with identical axiom output.

---

## 1. The fragment actually proved

`G1.lean` is a self-contained (no `import`) model of the gate layer, the equality
encoder and the variable-naming discipline of `src/native/bitblast.rs`, for the
term grammar of `src/native/logic.rs`:

```
Boolean terms:  tru | fls | not | eq n a b
word terms:     var n x | const n v | add n a b | sub n a b
```

* **M1 — gate layer.** Clauses are lists of `Lit` (`pos v` / `neg v`), a CNF is a
  list of clauses, and satisfaction `Sat F α` is over a total assignment
  `α : Nat → Bool`. Five Tseitin gates are defined — AND, XOR, XNOR (equality of
  two bits), ITE/mux, and 3-input majority (`majb` is spelled exactly as Rust's
  `or(and(a,b), and(c, xor(a,b)))`). For each gate the *iff* `sat_*` gives the
  soundness direction and the extension theorem `extend_*` gives the completeness
  direction (every input assignment extends, by one variable overwrite, to a
  satisfying assignment with the output equal to the Boolean function).
* **M2 — equality.** `blastEq n x y` is `n` XNOR gates (outputs at odd variables
  `av 0 … av (n-1)`) feeding a binary AND chain (seed at `av n`, gated from
  `av (n+1)`), with the final accumulator asserted by a unit clause.
  `blastEq_equiv` is the exact two-direction correspondence under the explicit
  agreement relation `Agrees`.
* **M5 — naming.** `encWord n x i = 2 · pr n (pr x i)` (even namespace) is proved
  injective (`encWord_inj`) and disjoint from the auxiliary gate namespace
  `av k = 2k+1` (`encWord_ne_av`).

---

## 2. Exact theorem statements (verbatim Lean signatures)

M1 — gate soundness (`↔` is the soundness direction and its converse) and
completeness (extension):

```lean
theorem sat_andC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (andC a b v) α ↔ α v = (a.eval α && b.eval α) := by

theorem sat_xorC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (xorC a b v) α ↔ α v = Bool.xor (a.eval α) (b.eval α) := by

theorem sat_xnorC (a b : Lit) (v : Nat) (α : Assignment) :
    Sat (xnorC a b v) α ↔ α v = !(Bool.xor (a.eval α) (b.eval α)) := by

theorem sat_muxC (c t e : Lit) (v : Nat) (α : Assignment) :
    Sat (muxC c t e v) α ↔ α v = (if c.eval α = true then t.eval α else e.eval α) := by

theorem sat_majC (a b c : Lit) (v : Nat) (α : Assignment) :
    Sat (majC a b c v) α ↔ α v = majb (a.eval α) (b.eval α) (c.eval α) := by

theorem extend_andC (a b : Lit) (v : Nat) (α : Assignment)
    (ha : a.var ≠ v) (hb : b.var ≠ v) :
    Sat (andC a b v) (override α v (a.eval α && b.eval α)) ∧
      override α v (a.eval α && b.eval α) v = (a.eval α && b.eval α) ∧
      (∀ m, m ≠ v → override α v (a.eval α && b.eval α) m = α m)
-- extend_xorC / extend_xnorC / extend_muxC / extend_majC are the same shape
-- (the mux and majority forms carry the extra freshness hypotheses for their
-- remaining input literals).
```

M2 — the CNF and the two directions, with `Agrees` spelled out:

```lean
def Agrees (τ : Assignment) (σ : Nat → Nat) : Prop :=
  ∀ (n x i : Nat), τ (encWord n x i) = (σ x % 2 ^ n).testBit i

theorem blastEq_sound (n x y : Nat) (σ : Nat → Nat) (τ : Assignment)
    (hagree : Agrees τ σ) (h : Sat (blastEq n x y) τ) :
    σ x % 2 ^ n = σ y % 2 ^ n := by

theorem blastEq_complete (n x y : Nat) (σ : Nat → Nat)
    (h : σ x % 2 ^ n = σ y % 2 ^ n) :
    ∃ τ, Sat (blastEq n x y) τ ∧ Agrees τ σ := by

theorem blastEq_equiv (n x y : Nat) (σ : Nat → Nat) :
    (∃ τ, Sat (blastEq n x y) τ ∧ Agrees τ σ) ↔ σ x % 2 ^ n = σ y % 2 ^ n := by
```

M5 — injectivity of the width/identifier/bit naming function:

```lean
theorem encWord_inj {n x i n' x' i' : Nat} (h : encWord n x i = encWord n' x' i') :
    n = n' ∧ x = x' ∧ i = i' := by

theorem encWord_ne_av (n x i k : Nat) : encWord n x i ≠ av k := by

def encWord (n x i : Nat) : Nat := 2 * pr3 n x i     -- pr3 n x i = pr n (pr x i)
def av (k : Nat) : Nat := 2 * k + 1
```

`blastEq` is built from named parts:

```lean
def blastEq (n x y : Nat) : Cnf := blastEqA n x y ++ blastEqB n ++ blastEqC n ++ blastEqD n
-- blastEqA = eqGates n 0 0 (varBits n x) (varBits n y)   (n XNOR gates)
-- blastEqB = [[Lit.pos (av n)]]                          (seed pinned true)
-- blastEqC = andFold (Lit.pos (av n)) (eqLits n 0) (n+1) (binary AND chain)
-- blastEqD = [[andFoldLit ...]]                          (final accumulator asserted)
```

Non-vacuity is checked by three compile-time `example`s in the file (a true
equality yields a satisfiable CNF; a false equality is unsatisfiable under a
separating valuation; the AND gate cannot have a true output with a false input).

---

## 3. Verbatim verification output

### 3.1 Version

```
$ /home/one/.elan/bin/lean --version
Lean (version 4.36.0, x86_64-unknown-linux-gnu, commit 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9, Release)
```

The pinned 4.29.1 toolchain is also present and reports
`Lean (version 4.29.1, ...)`; both compile `G1.lean` (see 3.4).

### 3.2 Compile `G1.lean`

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
EXIT_STATUS=0
```

No warnings, no errors. The ten lines above are the file's trailing
`#print axioms` audit (the file ends with them).

### 3.3 `sorry` / `admit` / `axiom` / `unsafe` / `native_decide` scan

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' G1.lean
5:  imports nothing (no Mathlib, no `lake`, no network), contains no `sorry`, no
6:  `admit`, no `axiom` declaration, no `unsafe`, and no `native_decide`.
GREP_EXIT=0
```

Both hits are prose in the file header (lines 5–6). There is **no** occurrence of
`sorry`, `admit`, `axiom`, `unsafe` or `native_decide` in any proof, definition
or command. The only `axiom`-like constructs are the `#print axioms` queries at
the end of the file.

### 3.4 Pinned 4.29.1 toolchain (cross-check)

```
$ /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean G1.lean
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
EXIT_STATUS=0
```

### 3.5 Existing file still compiles

```
$ /home/one/.elan/bin/lean Tnps.lean      # (4.36.0)
EXIT_STATUS=0
... (tail)
'hasConflict_sound' depends on axioms: [propext]
'propagate_no_conflict' depends on axioms: [propext]
'rup_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.accepted_models' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.refutation_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
```

Under 4.36.0 `Tnps.lean` additionally prints three `if_pos`/`if_neg` deprecated-
lemma warnings (lines 369, 591, 598); these are pre-existing and unrelated to this
task. Under the pinned 4.29.1 binary it compiles with no warnings and the same
six axiom lines, `EXIT=0`.

**`G1.lean` does not modify, import or otherwise touch `Tnps.lean`.**

---

## 4. Rust encoder construct → status

| `bitblast.rs` construct | Status | Where / note |
|---|---|---|
| AND gate `and` | **proved** | `sat_andC` (soundness iff), `extend_andC` (completeness) |
| XOR gate `xor` | **proved** | `sat_xorC`, `extend_xorC` |
| XNOR / equality of two bits (`xnor`) | **proved** | `sat_xnorC`, `extend_xnorC` |
| ITE / mux | **proved** | `sat_muxC`, `extend_muxC` (mux is not used by Rust's add/sub path; included as required) |
| majority (`or(and(a,b), and(c,xor(a,b)))`) | **proved** (as one 6-clause gate) | `sat_majC`, `extend_majC`; semantic function `majb` matches Rust's expression |
| OR gate (`or a b = ¬and(¬a,¬b)`) | not separately modelled | not needed by the equality fragment; Rust derives it from `and` |
| `eq` (`eq_bits`: XNOR chain conjoined) | **proved** for the equality fragment | `blastEq_equiv`; see deviations (seed pin, asserted positively) |
| `add` (ripple-carry, `s_i = x_i⊕y_i⊕c_i`, `c_{i+1} = maj`) | **NOT proved** | M3 not done |
| `sub` (`a + ¬b + 1`) | **NOT proved** | M3 not done |
| `const` folding | not modelled | M4 not done; a `const` is described in the header as pins, but no encoder for it exists in this file |
| `var` memoisation / `(name,width)` keying | **naming discipline proved** | M5: the pure function `encWord` names each bit by `(width,name,bit)`; its injectivity is the fact the encoder relies on. The traversal-level sharing is not proved (M4). |
| top-level "assert the negation" | **shape proved for eq** | `blastEq` asserts the equality positively; Rust asserts `¬P`. Equal up to one literal; noted below. |

---

## 5. What this does NOT establish

**(a) M3 and M4 are open.** The Rust ripple-carry addition encoder, its carry
auxiliary variables, and two's-complement subtraction (`a + ¬b + 1`) are **not**
proved correct by this file. Equivalently, the blast lemma is not discharged for
`add` or `sub`. The composition into a single term-level `blast` over
`tru, fls, not, eq, add, sub, var, const` is also not done. Consequently this
file closes G1 for the equality fragment only; `Cert.blast` in `Tnps.lean`
remains `opaque` and `blast_sound` remains a hypothesis there.

**(b) No connection to the Rust executable (G3).** Nothing here says that
`src/native/bitblast.rs` computes `blastEq`, that the compiled binary is
correct, or that `Cnf::to_dimacs` renders these clauses. G3 is untouched.
Likewise, no mechanical link to `Tnps.lean` is established: `G1.lean` does not
import `Tnps` (to avoid committing `.olean` artefacts), so the identity of the
`G1` evaluator with `Tnps.eval` is by inspection for the equality semantics
(`σ x % 2^n = σ y % 2^n`), not a proved equation. Wiring `blastEq` into
`Cert.theorem1`'s `blast_sound` hypothesis would require a separate file that
imports both.

**(c) The Lean encoder is a faithful model of `bitblast.rs` only insofar as the
clause sets are argued to match.** Deliberate deviations (also in the file
header):

1. **No constant folding.** Rust folds `Const` operands during gate construction;
   this model pins constants to fresh variables with unit clauses. No gate sees a
   constant either way, but the clause set differs.
2. **Majority is one 6-clause gate**, not Rust's four-binary-gate composition
   `or(and(a,b), and(c, xor(a,b)))`. Both compute `majb`.
3. **The equality accumulator is seeded at a pinned variable `av n`**, whereas
   Rust seeds it at `Const(true)`.
4. **Own variable numbering** (`encWord` even, `av` odd). Rust's byte-level
   allocation order (canonical traversal, `bb.next`) is not reproduced.
5. **Clause order and literal order** are this file's own; they are irrelevant to
   satisfiability but mean the CNF is not byte-identical to Rust's.
6. **`CSat`/`Sat` are recursive definitions over lists**; the `Cnf { num_vars,
   clauses }` header, `num_vars`, the `i32::MAX` / 4,000,000 caps, and the DIMACS
   rendering are not modelled. There is no unused-variable policy to speak of.
7. **Assertion polarity.** `blastEq` asserts the equality true; `bitblast`
   asserts the negation of the proposition so that UNSAT means valid. The two
   encodings differ by the sign of the top literal; we prove the positive form.

**No literal byte-level correspondence with `bitblast.rs` is proved.**

**(d) Width bounds and assumptions.** The Rust code enforces `1 ≤ width ≤ 64`
(`check_width` in `src/native/logic.rs`). **This proof assumes no width bound:**
`encWord_inj` holds for all widths, and `blastEq_equiv` holds for all `n ≥ 0`
(the `n = 0` case is the vacuous equality). This is strictly stronger than
`1..=64`, so the Rust bound is not used. The only logical assumptions are Lean's
standard axioms `propext`, `Quot.sound` and `Classical.choice` (the latter only
through the noncomputable completeness witness `wordAssign`, which decodes a
variable number back to its `(width,name,bit)` triple using `encWord_inj`).

---

## 6. Build artefacts and `.gitignore`

- `lean G1.lean` (plain, no `-o`) produced **no** `.olean`/`.ilean` files; verified
  with `ls | grep -E 'olean|ilean'` → none in `verification/tnps/`.
- `.gitignore` does **not** contain an `olean`/`ilean` pattern (checked). Per the
  brief this was **not** edited. Reported here instead. (This is a latent trap:
  any future `lean -o` or `lake build` would leave untracked artefacts.)
- `git --no-optional-locks status --short` after the run:

```
?? verification/tnps/G1.lean
?? research/receipts/xi-g2-blast-fragment.md
```

---

## 7. Why M3/M4 were not completed, and what they still owe

This is the "precise blocking obstacle" required by acceptance criterion 3, and
it is a complexity boundary, not a mathematical one.

* **The arithmetic layer.** The ripple sum bits must be shown equal to the bits
  of `(x + y) % 2^n`. The intended route is: define `bval` (bit-vector → `Nat`),
  prove `(bval f n).testBit i = f i` for `i < n` and `bval (bitAt v) n = v % 2^n`
  using core `Nat.testBit_succ`, `Nat.testBit_two_pow_mul_add`,
  `Nat.testBit_mod_two_pow` and `Nat.eq_of_testBit_eq`; prove the numeric
  ripple invariant `bval sum n + carry·2^n = bval x n + bval y n + c₀`. Then
  subtract via `bval (¬b) n = 2^n − 1 − bval b n`, so `a + ¬b + 1 = a + 2^n − b`
  agrees with `Tnps.eval`'s `(x + 2^n − y) % 2^n`.
* **The CNF chain.** The gate equations (`sat_xorC`, `sat_andC`, `sat_majC`) are
  already available. The hard part is **completeness of the chain**: unlike the
  equality fragment, the witness for addition cannot set every auxiliary variable
  to `true` (sum bits are not all true). Completeness therefore needs an
  extension-along-a-chain invariant: a lemma "satisfaction is stable under
  overriding a variable absent from the formula", plus a freshness predicate for
  gate variables that is preserved by the counter-threaded allocation. Soundness
  needs the dual chain induction. This is several hundred further lines of
  bookkeeping and was not attempted within this task's budget; M3 is therefore
  declared `NOT DONE` rather than stated with weakened hypotheses.
* **M4** additionally requires mutual recursion over the term grammar (word
  encoders returning bit functions, Boolean encoders returning a literal), the
  `const` pins, and the `not`/`tru`/`fls` cases, with an `Agrees` invariant
  threaded through the induction, and a decision on assertion polarity.

**G1 overall is therefore partially discharged: M1 + M2 + M5 for the equality
fragment. M3 and M4 remain open, and G3 (executable refinement) is untouched.**
