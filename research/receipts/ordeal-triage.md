# Receipt — Ordeal triage (XI.A.0, O1–O14)

- **Date:** 2026-11-30
- **Purpose:** state, per trial, what exists, what is missing, and whether the missing part is a
  code task, a measurement, or something this environment cannot supply (people, a second
  machine, an external archive). No trial is marked done without an artefact.
- **Rule:** only a theorem passing **every** trial is `TEKMERION-CERTIFIED`. None is.

## XI.A.0 — superset map

**Not written.** Annex A (every requirement of every mapped regime → an Ordeal clause at least as
strong, each with a planted defect) is a document-plus-conformance-suite deliverable. The
authority list exists in `06-TNPS-CHARTER.md` §2; the clause-by-clause superset proof does not.

## Trial status

| Trial | What exists | What is missing | Class of blocker |
|---|---|---|---|
| **O1** statement fidelity | challenge files post-hoc (`ix-o1-challenges.md`); statement/object/judge binding | O1.3 adversarial Pollack corpus (Unicode lookalikes, `T`/`F` printer swap); O1.4 two independent formalisations proved equivalent; O1.5 kernel witnesses; O1.6 spec-mutation sensitivity | measurement + HOL runs |
| **O2** derivation | HOL kernel checks; native five-rule checker; independent test oracle | O2.1 full proof-object export with no trusted tactics; O2.2 a second *product*; O2.3 `cake_lpr` — **binary absent**; O2.4 mutation control on every acceptance path | tooling + external checker |
| **O3** logical diversity | none | a second logic (Dedukti/MM0-style) accepting the same derivation | external system |
| **O4** context closure | `check_axioms()` passes for nine sealed x86 tasks; upstream drop-in 9/9 built | O4.1 empty-kernel re-check; whole-tree upstream build; downstream consumer | HOL runs |
| **O5** artifact binding | object/loader identities; typed revocation engine | digests bound into each proof record; the one-byte flip control end to end | code (engine wiring) |
| **O6** machine-model validity | none here | per-instruction vendor model / silicon co-simulation, digest-bound | external data |
| **O7** toolchain integrity | local reproducible tests | two-machine rebuild; DDC; signed tags with binary provenance | second machine + signing |
| **O8** execution integrity | one platform | two dissimilar platforms; transcript digests; one-bit-flip control | second machine |
| **O9** adversarial robustness | Rust 16/16, lifecycle 5/5, parser 16/16, Python 66/66 non-equivalent; native 19 tamper cases | refusal-site mutation of the **native checker** | code |
| **O10** evaluation integrity | tagged freeze; `verify_freeze` refuses a dirty `tools/`; container isolation (IX.54); one-shot split | container residual limits (host userland, tmpfs judge dir) | process |
| **O11** independence | none | external reviewers and an outside reproducer | **people** |
| **O12** honesty | numbers from receipts; losses beside wins; regression withdraws a claim; exact certification language now in the charter §10 | — | **met** |
| **O13** revocation | engine in `src/lib.rs` (`Store::status`, `Severity`) | not wired to proof records; no control that changing one ISA digest revokes exactly the dependents | code |
| **O14** longevity | plain versioned text in `research/08` | re-implementation test; archived packages with persistent identifiers | external archive |

## The two code-shaped next steps

Of the missing pieces, two are ordinary code tasks with no external dependency:

- **O13.1**: wire `Store`/`Pin`/`EdgeKind` to proof records so a digest change revokes the
  dependent theorems automatically, and add the "change one ISA-model digest → exactly the
  dependents revoke" control.
- **O9.3 (remaining)**: extend the refusal-site mutation campaign to `src/native/*` (the native
  checker's refusal sites are the last uncovered part of the TCB).

The rest need people, a second machine, an external checker (`cake_lpr`, a second logic) or an
archive. They are recorded as blockers, not waived.

## Result

**No theorem is `TEKMERION-CERTIFIED`.** That remains the correct result and is stated in the
charter (§10).
