# ALE.01 — encoder representation correspondence (invariance core)

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch / HEAD at start: `staging` / `597733f` (no commits, no branch changes)
- New file proved: `verification/tnps/Ale01.lean` (imports `G1`)
- Toolchains: pinned `leanprover--lean4---v4.29.1` (silent, exit 0) and default
  Lean 4.36.0 (exit 0, deprecation warnings only).
- Object language: `G1.Lit` / `G1.Clause` / `G1.Cnf` / `G1.Sat` / `G1.Satis`.

## 1. What is proved

### 1.1 Renaming

```lean
def renameLit (ρ : Nat → Nat) : Lit → Lit
def renameClause (ρ : Nat → Nat) (C : Clause) : Clause
def renameCnf (ρ : Nat → Nat) (F : Cnf) : Cnf

theorem renameLit_var (ρ : Nat → Nat) (l : Lit) :
    (renameLit ρ l).var = ρ l.var

theorem eval_renameLit {ρ : Nat → Nat} {τ τ' : Assignment}
    (h : ∀ v, τ' (ρ v) = τ v) (l : Lit) :
    (renameLit ρ l).eval τ' = l.eval τ

theorem csat_renameClause {ρ : Nat → Nat} {τ τ' : Assignment}
    (h : ∀ v, τ' (ρ v) = τ v) (C : Clause) :
    CSat (renameClause ρ C) τ' ↔ CSat C τ

theorem sat_rename {ρ : Nat → Nat} {F : Cnf} {τ τ' : Assignment}
    (h : ∀ v, τ' (ρ v) = τ v) :
    Sat F τ ↔ Sat (renameCnf ρ F) τ'

theorem sat_rename_forward {ρ : Nat → Nat} {F : Cnf} {τ τ' : Assignment}
    (hag : ∀ v, τ' (ρ v) = τ v) (h : Sat F τ) :
    Sat (renameCnf ρ F) τ'

theorem sat_rename_back {ρ : Nat → Nat} {F : Cnf} {τ' : Assignment}
    (h : Sat (renameCnf ρ F) τ') : Sat F (fun v => τ' (ρ v))

noncomputable def invFun (ρ : Nat → Nat) (_h : Function.Injective ρ) (w : Nat) : Nat
theorem invFun_apply {ρ : Nat → Nat} (h : Function.Injective ρ) (v : Nat) :
    invFun ρ h (ρ v) = v

theorem sat_rename_inv {ρ : Nat → Nat} (hρ : Function.Injective ρ)
    (F : Cnf) (τ : Assignment) :
    Sat F τ ↔ Sat (renameCnf ρ F) (fun w => τ (invFun ρ hρ w))

theorem satis_rename {ρ : Nat → Nat} (hρ : Function.Injective ρ) (F : Cnf) :
    Satis F ↔ Satis (renameCnf ρ F)
```

The fixed-assignment form needs only a total `τ'` with `τ' (ρ v) = τ v`; the
existential form uses injectivity (and `Classical.choice`) to build the inverse
witness.

### 1.2 Clause permutation

```lean
theorem sat_perm {F G : Cnf} (hp : F.Perm G) (τ : Assignment) :
    Sat F τ ↔ Sat G τ
theorem sat_perm_forward {F G : Cnf} (hp : F.Perm G) {τ : Assignment}
    (h : Sat F τ) : Sat G τ
theorem sat_perm_back {F G : Cnf} (hp : F.Perm G) {τ : Assignment}
    (h : Sat G τ) : Sat F τ
theorem satis_perm {F G : Cnf} (hp : F.Perm G) : Satis F ↔ Satis G
```

### 1.3 Duplicates / set semantics

```lean
theorem sat_dup {F : Cnf} {C : Clause} (hm : C ∈ F) (τ : Assignment) :
    Sat (C :: F) τ ↔ Sat F τ
theorem sat_dup_append {F : Cnf} {C : Clause} (hm : C ∈ F) (τ : Assignment) :
    Sat (F ++ [C]) τ ↔ Sat F τ
```

### 1.4 Pinning a fresh variable

```lean
theorem csat_override {C : Clause} {v : Nat}
    (hC : ∀ l ∈ C, l.var ≠ v) (α : Assignment) (b : Bool) :
    CSat C (override α v b) ↔ CSat C α
theorem sat_override {F : Cnf} {v : Nat}
    (hF : ∀ C ∈ F, ∀ l ∈ C, l.var ≠ v) (α : Assignment) (b : Bool) :
    Sat F (override α v b) ↔ Sat F α

theorem sat_pos_pin (α : Assignment) (v : Nat) :
    Sat [[Lit.pos v]] (override α v true)
theorem sat_neg_pin (α : Assignment) (v : Nat) :
    Sat [[Lit.neg v]] (override α v false)

theorem sat_pin_true {F : Cnf} {v : Nat}
    (hv : ∀ C ∈ F, ∀ l ∈ C, l.var ≠ v) :
    Satis (F ++ [[Lit.pos v]]) ↔ Satis F
theorem sat_pin_false {F : Cnf} {v : Nat}
    (hv : ∀ C ∈ F, ∀ l ∈ C, l.var ≠ v) :
    Satis (F ++ [[Lit.neg v]]) ↔ Satis F
```

Both pin theorems are proved in both directions; the freshness hypothesis is
explicit in each statement.

### 1.5 Unused auxiliaries

```lean
noncomputable def merge (k : Nat) (α σ : Assignment) : Assignment

theorem sat_congr_vars {F : Cnf} {β α : Assignment}
    (h : ∀ C ∈ F, ∀ l ∈ C, β l.var = α l.var) :
    Sat F β ↔ Sat F α

theorem satis_unused_aux {F G : Cnf} {k : Nat}
    (hF : PrimCnf k F)
    (hG : ∀ D ∈ G, ∀ l ∈ D, ¬ PrimVar k l.var)
    (hGsat : Satis G) :
    Satis (F ++ G) ↔ Satis F
```

This uses the `PrimVar` / `PrimCnf` machinery of `G1`: `F` only mentions
`Prim` variables; `G` only mentions non-`Prim` (fresh auxiliary) variables;
`merge` keeps `F`'s assignment on `Prim` variables and uses `G`'s witness
elsewhere.

### 1.6 The `rustStyle` instance

```lean
def shift (v : Nat) : Nat := v + 1
theorem shift_inj : Function.Injective shift

def RW : Term → Prop     -- var, const, add (declared word fragment)
def RS : Term → Prop     -- tru, fls, not, eq over RW (declared Bool fragment)

def rustRename (F : Cnf) : Cnf := renameCnf shift F
def rustPerm (F : Cnf) : Cnf := F.reverse
def rustPin (F : Cnf) : Cnf := F ++ [[Lit.pos 0]]

def rustStyle (t : Term) : Cnf :=
  rustPin (rustPerm (rustRename (blast t)))

theorem renameCnf_shift_var {F : Cnf} :
    ∀ C ∈ renameCnf shift F, ∀ l ∈ C, ∃ v, l.var = shift v
theorem rustRename_fresh {F : Cnf} :
    ∀ C ∈ rustRename F, ∀ l ∈ C, l.var ≠ 0
theorem rustPerm_fresh {F : Cnf} :
    ∀ C ∈ rustPerm (rustRename F), ∀ l ∈ C, l.var ≠ 0

theorem satis_rustRename (F : Cnf) : Satis (rustRename F) ↔ Satis F
theorem satis_rustPerm (F : Cnf) : Satis (rustPerm F) ↔ Satis F
theorem satis_rustPin (F : Cnf)
    (h : ∀ C ∈ F, ∀ l ∈ C, l.var ≠ 0) :
    Satis (rustPin F) ↔ Satis F

theorem rustStyle_equiv (t : Term) :
    (∃ τ, Sat (rustStyle t) τ) ↔ (∃ τ, Sat (blast t) τ)
```

`rustStyle_equiv` holds for **every** `Term`; the declared *modelled* fragment is
`RS` (an `eq` over `add`/`var`/`const`, with `tru`/`fls`/`not`), which is
inhabited by a checked `example`. The transformation is exactly the sequence of
lemmas 1–5: shift-renaming, reverse permutation, fresh pin.

## 2. Rust-specific differences: modelled vs not

| `src/native/bitblast.rs` choice | `rustStyle` model | Status |
|---|---|---|
| Fresh-variable numbering (`next`, 1-based) | injective `shift v = v + 1` | modelled as a renaming; `satis_rename` |
| Clause emission order | `List.reverse` | permutation invariance proved; exact order not modelled |
| Duplicate / repeated clauses | `sat_dup`, `sat_dup_append` | invariance proved |
| Constant handling (folded, not pinned) | fresh pin `[[Lit.pos 0]]` | pinning lemmas proved; the fold itself not modelled |
| Top-level assertion `top.neg()` | not modelled; `G1.blast` asserts the positive output and `rustStyle` adds a fresh neutral pin | **NOT modelled** |
| `or` decomposition inside `majority` | not modelled; `G1` gate clause sets are the object language | **NOT modelled** |
| `add`/`sub` gate emitter | `eq` over `RW` (`var`, `const`, `add`) | `add` inside `eq` modelled via `G1.blast`; bare `add`/`sub` uses G1's dummy Bool encoding, real emitter not modelled |
| Unused auxiliaries | `satis_unused_aux` (`Prim` machinery) | proved as an abstract lemma |

## 3. Verbatim verification

### 3.1 Pinned toolchain — `lean --version`

```
Lean (version 4.29.1, x86_64-unknown-linux-gnu, commit f72c35b3f637c8c6571d353742168ab66cc22c00, Release)
```

### 3.2 Pinned toolchain — `lean -o G1.olean G1.lean`

Exit status 0. Output (the `#print axioms` audit inside `G1.lean`):

```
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
```

### 3.3 Pinned toolchain — `LEAN_PATH=. lean Ale01.lean`

Exit status 0. Output (the per-theorem axiom audit at the end of `Ale01.lean`):

```
'Ale01.renameLit_var' does not depend on any axioms
'Ale01.eval_renameLit' depends on axioms: [propext]
'Ale01.csat_renameClause' depends on axioms: [propext, Quot.sound]
'Ale01.sat_rename' depends on axioms: [propext, Quot.sound]
'Ale01.sat_rename_forward' depends on axioms: [propext, Quot.sound]
'Ale01.sat_rename_back' depends on axioms: [propext, Quot.sound]
'Ale01.invFun_apply' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.sat_rename_inv' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.satis_rename' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.sat_perm' depends on axioms: [propext, Quot.sound]
'Ale01.sat_perm_forward' depends on axioms: [propext, Quot.sound]
'Ale01.sat_perm_back' depends on axioms: [propext, Quot.sound]
'Ale01.satis_perm' depends on axioms: [propext, Quot.sound]
'Ale01.sat_dup' depends on axioms: [propext, Quot.sound]
'Ale01.sat_dup_append' depends on axioms: [propext, Quot.sound]
'Ale01.csat_override' depends on axioms: [propext, Quot.sound]
'Ale01.sat_override' depends on axioms: [propext, Quot.sound]
'Ale01.sat_pos_pin' depends on axioms: [propext]
'Ale01.sat_neg_pin' depends on axioms: [propext]
'Ale01.sat_pin_true' depends on axioms: [propext, Quot.sound]
'Ale01.sat_pin_false' depends on axioms: [propext, Quot.sound]
'Ale01.sat_congr_vars' depends on axioms: [propext, Quot.sound]
'Ale01.satis_unused_aux' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.shift_inj' depends on axioms: [propext, Quot.sound]
'Ale01.renameCnf_shift_var' depends on axioms: [propext, Quot.sound]
'Ale01.rustRename_fresh' depends on axioms: [propext, Quot.sound]
'Ale01.rustPerm_fresh' depends on axioms: [propext, Quot.sound]
'Ale01.satis_rustRename' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.satis_rustPerm' depends on axioms: [propext, Quot.sound]
'Ale01.satis_rustPin' depends on axioms: [propext, Quot.sound]
'Ale01.rustStyle_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
```

Every line lists only Lean core axioms (`propext`, `Classical.choice`,
`Quot.sound`) or none. No `sorryAx` appears.

### 3.4 Default toolchain — `lean --version` and `LEAN_PATH=. lean Ale01.lean`

```
Lean (version 4.36.0, x86_64-unknown-linux-gnu, commit 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9, Release)
```

Exit status 0. The only diagnostics are three deprecation warnings
(`dif_pos`/`dif_neg` renamed in 4.36), followed by the same axiom audit:

```
Ale01.lean:138:6: warning: `dif_pos` has been deprecated: Use `dite_eq_left` instead

Hint: Replace the deprecated name:
  d̵i̵f̵_̵p̵o̵s̵d̲i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
Ale01.lean:309:12: warning: `dif_pos` has been deprecated: Use `dite_eq_left` instead

Hint: Replace the deprecated name:
  d̵i̵f̵_̵p̵o̵s̵d̲i̲t̲e̲_̲e̲q̲_̲l̲e̲f̲t̲
Ale01.lean:313:12: warning: `dif_neg` has been deprecated: Use `dite_eq_right` instead

Hint: Replace the deprecated name:
  d̵i̵f̵_̵n̵e̵g̵d̲i̲t̲e̲_̲e̲q̲_̲r̲i̲g̲h̲t̲
'Ale01.renameLit_var' does not depend on any axioms
'Ale01.eval_renameLit' depends on axioms: [propext]
'Ale01.csat_renameClause' depends on axioms: [propext, Quot.sound]
'Ale01.sat_rename' depends on axioms: [propext, Quot.sound]
'Ale01.sat_rename_forward' depends on axioms: [propext, Quot.sound]
'Ale01.sat_rename_back' depends on axioms: [propext, Quot.sound]
'Ale01.invFun_apply' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.sat_rename_inv' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.satis_rename' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.sat_perm' depends on axioms: [propext, Quot.sound]
'Ale01.sat_perm_forward' depends on axioms: [propext, Quot.sound]
'Ale01.sat_perm_back' depends on axioms: [propext, Quot.sound]
'Ale01.satis_perm' depends on axioms: [propext, Quot.sound]
'Ale01.sat_dup' depends on axioms: [propext, Quot.sound]
'Ale01.sat_dup_append' depends on axioms: [propext, Quot.sound]
'Ale01.csat_override' depends on axioms: [propext, Quot.sound]
'Ale01.sat_override' depends on axioms: [propext, Quot.sound]
'Ale01.sat_pos_pin' depends on axioms: [propext]
'Ale01.sat_neg_pin' depends on axioms: [propext]
'Ale01.sat_pin_true' depends on axioms: [propext, Quot.sound]
'Ale01.sat_pin_false' depends on axioms: [propext, Quot.sound]
'Ale01.sat_congr_vars' depends on axioms: [propext, Quot.sound]
'Ale01.satis_unused_aux' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.shift_inj' depends on axioms: [propext, Quot.sound]
'Ale01.renameCnf_shift_var' depends on axioms: [propext, Quot.sound]
'Ale01.rustRename_fresh' depends on axioms: [propext, Quot.sound]
'Ale01.rustPerm_fresh' depends on axioms: [propext, Quot.sound]
'Ale01.satis_rustRename' depends on axioms: [propext, Classical.choice, Quot.sound]
'Ale01.satis_rustPerm' depends on axioms: [propext, Quot.sound]
'Ale01.satis_rustPin' depends on axioms: [propext, Quot.sound]
'Ale01.rustStyle_equiv' depends on axioms: [propext, Classical.choice, Quot.sound]
```

### 3.5 `sorry` scan

Command:

```
grep -nE '\bsorry\b|\badmit\b|^\s*axiom |\bunsafe\b|native_decide' Ale01.lean
```

Output (the two matches are the file-header comment; **no match is in a
proof**):

```
49:  Lean 4 core only: no Mathlib, no `lake`, no `sorry`, no `admit`, no `axiom`,
50:  no `unsafe`, no `native_decide`.
```

### 3.6 `Tnps.lean` unchanged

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

### 3.7 `git status --short`

The generated `G1.olean` was deleted after the build; no `.olean`/`.ilean`
remains.

## 4. What this does NOT establish

**(a) The Rust emitter is not proved to produce these clauses.** No function in
`src/native/bitblast.rs` is transcribed; `rustStyle` is a transformation of
`G1.blast`, not of the Rust `Blaster`.  ALE.09 remains the only route to a
statement about the executable.

**(b) No byte-level identity.** Clause order, variable numbering, gate-clause
decomposition, and the constant/top handling of the Rust encoder are not shown
to agree with `G1` (or with `rustStyle`) on the emitted lists.

**(c) `top.neg()` is not modelled.** `G1.blast` asserts the positive output
literal; `rustStyle` appends a fresh satisfiability-neutral pin.  The theorem is
an equivalence of satisfiability, not of the asserted top polarity.

**(d) The real adder/subtractor and `majority`/`or` emitters are not modelled.**
`G1.blast` handles a bare `add`/`sub`/`var`/`const` with its dummy Boolean
encoding; the real adder proofs live in `G1.blastAdd`/`G1.blastSub` and are not
connected to `rustStyle`.  Only the declared Boolean fragment `RS` is the
modelling claim.

**(e) No claim about the binary.** Nothing here says the compiled `tekmerion`
binary or its DIMACS output is correct; that is the ALE.09 refinement.

## 5. Final `git status --short`

```
?? research/receipts/ale01-encoder-correspondence.md
?? verification/tnps/Ale01.lean
```
