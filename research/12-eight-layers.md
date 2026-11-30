# 12 — The eight-layer contract (XI.D.1)

Complexity increases outward; trust decreases outward. Each layer states its purpose, its trust
boundary, the artefacts that exist today, and the conformance standard a check must meet. "Exists"
means code or a receipt in this repository; "gap" means nothing yet.

- **Date:** 2026-11-30
- **Companions:** `06-TNPS-CHARTER.md`, `08-TNPS-SEMANTICS.md`, `07-ASSURANCE-FRONTIER.md`.

---

## 01 — Eternal nucleus

**Purpose.** The mathematics that is expected to outlast the implementation.

**Trust boundary.** Trusted: the definitions and the soundness statements. Nothing about silicon,
toolchains or people is here.

**Exists.** `08-TNPS-SEMANTICS.md` v0.1: terms, CNF/LRAT/certificate grammars, the acceptance
relation, five rules, assumptions A1–A8. The residue/carry identities are in `tools/bridge*.ml`
and the receipts (`lxiv`, `lxxii`).

**Conformance standard.** A change to a rule, a grammar production or an acceptance condition bumps
the document version and is recorded. **Status: partial** (versioned text exists; no independent
proof of the metatheory).

## 02 — Proof calculus

**Purpose.** The derivability relation the checker implements.

**Trust boundary.** Trusted: the five rules (`refl`, `sym`, `trans`, `congr`, `bitblast`). The SAT
solver and the trimming pass are untrusted; only the checked RUP/LRAT replay is inside.

**Exists.** `src/native/check.rs` (the only constructor of `Theorem`), `src/native/lrat.rs`
(strict RUP checker), `src/native/cert.rs` (canonical certificate).

**Conformance standard.** No unchecked inference (IX.11); exact theorem identity (IX.13); fail
closed on malformed input. **Status: partial** — the code enforces these; the metatheorem
`Check = Accept ⟹ F ⊢ J` is not proved (G1–G3 open).

## 03 — Semantic verification

**Purpose.** The bridge from a machine state or a word formula to the logic, so that a theorem is
about the program, not only about a formula.

**Trust boundary.** Untrusted: lowering, bit-blasting, rewrites, abstraction. Their **outputs** are
checked; the transformations themselves are not proved (IX.15).

**Exists.** `src/native/bitblast.rs` (deterministic Tseitin), closed by checked LRAT; the HOL
`bridge.ml` routes (borrow, folded, seeded) with kernel-checked residue certificates.

**Conformance standard.** A mutated decoder/encoder must be rejected at the semantics boundary
(X.4). **Status: gap** for the native route (no instruction semantics); partial for the HOL route
(the kernel checks the residue, but the simulation glue is partly transcribed).

## 04 — Accelerated computation

**Purpose.** Faster checking without new trust.

**Trust boundary.** Untrusted: every accelerated path. It may only *propose*; the scalar reference
decides.

**Exists.** Nothing beyond the scalar checker; `src/native/reference.rs` is a test-only oracle, not
the mandatory reference path.

**Conformance standard.** Every accelerated path agrees with the scalar reference on a corpus
(equivalence tests, not assertions); deterministic verdicts across backends. **Status: gap.**

## 05 — Verified execution

**Purpose.** The compiled checker behaves like the specified one.

**Trust boundary.** Trusted: the compiler/runtime only to the extent the refinement claim covers
them; today they are assumed (IX.16, G3).

**Exists.** The Rust checker and its 79-test differential suite; a Lean development for the
abstract logic (`verification/tnps/Tnps.lean`, G4).

**Conformance standard.** A machine-checked refinement from the abstract checker to the executing
code, or a verified extraction. **Status: gap.**

## 06 — Adversarial verification

**Purpose.** Resistance to hostile input and hostile code.

**Trust boundary.** Untrusted: every test generator, fuzzer and mutant. Their *findings* are
evidence, never authority.

**Exists.** `tests/native.rs` (19 tamper cases), `tests/native_semantics.rs` (differential, fuzz,
bit-flip), four refusal-site mutation harnesses, `tests/portability_scan.rs`, the native 19-case
tamper suite.

**Conformance standard.** Refusal-site mutation score 1.0 across the whole TCB; one miss halts
certification. **Status: partial** — the native checker's refusal sites are not yet covered by a
refusal-site campaign (O9.3 remainder).

## 07 — Assurance authority

**Purpose.** The court: who may label a result, and on what evidence.

**Trust boundary.** The label is not truth; it records which trials passed and which failed.

**Exists.** `06-TNPS-CHARTER.md` §10 (one label, exact language), `annex-a-ordeal-map.md`,
`receipts/ordeal-triage.md`, `defeater-ledger.json` (9 claims, 8 open).

**Conformance standard.** Only a theorem passing every Ordeal trial is `TEKMERION-CERTIFIED`; the
defeater ledger is non-empty and printed. **Status: partial** — the ledger and the map exist; no
theorem is certified, and C.1–C.5, C.7, C.9 are institutional.

## 08 — Continuity

**Purpose.** The result survives the people and machines that produced it.

**Trust boundary.** None: continuity is about preservation, not validity.

**Exists.** Plain versioned text (`08` v0.1), content-addressed fixtures, receipts, freeze tags.

**Conformance standard.** Re-implementation from the written spec reaches identical verdicts
(O14.2); archived with persistent identifiers (O14.3); multi-family digest renewal (O21). **Status:
gap** — O14.2/O14.3/O21 need external parties.

---

## What this contract establishes

It fixes the order of authority: the nucleus and the calculus decide; semantics and acceleration
only propose; execution is trusted only as far as a refinement proof reaches; the court labels; and
continuity preserves. It names, per layer, the artefact that exists and the standard that does not.

It does **not** claim any layer is verified. The layers with code (02, 03, 06, 07) are partial; the
layers whose standard is a proof or an external party (04, 05, 08) are gaps.
