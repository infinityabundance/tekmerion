# TRIAGE — M-A…M-F, N1…N12, C.1…C.7, R7…R10

- **Date:** 2026-11-30
- **Purpose:** resolve each open item in TODO Part II against the evidence that already exists,
  rather than leaving it ambiguous. Nothing here is a new measurement.
- **Primary evidence:** `research/04-NOVELTY-REGISTER.md` (class per mechanism and the single
  experiment that would settle it), `research/receipts/g2-prior-art-search.md`,
  `research/protocols/certcut-rfc.md`, `research/protocols/fc-pivot-preregistration.md`.
- **Common blocker:** **F4** — no model credentials exist in this environment, so no arm that
  needs a rollout can run. A second common blocker is that `cadical` is absent, so nothing on the
  SAT/reference route can be measured.

## M — v2 mechanisms (all registered in the novelty register)

| item | class | why it is not closed here | what would move it |
|---|---|---|---|
| **M-A** de-optimisation / twin | **EXISTING** mechanism; s2n-bignum already prescribes it | Re-scoped to an *agent-policy* A/B; needs model rollouts (F4) | two-arm A/B on 40 FC tasks at fixed budget |
| **M-B** external certified algebra (Gröbner/LRAT) into object-code proofs | UNVERIFIED_COMBINATION | Needs a certificate emitter and LRAT checker; `cadical` is absent, so the LRAT leg cannot run | replace one bit-vector side-condition block with an emitted certificate, same theorem |
| **M-C** executable ISA model as falsifier | UNVERIFIED_COMBINATION | Needs an executable model wired before the kernel and a candidate-invariant source; the model-side loop does not exist | kernel-calls per accepted proof, gate on/off, plus refuted-invariant count |
| **M-D** cross-ISA proof transport | UNVERIFIED_COMBINATION (`[†]`) | Same blocker as D2: no proof-term transport mechanism | conditional x86 solve rate vs unconditional, cache order ablated |
| **M-E** DSFB on symbolic-simulation traces | UNVERIFIED_COMBINATION | Same blocker as D4: needs rollout traces and a cut-off run | accepted proofs per kernel call: none / timeout / typed cutoff |
| **M-F** rustc P-256 object vs s2n-bignum spec | UNVERIFIED_COMBINATION | Needs a pinned `rustc` build and the object-level proof pipeline; no new ISA model | prove one openssl-rs P-256 kernel, report object sha256 |

## N — N1…N12

| item | class | status / blocker |
|---|---|---|
| **N1** typed-hole residuals | UNVERIFIED_COMBINATION | **Substrate infeasible on HOL Light**: LCF exposes `thm` values, not partial proof terms (register feasibility warning 1). Needs Lean/Coq/Agda or a bespoke elaborator. Blocked. |
| **N2** CEGIS for lemmas | UNVERIFIED_COMBINATION | Needs an SMT counterexample source (no `cadical`) and a lemma-reuse harness. Blocked. |
| **N3** conformal abstention | **PLAUSIBLY_NOVEL** (the only such row) | Needs calibration + temporal-holdout rollouts (F4). Preregistered caveat: exchangeability fails on a temporal split; fail closed. Blocked. |
| **N4** dense residual reward | **EXISTING** (mechanism) | Not a novelty claim; already contradicted as novel. Evaluation needs training rollouts (F4). Blocked. |
| **N5** proof repair by semantic transport | UNVERIFIED_COMBINATION | Needs a SemantEq-admissible diff and proof-term transport. Blocked with D2/M-D. |
| **N6** dual-logic acceptance + translation certificate | UNVERIFIED_COMBINATION | Needs a HOL→Lean translation and a certificate for the translation itself. No Lean bridge exists. Blocked. |
| **N7** slice ISA equivalence + digest + mutation control | UNVERIFIED_COMBINATION | Needs an executed-instruction slice digest and a semantic mutation that must make the proof fail. Neither exists; the IX.69 slice is a hypothesis-cone slice, not an ISA slice. Blocked. |
| **N8** relational leakage by transformation | UNVERIFIED_COMBINATION | Needs a proved constant-time transformer; not implemented. Blocked. |
| **N9** cross-logic failure intersection | UNVERIFIED_COMBINATION (`[†]`) | Needs a Lean backend. Blocked. |
| **N10** proof difficulty as spec-health | UNVERIFIED_COMBINATION | Needs a difficulty metric invariant to irrelevant edits; can be prototyped from strict inference counts, but the mutation-sensitivity leg needs proof re-runs. Blocked. |
| **N11** GPU-parallel checking | UNVERIFIED_COMBINATION | Needs GPU hardware/CUDA (not present); and by the register's own bound, parallelism helps across independent obligations, not within one derivation. Blocked. |
| **N12** SemantEq transforms as contamination probe | **EXISTING** (mechanism) | Needs model solve-rate measurement for the memorisation score (F4). Blocked. |

## C — CERTCUT RFC

Full design and gate table: `research/protocols/certcut-rfc.md`.

| item | status |
|---|---|
| **C.1** adopt CERTCUT as primary bet | **adopted**; smallest kernel-checked instance is P3 |
| **C.2** gates G0–G5 | G0 met (freeze manifests), G1 met (C3/P1), G2 demonstrated on `num` (P3), G3 partial (seeded/residue reuse on P-521), G4/G5 pending |
| **C.3** arms A0–A6 + L-x | defined in `02-EXPERIMENTS.md`; **blocked (F4)** |
| **C.4** splits S1/S2/S3 | defined; sealed manifests exist; **blocked (F4)** for evaluation |
| **C.5** types | `Intervention` implemented; `AttemptOutcome` mapping recorded; `KernelAccepted` contract recorded, **not implemented** |
| **C.6** module map | **met**: existing tree maps onto harness/trace/obligation/certcut/strategy/evidence/frontier; no fourteen crates |
| **C.7** reject list | **adopted** and recorded in the RFC |

## R — residual channels

| item | status |
|---|---|
| **R7** proof-term channel | blocked with N1 (needs typed holes) |
| **R8** specification channel | blocked: no candidate-spec generator or SemantEq distance implementation |
| **R9** cross-logic channel | blocked with N6/N9 (no Lean backend) |
| **R10** separate numeric from typed residuals | **adopted**: `02-EXPERIMENTS.md` E4 already reports subgoal-count delta, term-size delta, leading-connective match, multiset distance and edit distance separately and forbids summing them without an ablation |
