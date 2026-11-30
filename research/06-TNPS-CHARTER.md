# 06 — TNPS Charter

**Tekmerion Native Assurance.** A map from each external authority to the requirement it supplies,
and from each requirement to the artefact that answers it. This is a charter, not a claim of
certification. Normative standards, evolving drafts and research precedents are kept separate, and
every row states whether its source is verified in this repository or cited only.

- **Date:** 2026-11-30
- **Companions:** `08-TNPS-SEMANTICS.md` (native logical core), `09-TQL1-OBJECTIVES.md`
  (DO-330 objective map), `05-FRONTIER-FACTS.md`, `00-VERDICT.md`.
- **Rule of reading:** "met" means an artefact exists and is cited here; "partial" names the gap;
  "gap" means nothing yet. No row is "met" because a document says so.

---

## 1. The trust boundary (IX.1–IX.4)

| # | Requirement | Where it lives | Status |
|---|---|---|---|
| IX.1 | The native verifier declares its own verdict without HOL Light present; HOL Light may confirm, not confer truth | `src/native/check.rs`: *"There is no process spawning, no filesystem access, and no network access on this path."* Verdicts in `research/receipts/ix42-native*`, `ix43-tcb.md`, `ix54*` | **met** |
| IX.2 | No GPU kernel, SAT/SMT/CAS engine, model, optimizer, worker or adapter extends the trusted calculus; they propose, the checker accepts | the five-rule calculus in `src/native/check.rs`; bit-blasting is closed only by a checked RUP LRAT derivation | **met** by architecture |
| IX.3 | Exactly one public top grade, **Tekmerion Sealed**, with native check + complete dependency closure + independent recheck + provenance + policy; lower states never carry the label | sealed manifests `ix53-sealed-manifest.json`, `ix54-sealed-manifest.json`; `src/tools/sealed_court.rs` | **partial** — the grade exists in receipts and the sealed-court builder; a single enforced label policy is not in code |
| IX.4 | Rigor is the strength of the proven guarantee plus the completeness of assumptions, not a test count | this charter; `00-VERDICT.md` | **adopted** |

The centre of gravity is deliberately native. HOL Light, OpenTheory, Dedukti, Lean and Rocq are
*observers and export targets*, never sources of native truth.

## 2. Authorities and the requirement each supplies (IX.5)

Legend: **normative** = a standard setter's requirement; **draft** = not adopted, may change;
**precedent** = published research or a peer system from which a requirement is borrowed.

| Authority | Type | Requirement it supplies | Receipt status |
|---|---|---|---|
| DO-178C / DO-333 / DO-330 | normative | tool qualification, formal-methods supplement, tool life-cycle objectives | **cited only**; objective map in `09-TQL1-OBJECTIVES.md`, standards not fetched here |
| NASA-STD-8739.8B; 8739.8C draft (2026-11-05) | normative / **draft** | software assurance; the draft is evolving and is not adopted | **cited only**; treat 8739.8C as draft |
| ECSS-E-ST-40C Rev.1; ECSS-Q-ST-80C Rev.2 (2025-04-30) | normative | space-software engineering and product assurance | **cited only** |
| Common Criteria EAL7 | normative | formally verified design and testing | **cited only** |
| ARP4754B | normative (systems) | systems-context development assurance, not tool certification | **cited only** |
| Candle / CakeML / CakeLPR / CakePB | precedent | end-to-end soundness down to machine code; verified checkers | **cited only** (no receipt here) |
| seL4 / CompCert | precedent | machine-checked functional correctness and refinement | **cited only** |
| OpenTheory / Dedukti | precedent | proof export and cross-kernel translation | **cited only** |
| SLSA / in-toto / Sigstore | normative (supply chain) | provenance, signed steps, identities | **cited only** |
| NIST SP 800-193 / NIST SSDF | normative | platform firmware resiliency; secure software development | **cited only** |
| GSN community standard | normative (assurance case) | goal-structuring notation for the assurance argument | **cited only** |
| CUDA / Compute Sanitizer / GPUVerify / Kontroli | precedent | GPU fault models and device-error handling | **cited only** |
| online LRAT checking | precedent | checked refutations at scale | **verified in-repo**: `src/native/lrat.rs`, `tools/csat_lib.ml` |

**What this table does and does not say.** It says which requirement is being answered and whether
the source has been checked here. It does **not** say the standards have been met. The standards
are largely paywalled or normative text; none was fetched in this session, and a requirement whose
source is "cited only" must not be described as complied with.

## 3. Contracts (IX.6–IX.10)

| # | Contract | Status |
|---|---|---|
| IX.6 | **Native logic** — types, terms, inference rules, definitions, foundations | **written**: `08-TNPS-SEMANTICS.md` specifies the abstract system; it explicitly does not claim the Rust implementation is verified |
| IX.7 | **Execution semantics** — instructions, memory, control flow, concurrency, arithmetic, faults | **gap**: the native core checks bit-blasted word propositions, not an instruction semantics; what a native proof establishes about a *program* is not yet contracted |
| IX.8 | **Proof certificates** — inference DAG, local witnesses, premise references, canonical encoding, hash domains, no implicit coercion, no executable payload | **partial**: `src/native/cert.rs` implements a canonical certificate with digests and refuses malformed fields; the canonical-encoding contract is not written as a separate document |
| IX.9 | **Assurance manifests** — artifact/semantics/checker digests, dependencies, provenance, independent results, policy version, assumptions | **partial**: sealed manifests exist (`ix53`, `ix54`); the field contract is not yet normative |
| IX.10 | **Soundness target** `Check_TNPS(E, C, P) = Accept ⟹ E ⊨ P` | **gap**: implementing the checker and proving the implication are separate tasks; only the former exists |

## 4. The thirteen acceptance laws (IX.11–IX.23)

| Law | Meaning | Where answered | Status |
|---|---|---|---|
| IX.11 | No unchecked inference | `src/native/check.rs` (five rules, the only constructor of `Theorem`) | met for the native core |
| IX.12 | Complete dependency closure | benchmark `OK` uses inherited `CHEAT_TAC`; native certificates have no such context | **gap** for benchmark claims (IX.47) |
| IX.13 | Exact theorem identity | `Theorem` fixes proposition and digest; `tests/native.rs` | met for the native core |
| IX.14 | Exact program identity (bytes + ISA + environment digest) | no native instruction-level theorem yet | **gap** |
| IX.15 | Verified semantic transformations | bit-blasting is closed by checked LRAT; the transformation itself is not verified in a proof assistant | **partial** |
| IX.16 | Formally established checker soundness (parser and executable refinement long-term) | not proved | **gap** (IX.10) |
| IX.17 | Independent acceptance (a substantively independent implementation) | `src/native/reference.rs` is a **test oracle**, explicitly not a second product | **partial** |
| IX.18 | Deterministic verdicts across scalar/SIMD/AVX2/AVX-512/multicore/CUDA | scalar only | **partial** |
| IX.19 | Fail closed on malformed input, missing dependencies, unsupported semantics, overflow, resource exhaustion, disagreement | `src/native/mod.rs` error enum (`MalformedCertificate`, LRAT errors); negative tests in `tests/native.rs` | **partial** |
| IX.20 | Adversarial resistance (differential, property-based, fuzzing, mutation, negative proofs) | `tests/native_semantics.rs` differential tests; mutation harnesses in `src/tools/mutate*` | **partial** |
| IX.21 | Reproducible evidence (binary, provenance, policy, versions, offline) | receipts and digests; `.bench` excluded; CI | **partial** |
| IX.22 | Explicit residual assumptions (hardware, faults, OS, privilege, environment, foundations) | not published as one list | **gap** |
| IX.23 | Independent governance for trusted-rule changes | not implemented | **gap** |

## 5. Acceleration — evidence, never authority (IX.24–IX.28)

The rule is that an accelerated path may only *agree* with the scalar reference, never define truth.

- **IX.24** mandatory portable scalar reference checker: `src/native/reference.rs` is a deliberately
  naive differential oracle, **not** the mandatory reference path. **partial.**
- **IX.25** SIMD/AVX2/AVX-512: absent. **gap.**
- **IX.26** blocked multicore replay: absent. **gap.**
- **IX.27** CUDA two-mode: absent. **gap.**
- **IX.28** fault-injection campaign: mutation harnesses exist for Rust guards, not for certificate
  blocks/messages. **partial.**

## 6. Adapters are observations, not truth (IX.29–IX.32)

Export/import exists (`src/bin/holtrace_import.rs`, `src/episteme/import.rs`), but no OpenTheory or
Dedukti translator is implemented. A foreign acceptance is an observation record, never a native
theorem. **IX.29–IX.32: gap** (no translator to attest).

## 7. Assurance case and adversarial matrix (IX.33–IX.41)

- **IX.33** attack matrix as conformance tests: partial (negative tests, mutation harnesses).
- **IX.34** machine-readable assurance case: `09-TQL1-OBJECTIVES.md` is the objective map; not
  machine-readable. **partial.**
- **IX.35** state that a proof cannot show a specification reflects the true intent: **adopted**
  here.
- **IX.36–IX.39** provenance, reproducible builds, offline verification, stable grammar:
  partial/gap.
- **IX.40** `research/07-ASSURANCE-FRONTIER.md`: **not written**.
- **IX.41** audited dominance, never a universal superlative: **adopted**; every claim in this
  repository is scoped to a revision, mode and budget.

## 8. Milestones and current gaps

The milestones (IX.42–IX.46) are ordered as: semantic core → independent acceptance → accelerated
fabric → evaluated standard → decisive independence test. The current honest position:

1. **The native core exists and checks its own verdicts** (`src/native`, receipts `ix42`–`ix43`).
2. **Soundness is not proved** (IX.10/IX.16): the checker is written, the implication is not.
3. **No native instruction-level theorem** (IX.7/IX.14): the core is word-formula level.
4. **No independent second implementation** in production (IX.17).
5. **No acceleration** (IX.25–IX.27).
6. **The assurance case is an objective list with gaps**, not a certification.

The gaps IX.47–IX.49 (benchmark `OK` is under inherited `CHEAT_TAC`; P-384 glue is
`DEVELOPMENT_ONLY`; the Rust tree is an evidence layer, not a kernel) are all consistent with this
charter and are not softened here.

---

## 10. Certification language (O12.3)

The permitted phrases for Tekmerion itself are **"qualification-ready against DO-330 TQL-1
objectives"** and **"assurance case with gaps"**. "Qualified" and "certified" are not permitted
for Tekmerion.

A *theorem* may carry **`TEKMERION-CERTIFIED`** only after every Ordeal trial (O1–O14) passes for
that theorem. No current theorem is `TEKMERION-CERTIFIED`; the correct label is
`SCOPED_ACCEPTED [failed: …]` with the failures named.

## 11. Eternal vs empirical (O15)

Claims in this repository are split by what can outlast us:

- **Eternal:** the mathematics — the five rules, their soundness statements, the residue and
  carry identities, the theorem statements. These are presented as mathematics and are expected
  to outlast the implementation.
- **Empirical / dated:** claims about silicon, toolchains, benchmark revisions, model versions,
  timings, counts and people. Every such claim names its date, revision and environment and is
  never presented as timeless. A benchmark number without its revision is a bug; a timing
  without its machine is not evidence.

A claim that mixes the two (for example, "the proof is correct" without naming the kernel and
semantics it was checked against) is split before it is reported.

## What this charter does not claim

It does not claim any standard is met, that the checker is sound, that the implementation refines
the specification, or that Tekmerion has an independent acceptance path. It claims only the mapping:
each authority's requirement, the artefact that answers it today, and the gap where none does.
