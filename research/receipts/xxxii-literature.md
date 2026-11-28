# XXXII.4 — literature grounding for the levers (targeted, not a survey)

- **Date:** 2026-11-28
- **Purpose:** name the closest prior art for each mechanism the programme is now using, state what is
  standard and what is the *inversion* Tekmerion is testing, and record what was searched. This is a
  working note for `XXXII.4`/`XXXIII`, not a novelty claim.
- **Searches run:** arXiv API (`all:"proof term" AND all:"sharing"`, `all:"proof compression"`,
  `all:"hash-consing" AND all:"proof"`, `all:"frame rule" AND all:"machine code"`), plus the
  references below. The frame-rule+code query returned no hits; the relevant work is in the
  separation-logic and verified-kernel literature, cited from knowledge, not from that query.

## The levers and their nearest prior art

### 1. Proof-DAG sharing by theorem identity (the aggregate cache, `XXXII.2`)

**Standard.** LCF-style provers build proofs as values and a derived theorem can be reused at zero
marginal inference cost; proof terms are DAGs, not trees (Gordon–Milner–Wadsworth, *Edinburgh LCF*,
1979). Compiler CSE is the same idea over expressions (Cocke, 1970; Cooper–Torczon, *Engineering a
Compiler*). Resolution-proof compression (Gorzny–Postan–Woltzenlogel Paleo, arXiv:1804.06531;
RecyclePivots) removes redundant inferences from a *given* proof.

**Inversion tested here.** Instead of compressing a proof tree after the fact, the *producer* keeps
the constructed theorem and reuses it at a use site, guarded by a checked hypothesis-containment
condition (`hyp ⊆ context`). The kernel still re-checks the use; the gain is that the construction is
not repeated. This is CSE at the level of derivations, with the reuse licence stated as a proof
obligation rather than assumed.

### 2. Static frame invariant (`XXXII.3`)

**Standard.** The frame rule of separation logic (Reynolds, *Separation Logic*, 2002; Ishtiaq–O'Hearn
2001) and local reasoning (Berdine–Calcagno–O'Hearn, smallfoot) prove a program's footprint once and
frame it. For machine code, the seL4 line of work (Tuch–Klein–Norrish, *Types, Bytes and Separation
Logic*, 2007) applies separation logic to ARM.

**Inversion tested here.** The current engine *merges* a `MAYCHANGE` frame incrementally and
canonicalises it per step. The proposal computes the program's write set statically from the decoded
instructions, starts from that fixed frame, and proves per step only *containment* (`writes ⊆ F`),
relying on a checked `F ∘ F = F` for the frame type. The obligation moves from "compose correctly at
every step" to "the program's writes are inside a set computed once".

### 3. Interned component identity (`XXXII.4.3`)

**Standard.** Hash-consing/interning of terms is pervasive: Lean 4's `Expr` is hash-consed
(de Moura–Ullrich, *The Lean 4 Theorem Prover and Programming Language*, CADE 2021); Coq shares
`Constr` subterms. HOL Light terms are already hash-consed; the *component keys* in the liveness/frame
engine are not.

**Inversion tested here.** Intern the keys and use them as cache identity, replacing linear
`exists`/`aconv` scans and making cache scope explicit. This is an engineering change, not a new idea.

### 4. Library diet by import closure, inverted against the spent manifest (`XXXII.4.4`)

**Standard.** Proof-library minimisation by dependency closure is the OpenTheory model (Hurry, *The
OpenTheory Standard Theory Library*, NASA FM 2011): an article imports a named set of theorems, and
the import closure is the deliverable. Proof-carrying code (Necula, 1997) makes the certificate carry
its own dependencies.

**Inversion tested here.** Tekmerion already records a **spent manifest** and a **proof-object import
list**. The deletable set is the *complement* of the union of those closures: keep all OCaml code
(free) and only the proved theorems that the object actually imports. The diet is computed from the
artefact, not guessed from a module boundary.

### 5. Selector as a typed piecewise-affine op (`XXXII.4.5`)

**Standard.** If-conversion turns control dependence into predicated data flow (Allen–Kennedy, 1987);
LLVM's `select` and predication are the same idea. In verification conditions, `ite` is either case-
split or encoded arithmetically.

**Inversion tested here.** Keep `r = q·x + (1−q)·y`, `q = bitval b`, as a *typed* IR node. Do not
expand it into nonlinear polynomial arithmetic (which leaves the linear certificate engine) and do not
split on it at entry (which multiplies branches). Split once, late, at the selector.

### 6. Parametric facts (proof-level let-generalisation) (`XXXII.4.6`)

**Standard.** Hindley–Milner let-generalisation is the type-level analogue; in proof engineering the
analogue is proving a lemma for a schematic variable and instantiating it.

**Inversion tested here.** Prove the carry-bound fact for a *symbol* bounded by the aggregate once,
and instantiate it per carrier, instead of one concrete proof per carrier.

### 7. Proof slicing (`XXXII.4.7`)

**Standard.** Keep only the antecedents in the chosen certificate's support; the sparse-Farkas path
already does this (support ≤ 3). The broader idea is dependency-directed selection of premises.

## What is *not* claimed

- None of these mechanisms is new in isolation. The claim under test is that combining them in a
  proof *producer* — sharing checked theorems, computing state facts statically, and replaying
  certificates — beats an expert hand-written proof on primitive-inference count under a stated
  accounting. That claim is now measured for `neg` and `add` (`xxxiii-win.md`), and not for `sub`.
- No historical-priority claim is made for this machine-code theorem. Automated systems have found
  shorter proofs than human-authored ones before (for example GPT-f on Metamath).

## References (as used above)

- M. Gordon, R. Milner, C. Wadsworth, *Edinburgh LCF*, LNCS 78, 1979.
- J. C. Reynolds, *Separation Logic: A Logic for Shared Mutable Data Structures*, LICS 2002.
- S. Ishtiaq, P. O'Hearn, *BI as an Assertion Language for Mutable Data Structures*, POPL 2001.
- J. Berdine, C. Calcagno, P. O'Hearn, *Smallfoot*, 2005.
- H. Tuch, G. Klein, M. Norrish, *Types, Bytes, and Separation Logic*, POPL 2007.
- L. de Moura, S. Ullrich, *The Lean 4 Theorem Prover and Programming Language*, CADE 2021.
- J. Hurry, *The OpenTheory Standard Theory Library*, NASA Formal Methods 2011.
- G. Necula, *Proof-Carrying Code*, POPL 1997.
- F. Allen, K. Kennedy, *Automatic Translation of Fortran Programs to Vector Form*, TOPLAS 1987.
- J. Gorzny, E. Postan, B. Woltzenlogel Paleo, *Partial Regularization of First-Order Resolution
  Proofs*, arXiv:1804.06531.
- J. Alama, *Proof Identity for Mere Mortals*, arXiv:1403.0641.
- J. Cocke, *Global Common Subexpression Elimination*, SIGPLAN Symposium 1970.
- K. Cooper, L. Torczon, *Engineering a Compiler* (CSE, LICM).
