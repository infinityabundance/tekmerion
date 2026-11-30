# Receipt — XI.G.2b: `Cert.theorem1` with **no** `blast_sound` hypothesis

- **Date:** 2026-11-30
- **Branch:** `staging`, HEAD `8622263` ("XI.G.2 complete for the fragment …").
  No branch was created or switched, nothing was committed or pushed.
- **Write set used:**
  - `verification/tnps/Tnps.lean` (modified)
  - `research/receipts/xi-g2b-unconditional-theorem1.md` (this file, new)
  - `verification/tnps/G1.lean` — **not** modified (no shared-name or import
    change was needed on its side; it was already core-only and importable).
- **Toolchain:** Lean core only — no Mathlib, no `lake`, no network, no `sorry`,
  no `admit`, no `axiom`, no `unsafe`, no `native_decide`.
- **Verdict:** `Cert.checked_sound` and `Cert.theorem1` take **no** blast
  hypothesis.  Their **conclusions are unchanged**.  `Cert.blast` is now the
  concrete verified encoder of `G1.lean`, and `Cert.blast_sound_derived` proves
  the former hypothesis with no hypotheses of its own.  `#print axioms
  Cert.theorem1` = `[propext, Classical.choice, Quot.sound]` and
  `#check @Cert.theorem1` shows no `blast_sound` parameter.  Both files compile
  on **4.36.0** (`/home/one/.elan/bin/lean`) and on the pinned **4.29.1**.

---

## 1. Mechanism (explicit)

**One-way `import`.**  `Tnps.lean` now contains `import G1` immediately after its
module docstring; `G1.lean` has no imports and does not mention this file.  The
dependency direction is `Tnps.lean → G1.lean`.  The import is possible because
both files are single-module, core-only Lean files and `G1.lean` declares
everything inside `namespace G1`.

**Build recipe (because of the import).**  `import G1` needs `G1.olean` built by
the *same* toolchain (olean formats differ between 4.36.0 and 4.29.1):

```
cd verification/tnps
lean -o G1.olean G1.lean        # with the toolchain you intend to use
LEAN_PATH=. lean Tnps.lean      # resolves `import G1` to ./G1.olean
rm -f G1.olean G1.ilean         # no artefacts are committed or left behind
```

`G1.lean` itself remains checkable on its own with plain `lean G1.lean` (it has
no imports).  **No `.olean`/`.ilean` is left in the tree** (verified in §4.4).

**The bridge (`Part 3.5`, `namespace Bridge`).**  The two files use different
representations, so a bridge is proved rather than assumed:

| representation | `G1.lean` | `Tnps.lean` |
|---|---|---|
| literals | `Lit := pos v \| neg v` (0-based) | `Lit := Int`, 1-based (`ofNat (n+1)`, `negSucc n`) |
| clause truth | `G1.CSat` (recursive) | `CSat α C := ∃ l ∈ C, litTrue α l = true` |
| CNF truth | `G1.Sat` (recursive) | `FSat α F := ∀ C ∈ F, CSat α C`; `Sat F := ∃ α, FSat α F` |
| terms | `G1.Term` | `Term` (same constructors) |
| assignment | `Nat → Bool`, variable `v` | `Nat → Bool`, variable `v+1` |

Translations: `tLit`/`tClause`/`tCnf` (literals/clauses/CNFs), `tT`/`tS`
(terms/sorts), `liftA`/`dropA` (assignments).  Preservation is proved in both
directions for clause, CNF and existential satisfaction, and for evaluation
(`eval_bool_bridge`, `eval_word_bridge`).

**The `Cert` boundary.**  The old `opaque blast : Term → CNF` is replaced by

```lean
def blast (P : Term) : CNF := Bridge.tCnf (G1.blast (G1.Term.not (Bridge.tT P)))
```

i.e. **the negation of `P` is bit-blasted**.  This is the refutation-oriented
form: a refutation of the CNF of `¬ P` certifies that `P` is valid.  It matches
`src/native/bitblast.rs`, whose `bitblast` asserts `top.neg()` (and rejects
non-Boolean terms).  The direction Theorem 1 needs — `Unsat (blast P) → Valid P`
— is proved unconditionally as `Cert.blast_sound_derived`:

1. `Unsat (blast P)` and the bridge `sat_tCnf` give
   `¬ ∃ τ, G1.Sat (G1.blast (¬P)) τ`;
2. `G1.blast_equiv (¬P) ρ` says `(∃ τ, G1.Sat … τ ∧ G1.Agrees τ ρ) ↔
   G1.evalBool ρ (¬P) = some true`, so `¬P` is never `true` under any `ρ`;
3. `G1.evalBool` is total on well-typed terms (`G1.evalBool_some`), hence for a
   Boolean term it is `some false`, and flipping gives `G1.evalBool ρ P = some true`;
4. `Bridge.eval_bool_bridge` converts that to `eval ρ P = some (.bool true)`,
   i.e. `Valid P`.

Because `blast` was `opaque` *and* was only ever used through the hypothesis, no
statement about clause syntax changes anywhere else: `Justified`, `Step`,
`Checked` are byte-identical.

**Hypotheses removed, conclusions untouched.**

- `checked_sound` was `(blast_sound : ∀ P, HasType P .bool → Unsat (blast P) →
  Valid P) → ∀ {ss}, Checked ss → ∀ s ∈ ss, HasType s.conclusion .bool ∧
  Valid s.conclusion`; it now takes only `{ss}` and `Checked ss`.  The
  conclusion (the induction invariant) is unchanged, and its `bitblast` case
  now closes with `blast_sound_derived`.
- `theorem1` was `(blast_sound : …) → ∀ {ss} {root}, Checked (ss ++ [root]) →
  Valid root.conclusion`; it now takes only `{ss} {root}` and the certificate.
  The conclusion `Valid root.conclusion` is unchanged.
- The non-vacuity `example` no longer takes a `blast_sound` argument.
- **No changes** to `rup_sound`, `Lrat.accepted_models`, `Lrat.refutation_sound`
  (`verification/tnps` Part 1–3 is copied verbatim; see §5).

---

## 2. Bridge signatures (verbatim)

```lean
def tLit : G1.Lit → Lit
def tClause (C : G1.Clause) : Clause
def tCnf (F : G1.Cnf) : CNF
def liftA (τ : Nat → Bool) : TotalAssign
def dropA (α : TotalAssign) : Nat → Bool
def tT : Term → G1.Term
def tS : Ty → G1.Ty

theorem litTrue_lift (τ : Nat → Bool) (l : G1.Lit) :
    litTrue (liftA τ) (tLit l) = G1.Lit.eval τ l
theorem litTrue_drop (α : TotalAssign) (l : G1.Lit) :
    litTrue α (tLit l) = G1.Lit.eval (dropA α) l
theorem dropA_liftA (τ : Nat → Bool) : dropA (liftA τ) = τ
theorem mem_tClause {l : Lit} {C : G1.Clause} :
    l ∈ tClause C ↔ ∃ g, g ∈ C ∧ tLit g = l

theorem csat_tClause_lift (τ : Nat → Bool) (C : G1.Clause) :
    CSat (liftA τ) (tClause C) ↔ G1.CSat C τ
theorem csat_tClause_drop (α : TotalAssign) (C : G1.Clause) :
    CSat α (tClause C) ↔ G1.CSat C (dropA α)
theorem fsat_map (α : TotalAssign) (F : G1.Cnf) :
    FSat α (tCnf F) ↔ ∀ C, C ∈ F → CSat α (tClause C)
theorem fsat_tCnf_lift (τ : Nat → Bool) (F : G1.Cnf) :
    FSat (liftA τ) (tCnf F) ↔ G1.Sat F τ
theorem fsat_tCnf_drop (α : TotalAssign) (F : G1.Cnf) :
    FSat α (tCnf F) ↔ G1.Sat F (dropA α)
theorem sat_tCnf (F : G1.Cnf) :
    Sat (tCnf F) ↔ ∃ τ : Nat → Bool, G1.Sat F τ

theorem hasTy_tT : ∀ {P : Term} {s : Ty}, HasType P s → G1.HasTy (tT P) (tS s)

mutual
theorem eval_bool_bridge :
    ∀ {P : Term} (_h : HasType P .bool) (ρ : Nat → Nat) (b : Bool),
      eval ρ P = some (.bool b) ↔ G1.evalBool ρ (tT P) = some b
theorem eval_word_bridge :
    ∀ {P : Term} {n : Nat} (_h : HasType P (.bitvec n)) (ρ : Nat → Nat) (v : Nat),
      eval ρ P = some (.bits v) ↔ G1.evalWord ρ (tT P) = some v
end
```

The two evaluation bridges are mutually recursive on the typing derivation (the
`eq` case needs the word bridge for its operands, the `add`/`sub` cases need it
for theirs); both are total, so no definedness side conditions are needed.

## 3. The `Cert` boundary (verbatim)

```lean
def blast (P : Term) : CNF := Bridge.tCnf (G1.blast (G1.Term.not (Bridge.tT P)))

theorem blast_sound_derived : ∀ P, HasType P .bool → Unsat (blast P) → Valid P

theorem checked_sound :
    ∀ {ss : List Step}, Checked ss →
      ∀ s ∈ ss, HasType s.conclusion .bool ∧ Valid s.conclusion

theorem theorem1 {ss : List Step} {root : Step} (h : Checked (ss ++ [root])) :
    Valid root.conclusion
```

`#check` output (from the file itself, appended at the end):

```
@Cert.theorem1 : ∀ {ss : List Cert.Step} {root : Cert.Step}, Cert.Checked (ss ++ [root]) → Valid root.conclusion
@Cert.checked_sound : ∀ {ss : List Cert.Step},
  Cert.Checked ss → ∀ (s : Cert.Step), s ∈ ss → HasType s.conclusion Ty.bool ∧ Valid s.conclusion
```

Neither signature has a `blast_sound` parameter.

---

## 4. Verbatim verification

### 4.1 Lean 4.36.0 (`/home/one/.elan/bin/lean`)

```
$ /home/one/.elan/bin/lean --version
Lean (version 4.36.0, x86_64-unknown-linux-gnu, commit 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9, Release)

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
'G1.eq_sound' depends on axioms: [propext, Quot.sound]
'G1.eq_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.sat_andNC' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encW_bits_prim' depends on axioms: [propext, Quot.sound]
'G1.encW_sound' depends on axioms: [propext, Quot.sound]
'G1.encW_complete' depends on axioms: [propext, Quot.sound]
'G1.encB_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.encB_complete' depends on axioms: [propext, Classical.choice, Quot.sound]
'G1.blast_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
EXIT=0

$ /home/one/.elan/bin/lean -o G1.olean G1.lean
… emits the same 25-line audit as above (the file's own `#print axioms` block) …
EXIT=0

$ LEAN_PATH=. /home/one/.elan/bin/lean Tnps.lean
Tnps.lean:380:6: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead
Tnps.lean:602:12: warning: `if_pos` has been deprecated: Use `ite_eq_left` instead
Tnps.lean:609:12: warning: `if_neg` has been deprecated: Use `ite_eq_right` instead
'hasConflict_sound' depends on axioms: [propext]
'propagate_no_conflict' depends on axioms: [propext]
'rup_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.accepted_models' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.refutation_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.blast_sound_derived' depends on axioms: [propext, Classical.choice, Quot.sound]
@Cert.theorem1 : ∀ {ss : List Cert.Step} {root : Cert.Step}, Cert.Checked (ss ++ [root]) → Valid root.conclusion
@Cert.checked_sound : ∀ {ss : List Cert.Step},
  Cert.Checked ss → ∀ (s : Cert.Step), s ∈ ss → HasType s.conclusion Ty.bool ∧ Valid s.conclusion
EXIT=0
```

Each of the three `warning:` lines is followed by a two-line `Hint:` block with
strikethrough unicode (omitted here); they are the **pre-existing** `if_neg` /
`if_pos` deprecations in Part 2 (`HasType`/`eval` unchanged by this task), not
from the bridge or the `Cert` edits.  `Tnps.lean` itself has no new warnings.

**The `#print axioms Cert.theorem1` line is
`[propext, Classical.choice, Quot.sound]` — only core axioms, no `sorryAx`, no
user axiom.**  (The previous version had the same axiom list — a *hypothesis* is
not an axiom — so the observable change is the signature, shown by
`#check @Cert.theorem1` above: no `blast_sound` parameter.)

### 4.2 Pinned Lean 4.29.1

```
$ /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean --version
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)

$ /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean G1.lean
… the same 25-line audit as §4.1 …
EXIT=0

$ /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean -o G1.olean G1.lean
EXIT=0

$ LEAN_PATH=. /home/one/.elan/toolchains/leanprover--lean4---v4.29.1/bin/lean Tnps.lean
'hasConflict_sound' depends on axioms: [propext]
'propagate_no_conflict' depends on axioms: [propext]
'rup_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.accepted_models' depends on axioms: [propext, Classical.choice, Quot.sound]
'Lrat.refutation_sound' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.theorem1' depends on axioms: [propext, Classical.choice, Quot.sound]
'Cert.blast_sound_derived' depends on axioms: [propext, Classical.choice, Quot.sound]
@Cert.theorem1 : ∀ {ss : List Cert.Step} {root : Cert.Step}, Cert.Checked (ss ++ [root]) → Valid root.conclusion
@Cert.checked_sound : ∀ {ss : List Cert.Step},
  Cert.Checked ss → ∀ (s : Cert.Step), s ∈ ss → HasType s.conclusion Ty.bool ∧ Valid s.conclusion
EXIT=0
```

Under 4.29.1 there are **no warnings at all** (the three deprecations are
4.36-specific), and the axiom audit is identical.

### 4.3 `sorry` / `axiom` / `unsafe` scan

```
$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Tnps.lean
26:  Lean 4 core only: no mathlib, no lake, no `sorry`, no `axiom`, no
27:  `unsafe`, no `native_decide`.  The only axioms reported by `#print axioms`
GREP_TNPS=0

$ grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' G1.lean
5:  imports nothing (no Mathlib, no `lake`, no network), contains no `sorry`, no
6:  `admit`, no `axiom` declaration, no `unsafe`, and no `native_decide`.
GREP_G1=0

$ grep -nE '^(opaque|axiom) ' Tnps.lean
(no output; exit 1)
```

All matches are header comments.  No `opaque` or `axiom` declaration remains in
`Tnps.lean` (the old `opaque blast` is gone).

### 4.4 No build artefacts / clean tree

```
$ ls verification/tnps/
compile.log  G1.lean  README.md  Tnps.lean
```

`lean X.lean` (without `-o`) emits no `.olean`; the `-o G1.olean` used for the
import was removed after each run.  `.gitignore` does not cover `olean`/`ilean`,
so this was checked explicitly.

---

## 5. What changed in `Tnps.lean` (audit trail)

`git diff --stat`: `verification/tnps/Tnps.lean | 270 ++++...---`, i.e.
**252 insertions, 18 deletions** across 13 hunks.  The hunks are exactly:

1. the header docstring (G1 bullet, "Lean 4 core only", build recipe) — 5 hunks;
2. `+ import G1` (after the module docstring);
3. `+` the whole `Part 3.5` bridge (`namespace Bridge`, ~184 lines);
4. `opaque blast` (4 lines) replaced by `def blast` + `blast_sound_derived`
   (+37 lines);
5. `checked_sound`: first signature line loses the parameter; the `bitblast`
   case now calls `blast_sound_derived`;
6. `theorem1`: signature loses the parameter; body drops the argument;
7. the `refl` example: parameter and argument removed;
8. three audit lines appended (`#print axioms Cert.blast_sound_derived`,
   `#check @Cert.theorem1`, `#check @Cert.checked_sound`).

Parts 1–3 (through `end Lrat`) are a **verbatim copy** of the previous file, so
`rup_sound`, `Lrat.accepted_models`, `Lrat.refutation_sound` are unchanged
(statement and proof).  `Cert.checked_sound`'s and `Cert.theorem1`'s
*conclusions* are unchanged; only the hypothesis was removed.

---

## 6. What this does NOT establish

**(a) No byte-level identity with `src/native/bitblast.rs`.**  What is proved is
about `G1.lean`'s model of the encoder (clause *sets*, this model's variable
numbering and clause order), transported into `Tnps.lean`'s clause model.  The
`Cnf` header, DIMACS rendering, digest, the Rust allocator's exact numbering and
clause order are still not related to the Lean terms.  This is the same
modelling gap recorded in `xi-g2-blast-fragment.md` §5(c).

**(b) No link to the Rust executable — G3 remains open.**  Nothing here is
extracted from, linked to, or differentially tested against
`src/native/bitblast.rs` or `src/native/logic.rs`.  The chain is
`bitblast.rs` (unverified) ↔ `G1.lean` (model, verified) ↔ `Tnps.lean`
(bridge, verified).  G2 (parser) and G3 (executable refinement) are untouched.

**(c) Only the direction `Unsat → Valid` is proved — and that is all Theorem 1
needs.**  The converse (`Valid P → Unsat (blast P)`) is **not** claimed.  It
would need every satisfying assignment of the CNF to agree with some valuation
`ρ`; that is not available in this model, because one term may read the same
variable name at several widths, so an arbitrary CNF assignment need not be the
bit-expansion of any single `ρ`.  `G1.blast_equiv` is stated per `ρ`
(`(∃ τ, Sat ∧ Agrees τ ρ) ↔ evalBool ρ t = some true`), and
`blast_sound_derived` uses exactly the `→`-contrapositive.  This asymmetry is
also why the encoder is used in the **negated** form (`blast P` encodes `¬P`):
that is the direction that turns "the refutation succeeded" into "`P` is valid".

**(d) The bridge relates two *models*, not two implementations.**  `Tnps.Term`
and `G1.Term` are *distinct* inductive types related by the explicit translation
`tT`; `Tnps.eval` and `G1.evalBool`/`G1.evalWord` are distinct functions related
by the two mutually recursive lemmas.  There is no claim that the term syntax is
shared, and `tT`/`tS` are not proved inverse to anything (no round-trip lemma;
none is needed for Theorem 1, which only goes Tnps-term → G1-term).

**(e) Width bounds.**  `Tnps.HasType.var`/`const` carry `1 ≤ n` and `n ≤ 64`
(the `logic.rs` bound); `G1.HasTy` deliberately does not.  `hasTy_tT` carries a
`Tnps.HasType` derivation *forward* into `G1.HasTy`, so the theorem here is for
the `Tnps` fragment (widths `1..64`); the G1-side theorems are stronger (all
`n`) but the statements in `Tnps.lean` are not re-stated at that generality.

**(f) The trusted base grew.**  `Tnps.lean` now depends on `G1.lean`.  Anyone
auditing Theorem 1 must now trust the ~3500-line `G1.lean` (which is itself
core-only, `sorry`-free, and audited to `[propext, Classical.choice,
Quot.sound]`).  This is a deliberate decision (the alternative — re-deriving the
blaster inside `Tnps.lean` — would duplicate the proof and the definition).
Because of the import, `Tnps.lean` is **no longer checkable with a bare
`lean Tnps.lean`**; the two-step recipe in §1 (build `G1.olean`, then
`LEAN_PATH=. lean Tnps.lean`) is required, and no `.olean` is committed.

**(g) No change to the paper statement.**  `research/08-TNPS-SEMANTICS.md` and
`verification/tnps/README.md` still describe `blast` as an `opaque` function
with the soundness hypothesis (they were not in this task's write set).  They
should be updated to cite `Cert.blast_sound_derived` in a follow-up.

---

## 7. Repository state

```
$ git status --short
 M verification/tnps/Tnps.lean
?? research/receipts/xi-g2b-unconditional-theorem1.md
```

Only the two files of this task's write set appear.  `G1.lean`, `README.md`,
`compile.log`, `.gitignore`, `TODO.md`, `src/`, `tools/` are unchanged, and no
`.olean`/`.ilean` is present.
