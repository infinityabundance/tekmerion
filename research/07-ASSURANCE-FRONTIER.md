# 07 — Assurance frontier

A register of the dimensions on which an independent verification platform competes, the strongest
guarantee known from the cited literature, what Tekmerion has today, and the evidence that would
match or exceed it. This is a register, not a ranking: the dimensions are not commensurable and no
column is a universal score.

- **Date:** 2026-11-30
- **Companions:** `06-TNPS-CHARTER.md` (authority → requirement), `01-PRIOR-ART.md` (citations),
  `05-FRONTIER-FACTS.md`, `04-NOVELTY-REGISTER.md`.
- **Trusted path (decision):** if the chain stays green, the authoritative verdict for a certificate is the compiled Lean checker's, not the Rust checker's; a certificate counts only when Lean accepts it — see `decision-lean-checker-as-trusted-path.md`.

## How to read

- **Strongest known (cited):** the state of the art as cited in `01-PRIOR-ART.md` /
  `05-FRONTIER-FACTS.md`. Items marked *cited* were **not** independently fetched in this session;
  they are named so a reader can check them, not asserted as measured here.
- **Tekmerion today:** backed by a code path or a receipt in this repository.
- **To match / exceed:** the specific evidence that would settle the dimension, not a slogan.

## The register

| # | Dimension | Strongest known (cited) | Tekmerion today | Evidence to match / exceed |
|---|---|---|---|---|
| 1 | Kernel soundness to executable | **Candle**: end-to-end soundness reaching machine code *(cited)* | `src/native/check.rs`: five rules, a `Theorem` with no public constructor, but **not verified**; 2/4 gaps discharged for the model (G4 in Lean, `verification/tnps/Tnps.lean`; G1 for the modelled encoder, `verification/tnps/G1.lean`), G2 partial (`G2.lean`, LRAT grammar only) | a machine-checked refinement from the abstract checker to the executing code (IX.10/IX.16) |
| 2 | Certificate rigor | **cake_lpr / CakePB**: verified LRAT / proof checkers *(cited)* | `src/native/lrat.rs` is a strict RUP/LRAT checker, unverified; G4 only for the abstract logic | verify `lrat.rs` or link it to a verified checker |
| 3 | Binary correctness | **seL4**: machine-checked functional correctness of an OS kernel *(cited)* | no native instruction-level theorem; the native core is word-formula level | a native instruction semantics and one non-transcribed program theorem (IX.7/IX.14) |
| 4 | Compiler semantics | **CompCert**: verified C compiler *(cited)* | no compiler in the TCB for the HOL route; `rustc` is not in the pipeline | a verified translator, or a route with no compiler |
| 5 | Parallel checking | **Kontroli**, verified compositional checking, online LRAT *(cited)* | none | blocked DAG replay with checked joins and deterministic IDs (IX.26) |
| 6 | Interoperability | **OpenTheory / Dedukti** *(cited)* | importers exist (`holtrace_import`, `episteme/import`); no exporter | a checked export plus a meaning-preserving translator (IX.29/IX.30) |
| 7 | Lifecycle | **DO-333 / NASA / ECSS** *(cited; normative)* | objective map only (`09-TQL1-OBJECTIVES.md`) | traceability to a single baseline and independent review |
| 8 | Supply chain | **SLSA / in-toto / Sigstore** *(cited; normative)* | digests and receipts | signed provenance of the **exact** checking program (IX.36) |
| 9 | Fault resilience | GPU fault models: CUDA memcheck, GPUVerify, Kontroli *(cited)* | mutation harnesses for Rust guards only | a fault-injection campaign over certificate blocks, memory and messages (IX.28) |
| 10 | Native checker speed | **HOLTrace C 292 ms / 46.4 MB** on the common-source derivation *(Tekmerion measurement)* | **673 ms / 141.5 MB** — 2.305× slower, proof object 20.48 MB vs 25.65 MB (20 % smaller) | parity at equal accepted theorems, then 2–5× faster; measured in `research/receipts/` (KF.02/IX.87) |
| 11 | Arithmetic proof construction | Tekmerion's **own** historical route is the comparator here, not an external one | **112.66× strict reduction on P-521** (3,745,339 vs 421,975,664); folded/borrow/seeded routes on Curve25519; no regression on the three old tasks | a matched external comparison; the result is against the historical SAT route, not a competitor |
| 12 | Autonomous coverage | **s2n-bignum-bench** baseline 5/898 FC (poster abstract) and Tekmerion's recorded 36/898 upstream coverage | recorded coverage only; no sealed held-out run | a sealed, isolated held-out run with a tagged freeze (R5/K1″) |

## Two native substrates, two soundness obligations

"Native" names two checkers that share a repository, not a kernel. They are separate substrates
and their soundness obligations do not transfer.

- **Native word-logic/LRAT checker** — `src/native/{logic,bitblast,lrat,cert,check}.rs`. It
  accepts typed word formulas by deterministic Tseitin blasting to CNF, checks a RUP/LRAT
  refutation, and checks a canonical certificate DAG. Its named obligations are **G1**
  (bit-blaster equivalence), **G2** (parser refinement) and **G3** (executable-level
  refinement); all three are open. **G4** (machine-checked lemmas) is discharged only for the
  abstract logic, not for the executable (`08-TNPS-SEMANTICS.md` §12). Register rows 1–2 are
  scoped to this substrate.
- **Native HOL proof-object checker** — `src/tools/proof_object.rs` (front end
  `src/bin/proof_object.rs`). It replays HOL Light primitive-inference DAGs. Its soundness rests
  on different components: `alpha_eq` (binder-aware equality), `vsubst` (capture-avoiding
  substitution in HOL's `rev_assocd` order), and type-extension witness consistency
  (`TypeExtensionMismatch`), alongside axiom and definition authorisation. These are HOL-kernel
  obligations; **G1–G3 say nothing about them**. This checker is explicitly **not on the native
  verdict path** (`src/tools/mod.rs`).

Progress is therefore not transferable. A discharged bit-blaster lemma is not evidence that
`alpha_eq` is sound; a tested `alpha_eq` is not evidence of parser refinement. Each register row
names the substrate it describes, and neither column inherits the other's progress.

## What Tekmerion's own measurements support

Only dimensions 10 and 11 have same-workload measurements produced here:

- **10** is a like-for-like replay of one identical 872,821-inference derivation with zero imports:
  HOLTrace vs Tekmerion, with the object sizes reported alongside.
- **11** is a strict primitive-inference count against Tekmerion's own historical route, with the
  P-521 result measured five times consistently. It is **not** a comparison to an external system.

Everything else in the register is either a code path that exists but is unverified, or a cited
target that has not been matched.

## What this register does not say

It does not rank Tekmerion above or below any system overall. It does not claim any standard is
met. It does not treat a cited state of the art as measured here. Where the evidence is a receipt
in this repository, the receipt is named; where it is a citation, the row says *cited*.
