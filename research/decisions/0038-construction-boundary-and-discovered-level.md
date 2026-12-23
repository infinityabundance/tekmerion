# 0038 — Declared construction boundary and discovered construction level (T11.127.3)

- **Status:** accepted for staging worktree; pending orchestrator publication.
- **Date:** 2026-12-22.
- **Scope:** declaration and checker only. Not on the verdict path. No OCaml or
  HOL Light proof file is changed by this decision.
- **Machine-readable declaration:** `research/construction-boundary.json`
  (schema `tekmerion.construction-boundary/1`).
- **Checker:** `src/tools/construction_boundary.rs` and the
  `t11_127 construction-boundary` native CLI.
- **Tests:** `tests/t11_127_construction_boundary.rs`.

## 1. The line

Written-once knowledge is allowed. It is the fixed substrate that does not
encode the answer to any particular verification task:

1. **Kernel** — the trusted proof kernel and its primitive rules of inference.
2. **Instruction semantics** — written-once operational semantics of the
   instruction set, including exact simulation.
3. **Primitive inference rules** — primitive logical and arithmetic inference
   rules with no family, curve, modulus or routine content.
4. **General algorithms with no domain content** — exact integer/rational
   arithmetic, exact linear algebra, linear programming, integer rounding,
   unification, anti-unification, the generic induction schema, and general
   search with explicit primitive steps, budgets and obstruction handling.

Disallowed human-supplied knowledge is anything that encodes a chosen proof for
a particular operation or family:

- family-specific strategies and templates;
- particular-operation lemmas shaped by a known proof;
- proof-shaped tactic templates or hand-written telescoping advice;
- chain-specific code inserted into a bridge.

The distinction is about **provenance of domain content**, not about length or
difficulty. A long general elimination algorithm is on the allowed side if it
consults only the frozen semantics and arithmetic and never knows a routine,
curve, modulus, atom name or expected answer. A short helper is on the wrong
side if it exists because someone already knew the shape of the proof.

## 2. Frozen primitive set

The primitive set is frozen in
`src/tools/construction_boundary.rs::FROZEN_PRIMITIVES` and must be declared
exactly in the boundary document:

| id | category |
|---|---|
| `kernel` | `kernel` |
| `instruction_semantics` | `instruction_semantics` |
| `primitive_inference_rules` | `primitive_inference_rule` |
| `exact_arithmetic` | `general_algorithm` |
| `exact_linear_algebra` | `general_algorithm` |
| `linear_programming` | `general_algorithm` |
| `integer_rounding` | `general_algorithm` |
| `unification` | `general_algorithm` |
| `anti_unification` | `general_algorithm` |
| `induction_schema` | `general_algorithm` |
| `search` | `general_algorithm` |

Every declaration must list this exact set with `written_once: true` and
`domain_content: false`, and the matching category. Removing a frozen primitive,
adding an unknown id, marking domain content, or using a disallowed category is
refused by the checker. Primitive ids or rationales matching domain-specific
tokens (for example forward-Montgomery/curve/modulus names, `fwd_wc_tel`,
family-strategy or template tokens) are refused even if they appear alongside a
valid frozen set.

The trusted base does not grow silently. Changing the frozen set requires a
new decision record and a schema/checker update.

## 3. Discovered construction level

Any capability beyond the frozen primitive set is at the **discovered**
construction level. It must:

1. be marked `construction_level: "discovered"`;
2. carry a **discovery log** with:
   - a stable `log_id` and `origin`;
   - non-empty `source_certificates` (the system's own successful certificates);
   - an `anti_unification_pattern` and `conjecture`;
   - `induction_base` and `induction_step` checks;
   - the `checker` and a committed `evidence_receipt` path under
     `research/receipts/`;
   - `human_proof_leakage: false`;
   - ordered `construction_steps`, each naming a frozen primitive or an earlier
     discovered capability. Unknown references, cycles and out-of-order forward
     references are refused fail-closed.

A capability cannot also be declared as a primitive. Undeclared capabilities
cannot enter the primitive set. The boundary schema and native checker enforce
these conditions; the checker validates declarations and discovery-log
structure, not mathematical soundness beyond the referenced checker.

The first declared discovered capability is
`weighted_carry_telescope` (`discovery-0001-weighted-carry-telescope`), built
from anti-unified self-generated width-2..9 certificates and a generic
base/step induction check in `src/tools/theory_exploration.rs`. Its construction
steps use only `anti_unification`, `exact_linear_algebra`, `induction_schema` and
`exact_arithmetic`.

## 4. Forward-Montgomery bridge: wrong side of the line

The forward-Montgomery bridge's hand-written lines and telescoping advice
(`tools/bridge_fwd_mont.ml`, including the chain-specific `FWD_WC_TEL_2` and
`FWD_WC_TEL_3` material recorded in `TODO.md`) are **on the wrong side of the
boundary**. They encode a particular carry-chain proof rather than a general
algorithm or written-once semantics. This is recorded in the boundary document
under `recorded_boundary_violations` as:

- `forward_montgomery_bridge_hand_written_lines` (`kind:
  hand_written_chain_specific_lines`);
- `forward_montgomery_telescoping_advice` (`kind:
  hand_written_telescoping_advice`).

Both have `status: recorded_wrong_side_of_boundary` and a removal plan.

### Planned removal (not performed here)

1. Keep `tools/bridge_fwd_mont.ml` and the active T11.135.1 OCaml root
   elimination WIP untouched in this task (binding rule: no OCaml WIP edits).
2. Under T11.127.1/T11.127.7, remove the chain-specific `FWD_WC_TEL_2`,
   `FWD_WC_TEL_3` and hand-written telescoping lines from the production bridge.
3. Re-derive carry-chain elimination from the frozen primitives
   (`exact_linear_algebra`, `instruction_semantics`, `exact_arithmetic`) plus
   the discovery-logged `weighted_carry_telescope` lemma, with no target,
   modulus, literal or atom-name special case.
4. Keep `fwd_split_limit = 4` and fail-closed refusal; validate add/sub chains of
   length 2..9, the private witness family and the development `tomont_p384`
   under the existing capped measurement protocol.
5. Any capability that still needs domain content must be refused or carry a new
   discovery log and decision record.

## 5. Refusals and tests

`tests/t11_127_construction_boundary.rs` verifies the committed declaration
against the schema and checker, and checks fail-closed refusal of:

- a missing frozen primitive;
- an unknown/undeclared primitive;
- a domain-specific primitive id/token;
- `domain_content: true` or `written_once: false`;
- a disallowed category;
- a capability beyond the primitive set without a discovery log;
- a discovery log with a bad evidence path or `human_proof_leakage: true`;
- a discovery step referencing an unknown or cyclic capability;
- a recorded boundary violation without a removal plan or without the
  forward-Montgomery bridge path;
- a missing construction level.

The declaration does not make a claim about the HOL Light kernel, does not edit
the OCaml WIP, and remains not on the verdict path.

## 6. Hand-supplied provenance note — Montgomery helper lemmas (2026-12-23 review)

The per-width Montgomery helper lemmas in the committed dev corpus
(`research/dev-corpus/mont/mont_help_extra.ml`, `mont_help_widths.ml` and
`research/dev-corpus/shared/mont_telescopes.ml`) were written/guided by hand.
The eight generic width-parametric schemas and two block-composition lemmas in
`src/tools/width_parametric.rs` were shaped from those helpers. For provenance
purposes they carry **hand-supplied / hand-guided** domain content and are not
claimed as discovered from the frozen primitives; their before/after operation
counts measure the module's own declared algorithms, not real emitter or kernel
proof steps, and the exact algebra was checked in Rust, not in HOL Light. This
notes provenance only and does not change the frozen primitive set or
the checker declaration.

### Ten HOL width-parametric lemmas — hand-supplied statements (2026-12-23 tidy)

The ten statements in `research/dev-corpus/shared/mont_width_lemmas.ml`
(`WEIGHTED_WORDLIST_WIDTH`, `SUM_WORD_LT_R_WIDTH`, `SELECT_SUM_WIDTH`,
`TELESCOPE_ADD_WIDTH`, `TELESCOPE_PROD_WIDTH`, `EQ_TO_MONT_WIDTH`,
`T_LT_2P_WIDTH`, `TV_REASSOC_WIDTH`, `TELESCOPE_ADD_COMPOSITION_WIDTH`,
`TELESCOPE_PROD_COMPOSITION_WIDTH`) are **hand-supplied statements** under
this decision. Their HOL proofs are new work in that file, but the statements
themselves were written by hand from the committed per-width helpers and the
Rust generic schemas and were **not engine-discovered**. Each statement is
labelled in the proof file and reported by `mont_width_lemmas_check.ml` with
`origin=hand-supplied-decision-0038`. This label does not change the frozen
primitive set, the checker declaration, or any measured claim.

The tidy `WEIGHTED_WORDLIST_WIDTH` row is stated for arbitrary base `B`
against the generalized fold `bignum_of_wordlist_at B`; the prelude
`bignum_of_wordlist` is definitionally base `2 EXP 64`, so the literal
fixed-base equality holds only at `B = 2 EXP 64`
(`WEIGHTED_WORDLIST_64_SPECIALIZATION`). 32-bit halves are `int64` subwords
produced by `word_subword` and instantiate the same fold at `B = 2 EXP 32`
(`WEIGHTED_WORDLIST_32_HALVES`). The composition real cases
(`TELESCOPE_ADD_COMPOSITION_WIDTH_2_4_6` with `B^2`, `B^4`, `B^6`;
`TELESCOPE_PROD_COMPOSITION_WIDTH_2_4_SHIFT` with `B^2`;
`TELESCOPE_ADD_REAL_2_4_6` joining width-2 and width-4 telescopes into width
6) are new proofs, not hand-supplied statement changes. The discovery
experiment in `src/tools/width_parametric.rs` hides these ten lemmas and
reports an honest negative: the engine generalises its own certificates into
one weighted-carry telescope (schema-adjacent to `telescope_add` with
opposite carry orientation and fixed base literal 10), matching 0/10 of the
hand-supplied statements exactly.
