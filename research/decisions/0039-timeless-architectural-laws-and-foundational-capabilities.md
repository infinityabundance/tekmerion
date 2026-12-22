# 0039 — Six timeless architectural laws and seven foundational capabilities (T11.128.2)

- **Status:** Accepted (doctrine and executable checklist/checker adoption; no
  coverage, reserve, admission, kernel, provenance, trusted-base or sealed-policy
  verdict is changed)
- **Date:** 2026-12-22
- **Task:** T11.128.2
- **Decision record:**
  `research/decisions/0039-timeless-architectural-laws-and-foundational-capabilities.md`
- **Canonical doctrine:** `research/DOCTRINE.md` (extended additively; the
  existing seven-invariant doctrine and decision history are preserved)
- **Related decisions:**
  - `research/decisions/0030-architectural-doctrine-and-898-integration.md`
    (seven invariants and tracked progress; unchanged)
  - `research/decisions/0031-defer-interactive-tui-inspector.md` (the decision
    numbered 0031 in the review intake; preserved unchanged)
  - `research/decisions/0038-construction-boundary-and-discovered-level.md`
    (declared construction boundary; unchanged)
- **Machine-readable checklist:** `research/doctrine-laws-checklist.json`
  (schema `tekmerion.doctrine-laws-checklist/1`)
- **TODO adoption baseline:** `research/doctrine-laws-todo-baseline.json`
  (schema `tekmerion.doctrine-laws-todo-baseline/1`)
- **Checker and report:** `src/tools/doctrine_laws.rs`, CLI
  `target/debug/t11_128 doctrine-laws --check` / `--json`, schema
  `schemas/tekmerion.doctrine-laws-check.v1.json`
- **Tests:** `tests/t11_128_doctrine_laws.rs`

## Context

The review intake asks the programme to adopt six timeless architectural laws
and seven foundational capabilities, and to make every future TODO addition
declare which one objective it advances and its trusted-base impact. The
existing doctrine (`research/DOCTRINE.md`, decision 0030) records seven
efficiency invariants and nine multipliers, but does not state the six
timeless laws, the seven capabilities, or a fail-closed queue-addition check.

In this repository the decision numbered `0031` is
`0031-defer-interactive-tui-inspector.md`. Decision history is preserved
unchanged: this new decision references 0031 and 0030 rather than rewriting
them.

## Decision

### 1. Adopt the six timeless architectural laws

1. **L1 —Mathematics must outlive implementation.** A mathematical statement,
   its dependencies and its evidence identity are recorded independently of a
   particular implementation, binary or solver. Implementation change may
   require replay but may not silently erase or redefine the mathematics.
2. **L2 —Trust must be reconstructable.** Trust is not an opaque boolean in a
   stored record. It must be reconstructable from content-addressed evidence,
   independent replay, explicit assumptions/defeaters and declared policy.
3. **L3 —Knowledge must be cumulative.** Verified results, canonical forms,
   applicability judgments and discovered obstructions accumulate in an
   append-only, traceable form; later work reuses them without silently
   overwriting earlier evidence.
4. **L4 —Nothing unverified may silently acquire verified status.** Every
   transition that could promote evidence to an assured/unconditional verdict
   must be checked fail-closed; missing, stale, conditional, unauthorised or
   corrupted evidence is refused, never silently upgraded.
5. **L5 —Complexity must justify its existence.** New machinery must be
   necessary for an explicit objective and must carry its own tests, schema and
   measured receipt; an unverified or unexplained subsystem is not added.
6. **L6 —Assurance machinery must itself be subject to assurance.** The checker,
   algebra, gate, doctrine checker and continuity records are themselves
   subject to finite-model/property checks, adversarial tests, schema
   conformance and receipt review; they do not self-certify.

### 2. Adopt the seven foundational capabilities

- `soundness` — **soundness**: no invalid evidence becomes valid and every
  acceptance step is checked.
- `semantic_correspondence` — **semantic correspondence**: evidence is bound to
  the actual artifact's semantics, not just a filename or claimed digest.
- `canonical_mathematical_knowledge` — **canonical mathematical knowledge**:
  mathematical statements and evidence have deterministic canonical identities
  that support reuse without losing meaning.
- `formal_evidence_lifecycle` — **formal evidence lifecycle**: evidence can be
  reused, composed, compressed, checked for applicability after change,
  migrated, recovered, weakened only when sound, and independently
  reconstructed.
- `recoverable_foundations` — **recoverable foundations**: trust can be
  reconstructed and corrupted storage can be detected and recovered from
  verified copies without accepting corrupted bytes.
- `resource_efficient_reasoning` — **resource-efficient reasoning**: reuse,
  canonicalisation and bounded finite models reduce repeated work without
  weakening assurance.
- `explicit_epistemic_boundaries` — **explicit epistemic boundaries**: every
  claim states its assumptions, defeaters, policy, scope and limitations;
  prototype, executable check and formal proof are not conflated.

The executable spelling is the id list in
`src/tools/doctrine_laws.rs::CAPABILITIES`: `soundness`,
`semantic_correspondence`, `canonical_mathematical_knowledge`,
`formal_evidence_lifecycle`, `recoverable_foundations`,
`resource_efficient_reasoning`, `explicit_epistemic_boundaries`.

### 3. Future TODO additions must advance one objective without expanding the TCB

Every future TODO item added after adoption must declare exactly one objective
from the seven capabilities and its TBC impact. The declaration is either an
inline item line of the form:

```
> Doctrine: objective=<capability-id>; tbc_impact=unchanged
```

or a matching entry in `research/doctrine-laws-checklist.json` naming the
`todo_id`. `tbc_impact` is `unchanged` by default. Any expansion requires
`tbc_impact=approved_expansion` together with an explicit existing decision
record (`tbc_decision=<path>`), and the trusted base never grows without a
decision record (AGENTS.md §9).

Existing TODO items present at adoption time are grandfathered by identifier in
`research/doctrine-laws-todo-baseline.json` (generated by
`t11_128 doctrine-laws --write-baseline`). The checker fails closed on any
post-adoption TODO item with no declaration, any undeclared or multiple
objective, any invalid TBC impact, any checklist entry without a rationale or
with an unknown `todo_id`, missing laws/capabilities, or a decision/doctrine
document that omits an adopted statement.

## Scope and honesty

- The checker is a native Rust structural and declaration checker. It verifies
  that declarations exist and are well formed; it does not prove that the work
  actually advances the declared objective.
- No existing TODO item, coverage ledger, reserve membership, admission,
  kernel, provenance or sealed policy is modified by this decision.
- The six laws and seven capabilities are normative engineering rules; this
  decision does not claim they are mechanised in the HOL Light kernel.
- No `.py` file, protected path, OCaml WIP, network or new dependency is touched.

## Verification

Receipt `research/receipts/t11_128_assurance_algebra_laws_gate_continuity.md`
and raw outputs under `research/receipts/t11_128_measurements/part_a/` record the
actual `doctrine-laws --check`/`--json` outputs, schema conformance, receipt
lint, parity checks and tests.
