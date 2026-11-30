# 15 — Issuance gates G01–G15 (XI.H.3)

A normative registry of the gates an issuance must clear, with a falsifiable evidence requirement and
a total applicability rule for each. Machine-readable companion: `research/issuance-gates.json`,
validated by `tests/issuance_gates.rs`.

- **Date:** 2026-11-30
- **Companions:** `06-TNPS-CHARTER.md` §10–§11, `07-ASSURANCE-FRONTIER.md`,
  `12-eight-layers.md`, `13-semantic-constitution.md`, `14-fault-model.md`,
  `assumptions.json`, `fault-model.json`, `trust-graph.json`.

## 1. Policy

1. Issuance requires **every applicable gate**. A failed gate fails issuance; there is no partial
   pass and no "mostly satisfied".
2. **No score compensates for a failed gate.** Gates are not commensurable, and no tally, average,
   weighting or aggregate substitutes for a missing receipt.
3. **No gate may be waived and keep the label.** Suppressing a gate converts an issuance into a
   non-issuance; it does not preserve the label.
4. A `not_applicable` status is itself auditable: it requires a written rationale naming the
   condition that discharges it, and the condition must be one of the declared `applies_unless`
   values.
5. Status is a citation convention, not a theorem. `satisfied` means the cited receipt exists and
   answers the gate's evidence requirement, not that anything has been proved beyond what the
   receipt says.

Applicability is total: every gate is either `{"kind":"always"}` or
`{"kind":"unless","condition":…}` with the condition drawn from the registry's declared
`applies_unless` list:

| condition | meaning |
|---|---|
| `no_subject_claim` | the claim names no concrete subject, so adequacy of a statement about a subject cannot be assessed |
| `no_exported_artefact` | no artefact is exported to outlive this environment, so there is nothing to preserve |
| `no_receipt` | no receipt is issued, so there is no recorded result whose continuing validity must be tracked |

## 2. The gates

| id | dimension | question | applicability | status |
|---|---|---|---|---|
| G01 | identity | Does the theorem identify its proposition, bytes, checker binary and semantics version exactly? | always | partial |
| G02 | grammar | Does the parser accept exactly the canonical language, with a proved refinement? | always | partial |
| G03 | logic | Does an accepted derivation entail a valid proposition? | always | satisfied (abstract model only) |
| G04 | foundations | Are axioms and encodings explicit, minimal and machine-checked to the scope claimed? | always | partial |
| G05 | semantics | Is there a written, subject-scoped semantics including its declared gaps? | always | partial |
| G06 | adequacy | Does the formal statement express the intended claim about the intended subject? | unless `no_subject_claim` | partial |
| G07 | implementation | Does the compiled executable refine the abstract acceptance relation? | always | unsatisfied |
| G08 | independence | Is the result rechecked by a substantively independent implementation? | always | unsatisfied |
| G09 | fault integrity | Under the declared fault model, is every check correct or a refusal? | always | partial |
| G10 | adversarial scrutiny | Has a hostile campaign left no unexplained survivor? | always | partial |
| G11 | resource integrity | Is checking bounded with distinct outcomes, so exhaustion is never an acceptance? | always | partial |
| G12 | provenance | Is the exact checking program bound by signed provenance, not assertion? | always | partial |
| G13 | preservation | Does a capsule preserve judgement, derivation and interpreter for later replay? | unless `no_exported_artefact` | unsatisfied |
| G14 | assurance | Is there a published assurance case with open defeaters printed and independently reviewed? | always | partial |
| G15 | continuing validity | Does a dependency change revoke or re-certify the result? | unless `no_receipt` | partial |

The three `satisfied` prohibitions are deliberate and are asserted by the validator: **G07 is
unsatisfied** because G3 (executable refinement) is open (`08-TNPS-SEMANTICS.md` §12); **G08 is
unsatisfied** because the two checkers share the signed bit-blaster (`trust-graph.json`); **G13 is
unsatisfied** because no capsule or archive exists (XI.H.1). **G09** and **G15** are at most
partial (`14-fault-model.md`; the `src/proofs.rs` revocation prototype).

G03 is `satisfied` **only in the scope of the abstract Lean model**: `Cert.theorem1` is
unconditional after XI.G.2b (receipt `research/receipts/xi-g2b-unconditional-theorem1.md`). It is
not a statement about the Rust executable. G04 claims no more than G1 supports for the modelled
blast fragment (`research/receipts/xi-g2-blast-fragment.md`) and G2 for the LRAT grammar only
(`research/receipts/xi-g3-parser-lemmas.md`).

## 3. How evidence is checked

- Each gate carries a non-empty list of `{claim, artefact, check}` objects. The artefact is a
  **repository-relative** path, and the validator requires it to exist on disk; absolute and
  parent-relative paths are refused.
- The check is a command or a named test that a reader can run. It is not a promise that the
  command currently passes for every claim; a receipt's own commands are the authority for what
  was measured.
- A `satisfied` gate must carry a `receipt` under `research/receipts/`, and the file must exist.
  Every other status must **not** carry a receipt, so a status cannot be upgraded by editing a
  string in the registry alone.
- `tests/issuance_gates.rs` enforces: exactly fifteen gates with ids `G01`…`G15` in order, one gate
  per declared dimension, a non-empty question and status reason, a total declared applicability
  rule, existing artefacts and non-empty checks, the receipt rule, the four allowed statuses, the
  `not_applicable` rationale, and the G07/G08/G13/G09/G15 prohibitions.

## 4. What this does NOT establish

- **The issuance implementation is not here.** `Issue(C,P) ⇔ ∀g∈G, Satisfied(g,C,P)` is XI.H.4.
  This registry is the policy and its evidence bookkeeping; no program is verified against it, and
  no value in this file is emitted by an issuer.
- **A `satisfied` status is not a theorem.** It is an evidence-citation convention, scoped to the
  cited receipt, its date and its version. It does not establish soundness, refinement, measured
  independence or preservation.
- **The statuses are a dated snapshot.** A receipt can be overtaken by a later change; the tree,
  not this table, is truth, and a disagreement is a reason to re-delegate, not to edit the status.
- **No standard is met and no label is conferred.** In particular, the open gaps that make G07,
  G08 and G13 unsatisfied are not softened by the partial gates around them.
- **No gate is optional.** A gate that is inapplicable must say why, and that rationale is itself
  subject to audit; silence is not `not_applicable`.
